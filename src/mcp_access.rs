use std::fs::{self, DirBuilder, File};
use std::io::ErrorKind;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Path, PathBuf};

use crate::mcp_worktree::Worktree;
use anyhow::{Context, Result, ensure};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Local,
    Standard,
    Extended,
    #[serde(skip)]
    Revoke,
}

#[derive(PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grant {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub desk_worktrees: bool,
    pub root: PathBuf,
    pub level: Level,
    pub local_key: Option<String>,
    pub harness: Option<PathBuf>,
}

pub struct Repository {
    pub root: PathBuf,
    directory: PathBuf,
    id: String,
    session: Option<Worktree>,
}

fn identity(root: &Path) -> Result<String> {
    let info = root.symlink_metadata()?;
    ensure!(info.is_dir(), "repository must be a directory");
    Ok(format!("{}-{}.json", info.dev(), info.ino()))
}

pub fn trusted_program(path: &Path, root: &Path) -> Result<PathBuf> {
    ensure!(path.is_absolute(), "use an absolute Harness path");
    let program = path.canonicalize()?;
    ensure!(
        program.is_file() && !program.starts_with(root),
        "Harness must be a file outside the repository"
    );
    Ok(program)
}

impl Repository {
    pub fn open(path: &Path) -> Result<Self> {
        let home = PathBuf::from(std::env::var_os("HOME").context("missing HOME")?);
        Self::with_home(path, &home)
    }

    pub fn desk(root: &Path, session: &Path, home: &Path) -> Result<Self> {
        let mut repo = Self::with_home(root, home)?;
        ensure!(root == repo.root, "expected the canonical Desk repository");
        ensure!(
            !repo.directory.starts_with(session) && !session.starts_with(&repo.directory),
            "MCP permissions must be outside the worktree"
        );
        repo.session = Some(Worktree::bind(root, session)?);
        Ok(repo)
    }

    pub(crate) fn is_desk(&self) -> bool {
        self.session.is_some()
    }

    fn with_home(path: &Path, home: &Path) -> Result<Self> {
        let root = path.canonicalize().context("cannot open repository")?;
        let id = identity(&root)?;
        ensure!(home.is_absolute(), "HOME must be absolute");
        let directory = home.canonicalize()?.join(".flow-local-mcp");
        ensure!(
            !directory.starts_with(&root) && !root.starts_with(&directory),
            "MCP permissions must be outside the repository"
        );
        Ok(Self {
            root,
            directory,
            id,
            session: None,
        })
    }

    fn file(&self) -> Result<PathBuf> {
        self.permission_path()?
            .context("missing MCP permission directory")
    }

    fn permission_path(&self) -> Result<Option<PathBuf>> {
        ensure!(
            self.root.canonicalize()? == self.root && identity(&self.root)? == self.id,
            "repository changed"
        );
        let info = match self.directory.symlink_metadata() {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            result => result?,
        };
        ensure!(
            info.is_dir()
                && info.mode() & 0o077 == 0
                && self.directory.canonicalize()? == self.directory,
            "expected a private MCP directory"
        );
        Ok(Some(self.directory.join(&self.id)))
    }

    pub fn authorized(&self) -> Result<Grant> {
        let mut grant = self.grant()?;
        if let Some(session) = &self.session {
            session.verify(&self.root)?;
            ensure!(
                grant.includes_desk(),
                "Desk worktrees require confirmed standard or extended access"
            );
            if let Some(program) = &grant.harness {
                trusted_program(program, &session.path)?;
            }
            grant.root = session.path.clone();
        }
        if grant.level == Level::Local {
            ensure!(
                grant
                    .valid_local_key()
                    .is_some_and(|key| std::env::var("FLOW_MCP_LOCAL_KEY").as_deref() == Ok(key)),
                "missing local MCP key"
            );
        } else {
            ensure!(grant.local_key.is_none(), "unexpected local MCP key");
        }
        Ok(grant)
    }

    fn grant(&self) -> Result<Grant> {
        self.grant_if_present()?
            .context("missing MCP permission file")
    }

    fn grant_if_present(&self) -> Result<Option<Grant>> {
        let Some(path) = self.permission_path()? else {
            return Ok(None);
        };
        let info = match path.symlink_metadata() {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            result => result?,
        };
        ensure!(
            info.is_file() && info.mode() & 0o077 == 0 && info.len() <= 16384,
            "invalid MCP permission file"
        );
        let file = File::open(path)?;
        let opened = file.metadata()?;
        ensure!(
            (opened.dev(), opened.ino()) == (info.dev(), info.ino()),
            "MCP permission file changed"
        );
        let grant: Grant =
            serde_json::from_reader(file).context("the MCP permission file is not valid JSON")?;
        ensure!(
            grant.root == self.root,
            "permission belongs to a different repository"
        );
        if let Some(path) = &grant.harness {
            let program = trusted_program(path, &self.root)
                .context("the saved Harness program cannot be used")?;
            ensure!(program == *path, "Harness path changed");
        }
        Ok(Some(grant))
    }

    pub fn save(&self, grant: &Grant) -> Result<()> {
        if grant.level == Level::Revoke {
            fs::remove_file(self.file()?).context("cannot revoke MCP access")?;
            return Ok(());
        }
        if !self.directory.try_exists()? {
            DirBuilder::new().mode(0o700).create(&self.directory)?;
        }
        let destination = self.file()?;
        let mut pending = tempfile::NamedTempFile::new_in(&self.directory)?;
        serde_json::to_writer(&mut pending, grant)?;
        pending.as_file().sync_all()?;
        pending.persist(destination)?;
        ensure!(self.grant()? == *grant, "saved permission changed");
        Ok(())
    }
}

impl Grant {
    fn valid_local_key(&self) -> Option<&str> {
        self.local_key
            .as_deref()
            .filter(|key| key.starts_with("floc_") && key.len() == 37)
    }

    fn includes_desk(&self) -> bool {
        self.desk_worktrees
            && matches!(self.level, Level::Standard | Level::Extended)
            && self.local_key.is_none()
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DeskLevel {
    None,
    Local,
    Standard,
    Extended,
    Unreadable,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WorktreeAccess {
    Inactive,
    Confirm,
    Enabled,
    Unknown,
}

#[derive(Clone, Debug, Serialize)]
pub struct DeskAccess {
    pub root: String,
    pub level: DeskLevel,
    pub worktrees: WorktreeAccess,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub harness: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
}

impl DeskAccess {
    pub fn enabled(&self) -> bool {
        matches!(self.worktrees, WorktreeAccess::Enabled)
    }

    pub fn read(root: &Path, home: &Path) -> Self {
        let grant = Repository::with_home(root, home).and_then(|repository| {
            ensure!(
                repository.root.to_str().is_some(),
                "repository path is not valid UTF-8"
            );
            repository.grant_if_present()
        });
        let problem = match &grant {
            Err(error) => Some(error.to_string()),
            Ok(_) => None,
        };
        let (level, worktrees, harness) = match grant {
            Ok(None) => (DeskLevel::None, WorktreeAccess::Inactive, None),
            Ok(Some(grant)) if grant.level == Level::Local && grant.valid_local_key().is_some() => {
                (DeskLevel::Local, WorktreeAccess::Inactive, grant.harness)
            }
            Ok(Some(grant))
                if matches!(grant.level, Level::Standard | Level::Extended)
                    && grant.local_key.is_none() =>
            {
                let level = if grant.level == Level::Standard {
                    DeskLevel::Standard
                } else {
                    DeskLevel::Extended
                };
                let worktrees = if grant.includes_desk() {
                    WorktreeAccess::Enabled
                } else {
                    WorktreeAccess::Confirm
                };
                (level, worktrees, grant.harness)
            }
            _ => (DeskLevel::Unreadable, WorktreeAccess::Unknown, None),
        };
        let problem = problem.or_else(|| {
            matches!(level, DeskLevel::Unreadable)
                .then(|| "the saved permission and its local key do not match".to_owned())
        });
        Self {
            root: root.to_string_lossy().into_owned(),
            level,
            worktrees,
            harness,
            problem,
        }
    }
}

pub fn desk_access(root: &Path, home: &Path) -> bool {
    DeskAccess::read(root, home).enabled()
}
