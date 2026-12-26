use std::fs::File;
use std::io::Write;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use rustix::fs::{AtFlags, Dir, Mode, OFlags, mkdirat, openat, renameat, statat, unlinkat};
use rustix::io::Errno;
use sha2::{Digest, Sha256};

use crate::handoff::Handoff;

pub struct HandoffStore {
    root: PathBuf,
    home: PathBuf,
    home_dir: File,
    scope: String,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn scope(path: &Path) -> Result<String> {
    let meta = path
        .symlink_metadata()
        .context("cannot inspect repository")?;
    ensure!(meta.is_dir(), "expected a repository directory");
    let hash = Sha256::new()
        .chain_update(path.as_os_str().as_encoded_bytes())
        .chain_update(meta.dev().to_le_bytes())
        .chain_update(meta.ino().to_le_bytes())
        .finalize();
    Ok(format!("{}-", hex(&hash)))
}

fn check_private(file: &File, directory: bool) -> Result<()> {
    let info = file.metadata()?;
    let expected = if directory { 0o700 } else { 0o600 };
    ensure!(
        info.uid() == rustix::process::geteuid().as_raw()
            && info.mode() & 0o7777 == expected
            && (if directory {
                info.is_dir()
            } else {
                info.is_file() && info.nlink() == 1
            }),
        "expected an owner-only handoff {} with mode {expected:o}",
        if directory { "directory" } else { "file" }
    );
    Ok(())
}

fn child(parent: &File, name: &str, create: bool) -> Result<Option<File>> {
    if create {
        match mkdirat(parent, name, Mode::RWXU) {
            Ok(()) | Err(Errno::EXIST) => (),
            Err(error) => return Err(error).context("cannot create private directory"),
        }
    }
    let flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::DIRECTORY | OFlags::NOFOLLOW;
    let file = match openat(parent, name, flags, Mode::empty()) {
        Ok(fd) => File::from(fd),
        Err(Errno::NOENT) if !create => return Ok(None),
        Err(error) => return Err(error).context("cannot open private directory"),
    };
    check_private(&file, true)?;
    ensure!(
        matches!(
            statat(&file, ".git", AtFlags::SYMLINK_NOFOLLOW),
            Err(Errno::NOENT)
        ),
        "cannot store handoffs inside a repository"
    );
    Ok(Some(file))
}

impl HandoffStore {
    pub fn for_repo(path: &Path) -> Result<Self> {
        let home = std::env::var_os("HOME").context("missing HOME")?;
        Self::open(path, Path::new(&home))
    }

    pub fn open(path: &Path, home: &Path) -> Result<Self> {
        ensure!(home.is_absolute(), "HOME must be absolute");
        let root = path.canonicalize().context("cannot locate repository")?;
        let home = home
            .canonicalize()
            .context("cannot locate home directory")?;
        let directory = home.join(".flow-local");
        ensure!(
            !directory.starts_with(&root) && !root.starts_with(&directory),
            "handoffs must be outside the repository"
        );
        let scope = scope(&root)?;
        let home_dir = File::open(&home)?;
        ensure!(
            home_dir.metadata()?.is_dir()
                && home_dir.metadata()?.uid() == rustix::process::geteuid().as_raw(),
            "home must belong to the current user"
        );
        Ok(Self {
            root,
            home,
            home_dir,
            scope,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn directory(&self, create: bool) -> Result<Option<File>> {
        ensure!(scope(&self.root)? == self.scope, "repository changed");
        for ancestor in self.home.ancestors() {
            ensure!(
                matches!(ancestor.join(".git").symlink_metadata(),Err(e) if e.kind()==std::io::ErrorKind::NotFound),
                "cannot guarantee handoffs are outside a repository"
            );
        }
        let original = self.home_dir.metadata()?;
        let current = self.home.symlink_metadata()?;
        ensure!(
            current.is_dir()
                && current.dev() == original.dev()
                && current.ino() == original.ino()
                && self.home.canonicalize()? == self.home,
            "home directory changed"
        );
        let Some(parent) = child(&self.home_dir, ".flow-local", create)? else {
            return Ok(None);
        };
        child(&parent, "handoffs", create)
    }

    fn filename(&self, id: &str) -> String {
        format!("{}{}.json", self.scope, hex(&Sha256::digest(id)))
    }

    fn read_entry(&self, directory: &File, name: &str) -> Result<Option<Handoff>> {
        let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
        let file = match openat(directory, name, flags, Mode::empty()) {
            Ok(fd) => File::from(fd),
            Err(Errno::NOENT) => return Ok(None),
            Err(error) => return Err(error).context("cannot open handoff file"),
        };
        check_private(&file, false)?;
        let record = Handoff::read(file)?;
        ensure!(
            self.filename(record.task_id()) == name,
            "handoff task ID does not match its file"
        );
        Ok(Some(record))
    }

    pub fn load(&self, id: &str) -> Result<Option<Handoff>> {
        let Some(directory) = self.directory(false)? else {
            return Ok(None);
        };
        self.read_entry(&directory, &self.filename(id))
    }

    pub fn list(&self) -> Result<Vec<(String, String)>> {
        let mut entries = Vec::new();
        if let Some(directory) = self.directory(false)? {
            for item in Dir::read_from(&directory)? {
                let item = item?;
                let Ok(name) = item.file_name().to_str() else {
                    continue;
                };
                if name.starts_with(&self.scope) && name.ends_with(".json") {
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

fn replace(directory: &File, name: &str, content: &[u8]) -> Result<()> {
    let nonce = getrandom::u64().map_err(|_| anyhow::anyhow!("cannot generate temporary name"))?;
    let temp = format!(".{nonce:016x}.tmp");
    let flags = OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC | OFlags::NOFOLLOW;
    let mut file = File::from(openat(
        directory,
        temp.as_str(),
        flags,
        Mode::RUSR | Mode::WUSR,
    )?);
    let mut write = || -> Result<()> {
        check_private(&file, false)?;
        file.write_all(content)?;
        file.sync_all()?;
        renameat(directory, temp.as_str(), directory, name)?;
        Ok(())
    };
    if let Err(error) = write() {
        unlinkat(directory, temp.as_str(), AtFlags::empty())
            .context("save failed and could not remove temporary handoff")?;
        return Err(error).context("cannot save handoff");
    }
    Ok(())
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
