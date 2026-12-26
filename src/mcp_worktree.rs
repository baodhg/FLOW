use std::fs::{File, OpenOptions};
use std::io::Read;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use rustix::fs::OFlags;

pub struct Worktree {
    pub path: PathBuf,
    handles: Vec<File>,
}

fn open(path: &Path, directory: bool) -> Result<File> {
    let flags = OFlags::NOFOLLOW | OFlags::NONBLOCK;
    let info = path
        .symlink_metadata()
        .context("missing Git worktree link")?;
    ensure!(
        (if directory {
            info.is_dir()
        } else {
            info.is_file()
        }) && path.canonicalize()? == path,
        "expected a real Git worktree path without symlinks"
    );
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(flags.bits() as i32)
        .open(path)?;
    let opened = file.metadata()?;
    ensure!(
        (info.dev(), info.ino()) == (opened.dev(), opened.ino()),
        "Git worktree path changed"
    );
    Ok(file)
}

fn pointer(file: &File) -> Result<String> {
    let mut text = String::new();
    file.take(8193).read_to_string(&mut text)?;
    let value = text.strip_suffix('\n').unwrap_or(&text);
    ensure!(
        text.len() <= 8192 && !value.is_empty() && !value.contains(['\r', '\n', '\0']),
        "invalid Git worktree pointer"
    );
    Ok(value.to_owned())
}

fn resolve(base: &Path, pointer: &str) -> Result<PathBuf> {
    let mut base = base;
    let mut path = Path::new(pointer);
    while let Ok(rest) = path.strip_prefix("..") {
        base = base
            .parent()
            .context("Git worktree pointer escapes the filesystem root")?;
        path = rest;
    }
    ensure!(
        !path
            .components()
            .any(|component| component == std::path::Component::ParentDir),
        "ambiguous Git worktree pointer"
    );
    Ok(base.join(path))
}

fn admin_folder(path: &Path, marker: &str) -> Result<PathBuf> {
    resolve(
        path,
        marker
            .strip_prefix("gitdir: ")
            .context("invalid worktree .git file")?,
    )
}

pub struct LinkedGit {
    pub common: PathBuf,
    pub admin: PathBuf,
}

pub fn linked_git(path: &Path) -> Result<LinkedGit> {
    let marker = open(&path.join(".git"), false)?;
    let admin = admin_folder(path, &pointer(&marker)?)?;
    let root = admin
        .ancestors()
        .nth(3)
        .context("worktree does not belong to a repository")?;
    Worktree::bind(root, path)?;
    Ok(LinkedGit {
        common: root.join(".git"),
        admin,
    })
}

impl Worktree {
    pub fn bind(root: &Path, path: &Path) -> Result<Self> {
        let mut handles = vec![open(root, true)?, open(path, true)?];
        if root != path {
            let common = root.join(".git");
            let registry = common.join("worktrees");
            let marker = path.join(".git");
            let forward = open(&marker, false)?;
            let text = pointer(&forward)?;
            let admin = admin_folder(path, &text)?;
            ensure!(
                admin.parent() == Some(registry.as_path()),
                "worktree does not belong to the approved repository"
            );
            handles.extend([
                forward,
                open(&common, true)?,
                open(&registry, true)?,
                open(&admin, true)?,
            ]);
            let reverse = open(&admin.join("gitdir"), false)?;
            ensure!(
                resolve(&admin, &pointer(&reverse)?)? == marker,
                "Git worktree backlink does not match the session"
            );
            let shared = open(&admin.join("commondir"), false)?;
            let value = pointer(&shared)?;
            ensure!(
                resolve(&admin, &value)? == common,
                "Git worktree common directory does not match the repository"
            );
            handles.extend([reverse, shared]);
        }
        Ok(Self {
            path: path.to_owned(),
            handles,
        })
    }

    pub fn verify(&self, root: &Path) -> Result<()> {
        let active = Self::bind(root, &self.path)?;
        for (old, new) in self.handles.iter().zip(active.handles) {
            let old = old.metadata()?;
            let new = new.metadata()?;
            ensure!(
                (old.dev(), old.ino()) == (new.dev(), new.ino()),
                "Git worktree changed since launch"
            );
        }
        Ok(())
    }
}
