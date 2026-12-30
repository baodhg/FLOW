use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use tempfile::TempDir;

use crate::error::{Error, ErrorCode, Result};
use crate::git::read;
use crate::process::read_git_as_user;

pub(crate) const PATIENCE: Duration = Duration::from_secs(5);
pub(crate) const RETRY: Duration = Duration::from_millis(25);
const PREFIX: &str = "flow-index-";
const LEFT_BEHIND: Duration = Duration::from_secs(24 * 60 * 60);
const LIMIT: Duration = Duration::from_secs(60);
const MAX_LISTING_BYTES: usize = 512 * 1024 * 1024;

type Entries = BTreeMap<Vec<u8>, Vec<Vec<u8>>>;

pub(crate) struct PrivateIndex<'a> {
    top: &'a Path,
    environment: &'a [(&'a str, &'a str)],
    real: PathBuf,
    folder: TempDir,
}

struct Lock(PathBuf);

impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

impl<'a> PrivateIndex<'a> {
    pub(crate) fn copy(top: &'a Path, environment: &'a [(&'a str, &'a str)]) -> Result<Self> {
        let place = |args: &[&str]| -> Result<PathBuf> {
            Ok(top.join(read(top, args)?.trim_end_matches('\n')))
        };
        let real = place(&["rev-parse", "--git-path", "index"])?;
        let git = place(&["rev-parse", "--absolute-git-dir"])?;
        sweep(&git);
        let folder = tempfile::Builder::new().prefix(PREFIX).tempdir_in(git);
        let folder = folder.map_err(|error| failed("copy the index", error))?;
        let index = Self {
            top,
            environment,
            real,
            folder,
        };
        index.copy_file(&index.real, &index.before())?;
        index.copy_file(&index.before(), &index.path())?;
        Ok(index)
    }

    pub(crate) fn path(&self) -> PathBuf {
        self.folder.path().join("index")
    }

    fn before(&self) -> PathBuf {
        self.folder.path().join("before")
    }

    fn copy_file(&self, from: &Path, to: &Path) -> Result<()> {
        let copied = File::open(from).and_then(|mut source| {
            let metadata = source.metadata()?;
            let mut copy = File::create(to)?;
            io::copy(&mut source, &mut copy)?;
            copy.set_permissions(metadata.permissions())?;
            copy.set_modified(metadata.modified()?)
        });
        match copied {
            Err(error) if error.kind() != ErrorKind::NotFound => {
                Err(failed("copy the index", error))
            }
            _ => Ok(()),
        }
    }

    pub(crate) fn publish(&self, refuse: Option<&dyn Fn(&str) -> Error>) -> Result<()> {
        self.publish_checked(refuse, || Ok(()))
    }

    pub(crate) fn publish_checked(
        &self,
        refuse: Option<&dyn Fn(&str) -> Error>,
        check: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        let (before, after) = (self.entries(&self.before())?, self.entries(&self.path())?);
        let paths = before.keys().chain(after.keys());
        let changed = paths
            .filter(|path| before.get(*path) != after.get(*path))
            .collect::<std::collections::BTreeSet<_>>();
        if changed.is_empty() {
            return Ok(());
        }
        let _lock = self.lock()?;
        let next = self.folder.path().join("next");
        self.copy_file(&self.real, &next)?;
        let now = self.entries(&next)?;
        let mut update = Vec::new();
        for path in changed {
            let (current, wanted) = (now.get(path), after.get(path));
            if current == wanted {
                continue;
            }
            if current != before.get(path) {
                if let Some(refuse) = refuse {
                    return Err(refuse(&String::from_utf8_lossy(path)));
                }
                continue;
            }
            let known = current.or(wanted).and_then(|lines| lines.first());
            let id = known.and_then(|line| line.split(|byte| *byte == b' ').nth(1));
            update.extend([b"0 ", &*vec![b'0'; id.map_or(40, <[u8]>::len)], b"\t", path].concat());
            update.push(0);
            for line in wanted.into_iter().flatten() {
                update.extend_from_slice(line);
                update.push(0);
            }
        }
        if update.is_empty() {
            return Ok(());
        }
        self.git(&["update-index", "-z", "--index-info"], &next, &update)?;
        let _ = self.git(&["update-index", "-q", "--refresh"], &next, &[]);
        check()?;
        fs::rename(&next, &self.real).map_err(|error| failed("replace the index", error))
    }

    fn lock(&self) -> Result<Lock> {
        let place = self.real.with_extension("lock");
        let started = Instant::now();
        loop {
            match OpenOptions::new().write(true).create_new(true).open(&place) {
                Ok(_) => return Ok(Lock(place)),
                Err(error) if error.kind() != ErrorKind::AlreadyExists => {
                    return Err(failed("lock the index", error));
                }
                Err(_) if started.elapsed() < PATIENCE => thread::sleep(RETRY),
                Err(_) => {
                    let reason = format!(
                        "another git process holds {}; if none is running, the file is stale",
                        place.display()
                    );
                    return Err(Error::new(ErrorCode::WorkspaceUnreadable, reason));
                }
            }
        }
    }

    fn entries(&self, index: &Path) -> Result<Entries> {
        let listed = self.git(&["ls-files", "--stage", "-z"], index, &[])?;
        let mut entries = Entries::new();
        for line in listed.split(|byte| *byte == 0) {
            if let Some(at) = line.iter().position(|byte| *byte == b'\t') {
                let lines = entries.entry(line[at + 1..].to_vec()).or_default();
                lines.push(line.to_vec());
            }
        }
        Ok(entries)
    }

    fn git(&self, args: &[&str], index: &Path, input: &[u8]) -> Result<Vec<u8>> {
        let index = index.to_string_lossy();
        let environment = over(self.environment, &index);
        let most = MAX_LISTING_BYTES;
        let done = read_git_as_user(args, self.top, LIMIT, input, &environment, most);
        let done = done.map_err(|error| {
            let reason = format!("cannot run git {}: {error}", args[0]);
            Error::new(ErrorCode::WorkspaceUnreadable, reason)
        })?;
        if done.success {
            return Ok(done.stdout);
        }
        let reason = format!("git {} failed: {}", args[0], done.stderr.trim());
        Err(Error::new(ErrorCode::WorkspaceUnreadable, reason))
    }
}

pub(crate) fn over<'e>(
    environment: &[(&'e str, &'e str)],
    index: &'e str,
) -> Vec<(&'e str, &'e str)> {
    [environment, &[("GIT_INDEX_FILE", index)]].concat()
}

fn sweep(git: &Path) {
    let is_left = |entry: &fs::DirEntry| {
        let changed = entry.metadata().and_then(|metadata| metadata.modified());
        let age = changed.ok().and_then(|changed| changed.elapsed().ok());
        entry.file_name().to_string_lossy().starts_with(PREFIX)
            && age.is_some_and(|age| age > LEFT_BEHIND)
    };
    let entries = fs::read_dir(git).into_iter().flatten().flatten();
    for entry in entries.filter(is_left) {
        let _ = fs::remove_dir_all(entry.path());
    }
}

fn failed(action: &str, error: io::Error) -> Error {
    Error::new(ErrorCode::WorkspaceUnreadable, format!("cannot {action}")).caused_by(error)
}
