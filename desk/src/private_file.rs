use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use flow_local::error::{Error, ErrorCode, Result};
use serde::Serialize;

const OWNER_ONLY: u32 = 0o600;

pub fn replace_json(path: &Path, what: &str, value: &impl Serialize) -> Result<()> {
    let folder = path.parent().unwrap_or(Path::new("."));
    let internal = |action: &str, error: io::Error| {
        let message = format!("cannot {action} in {}", folder.display());
        Error::new(ErrorCode::Internal, message).caused_by(error)
    };
    fs::create_dir_all(folder).map_err(|error| internal("create the folder", error))?;
    let mut contents = serde_json::to_vec_pretty(value).map_err(|error| {
        Error::new(ErrorCode::Internal, format!("cannot encode the {what}")).caused_by(error)
    })?;
    contents.push(b'\n');
    let temporary = path.with_extension(format!("json.{}.tmp", std::process::id()));
    let written = write_private(&temporary, &contents)
        .map_err(|error| internal(&format!("write the {what}"), error))
        .and_then(|()| {
            fs::rename(&temporary, path)
                .map_err(|error| internal(&format!("replace the {what}"), error))
        });
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    written
}

pub fn write_private(path: &Path, contents: &[u8]) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(OWNER_ONLY)
        .open(path)?;
    file.write_all(contents)
}
