use std::fs::{self, DirBuilder, File};
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Path, PathBuf};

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
    pub root: PathBuf,
    pub level: Level,
    pub local_key: Option<String>,
    pub harness: Option<PathBuf>,
}

pub struct Repository {
    pub root: PathBuf,
    directory: PathBuf,
    id: String,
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
        let root = path.canonicalize().context("cannot open repository")?;
        let id = identity(&root)?;
        let home = PathBuf::from(std::env::var_os("HOME").context("missing HOME")?);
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
        })
    }

    fn file(&self) -> Result<PathBuf> {
        ensure!(
            self.root.canonicalize()? == self.root && identity(&self.root)? == self.id,
            "repository changed"
        );
        let info = self.directory.symlink_metadata()?;
        ensure!(
            info.is_dir()
                && info.mode() & 0o077 == 0
                && self.directory.canonicalize()? == self.directory,
            "expected a private MCP directory"
        );
        Ok(self.directory.join(&self.id))
    }

    pub fn authorized(&self) -> Result<Grant> {
        let grant = self.grant()?;
        if grant.level == Level::Local {
            ensure!(
                grant
                    .local_key
                    .as_ref()
                    .is_some_and(|key| key.starts_with("floc_")
                        && key.len() == 37
                        && std::env::var("FLOW_MCP_LOCAL_KEY").as_ref() == Ok(key)),
                "missing local MCP key"
            );
        } else {
            ensure!(grant.local_key.is_none(), "unexpected local MCP key");
        }
        Ok(grant)
    }

    fn grant(&self) -> Result<Grant> {
        let path = self.file()?;
        let info = path.symlink_metadata()?;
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
        let grant: Grant = serde_json::from_reader(file)?;
        ensure!(
            grant.root == self.root,
            "permission belongs to a different repository"
        );
        if let Some(path) = &grant.harness {
            ensure!(
                trusted_program(path, &self.root)? == *path,
                "Harness path changed"
            );
        }
        Ok(grant)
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
