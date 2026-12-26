use std::fs::File;
use std::io::Write;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use rustix::fs::{AtFlags, Mode, OFlags, mkdirat, openat, renameat, statat, unlinkat};
use rustix::io::Errno;
use sha2::{Digest, Sha256};

pub struct PrivateStore {
    root: PathBuf,
    home: PathBuf,
    home_dir: File,
    scope: String,
    folder: &'static str,
}

pub fn hex(bytes: &[u8]) -> String {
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
        "expected an owner-only {} with mode {expected:o}",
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
        "cannot store private data inside a repository"
    );
    Ok(Some(file))
}

impl PrivateStore {
    pub fn for_repo(path: &Path, folder: &'static str) -> Result<Self> {
        let home = std::env::var_os("HOME").context("missing HOME")?;
        Self::open(path, Path::new(&home), folder)
    }

    pub fn open(path: &Path, home: &Path, folder: &'static str) -> Result<Self> {
        ensure!(home.is_absolute(), "HOME must be absolute");
        let root = path.canonicalize().context("cannot locate repository")?;
        let home = home
            .canonicalize()
            .context("cannot locate home directory")?;
        let directory = home.join(".flow-local");
        ensure!(
            !directory.starts_with(&root) && !root.starts_with(&directory),
            "private data must be outside the repository"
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
            folder,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn scope(&self) -> &str {
        &self.scope
    }

    pub fn directory(&self, create: bool) -> Result<Option<File>> {
        ensure!(scope(&self.root)? == self.scope, "repository changed");
        for ancestor in self.home.ancestors() {
            ensure!(
                matches!(ancestor.join(".git").symlink_metadata(),Err(e) if e.kind()==std::io::ErrorKind::NotFound),
                "cannot guarantee private data is outside a repository"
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
        child(&parent, self.folder, create)
    }
}

pub fn open_file(directory: &File, name: &str) -> Result<Option<File>> {
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let file = match openat(directory, name, flags, Mode::empty()) {
        Ok(fd) => File::from(fd),
        Err(Errno::NOENT) => return Ok(None),
        Err(error) => return Err(error).context("cannot open private file"),
    };
    check_private(&file, false)?;
    Ok(Some(file))
}

pub fn replace(directory: &File, name: &str, content: &[u8]) -> Result<()> {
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
            .context("save failed and could not remove the temporary file")?;
        return Err(error).context("cannot save private file");
    }
    Ok(())
}
