use std::collections::BTreeSet;
use std::fs;
use std::io::{ErrorKind, Write};

use crate::error::{Error, ErrorCode, Result, require};
use crate::git::read;
use crate::git_write::Writer;

const IGNORE_FILE: &str = ".gitignore";

fn pattern_of(path: &str) -> String {
    let mut pattern = String::with_capacity(path.len());
    for (index, letter) in path.char_indices() {
        let is_marker = index == 0 && matches!(letter, '#' | '!');
        let is_last_space = letter == ' ' && index + 1 == path.len();
        if is_marker || is_last_space || matches!(letter, '\\' | '*' | '?' | '[') {
            pattern.push('\\');
        }
        pattern.push(letter);
    }
    pattern
}

impl Writer<'_> {
    pub fn ignore(&self, paths: &[String]) -> Result<()> {
        require(!paths.is_empty(), ErrorCode::InvalidArgument, || {
            "no file was chosen".to_owned()
        })?;
        for path in paths {
            self.locate(path)?;
            require(
                path != IGNORE_FILE && !path.contains(['\n', '\r']),
                ErrorCode::InvalidArgument,
                || format!("{path:?} cannot be added to {IGNORE_FILE}"),
            )?;
        }
        let mut tracked = Vec::new();
        for path in paths {
            if self.is_tracked(path)? {
                tracked.push(path.as_str());
            }
        }
        let added = self.append_patterns(paths)?;
        let done = self.check_ignored(paths).and_then(|()| {
            if tracked.is_empty() {
                return Ok(());
            }
            let mut args = vec!["rm", "--cached", "--quiet", "--"];
            args.extend(&tracked);
            self.quiet(&args)
        });
        if done.is_err() {
            self.take_back(&added)?;
        }
        done
    }

    fn append_patterns(&self, paths: &[String]) -> Result<String> {
        let file = self.top.join(IGNORE_FILE);
        let unreadable = |error: std::io::Error| {
            Error::new(
                ErrorCode::WorkspaceUnreadable,
                format!("cannot write {IGNORE_FILE}"),
            )
            .caused_by(error)
        };
        match fs::symlink_metadata(&file) {
            Ok(metadata) => require(metadata.is_file(), ErrorCode::InvalidArgument, || {
                format!("{IGNORE_FILE} is not a regular file")
            })?,
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(unreadable(error)),
        }
        let text = match fs::read(&file) {
            Err(error) if error.kind() == ErrorKind::NotFound => Vec::new(),
            text => text.map_err(unreadable)?,
        };
        let shown = String::from_utf8_lossy(&text);
        let known: BTreeSet<&str> = shown.lines().collect();
        let end = if shown.contains("\r\n") { "\r\n" } else { "\n" };
        let mut added = String::new();
        for path in paths {
            let pattern = pattern_of(path);
            if !known.contains(pattern.as_str()) {
                added.push_str(&pattern);
                added.push_str(end);
            }
        }
        if added.is_empty() {
            return Ok(added);
        }
        if !text.is_empty() && !text.ends_with(b"\n") {
            added.insert_str(0, end);
        }
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&file)
            .and_then(|mut file| file.write_all(added.as_bytes()))
            .map_err(unreadable)?;
        Ok(added)
    }

    fn check_ignored(&self, paths: &[String]) -> Result<()> {
        for path in paths {
            let place = format!("./{path}");
            let args = ["check-ignore", "--quiet", "--no-index", "--", &place];
            read(&self.top, &args).map_err(|_| {
                Error::new(
                    ErrorCode::InvalidArgument,
                    format!("another ignore rule keeps {path:?} visible"),
                )
            })?;
        }
        Ok(())
    }

    fn take_back(&self, added: &str) -> Result<()> {
        if added.is_empty() {
            return Ok(());
        }
        let file = self.top.join(IGNORE_FILE);
        let restored = fs::read(&file).and_then(|text| match text.strip_suffix(added.as_bytes()) {
            Some([]) => fs::remove_file(&file),
            Some(before) => fs::write(&file, before),
            None => Err(std::io::Error::other("the file changed meanwhile")),
        });
        restored.map_err(|error| {
            Error::new(
                ErrorCode::WorkspaceUnreadable,
                format!("cannot take back the lines added to {IGNORE_FILE}"),
            )
            .caused_by(error)
        })
    }
}
