use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

use flow_local::error::{Error, ErrorCode, Result};

const PATIENCE: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Scope {
    Worktree(PathBuf),
    Remote(PathBuf),
    Stashes(PathBuf),
}

impl Scope {
    pub fn worktree(folder: &Path) -> Self {
        Self::Worktree(resolved(folder))
    }

    pub fn remote(folder: &Path) -> Self {
        Self::Remote(resolved(folder))
    }

    pub fn stashes(main_tree: &Path) -> Self {
        Self::Stashes(resolved(main_tree))
    }

    fn place(&self) -> &'static str {
        match self {
            Self::Worktree(_) | Self::Remote(_) => "this worktree",
            Self::Stashes(_) => "another worktree of this repository",
        }
    }
}

fn resolved(folder: &Path) -> PathBuf {
    folder
        .canonicalize()
        .unwrap_or_else(|_| folder.to_path_buf())
}

pub struct GitTurns {
    running: Mutex<BTreeMap<Scope, String>>,
    ended: Condvar,
    patience: Duration,
}

impl Default for GitTurns {
    fn default() -> Self {
        Self::waiting(PATIENCE)
    }
}

impl GitTurns {
    fn waiting(patience: Duration) -> Self {
        Self {
            running: Mutex::default(),
            ended: Condvar::new(),
            patience,
        }
    }

    pub fn take(&self, command: &str, scopes: Vec<Scope>) -> Result<Turn<'_>> {
        let running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        let is_blocked = |running: &mut BTreeMap<Scope, String>| {
            scopes.iter().any(|scope| running.contains_key(scope))
        };
        let (mut running, _) = self
            .ended
            .wait_timeout_while(running, self.patience, is_blocked)
            .unwrap_or_else(PoisonError::into_inner);
        let blocking = scopes
            .iter()
            .find_map(|scope| Some((scope.place(), running.get(scope)?)));
        if let Some((place, other)) = blocking {
            return Err(Error::new(
                ErrorCode::InvalidArgument,
                format!("{other:?} is still running in {place}; try again when it ends"),
            ));
        }
        for scope in &scopes {
            running.insert(scope.clone(), command.to_owned());
        }
        Ok(Turn {
            turns: self,
            scopes,
        })
    }
}

pub struct Turn<'a> {
    turns: &'a GitTurns,
    scopes: Vec<Scope>,
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        let running = self.turns.running.lock();
        let mut running = running.unwrap_or_else(PoisonError::into_inner);
        for scope in &self.scopes {
            running.remove(scope);
        }
        drop(running);
        self.turns.ended.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(name: &str) -> Scope {
        Scope::worktree(Path::new(name))
    }

    #[test]
    fn cùng_cây_thì_chờ_rồi_nêu_tên_lệnh_đang_chạy_còn_cây_khác_chạy_ngay() {
        let turns = GitTurns::waiting(Duration::from_millis(50));
        let commit = turns.take("commit changes", vec![tree("/a")]).unwrap();
        let refused = turns.take("push", vec![tree("/a")]).err().unwrap();
        assert_eq!(
            refused.to_string(),
            "\"commit changes\" is still running in this worktree; try again when it ends"
        );
        drop(turns.take("push", vec![tree("/b")]).unwrap());
        drop(commit);
        drop(turns.take("push", vec![tree("/a")]).unwrap());
    }

    #[test]
    fn bị_từ_chối_vì_stash_thì_không_giữ_lại_khoá_của_cây() {
        let turns = GitTurns::waiting(Duration::from_millis(50));
        let stashes = Scope::stashes(Path::new("/a"));
        let first = turns.take("stash", vec![tree("/a"), stashes.clone()]);
        let first = first.unwrap();
        let refused = turns.take("unstash", vec![tree("/b"), stashes]);
        let refused = refused.err().unwrap().to_string();
        assert!(refused.contains("another worktree"), "{refused}");
        drop(turns.take("push", vec![tree("/b")]).unwrap());
        drop(first);
    }

    #[test]
    fn lệnh_hỏng_giữa_chừng_vẫn_nhả_khoá() {
        let turns = GitTurns::waiting(Duration::from_millis(50));
        let broken = std::thread::scope(|scope| {
            let run = scope.spawn(|| {
                let _turn = turns.take("push", vec![tree("/a")]).unwrap();
                panic!("stopped early");
            });
            run.join()
        });
        assert!(broken.is_err());
        drop(turns.take("push", vec![tree("/a")]).unwrap());
    }

    #[test]
    fn lượt_đang_chờ_chạy_tiếp_ngay_khi_lượt_trước_xong() {
        let turns = GitTurns::waiting(Duration::from_secs(20));
        let started = std::time::Instant::now();
        let first = turns.take("commit changes", vec![tree("/a")]).unwrap();
        std::thread::scope(|scope| {
            let next = scope.spawn(|| turns.take("push", vec![tree("/a")]).is_ok());
            std::thread::sleep(Duration::from_millis(50));
            drop(first);
            assert!(next.join().unwrap());
        });
        assert!(started.elapsed() < Duration::from_secs(10));
    }
}
