use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use flow_local::git::FileStatus;
use flow_local::workspace::{OmitReason, list_files};
use serde::Serialize;

use crate::file_changes::{AgentRun, ChangedFile, first_start, sessions_at};

const MAX_CHANGED: usize = 500;

#[derive(Debug, Serialize)]
pub struct FolderChanges {
    pub files: Vec<ChangedFile>,
    pub omitted: std::collections::BTreeMap<OmitReason, usize>,
    pub capped: usize,
    pub agents: usize,
}

pub fn read(
    folder: &Path,
    runs: &[AgentRun],
    agents: usize,
) -> flow_local::error::Result<FolderChanges> {
    let listing = list_files(folder, ".")?;
    let Some(started) = first_start(runs) else {
        return Ok(FolderChanges {
            files: Vec::new(),
            omitted: listing.omitted,
            capped: listing.capped,
            agents,
        });
    };
    let mut files = Vec::new();
    let mut omitted = listing.omitted;
    for path in listing.paths {
        let target = folder.join(&path);
        let modified = match fs::metadata(&target).and_then(|metadata| metadata.modified()) {
            Ok(modified) => modified,
            Err(_) => {
                *omitted
                    .entry(OmitReason::Skipped(
                        flow_local::workspace::SkipReason::Unreadable,
                    ))
                    .or_default() += 1;
                continue;
            }
        };
        if modified <= started {
            continue;
        }
        files.push(ChangedFile {
            path,
            status: FileStatus::Modified,
            changed_at: milliseconds(modified),
            sessions: sessions_at(runs, modified),
        });
    }
    files.sort_by_key(|file| std::cmp::Reverse(file.changed_at));
    let capped = files.len().saturating_sub(MAX_CHANGED);
    files.truncate(MAX_CHANGED);
    Ok(FolderChanges {
        files,
        omitted,
        capped: capped + listing.capped,
        agents,
    })
}

fn milliseconds(at: SystemTime) -> u64 {
    u64::try_from(
        at.duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis(),
    )
    .unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn tệp_sau_lúc_bắt_đầu_được_liệt_kê_và_tệp_bị_lọc_được_đếm_theo_lý_do() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("new.txt"), "new").unwrap();
        fs::write(folder.path().join(".env"), "secret").unwrap();
        fs::write(folder.path().join(".hidden"), "hidden").unwrap();
        fs::create_dir(folder.path().join("target")).unwrap();
        fs::write(folder.path().join("target/output"), "build").unwrap();
        let run = AgentRun::new(7, SystemTime::now() - Duration::from_secs(2));
        let changes = read(folder.path(), &[run], 1).unwrap();
        assert_eq!(
            changes
                .files
                .iter()
                .map(|file| file.path.as_str())
                .collect::<Vec<_>>(),
            ["new.txt"]
        );
        assert_eq!(changes.files[0].sessions, [7]);
        assert!(changes.omitted.values().sum::<usize>() >= 3);
        assert_eq!(changes.agents, 1);
    }

    #[test]
    fn thư_mục_trống_chưa_có_agent_thì_không_có_tệp_đổi() {
        let folder = tempfile::tempdir().unwrap();
        let changes = read(folder.path(), &[], 0).unwrap();
        assert!(changes.files.is_empty());
        assert_eq!(changes.agents, 0);
    }
}
