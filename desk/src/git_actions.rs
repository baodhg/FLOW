use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use flow_local::check_log::CheckLog;
use flow_local::commit_draft::{self, CommitDraft};
use flow_local::error::{Error, ErrorCode, Result, require};
use flow_local::git::{self, DiffReport};
use flow_local::git_branches::{self, Branches, GitAction, GitOutcome};
use flow_local::git_conflicts::{self, Conflict, ConflictEnd, Conflicts, Solution};
use flow_local::git_history::{
    self, AddedLines, Blame, CommitDetail, FileText, FileVersion, History,
};
use flow_local::git_write::{self, Changes, Discarded, Pick, Writer};
use flow_local::output::Success;
use flow_local::process;
use flow_local::pull_requests::{CommitCheck, Forge, MergeMethod, NewPullRequest, PullRequests};
use flow_local::runtime::{LlamaServer, StopHandle};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Runtime, State};

use crate::agent_runtime::AgentRuntime;
use crate::answer::{Answer, answer};
use crate::folder::Selection;
use crate::git_turns::Scope;
use crate::places::Place;
use crate::session_impact::Owners;
use crate::settings::SettingsFile;

const MAX_DISCARDS: usize = 20;

#[derive(Default)]
pub struct Discards {
    last: AtomicU64,
    kept: Mutex<VecDeque<Kept>>,
}

struct Kept {
    id: u64,
    folder: PathBuf,
    files: Vec<Discarded>,
}

impl Discards {
    fn keep(&self, folder: PathBuf, files: Vec<Discarded>) -> u64 {
        let id = self.last.fetch_add(1, Ordering::Relaxed) + 1;
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        if kept.len() == MAX_DISCARDS {
            kept.pop_front();
        }
        kept.push_back(Kept { id, folder, files });
        id
    }

    fn undo(&self, id: u64, writer: &Writer<'_>, folder: &PathBuf) -> Result<Vec<UnrestoredFile>> {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let at = kept
            .iter()
            .position(|item| item.id == id && item.folder == *folder)
            .ok_or_else(|| {
                Error::new(
                    ErrorCode::InvalidArgument,
                    "this discard can no longer be undone",
                )
            })?;
        let Err(stuck) = writer.restore(&kept[at].files) else {
            kept.remove(at);
            return Ok(Vec::new());
        };
        let (files, left) = stuck
            .files
            .into_iter()
            .map(|(file, error)| {
                let left = UnrestoredFile {
                    path: file.path.clone(),
                    reason: reason_of(&error),
                };
                (file, left)
            })
            .unzip();
        kept[at].files = files;
        Ok(left)
    }
}

#[derive(Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ActionAnswer {
    Done,
    Conflicted,
    LosesCommits { commits: usize },
    NewCommits { commits: usize },
    AgentsRunning { agents: Vec<RunningAgent> },
}

#[derive(Serialize)]
pub struct UnrestoredFile {
    pub path: String,
    pub reason: String,
}

fn reason_of(error: &Error) -> String {
    let mut parts = vec![error.to_string()];
    parts.extend(error.causes());
    parts.join(": ")
}

#[derive(Serialize)]
pub struct RunningAgent {
    pub id: u64,
    pub name: String,
}

fn folder_of(selection: &Selection, agents: &AgentRuntime, worktree: &str) -> Result<PathBuf> {
    let place = Place::find(selection, &agents.registry, worktree)?;
    git::worktree_inside(&place.root, &place.path)
}

#[derive(Clone, Copy)]
struct Reach {
    files: bool,
    remote: bool,
    stashes: bool,
}

impl Reach {
    const FILES: Self = Self {
        files: true,
        remote: false,
        stashes: false,
    };

    const COMMITS: Self = Self {
        remote: true,
        ..Self::FILES
    };

    fn of(action: &GitAction) -> Self {
        Self {
            files: !action.only_moves_commits(),
            remote: !action.uses_stashes(),
            stashes: action.uses_stashes(),
        }
    }

    fn scopes(self, folder: &Path) -> Result<Vec<Scope>> {
        let mut scopes = Vec::new();
        if self.files {
            scopes.push(Scope::worktree(folder));
        }
        if self.remote {
            scopes.push(Scope::remote(folder));
        }
        if self.stashes {
            let trees = git::worktree_membership(folder, ".")?;
            scopes.push(Scope::stashes(trees.main_tree()));
        }
        Ok(scopes)
    }
}

async fn write<R: Runtime, T: Send + 'static>(
    command: &'static str,
    app: AppHandle<R>,
    worktree: String,
    run: impl FnOnce(&Writer<'_>, &PathBuf, &Discards) -> Result<T> + Send + 'static,
) -> Answer<T> {
    let shown = command.replace('_', " ");
    write_as(command, (shown, Reach::FILES), app, worktree, run).await
}

async fn write_as<R: Runtime, T: Send + 'static>(
    command: &'static str,
    (shown, reach): (String, Reach),
    app: AppHandle<R>,
    worktree: String,
    run: impl FnOnce(&Writer<'_>, &PathBuf, &Discards) -> Result<T> + Send + 'static,
) -> Answer<T> {
    let done = tauri::async_runtime::spawn_blocking(move || {
        let agents = app.state::<AgentRuntime>();
        let folder = folder_of(&app.state::<Selection>(), &agents, &worktree)?;
        let path = agents.registry.path.login().map(|path| ("PATH", path));
        let environment = path.into_iter().collect::<Vec<_>>();
        let turn = agents.turns.take(&shown, reach.scopes(&folder)?)?;
        let writer = Writer::open(&folder, &environment)?;
        let result = run(&writer, &folder, &app.state::<Discards>());
        drop(turn);
        agents.branches.refresh_for_review(&folder);
        result
    })
    .await;
    answer(command, |_| {
        done.map_err(|error| {
            Error::new(ErrorCode::Internal, "the git command stopped early").caused_by(error)
        })?
    })
}

#[tauri::command(async)]
pub fn read_changes(
    worktree: String,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
) -> Answer<Success<Changes>> {
    answer("read_changes", |request| {
        let folder = folder_of(&selection, &agents, &worktree)?;
        Ok(Success {
            data: git_write::changes(&folder)?,
            meta: request.meta(None, None),
            warnings: Vec::new(),
        })
    })
}

#[tauri::command(async)]
pub fn read_changes_revision(
    worktree: String,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
) -> Answer<String> {
    answer("read_changes_revision", |_| {
        git_write::changes_revision(&folder_of(&selection, &agents, &worktree)?)
    })
}

#[tauri::command]
pub async fn stage_changes<R: Runtime>(
    worktree: String,
    picks: Vec<Pick>,
    app: AppHandle<R>,
) -> Answer<()> {
    write("stage_changes", app, worktree, move |writer, _, _| {
        writer.stage(&picks)
    })
    .await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn unstage_changes<R: Runtime>(
    worktree: String,
    staged_revision: String,
    picks: Vec<Pick>,
    app: AppHandle<R>,
) -> Answer<()> {
    write("unstage_changes", app, worktree, move |writer, _, _| {
        writer.unstage(&picks, &staged_revision)
    })
    .await
}

#[tauri::command]
pub async fn discard_changes<R: Runtime>(
    worktree: String,
    picks: Vec<Pick>,
    app: AppHandle<R>,
) -> Answer<u64> {
    write(
        "discard_changes",
        app,
        worktree,
        move |writer, folder, discards| {
            let files = writer.discard(&picks)?;
            Ok(discards.keep(folder.clone(), files))
        },
    )
    .await
}

#[tauri::command]
pub async fn ignore_files<R: Runtime>(
    worktree: String,
    paths: Vec<String>,
    app: AppHandle<R>,
) -> Answer<()> {
    write("ignore_files", app, worktree, move |writer, _, _| {
        writer.ignore(&paths)
    })
    .await
}

#[tauri::command]
pub async fn undo_discard<R: Runtime>(
    worktree: String,
    id: u64,
    app: AppHandle<R>,
) -> Answer<Vec<UnrestoredFile>> {
    write(
        "undo_discard",
        app,
        worktree,
        move |writer, folder, discards| discards.undo(id, writer, folder),
    )
    .await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn commit_changes<R: Runtime>(
    worktree: String,
    message: String,
    branch: Option<String>,
    staged_revision: String,
    picks: Vec<Pick>,
    amend: bool,
    app: AppHandle<R>,
) -> Answer<String> {
    let reach = if amend { Reach::COMMITS } else { Reach::FILES };
    let turn = ("commit changes".to_owned(), reach);
    write_as(
        "commit_changes",
        turn,
        app,
        worktree,
        move |writer, _, _| {
            writer.commit(&message, branch.as_deref(), &staged_revision, &picks, amend)
        },
    )
    .await
}

#[tauri::command(async)]
pub fn read_branches(
    worktree: String,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
) -> Answer<Success<Branches>> {
    answer("read_branches", |request| {
        let folder = folder_of(&selection, &agents, &worktree)?;
        Ok(Success {
            data: git_branches::branches(&folder)?,
            meta: request.meta(None, None),
            warnings: Vec::new(),
        })
    })
}

async fn with_folder<R: Runtime, T: Send + 'static>(
    command: &'static str,
    app: AppHandle<R>,
    worktree: String,
    run: impl FnOnce(&Path, &[(&str, &str)]) -> Result<T> + Send + 'static,
) -> Answer<T> {
    let done = tauri::async_runtime::spawn_blocking(move || {
        let agents = app.state::<AgentRuntime>();
        let folder = folder_of(&app.state::<Selection>(), &agents, &worktree)?;
        let path = agents.registry.path.login().map(|path| ("PATH", path));
        run(&folder, &path.into_iter().collect::<Vec<_>>())
    })
    .await;
    answer(command, |_| {
        done.map_err(|error| {
            Error::new(ErrorCode::Internal, "the GitHub command stopped early").caused_by(error)
        })?
    })
}

async fn forge<R: Runtime, T: Send + 'static>(
    command: &'static str,
    app: AppHandle<R>,
    worktree: String,
    run: impl FnOnce(&Forge<'_>) -> Result<T> + Send + 'static,
) -> Answer<T> {
    with_folder(command, app, worktree, |folder, environment| {
        run(&Forge::open(folder, environment)?)
    })
    .await
}

async fn watched<R: Runtime, T: Default + Send + 'static>(
    command: &'static str,
    app: AppHandle<R>,
    worktree: String,
    run: impl FnOnce(&Forge<'_>) -> Result<T> + Send + 'static,
) -> Answer<T> {
    match app.state::<SettingsFile>().pull_watch() {
        Ok(true) => {}
        off => return answer(command, |_| off.map(|_| T::default())),
    }
    with_folder(
        command,
        app,
        worktree,
        |folder, environment| match Forge::watched(folder, environment)? {
            Some(forge) => run(&forge),
            None => Ok(T::default()),
        },
    )
    .await
}

#[tauri::command]
pub async fn read_pull_request<R: Runtime>(
    worktree: String,
    app: AppHandle<R>,
) -> Answer<PullRequests> {
    forge("read_pull_request", app, worktree, |forge| forge.read()).await
}

#[tauri::command(async)]
pub fn read_pull_watch(settings: State<'_, SettingsFile>) -> Answer<bool> {
    answer("read_pull_watch", |_| settings.pull_watch())
}

#[tauri::command(async)]
pub fn set_pull_watch(enabled: bool, settings: State<'_, SettingsFile>) -> Answer<bool> {
    answer("set_pull_watch", |_| {
        settings.set_pull_watch(enabled).map(|()| enabled)
    })
}

#[tauri::command]
pub async fn poll_pull_request<R: Runtime>(
    worktree: String,
    app: AppHandle<R>,
) -> Answer<Option<PullRequests>> {
    watched("poll_pull_request", app, worktree, |forge| forge.poll()).await
}

#[tauri::command]
pub async fn read_commit_checks<R: Runtime>(
    worktree: String,
    commits: Vec<String>,
    app: AppHandle<R>,
) -> Answer<Vec<CommitCheck>> {
    watched("read_commit_checks", app, worktree, move |forge| {
        forge.commit_checks(&commits)
    })
    .await
}

#[tauri::command]
pub async fn create_pull_request<R: Runtime>(
    worktree: String,
    wanted: NewPullRequest,
    app: AppHandle<R>,
) -> Answer<u64> {
    forge("create_pull_request", app, worktree, move |forge| {
        forge.create(&wanted)
    })
    .await
}

#[tauri::command]
pub async fn merge_pull_request<R: Runtime>(
    worktree: String,
    number: u64,
    head: String,
    method: MergeMethod,
    app: AppHandle<R>,
) -> Answer<()> {
    forge("merge_pull_request", app, worktree, move |forge| {
        forge.merge(number, &head, method)
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CheckPage {
    page: Option<String>,
}

#[tauri::command]
pub async fn open_pull_request<R: Runtime>(
    worktree: String,
    number: u64,
    checks: Option<CheckPage>,
    app: AppHandle<R>,
) -> Answer<()> {
    forge("open_pull_request", app, worktree, move |forge| {
        let page = match &checks {
            Some(CheckPage { page }) => forge.check_page(number, page.as_deref()),
            None => forge.page(number),
        };
        system_open(&[&page])
    })
    .await
}

#[tauri::command]
pub async fn read_check_log<R: Runtime>(
    worktree: String,
    page: String,
    app: AppHandle<R>,
) -> Answer<CheckLog> {
    forge("read_check_log", app, worktree, move |forge| {
        forge.job_log(&page)
    })
    .await
}

fn system_open(args: &[&str]) -> Result<()> {
    let done = process::run(
        Path::new("/usr/bin/open"),
        args,
        Path::new("/tmp"),
        Duration::from_secs(10),
    );
    let done = done.map_err(|error| Error::new(ErrorCode::Internal, error.to_string()))?;
    require(done.success, ErrorCode::Internal, || {
        done.stderr.trim().to_owned()
    })
}

#[tauri::command(async)]
pub fn reveal_file(
    worktree: String,
    path: String,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
) -> Answer<()> {
    answer("reveal_file", |_| {
        let folder = folder_of(&selection, &agents, &worktree)?;
        let file = git_history::file_on_disk(&folder, &path)?;
        system_open(&["-R", &file.to_string_lossy()])
    })
}

#[derive(Default, Serialize)]
pub struct SideAgents {
    current: Vec<u64>,
    incoming: Vec<u64>,
}

#[derive(Serialize)]
pub struct ShownConflicts {
    #[serde(flatten)]
    found: Conflicts,
    agents: BTreeMap<String, SideAgents>,
}

#[derive(Serialize)]
pub struct ShownConflict {
    #[serde(flatten)]
    found: Conflict,
    agents: Vec<SideAgents>,
}

#[derive(Serialize)]
pub struct CommitAgents {
    commit: String,
    agents: Vec<u64>,
    is_read: bool,
}

fn commit_agents(
    agents: &AgentRuntime,
    folder: &Path,
    commits: &[String],
) -> Result<Vec<CommitAgents>> {
    let trees = trees_of(folder)?;
    let impacts = agents.supervisor.impacts();
    let edited = impacts.edited_paths(&trees)?;
    if edited.is_empty() {
        return Ok(Vec::new());
    }
    let starts = agents.supervisor.starts();
    let mut credited = Vec::new();
    for AddedLines {
        commit,
        committed_at,
        files,
    } in git_history::added_lines(folder, commits)?
    {
        let mut found = BTreeSet::new();
        let is_read = files.is_some();
        let mut files = files.unwrap_or_default();
        files.retain(|path, _| edited.contains(path));
        let branches = if files.is_empty() {
            Vec::new()
        } else {
            git_history::branches_with(folder, &commit)?
        };
        for (path, lines) in files {
            let text = match &lines {
                Some(_) => git::committed_text(folder, &commit, &path)?,
                None => None,
            };
            for branch in &branches {
                let owners = impacts.owners(&trees, branch, &path, text.as_deref())?;
                let owns = |(session, held): (u64, Vec<usize>)| {
                    let wrote = lines
                        .as_ref()
                        .is_none_or(|lines| held.iter().any(|line| lines.contains(line)));
                    let was_there = starts
                        .get(&session)
                        .is_none_or(|start| *start <= committed_at);
                    (wrote && was_there).then_some(session)
                };
                found.extend(owners.into_iter().filter_map(owns));
            }
        }
        if !found.is_empty() || !is_read {
            credited.push(CommitAgents {
                commit,
                agents: found.into_iter().collect(),
                is_read,
            });
        }
    }
    Ok(credited)
}

#[tauri::command(async)]
pub fn read_commit_agents(
    worktree: String,
    commits: Vec<String>,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
) -> Answer<Success<Vec<CommitAgents>>> {
    answer("read_commit_agents", |request| {
        let folder = folder_of(&selection, &agents, &worktree)?;
        Ok(Success {
            data: commit_agents(&agents, &folder, &commits)?,
            meta: request.meta(None, None),
            warnings: Vec::new(),
        })
    })
}

fn trees_of(folder: &Path) -> Result<Vec<PathBuf>> {
    let found = git::worktree_membership(folder, ".")?;
    let trees = found.trees().filter_map(|tree| tree.canonicalize().ok());
    Ok(trees.collect())
}

fn conflict_owners(
    agents: &AgentRuntime,
    (folder, trees): (&Path, &[PathBuf]),
    ends: [&ConflictEnd; 2],
    path: &str,
) -> Result<[Owners; 2]> {
    let texts = git_conflicts::side_texts(folder, path);
    let impacts = agents.supervisor.impacts();
    let owners = |at: usize| {
        let branch = ends[at].branch.as_deref();
        let text = texts[at].as_deref();
        branch.map_or_else(
            || Ok(Owners::new()),
            |branch| impacts.owners(trees, branch, path, text),
        )
    };
    Ok([owners(0)?, owners(1)?])
}

fn within(owners: &Owners, side: &git_conflicts::HunkSide) -> Vec<u64> {
    let Some(first) = side.first_line else {
        return Vec::new();
    };
    let shown = first..first + side.lines.len();
    let held = owners
        .iter()
        .filter(|(_, lines)| lines.iter().any(|line| shown.contains(line)));
    held.map(|(session, _)| *session).collect()
}

#[tauri::command(async)]
pub fn read_conflicts(
    worktree: String,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
) -> Answer<Success<ShownConflicts>> {
    answer("read_conflicts", |request| {
        let folder = folder_of(&selection, &agents, &worktree)?;
        let found = git_conflicts::conflicts(&folder)?;
        let trees = trees_of(&folder)?;
        let open = found.files.iter().filter(|file| !file.is_resolved);
        let mut sides = BTreeMap::new();
        for file in open {
            let ends = [&found.current, &found.incoming];
            let [current, incoming] =
                conflict_owners(&agents, (&folder, &trees), ends, &file.path)?;
            let shown = SideAgents {
                current: current.into_keys().collect(),
                incoming: incoming.into_keys().collect(),
            };
            sides.insert(file.path.clone(), shown);
        }
        Ok(Success {
            data: ShownConflicts {
                found,
                agents: sides,
            },
            meta: request.meta(None, None),
            warnings: Vec::new(),
        })
    })
}

#[tauri::command(async)]
pub fn read_conflict(
    worktree: String,
    path: String,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
) -> Answer<Success<ShownConflict>> {
    answer("read_conflict", |request| {
        let folder = folder_of(&selection, &agents, &worktree)?;
        let found = git_conflicts::conflict(&folder, &path)?;
        let listed = git_conflicts::conflicts(&folder)?;
        let ends = [&listed.current, &listed.incoming];
        let trees = trees_of(&folder)?;
        let [current, incoming] = conflict_owners(&agents, (&folder, &trees), ends, &path)?;
        let hunks = found.hunks.iter().map(|hunk| SideAgents {
            current: within(&current, &hunk.current),
            incoming: within(&incoming, &hunk.incoming),
        });
        Ok(Success {
            data: ShownConflict {
                agents: hunks.collect(),
                found,
            },
            meta: request.meta(None, None),
            warnings: Vec::new(),
        })
    })
}

#[tauri::command]
pub async fn resolve_conflict<R: Runtime>(
    worktree: String,
    path: String,
    revision: String,
    solution: Solution,
    app: AppHandle<R>,
) -> Answer<u64> {
    write(
        "resolve_conflict",
        app,
        worktree,
        move |writer, folder, discards| {
            let kept = writer.resolve(&path, &revision, &solution)?;
            Ok(discards.keep(folder.clone(), vec![kept]))
        },
    )
    .await
}

#[tauri::command]
pub async fn run_git_action<R: Runtime>(
    worktree: String,
    action: GitAction,
    branch: Option<String>,
    confirmed: bool,
    app: AppHandle<R>,
) -> Answer<ActionAnswer> {
    let runtime = app.clone();
    let turn = (action.name(), Reach::of(&action));
    write_as(
        "run_git_action",
        turn,
        app,
        worktree,
        move |writer, folder, _| {
            let sessions = runtime
                .state::<AgentRuntime>()
                .supervisor
                .sessions_in(folder);
            let agents = sessions
                .into_iter()
                .filter(|session| session.is_active())
                .map(|session| RunningAgent {
                    id: session.id,
                    name: session.name,
                })
                .collect::<Vec<_>>();
            let disturbs = !confirmed
                && !agents.is_empty()
                && match &action {
                    GitAction::Sync { branch, .. } => writer.sync_changes_files(branch)?,
                    _ => action.disturbs_agents(),
                };
            if disturbs {
                return Ok(ActionAnswer::AgentsRunning { agents });
            }
            Ok(match writer.act(&action, branch.as_deref())? {
                GitOutcome::Done => ActionAnswer::Done,
                GitOutcome::Conflicted => ActionAnswer::Conflicted,
                GitOutcome::LosesCommits(commits) => ActionAnswer::LosesCommits { commits },
                GitOutcome::NewCommits(commits) => ActionAnswer::NewCommits { commits },
            })
        },
    )
    .await
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn read_history(
    worktree: String,
    path: Option<String>,
    limit: usize,
    all_branches: bool,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
) -> Answer<Success<History>> {
    answer("read_history", |request| {
        let folder = folder_of(&selection, &agents, &worktree)?;
        Ok(Success {
            data: git_history::history(&folder, path.as_deref(), limit, all_branches)?,
            meta: request.meta(None, None),
            warnings: Vec::new(),
        })
    })
}

#[tauri::command(async)]
pub fn read_blame(
    worktree: String,
    path: String,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
) -> Answer<Success<Blame>> {
    answer("read_blame", |request| {
        let folder = folder_of(&selection, &agents, &worktree)?;
        Ok(Success {
            data: git_history::blame(&folder, &path)?,
            meta: request.meta(None, None),
            warnings: Vec::new(),
        })
    })
}

#[tauri::command(async)]
pub fn read_version(
    worktree: String,
    path: String,
    version: FileVersion,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
) -> Answer<Success<FileText>> {
    answer("read_version", |request| {
        let folder = folder_of(&selection, &agents, &worktree)?;
        Ok(Success {
            data: git_history::file_version(&folder, &path, &version)?,
            meta: request.meta(None, None),
            warnings: Vec::new(),
        })
    })
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn read_file_diff(
    worktree: String,
    path: String,
    before: Option<FileVersion>,
    after: FileVersion,
    ignores_whitespace: bool,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
) -> Answer<Success<DiffReport>> {
    answer("read_file_diff", |request| {
        let folder = folder_of(&selection, &agents, &worktree)?;
        let before = before.as_ref();
        Ok(Success {
            data: git_history::file_diff(&folder, &path, before, &after, ignores_whitespace)?,
            meta: request.meta(None, None),
            warnings: Vec::new(),
        })
    })
}

#[derive(Default)]
pub struct Drafting(Mutex<Option<StopHandle>>);

impl Drafting {
    fn replace(&self, next: Option<StopHandle>) {
        let mut active = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(previous) = std::mem::replace(&mut *active, next) {
            previous.stop();
        }
    }

    pub fn stop(&self) {
        self.replace(None);
    }
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn draft_commit_message(
    worktree: String,
    server: String,
    staged_revision: String,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
    drafting: State<'_, Drafting>,
) -> Answer<CommitDraft> {
    answer("draft_commit_message", |_| {
        let folder = folder_of(&selection, &agents, &worktree)?;
        let server = LlamaServer::new(server.parse()?);
        drafting.replace(Some(server.stop_handle()));
        commit_draft::draft(&server, &folder, &staged_revision)
    })
}

#[tauri::command]
pub fn stop_commit_draft(drafting: State<'_, Drafting>) {
    drafting.stop();
}

#[derive(Serialize)]
pub struct ShownImage {
    pub media_type: &'static str,
    pub bytes: usize,
    pub base64: String,
}

#[tauri::command(async)]
pub fn read_image(
    worktree: String,
    path: String,
    version: FileVersion,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
) -> Answer<Success<Option<ShownImage>>> {
    answer("read_image", |request| {
        let folder = folder_of(&selection, &agents, &worktree)?;
        let image = git_history::image_version(&folder, &path, &version)?;
        Ok(Success {
            data: image.map(|image| ShownImage {
                media_type: image.media_type,
                bytes: image.bytes.len(),
                base64: STANDARD.encode(&image.bytes),
            }),
            meta: request.meta(None, None),
            warnings: Vec::new(),
        })
    })
}

#[tauri::command(async, rename_all = "snake_case")]
pub fn read_commit(
    worktree: String,
    commit: String,
    ignores_whitespace: bool,
    selection: State<'_, Selection>,
    agents: State<'_, AgentRuntime>,
) -> Answer<Success<CommitDetail>> {
    answer("read_commit", |request| {
        let folder = folder_of(&selection, &agents, &worktree)?;
        Ok(Success {
            data: git_history::commit_detail(&folder, &commit, ignores_whitespace)?,
            meta: request.meta(None, None),
            warnings: Vec::new(),
        })
    })
}
