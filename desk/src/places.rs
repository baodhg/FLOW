use std::path::{Path, PathBuf};

use flow_local::error::Result;
use flow_local::workspace;

use crate::agents::AgentRegistry;
use crate::folder::Selection;

pub struct Place {
    pub root: PathBuf,
    pub path: String,
    is_outside: bool,
}

impl Place {
    pub fn find(selection: &Selection, registry: &AgentRegistry, wanted: &str) -> Result<Self> {
        Self::from_root(selection.root()?, registry, wanted)
    }

    pub(crate) fn from_root(root: PathBuf, registry: &AgentRegistry, wanted: &str) -> Result<Self> {
        if Path::new(wanted).is_absolute()
            && let Some(worktrees) = worktree_folder(registry)?
            && let Some(path) = path_under(&worktrees, wanted)
        {
            return Ok(Self {
                root: worktrees,
                path,
                is_outside: true,
            });
        }
        Ok(Self {
            root,
            path: wanted.to_owned(),
            is_outside: false,
        })
    }

    pub fn folder(&self) -> Result<PathBuf> {
        let path = if self.path == "." { "" } else { &self.path };
        workspace::locate_folder(&self.root, path)
    }

    pub fn name(&self, path: &str) -> String {
        if self.is_outside {
            self.root.join(path).display().to_string()
        } else {
            path.to_owned()
        }
    }
}

pub fn allowed_folders(selection: &Selection, registry: &AgentRegistry) -> Result<Vec<PathBuf>> {
    let mut folders = vec![selection.root()?];
    folders.extend(worktree_folder(registry)?);
    Ok(folders)
}

pub fn worktree_folder(registry: &AgentRegistry) -> Result<Option<PathBuf>> {
    let chosen = registry.settings()?.worktree_directory;
    Ok(chosen.and_then(|folder| folder.canonicalize().ok()))
}

fn path_under(folder: &Path, location: &str) -> Option<String> {
    let path = Path::new(location).strip_prefix(folder).ok()?.to_str()?;
    Some(path.to_owned())
}
