use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use flow_local::changed_paths::ChangedPath;
use flow_local::exposed_secrets::should_be_ignored;
use flow_local::git::FileStatus;
use serde::Serialize;

const MAX_LISTED: usize = 500;
const LISTENING_GAP: Duration = Duration::from_secs(1);

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ChangedFile {
    pub path: String,
    pub status: FileStatus,
    pub changed_at: u64,
    pub sessions: Vec<u64>,
}

#[derive(Clone, Debug)]
pub struct AgentRun {
    session: u64,
    from: SystemTime,
    until: Option<SystemTime>,
    outputs: Vec<OutputSpan>,
}

#[derive(Clone, Copy, Debug)]
struct OutputSpan {
    from: SystemTime,
    until: SystemTime,
}

impl AgentRun {
    pub fn new(session: u64, from: SystemTime) -> Self {
        Self {
            session,
            from,
            until: None,
            outputs: Vec::new(),
        }
    }

    pub fn resumed(session: u64, from: SystemTime, now: SystemTime) -> Self {
        Self {
            outputs: vec![OutputSpan { from, until: now }],
            ..Self::new(session, from)
        }
    }

    pub fn hear(&mut self, now: SystemTime, quiet_for: Duration, idle_after: Duration) {
        if self.until.is_some() {
            return;
        }
        let last = (now - quiet_for).max(self.from);
        let until = last + idle_after;
        match self.outputs.last_mut() {
            Some(span) if last <= span.until => span.until = span.until.max(until),
            previous => {
                let earliest = previous.map_or(self.from, |span| span.until);
                self.outputs.push(OutputSpan {
                    from: earliest.max(last - LISTENING_GAP),
                    until,
                });
            }
        }
    }

    pub fn end(&mut self, now: SystemTime) {
        self.until.get_or_insert(now);
    }

    fn covers(&self, at: SystemTime) -> bool {
        self.from <= at && self.until.is_none_or(|until| at <= until)
    }

    fn has_output(&self, at: SystemTime) -> bool {
        let mut spans = self.outputs.iter();
        spans.any(|span| span.from <= at && at <= span.until)
    }

    fn turns(&self) -> impl Iterator<Item = SystemTime> {
        self.outputs.iter().map(|span| span.until).chain(self.until)
    }
}

pub fn sessions_at(runs: &[AgentRun], at: SystemTime) -> Vec<u64> {
    let present: Vec<&AgentRun> = runs.iter().filter(|run| run.covers(at)).collect();
    let is_heard = present.iter().any(|run| run.has_output(at));
    present
        .into_iter()
        .filter(|run| !is_heard || run.has_output(at))
        .map(|run| run.session)
        .collect()
}

pub fn first_start(runs: &[AgentRun]) -> Option<SystemTime> {
    runs.iter().map(|run| run.from).min()
}

fn noticed_at(runs: &[AgentRun], after: SystemTime, now: SystemTime) -> SystemTime {
    runs.iter()
        .flat_map(|run| run.turns().filter(|turn| run.covers(*turn)))
        .filter(|turn| after < *turn && *turn <= now)
        .max()
        .unwrap_or(now)
}

#[derive(Debug, Default)]
pub struct ChangeTrack {
    seen: BTreeMap<String, Seen>,
    read_at: Option<SystemTime>,
    branch: Option<String>,
    left: BTreeMap<String, BTreeMap<String, Seen>>,
    returned: BTreeMap<String, Seen>,
    pub(crate) verified: BTreeMap<String, Verified>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Verified {
    pub modified: Option<SystemTime>,
    pub start: String,
    pub revision: u64,
    pub authors: Option<BTreeSet<u64>>,
}

#[derive(Clone, Debug)]
struct Seen {
    file: ChangedPath,
    at: SystemTime,
}

impl ChangeTrack {
    pub fn is_empty(&self) -> bool {
        self.read_at.is_none()
    }

    pub fn arrive(&mut self, branch: Option<&str>) {
        let Some(branch) = branch.filter(|name| self.branch.as_deref() != Some(name)) else {
            return;
        };
        if let Some(left) = self.branch.replace(branch.to_owned()) {
            self.left.insert(left, self.seen.clone());
        }
        self.returned = self.left.remove(branch).unwrap_or_default();
    }

    pub fn observe(&mut self, files: Vec<ChangedPath>, read_at: SystemTime, runs: &[AgentRun]) {
        if self.read_at.is_some_and(|previous| read_at <= previous) {
            return;
        }
        let mut before = std::mem::take(&mut self.seen);
        let mut returned = std::mem::take(&mut self.returned);
        for file in files {
            let known = before
                .remove(&file.path)
                .filter(|seen| seen.file.modified == file.modified)
                .or_else(|| returned.remove(&file.path));
            let at = match (known, self.read_at, file.modified) {
                (Some(seen), _, _) => seen.at,
                (None, None, modified) => modified.map_or(read_at, |at| at.min(read_at)),
                (None, Some(previous), Some(modified)) if modified >= previous => modified,
                (None, Some(previous), _) => noticed_at(runs, previous, read_at),
            };
            self.seen.insert(file.path.clone(), Seen { file, at });
        }
        self.read_at = Some(read_at);
    }

    fn sessions_of(&self, seen: &Seen, runs: &[AgentRun]) -> Vec<u64> {
        let verified = self.verified.get(&seen.file.path);
        let authors = verified
            .filter(|verified| verified.modified == seen.file.modified)
            .and_then(|verified| verified.authors.as_ref());
        match authors {
            Some(authors) => {
                let present = runs.iter().map(|run| run.session);
                present.filter(|id| authors.contains(id)).collect()
            }
            None => sessions_at(runs, seen.at),
        }
    }

    pub fn exposed_secrets(&self) -> Vec<String> {
        let files = self.seen.values().map(|seen| &seen.file);
        files
            .filter(|file| matches!(file.status, FileStatus::Untracked | FileStatus::Added))
            .filter(|file| !file.is_folder && should_be_ignored(&file.path))
            .map(|file| file.path.clone())
            .collect()
    }

    pub fn listed(&self, runs: &[AgentRun]) -> (Vec<ChangedFile>, usize) {
        let mut shown: Vec<&Seen> = self
            .seen
            .values()
            .filter(|seen| !seen.file.is_folder)
            .collect();
        shown.sort_by_key(|seen| std::cmp::Reverse(seen.at));
        shown.truncate(MAX_LISTED);
        let omitted = self.seen.len() - shown.len();
        let files = shown
            .into_iter()
            .map(|seen| ChangedFile {
                path: seen.file.path.clone(),
                status: seen.file.status,
                changed_at: milliseconds(seen.at),
                sessions: self.sessions_of(seen, runs),
            })
            .collect();
        (files, omitted)
    }
}

pub fn since_start(
    worktree: &Path,
    committed: &[ChangedPath],
    uncommitted: &[ChangedPath],
) -> Vec<ChangedPath> {
    let mut files: BTreeMap<&str, ChangedPath> = uncommitted
        .iter()
        .map(|file| (file.path.as_str(), file.clone()))
        .collect();
    let has_renames = uncommitted
        .iter()
        .any(|file| file.status == FileStatus::Renamed);
    for file in committed {
        let now = files.get(file.path.as_str());
        let was_removed = file.status == FileStatus::Added
            && now.is_some_and(|now| now.status == FileStatus::Deleted);
        if was_removed {
            files.remove(file.path.as_str());
            continue;
        }
        let is_renamed_away = has_renames
            && now.is_none()
            && file.status != FileStatus::Deleted
            && fs::symlink_metadata(worktree.join(&file.path))
                .is_err_and(|error| error.kind() == ErrorKind::NotFound);
        if is_renamed_away {
            continue;
        }
        files
            .entry(&file.path)
            .and_modify(|now| {
                if now.status == FileStatus::Modified {
                    now.status = file.status;
                }
            })
            .or_insert_with(|| ChangedPath::at(worktree, &file.path, file.status));
    }
    files.into_values().collect()
}

fn milliseconds(at: SystemTime) -> u64 {
    let elapsed = at.duration_since(UNIX_EPOCH).unwrap_or_default();
    u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDLE: Duration = Duration::from_secs(8);

    fn at(seconds: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(1_000_000 + seconds)
    }

    fn run(session: u64, from: u64, heard: &[u64], until: Option<u64>) -> AgentRun {
        let mut run = AgentRun::new(session, at(from));
        for second in heard {
            run.hear(at(*second), Duration::ZERO, IDLE);
        }
        if let Some(until) = until {
            run.end(at(until));
        }
        run
    }

    fn changed(path: &str, modified: Option<u64>) -> ChangedPath {
        ChangedPath {
            path: path.to_owned(),
            status: modified.map_or(FileStatus::Deleted, |_| FileStatus::Modified),
            modified: modified.map(at),
            is_folder: false,
        }
    }

    fn sessions(track: &ChangeTrack, runs: &[AgentRun], path: &str) -> Vec<u64> {
        let (files, _) = track.listed(runs);
        let file = files.into_iter().find(|file| file.path == path);
        file.unwrap().sessions
    }

    fn started() -> ChangeTrack {
        let mut track = ChangeTrack::default();
        track.observe(Vec::new(), at(0), &[]);
        track
    }

    fn merged(
        worktree: &Path,
        committed: &[(&str, FileStatus)],
        uncommitted: &[(&str, FileStatus)],
    ) -> Vec<(String, FileStatus)> {
        let read = |files: &[(&str, FileStatus)]| -> Vec<ChangedPath> {
            let files = files.iter();
            files
                .map(|(path, status)| ChangedPath::at(worktree, path, *status))
                .collect()
        };
        since_start(worktree, &read(committed), &read(uncommitted))
            .into_iter()
            .map(|file| (file.path, file.status))
            .collect()
    }

    #[test]
    fn tệp_đã_commit_rồi_đổi_tên_thì_chỉ_còn_tên_mới() {
        let worktree = tempfile::tempdir().unwrap();
        for name in ["new.md", "kept.md"] {
            fs::write(worktree.path().join(name), "text").unwrap();
        }
        let files = merged(
            worktree.path(),
            &[
                ("old.md", FileStatus::Added),
                ("kept.md", FileStatus::Modified),
            ],
            &[("new.md", FileStatus::Renamed)],
        );
        assert_eq!(
            files,
            [
                ("kept.md".to_owned(), FileStatus::Modified),
                ("new.md".to_owned(), FileStatus::Renamed)
            ]
        );
    }

    #[test]
    fn tệp_tạo_sau_mốc_rồi_xoá_thì_không_còn_là_thay_đổi() {
        let worktree = tempfile::tempdir().unwrap();
        let files = merged(
            worktree.path(),
            &[
                ("made.md", FileStatus::Added),
                ("old.md", FileStatus::Modified),
            ],
            &[
                ("made.md", FileStatus::Deleted),
                ("old.md", FileStatus::Deleted),
            ],
        );
        assert_eq!(files, [("old.md".to_owned(), FileStatus::Deleted)]);
    }

    #[test]
    fn một_agent_nhận_tệp_đổi_trong_lúc_nó_chạy_kể_cả_lúc_đang_chờ() {
        let runs = [run(1, 1, &[1], None)];
        let mut track = started();
        track.observe(
            vec![changed("early.rs", Some(3)), changed("late.rs", Some(25))],
            at(30),
            &runs,
        );
        assert_eq!(sessions(&track, &runs, "early.rs"), [1]);
        assert_eq!(sessions(&track, &runs, "late.rs"), [1]);
    }

    #[test]
    fn hai_agent_cùng_có_đầu_ra_thì_cả_hai_nhận_tệp() {
        let runs = [run(1, 1, &[1, 5, 10], None), run(2, 2, &[2, 9], None)];
        let mut track = started();
        track.observe(vec![changed("a.rs", Some(11))], at(12), &runs);
        assert_eq!(sessions(&track, &runs, "a.rs"), [1, 2]);
    }

    #[test]
    fn agent_im_lặng_nhường_tệp_cho_agent_có_đầu_ra() {
        let runs = [run(1, 1, &[1], None), run(2, 2, &[2, 9, 16, 20], None)];
        let mut track = started();
        track.observe(vec![changed("a.rs", Some(21))], at(22), &runs);
        assert_eq!(sessions(&track, &runs, "a.rs"), [2]);
    }

    #[test]
    fn không_agent_nào_có_đầu_ra_thì_mọi_agent_đang_chờ_nhận_tệp() {
        let runs = [run(1, 1, &[1], None), run(2, 2, &[2], None)];
        let mut track = started();
        track.observe(vec![changed("a.rs", Some(40))], at(41), &runs);
        assert_eq!(sessions(&track, &runs, "a.rs"), [1, 2]);
    }

    #[test]
    fn người_dùng_sửa_tay_khi_không_có_agent_thì_không_gán() {
        let runs = [run(1, 1, &[1], Some(5)), run(2, 20, &[20], None)];
        let mut track = started();
        track.observe(vec![changed("a.rs", Some(12))], at(21), &runs);
        assert_eq!(sessions(&track, &runs, "a.rs"), Vec::<u64>::new());
    }

    #[test]
    fn tệp_bẩn_từ_trước_không_gán_cho_tới_khi_agent_sửa_lại() {
        let runs = [run(1, 10, &[10], None)];
        let mut track = ChangeTrack::default();
        track.observe(
            vec![changed("a.rs", Some(2)), changed("future.rs", Some(900))],
            at(9),
            &[],
        );
        assert_eq!(sessions(&track, &runs, "a.rs"), Vec::<u64>::new());
        assert_eq!(sessions(&track, &runs, "future.rs"), Vec::<u64>::new());
        track.observe(vec![changed("a.rs", Some(12))], at(13), &runs);
        assert_eq!(sessions(&track, &runs, "a.rs"), [1]);
    }

    #[test]
    fn tệp_vừa_commit_giữ_nguyên_agent_đã_nhận() {
        let runs = [run(1, 1, &[1], Some(8)), run(2, 20, &[20], None)];
        let mut track = started();
        track.observe(vec![changed("a.rs", Some(4))], at(9), &runs);
        let mut committed = changed("a.rs", Some(4));
        committed.status = FileStatus::Added;
        track.observe(vec![committed], at(21), &runs);
        let (files, _) = track.listed(&runs);
        assert_eq!(files[0].sessions, [1]);
        assert_eq!(files[0].status, FileStatus::Added);
    }

    #[test]
    fn tệp_bị_xoá_gán_theo_lúc_phát_hiện() {
        let runs = [run(1, 1, &[1, 8, 15, 22, 29], None)];
        let mut track = started();
        track.observe(vec![changed("a.rs", None)], at(30), &runs);
        assert_eq!(sessions(&track, &runs, "a.rs"), [1]);
        assert_eq!(track.listed(&runs).0[0].changed_at, milliseconds(at(30)));
    }

    #[test]
    fn agent_xoá_tệp_rồi_thoát_ngay_vẫn_nhận_tệp_đó() {
        let runs = [run(1, 1, &[1], Some(5)), run(2, 2, &[2, 5], None)];
        let mut track = started();
        track.observe(vec![changed("a.rs", None)], at(6), &runs);
        assert_eq!(sessions(&track, &runs, "a.rs"), [1, 2]);
    }

    #[test]
    fn tệp_được_chuyển_tới_với_giờ_sửa_cũ_gán_theo_lúc_phát_hiện() {
        let runs = [run(1, 11, &[11], None)];
        let mut track = ChangeTrack::default();
        track.observe(Vec::new(), at(10), &[]);
        track.observe(vec![changed("moved.rs", Some(3))], at(12), &runs);
        assert_eq!(sessions(&track, &runs, "moved.rs"), [1]);
    }

    #[test]
    fn git_ghi_lại_tệp_khi_quay_về_nhánh_cũ_không_đổi_agent_đã_nhận() {
        let runs = [run(1, 1, &[1], Some(8)), run(2, 20, &[20, 28, 36], None)];
        let mut track = started();
        track.arrive(Some("feat/a"));
        track.observe(vec![changed("a.rs", Some(4))], at(9), &runs);
        track.arrive(Some("feat/b"));
        track.observe(vec![changed("b.rs", Some(22))], at(23), &runs);
        track.arrive(None);
        track.arrive(Some("feat/a"));
        track.observe(vec![changed("a.rs", Some(30))], at(31), &runs);
        assert_eq!(sessions(&track, &runs, "a.rs"), [1]);
        track.observe(vec![changed("a.rs", Some(33))], at(34), &runs);
        assert_eq!(sessions(&track, &runs, "a.rs"), [2]);
    }

    #[test]
    fn phần_không_hiện_tên_và_phần_vượt_giới_hạn_đều_được_đếm() {
        let mut track = ChangeTrack::default();
        let mut files: Vec<ChangedPath> = (0..=MAX_LISTED)
            .map(|index| changed(&format!("{index}.rs"), Some(1)))
            .collect();
        files.push(changed(".env", Some(1)));
        files.push(ChangedPath {
            is_folder: true,
            ..changed("nested/", Some(1))
        });
        track.observe(files, at(2), &[]);
        let (files, omitted) = track.listed(&[]);
        assert_eq!((files.len(), omitted), (MAX_LISTED, 3));
        let named = |path: &str| files.iter().any(|file| file.path == path);
        assert!(!named("nested/"));
        assert!(track.exposed_secrets().is_empty());
        let mut fresh = changed(".env", Some(3));
        fresh.status = FileStatus::Untracked;
        track.observe(vec![fresh], at(4), &[]);
        assert_eq!(track.exposed_secrets(), [".env"]);
    }

    #[test]
    fn tệp_đã_xác_minh_tác_giả_thì_không_đoán_cho_agent_đang_chạy() {
        let runs = [run(1, 1, &[1, 5, 10], None), run(2, 2, &[2, 9], None)];
        let mut track = started();
        track.observe(vec![changed("a.rs", Some(11))], at(12), &runs);
        let verified = |authors: Option<&[u64]>| Verified {
            modified: Some(at(11)),
            start: "start".to_owned(),
            revision: 1,
            authors: authors.map(|authors| authors.iter().copied().collect()),
        };
        let mut check = |authors: Option<&[u64]>| {
            track.verified = BTreeMap::from([("a.rs".to_owned(), verified(authors))]);
            sessions(&track, &runs, "a.rs")
        };
        assert_eq!(check(None), [1, 2]);
        assert!(check(Some(&[7])).is_empty());
        assert_eq!(check(Some(&[1, 7])), [1]);
        track.observe(vec![changed("a.rs", Some(13))], at(14), &runs);
        assert_eq!(sessions(&track, &runs, "a.rs"), [1, 2]);
    }
}
