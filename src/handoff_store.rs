use std::fs::File;
use std::path::Path;

use anyhow::{Context, Result, ensure};
use rustix::fs::{AtFlags, Dir, unlinkat};
use sha2::{Digest, Sha256};

use crate::handoff::Handoff;
use crate::private_store::{PrivateStore, hex, open_file, replace};

const FOLDER: &str = "handoffs";

pub struct HandoffStore {
    files: PrivateStore,
}

impl HandoffStore {
    pub fn for_repo(path: &Path) -> Result<Self> {
        let files = PrivateStore::for_repo(path, FOLDER)?;
        Ok(Self { files })
    }

    pub fn open(path: &Path, home: &Path) -> Result<Self> {
        let files = PrivateStore::open(path, home, FOLDER)?;
        Ok(Self { files })
    }

    pub fn root(&self) -> &Path {
        self.files.root()
    }

    fn filename(&self, id: &str) -> String {
        format!("{}{}.json", self.files.scope(), hex(&Sha256::digest(id)))
    }

    fn read_entry(&self, directory: &File, name: &str) -> Result<Option<Handoff>> {
        let Some(file) = open_file(directory, name)? else {
            return Ok(None);
        };
        let record = Handoff::read(file)?;
        ensure!(
            self.filename(record.task_id()) == name,
            "handoff task ID does not match its file"
        );
        Ok(Some(record))
    }

    pub fn load(&self, id: &str) -> Result<Option<Handoff>> {
        let Some(directory) = self.files.directory(false)? else {
            return Ok(None);
        };
        self.read_entry(&directory, &self.filename(id))
    }

    pub fn list(&self) -> Result<Vec<(String, String)>> {
        let mut entries = Vec::new();
        if let Some(directory) = self.files.directory(false)? {
            for item in Dir::read_from(&directory)? {
                let item = item?;
                let Ok(name) = item.file_name().to_str() else {
                    continue;
                };
                if name.starts_with(self.files.scope()) && name.ends_with(".json") {
                    let record = self
                        .read_entry(&directory, name)?
                        .context("handoff disappeared while listing")?;
                    entries.push((record.task_id().to_owned(), record.status().to_owned()));
                }
            }
        }
        entries.sort();
        Ok(entries)
    }

    pub fn change(&self, previous: Option<&Handoff>, next: Option<&Handoff>) -> Result<()> {
        let id = next.or(previous).context("missing handoff")?.task_id();
        ensure!(
            previous.is_none_or(|item| item.task_id() == id),
            "cannot change the task ID"
        );
        let directory = self
            .files
            .directory(previous.is_none())?
            .context("handoff directory disappeared")?;
        directory.lock().context("cannot lock handoff directory")?;
        let filename = self.filename(id);
        let current = self.read_entry(&directory, &filename)?;
        ensure!(
            serde_json::to_vec(&current)? == serde_json::to_vec(&previous)?,
            "handoff changed since preview, review again"
        );
        if let Some(next) = next {
            replace(&directory, &filename, &serde_json::to_vec(next)?)?;
        } else {
            unlinkat(&directory, filename.as_str(), AtFlags::empty())
                .context("cannot delete handoff")?;
        }
        directory
            .sync_all()
            .context("change applied but cannot confirm directory sync")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handoff::tests::sample;
    use std::fs;
    use std::os::unix::fs::{PermissionsExt, symlink};
    use tempfile::tempdir;

    fn checkpoint(next: &str) -> Handoff {
        let mut value = sample();
        value["next"] = serde_json::json!(next);
        Handoff::read(value.to_string().as_bytes()).unwrap()
    }

    #[test]
    fn tách_repo_và_chặn_thay_hoặc_xóa_với_xác_nhận_cũ() {
        let home = tempdir().unwrap();
        let repo = tempdir().unwrap();
        let other = tempdir().unwrap();
        let store = HandoffStore::open(repo.path(), home.path()).unwrap();
        let first = checkpoint("one");
        let second = checkpoint("two");
        assert!(store.load("renew").unwrap().is_none());
        assert!(!home.path().join(".flow-local").exists());
        store.change(None, Some(&first)).unwrap();
        assert!(store.load("renew").unwrap().is_some());
        assert!(
            HandoffStore::open(other.path(), home.path())
                .unwrap()
                .load("renew")
                .unwrap()
                .is_none()
        );
        assert!(store.change(None, Some(&second)).is_err());
        store.change(Some(&first), Some(&second)).unwrap();
        assert!(store.change(Some(&first), None).is_err());
        assert!(store.change(Some(&first), Some(&first)).is_err());
        store.change(Some(&second), None).unwrap();
        assert!(store.load("renew").unwrap().is_none());
    }

    #[test]
    fn không_ghi_trong_repo_hoặc_qua_liên_kết() {
        let home = tempdir().unwrap();
        let repo = tempdir().unwrap();
        assert!(HandoffStore::open(home.path(), home.path()).is_err());
        symlink(repo.path(), home.path().join(".flow-local")).unwrap();
        let store = HandoffStore::open(repo.path(), home.path()).unwrap();
        assert!(store.change(None, Some(&checkpoint("one"))).is_err());
        assert_eq!(fs::read_dir(repo.path()).unwrap().count(), 0);
    }

    #[test]
    fn chỉ_đọc_một_tệp_riêng_đúng_quyền_và_không_ghi_đè_tệp_hỏng() {
        let home = tempdir().unwrap();
        let repo = tempdir().unwrap();
        let store = HandoffStore::open(repo.path(), home.path()).unwrap();
        let first = checkpoint("one");
        store.change(None, Some(&first)).unwrap();
        let directory = home.path().join(".flow-local/handoffs");
        let file = fs::read_dir(&directory)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!((mode(&directory), mode(&file)), (0o700, 0o600));
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(store.load("renew").is_err());
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        fs::write(&file, "invalid").unwrap();
        assert!(store.change(Some(&first), Some(&first)).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), "invalid");
        let link = directory.join("other");
        fs::rename(&file, &link).unwrap();
        symlink(&link, &file).unwrap();
        assert!(store.load("renew").is_err());
        fs::remove_file(&file).unwrap();
        fs::write(&link, serde_json::to_vec(&first).unwrap()).unwrap();
        fs::hard_link(&link, &file).unwrap();
        assert!(store.load("renew").is_err());
    }

    #[test]
    fn hai_phiên_cùng_tạo_chỉ_một_bản_được_lưu() {
        let home = tempdir().unwrap();
        let repo = tempdir().unwrap();
        let store = HandoffStore::open(repo.path(), home.path()).unwrap();
        let outcomes = std::thread::scope(|threads| {
            let run = |next| store.change(None, Some(&checkpoint(next))).is_ok();
            let one = threads.spawn(move || run("first"));
            let two = threads.spawn(move || run("second"));
            [one.join().unwrap(), two.join().unwrap()]
        });
        assert_ne!(outcomes[0], outcomes[1]);
        assert_eq!(
            store.list().unwrap(),
            vec![("renew".to_string(), "in_progress".to_string())]
        );
    }

    #[test]
    fn đổi_thư_mục_nhà_thành_liên_kết_trong_lúc_xác_nhận() {
        let temp = tempdir().unwrap();
        let home = temp.path().join("home");
        let repo = temp.path().join("repo");
        fs::create_dir(&home).unwrap();
        fs::create_dir(&repo).unwrap();
        let store = HandoffStore::open(&repo, &home).unwrap();
        fs::remove_dir(&home).unwrap();
        symlink(&repo, &home).unwrap();
        assert!(store.change(None, Some(&checkpoint("next"))).is_err());
        assert_eq!(fs::read_dir(&repo).unwrap().count(), 0);
    }
}
