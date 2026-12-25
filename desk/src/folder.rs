use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use flow_local::error::{Error, ErrorCode, Result, require};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OpenedFolder {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Default)]
pub struct Selection(Mutex<Option<PathBuf>>);

impl Selection {
    pub fn choose(&self, folder: &Path) -> Result<OpenedFolder> {
        let unreadable = || format!("cannot open folder {}", folder.display());
        let root = folder.canonicalize().map_err(|error| {
            Error::new(ErrorCode::WorkspaceUnreadable, unreadable()).caused_by(error)
        })?;
        require(root.is_dir(), ErrorCode::WorkspaceUnreadable, || {
            format!("{} is not a folder", folder.display())
        })?;
        let opened = describe(&root);
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(root);
        Ok(opened)
    }

    pub fn current(&self) -> Option<OpenedFolder> {
        self.folder().as_deref().map(describe)
    }

    pub fn root(&self) -> Result<PathBuf> {
        self.folder()
            .ok_or_else(|| Error::new(ErrorCode::WorkspaceUnreadable, "no folder is open"))
    }

    pub fn folder(&self) -> Option<PathBuf> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

fn describe(root: &Path) -> OpenedFolder {
    let name = root.file_name().unwrap_or(root.as_os_str());
    OpenedFolder {
        name: name.to_string_lossy().into_owned(),
        path: root.display().to_string(),
    }
}
