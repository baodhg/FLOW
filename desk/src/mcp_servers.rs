use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::thread;

use flow_local::error::{Error, ErrorCode, Result, require};
use flow_local::git::list_repositories;
use flow_local::mcp_access::{DeskAccess, desk_access};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::agent_launch::AgentDefinition;
use crate::agent_launch::{Family, Launch, McpDelivery, Review};
use crate::agent_mcp_config::plan_removal;
use crate::agent_mcp_config::{OwnServer, OwnServers, read_family, read_own_servers, shown_path};
use crate::command_words::readable;
use crate::language::Language;
use crate::mcp_check::{McpCheck, McpState, check};
use crate::mcp_connection::{ConnectionKind, McpConnection, ShownConnection};
use crate::mcp_delivery::{
    BlockReason, SessionFile, block_reason, deliver, override_names, remove_stale_files,
};
use crate::mcp_paste::{EntryProblem, McpPaste, Reading, ServerDraft, free_name, read_paste, slug};
use crate::review::{REPOSITORY_DEPTH, UnreadableRepository};
use crate::search_path::SearchPath;
use crate::settings::SettingsFile;

const SETTING: &str = "mcp_servers";
const SESSION_FOLDER: &str = "mcp-sessions";
const MAX_PASTE_BYTES: usize = 256 * 1024;

#[derive(Clone, Deserialize, PartialEq, Serialize)]
pub struct SharedServer {
    pub name: String,
    pub connection: McpConnection,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub environment: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub headers: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub disabled_agents: BTreeSet<String>,
    #[serde(default)]
    pub repos: BTreeMap<String, bool>,
    #[serde(default)]
    pub includes_new_repos: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_check: Option<McpCheck>,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Serialize)]
pub struct FlowMcp {
    pub access: Vec<DeskAccess>,
    pub worktree_repos: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct McpList {
    pub flow_mcp: FlowMcp,
    pub servers: Vec<McpServer>,
    pub broken: Vec<BrokenServer>,
    pub agents: Vec<McpAgent>,
    pub repos: Vec<String>,
    pub unread_repos: Vec<UnreadableRepository>,
    pub agent_own: Vec<AgentOwnServer>,
    pub agent_own_unread: Vec<UnreadAgentServer>,
    pub agent_own_in_projects: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct McpServer {
    pub name: String,
    pub connection: ShownConnection,
    pub environment: Vec<String>,
    pub headers: Vec<String>,
    pub agents: Vec<String>,
    pub blocked_agents: Vec<BlockedAgent>,
    pub repos: Vec<String>,
    pub includes_new_repos: bool,
    pub last_check: Option<McpCheck>,
}

#[derive(Clone, Debug, Serialize)]
pub struct BlockedAgent {
    pub agent: String,
    pub reason: BlockReason,
}

#[derive(Clone, Debug, Serialize)]
pub struct BrokenServer {
    pub name: Option<String>,
    pub reason: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct McpAgent {
    pub name: String,
    pub provider: String,
    pub family: Option<Family>,
}

#[derive(Clone, Debug, Serialize)]
pub struct AgentOwnServer {
    pub name: String,
    pub connection: ShownConnection,
    pub environment: Vec<String>,
    pub headers: Vec<String>,
    pub ignored: Vec<String>,
    pub is_shared: bool,
    pub declared_in: Vec<AgentConfigFile>,
}

#[derive(Clone, Debug, Serialize)]
pub struct AgentConfigFile {
    pub agent: String,
    pub path: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct UnreadAgentServer {
    pub path: String,
    pub name: Option<String>,
    pub problem: EntryProblem,
    pub detail: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct McpMove {
    pub name: String,
    pub backups: Vec<String>,
    pub list: McpList,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum McpChange {
    Agent { agent: String, enabled: bool },
    Repo { repo: String, enabled: bool },
    NewRepos { enabled: bool },
}

pub struct McpScene {
    agents: Vec<AgentDefinition>,
    repos: Vec<String>,
    unread_repos: Vec<UnreadableRepository>,
}

impl McpScene {
    pub fn new(agents: Vec<AgentDefinition>, folder: Option<&Path>) -> Result<Self> {
        let mut scene = Self {
            agents,
            repos: Vec::new(),
            unread_repos: Vec::new(),
        };
        let Some(folder) = folder else {
            return Ok(scene);
        };
        for repository in list_repositories(folder, REPOSITORY_DEPTH)?.repos {
            match repository.worktrees.first() {
                Some(main) if repository.readable => scene.repos.push(repo_id(&main.path)),
                _ => scene.unread_repos.push(UnreadableRepository {
                    path: repository.path,
                    reason: repository.reason.unwrap_or_default(),
                }),
            }
        }
        scene.repos.sort();
        scene.repos.dedup();
        Ok(scene)
    }
}

fn repo_id(path: impl AsRef<Path>) -> String {
    let path = path.as_ref();
    let path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    path.to_string_lossy().into_owned()
}

impl SharedServer {
    fn new(draft: ServerDraft, repos: &[String]) -> Self {
        Self {
            name: draft.name,
            connection: draft.connection,
            environment: draft.environment,
            headers: draft.headers,
            disabled_agents: BTreeSet::new(),
            repos: repos.iter().map(|repo| (repo.clone(), true)).collect(),
            includes_new_repos: false,
            last_check: None,
            other: BTreeMap::new(),
        }
    }

    fn draft(&self) -> ServerDraft {
        ServerDraft {
            name: self.name.clone(),
            connection: self.connection.clone(),
            environment: self.environment.clone(),
            headers: self.headers.clone(),
        }
    }

    fn is_on_in(&self, repo: &str) -> bool {
        self.repos
            .get(repo)
            .copied()
            .unwrap_or(self.includes_new_repos)
    }

    fn is_on_for(&self, agent: &AgentDefinition) -> bool {
        !self.disabled_agents.contains(&agent.name)
            && block_reason(Family::of(agent), &self.connection).is_none()
    }

    fn apply(&mut self, change: &McpChange, scene: &McpScene) -> Result<()> {
        match change {
            McpChange::Agent { agent, enabled } => {
                let known = scene.agents.iter().find(|known| known.name == *agent);
                require(known.is_some(), ErrorCode::InvalidArgument, || {
                    format!("agent {agent} does not exist")
                })?;
                if *enabled {
                    self.disabled_agents.remove(agent);
                } else {
                    self.disabled_agents.insert(agent.clone());
                }
            }
            McpChange::Repo { repo, enabled } => {
                require(
                    scene.repos.contains(repo) || self.repos.contains_key(repo),
                    ErrorCode::InvalidArgument,
                    || format!("repository {repo} is not open"),
                )?;
                self.repos.insert(repo.clone(), *enabled);
            }
            McpChange::NewRepos { enabled } => {
                for repo in &scene.repos {
                    let is_on = self.is_on_in(repo);
                    self.repos.insert(repo.clone(), is_on);
                }
                self.includes_new_repos = *enabled;
            }
        }
        Ok(())
    }

    fn shown(&self, scene: &McpScene, repos: &[String]) -> McpServer {
        McpServer {
            name: self.name.clone(),
            connection: self.connection.shown(),
            environment: self.environment.keys().cloned().collect(),
            headers: self.headers.keys().cloned().collect(),
            agents: scene
                .agents
                .iter()
                .filter(|agent| self.is_on_for(agent))
                .map(|agent| agent.name.clone())
                .collect(),
            blocked_agents: scene
                .agents
                .iter()
                .filter_map(|agent| {
                    Some(BlockedAgent {
                        agent: agent.name.clone(),
                        reason: block_reason(Family::of(agent), &self.connection)?,
                    })
                })
                .collect(),
            repos: repos
                .iter()
                .filter(|repo| self.is_on_in(repo))
                .cloned()
                .collect(),
            includes_new_repos: self.includes_new_repos,
            last_check: self.last_check.clone(),
        }
    }
}

pub struct McpReview {
    servers: Vec<ServerDraft>,
}

impl Review for McpReview {
    fn title(&self, language: Language) -> String {
        let names: Vec<&str> = self
            .servers
            .iter()
            .map(|server| server.name.as_str())
            .collect();
        let names = names.join(", ");
        let kind = language.pick("Add MCP server", "Thêm server MCP");
        format!("{kind} {names}?")
    }

    fn text(&self, language: Language) -> String {
        let servers: Vec<String> = self
            .servers
            .iter()
            .map(|server| {
                let shown = server.connection.shown();
                let label = match shown.kind {
                    ConnectionKind::Command => language.pick("Run command", "Chạy lệnh"),
                    ConnectionKind::Url => language.pick("Connect to", "Kết nối tới"),
                };
                let mut lines = vec![format!("{label}: {}", shown.text)];
                for (label, values) in [
                    (
                        language.pick("Environment variables", "Biến môi trường"),
                        &server.environment,
                    ),
                    ("Header", &server.headers),
                ] {
                    if !values.is_empty() {
                        let names: Vec<String> = values.keys().cloned().collect();
                        lines.push(format!("{label}: {}", readable(&names)));
                    }
                }
                lines.join("\n")
            })
            .collect();
        servers.join("\n\n")
    }

    fn is_unrestricted(&self) -> bool {
        false
    }
}

struct OwnGroup {
    name: String,
    members: Vec<OwnServer>,
}

#[derive(Debug, Serialize)]
pub struct McpAccess {
    pub access: Vec<DeskAccess>,
    pub unread_repos: Vec<UnreadableRepository>,
}

#[derive(Clone)]
pub struct McpServers {
    file: SettingsFile,
    path: SearchPath,
    home: PathBuf,
}

impl McpServers {
    pub fn new(file: SettingsFile, path: SearchPath, home: PathBuf) -> Self {
        Self { file, path, home }
    }

    pub fn remove_stale_files(&self, kept: &[PathBuf]) {
        remove_stale_files(&self.session_folder(), kept);
    }

    fn session_folder(&self) -> PathBuf {
        self.file.beside(SESSION_FOLDER)
    }

    fn stored(&self) -> Result<(Vec<SharedServer>, Vec<BrokenServer>)> {
        parsed(&entries(&self.file.read()?)?)
    }

    pub fn access(&self, scene: &McpScene) -> McpAccess {
        McpAccess {
            access: scene
                .repos
                .iter()
                .map(|root| DeskAccess::read(Path::new(root), &self.home))
                .collect(),
            unread_repos: scene.unread_repos.clone(),
        }
    }

    pub fn list(&self, scene: &McpScene) -> Result<McpList> {
        let (mut servers, broken) = self.stored()?;
        servers.sort_by(|one, other| (urgency(one), &one.name).cmp(&(urgency(other), &other.name)));
        let mut repos: BTreeSet<String> = scene.repos.iter().cloned().collect();
        repos.extend(servers.iter().flat_map(|server| {
            let on = server.repos.iter().filter(|(_, is_on)| **is_on);
            on.map(|(repo, _)| repo.clone())
        }));
        let repos: Vec<String> = repos.into_iter().collect();
        let OwnServers {
            servers: own,
            unread,
            in_projects,
        } = read_own_servers(&self.home);
        let McpAccess {
            access,
            unread_repos,
        } = self.access(scene);
        Ok(McpList {
            flow_mcp: FlowMcp {
                worktree_repos: access
                    .iter()
                    .filter(|entry| entry.enabled())
                    .map(|entry| entry.root.clone())
                    .collect(),
                access,
            },
            agent_own: grouped(own)
                .iter()
                .map(|group| shown_group(group, &servers))
                .collect(),
            agent_own_unread: unread
                .into_iter()
                .map(|unread| UnreadAgentServer {
                    path: shown_path(unread.family).to_owned(),
                    name: unread.name,
                    problem: unread.problem,
                    detail: unread.detail,
                })
                .collect(),
            agent_own_in_projects: in_projects,
            servers: servers
                .iter()
                .map(|server| server.shown(scene, &repos))
                .collect(),
            broken,
            agents: scene
                .agents
                .iter()
                .map(|agent| McpAgent {
                    name: agent.name.clone(),
                    provider: agent.provider.clone(),
                    family: Family::of(agent),
                })
                .collect(),
            repos,
            unread_repos,
        })
    }

    pub fn read_paste(&self, text: &str) -> Result<McpPaste> {
        Ok(self.reading(text)?.shown())
    }

    fn reading(&self, text: &str) -> Result<Reading> {
        require(
            text.len() <= MAX_PASTE_BYTES,
            ErrorCode::InvalidArgument,
            || format!("the pasted text is larger than {MAX_PASTE_BYTES} bytes"),
        )?;
        let (servers, _) = self.stored()?;
        Ok(read_paste(
            text,
            servers
                .iter()
                .map(|server| (server.name.as_str(), &server.connection)),
        ))
    }

    pub fn add(
        &self,
        text: &str,
        names: &[String],
        scene: &McpScene,
        confirm: impl FnOnce(&dyn Review) -> bool,
    ) -> Result<()> {
        let mut found = self.reading(text)?.found;
        found.retain(|found| !found.is_added);
        let drafts = names
            .iter()
            .map(|name| {
                found
                    .iter()
                    .find(|found| found.draft.name == *name)
                    .map(|found| found.draft.clone())
                    .ok_or_else(|| {
                        Error::new(
                            ErrorCode::InvalidArgument,
                            format!("the pasted text has no new server named {name}"),
                        )
                    })
            })
            .collect::<Result<Vec<_>>>()?;
        require(!drafts.is_empty(), ErrorCode::InvalidArgument, || {
            "no server was chosen".to_owned()
        })?;
        let review = McpReview { servers: drafts };
        review.check_length()?;
        require(confirm(&review), ErrorCode::InvalidArgument, || {
            "the change was not confirmed, so nothing was saved".to_owned()
        })?;
        self.save_new(&review.servers, &scene.repos)?;
        self.check(names)
    }

    fn save_new(&self, drafts: &[ServerDraft], repos: &[String]) -> Result<()> {
        self.edit(|entries| {
            let (servers, _) = parsed(entries)?;
            for draft in drafts {
                require(
                    !servers.iter().any(|server| {
                        server.name == draft.name || server.connection.is_same(&draft.connection)
                    }) && !entries
                        .iter()
                        .any(|entry| name_in(entry) == Some(&draft.name)),
                    ErrorCode::InvalidArgument,
                    || format!("{} is already in the list", draft.name),
                )?;
                entries.push(encoded(&SharedServer::new(draft.clone(), repos))?);
            }
            Ok(())
        })
    }

    pub fn check(&self, names: &[String]) -> Result<()> {
        let (servers, _) = self.stored()?;
        let wanted: Vec<ServerDraft> = servers
            .iter()
            .filter(|server| names.is_empty() || names.contains(&server.name))
            .map(SharedServer::draft)
            .collect();
        for name in names {
            require(
                wanted.iter().any(|server| server.name == *name),
                ErrorCode::InvalidArgument,
                || no_server(name),
            )?;
        }
        let checks: Vec<McpCheck> = thread::scope(|scope| {
            let running: Vec<_> = wanted
                .iter()
                .map(|server| scope.spawn(|| check(server, &self.path)))
                .collect();
            running
                .into_iter()
                .map(|check| {
                    check
                        .join()
                        .map_err(|_| Error::new(ErrorCode::Internal, "a server check stopped"))
                })
                .collect::<Result<_>>()
        })?;
        self.edit(|entries| {
            for entry in entries {
                let Ok(mut server) = serde_json::from_value::<SharedServer>(entry.clone()) else {
                    continue;
                };
                let found = wanted.iter().position(|wanted| *wanted == server.draft());
                if let Some(index) = found {
                    server.last_check = Some(checks[index].clone());
                    *entry = encoded(&server)?;
                }
            }
            Ok(())
        })
    }

    pub fn change(&self, name: &str, change: &McpChange, scene: &McpScene) -> Result<()> {
        self.edit(|entries| {
            for entry in entries {
                if name_in(entry) == Some(name) {
                    let mut server: SharedServer = decoded(entry)?;
                    server.apply(change, scene)?;
                    *entry = encoded(&server)?;
                    return Ok(());
                }
            }
            Err(Error::new(ErrorCode::InvalidArgument, no_server(name)))
        })
    }

    pub fn remove(&self, name: &str) -> Result<()> {
        self.edit(|entries| {
            let before = entries.len();
            entries.retain(|entry| name_in(entry) != Some(name));
            require(entries.len() < before, ErrorCode::InvalidArgument, || {
                no_server(name)
            })
        })
    }

    pub fn move_from_agent(&self, name: &str, agent: &str, scene: &McpScene) -> Result<McpMove> {
        let group = grouped(read_own_servers(&self.home).servers)
            .into_iter()
            .find(|group| {
                group.name == name
                    && group
                        .members
                        .iter()
                        .any(|member| member.family.name() == agent)
            })
            .ok_or_else(|| {
                Error::new(
                    ErrorCode::InvalidArgument,
                    format!("{agent} has no server named {name}"),
                )
            })?;
        let entry = &group.members[0].entry;
        require(entry.ignored.is_empty(), ErrorCode::InvalidArgument, || {
            format!(
                "FLOW cannot keep these settings of {name}: {}",
                entry.ignored.join(", ")
            )
        })?;
        let removals = group
            .members
            .iter()
            .map(|member| plan_removal(&self.home, member.family, name))
            .collect::<Result<Vec<_>>>()?;
        let (servers, broken) = self.stored()?;
        let shared = servers
            .iter()
            .find(|server| server.connection.is_same(&entry.connection));
        let kept = match shared {
            Some(server) => server.name.clone(),
            None => {
                let kept = free_name(&slug(name), |name| {
                    servers.iter().any(|server| server.name == name)
                        || broken
                            .iter()
                            .any(|server| server.name.as_deref() == Some(name))
                });
                let draft = ServerDraft {
                    name: kept.clone(),
                    connection: entry.connection.clone(),
                    environment: entry.environment.clone(),
                    headers: entry.headers.clone(),
                };
                self.save_new(&[draft], &scene.repos)?;
                kept
            }
        };
        let backups = removals
            .iter()
            .map(|removal| Ok(removal.apply()?.display().to_string()))
            .collect::<Result<_>>()?;
        if shared.is_none() {
            self.check(std::slice::from_ref(&kept))?;
        }
        Ok(McpMove {
            name: kept,
            backups,
            list: self.list(scene)?,
        })
    }

    pub fn deliver(
        &self,
        launch: &mut Launch,
        agent: &AgentDefinition,
        worktree: &Path,
        run_in: &Path,
        worktree_directory: Option<&Path>,
        repository: impl FnOnce() -> Result<PathBuf>,
    ) -> Result<Option<SessionFile>> {
        let Some(family) = Family::of(agent).filter(|family| family.mcp_delivery().is_some())
        else {
            return Ok(None);
        };
        let (mut servers, _) = self.stored()?;
        servers.retain(|server| server.is_on_for(agent));
        if servers.is_empty() && !worktree.join(".git").exists() {
            return Ok(None);
        }
        let root = repository()?;
        let repo = repo_id(&root);
        let use_flow = desk_access(&root, &self.home);
        let mut wanted: Vec<ServerDraft> = servers
            .iter()
            .filter(|server| server.is_on_in(&repo))
            .map(SharedServer::draft)
            .collect();
        let mut own = OwnServers::default();
        if use_flow
            || (family.mcp_delivery() == Some(McpDelivery::TomlOverrides) && !wanted.is_empty())
        {
            read_family(&self.home, family, &mut own);
        }
        let taken: BTreeSet<String> = own
            .servers
            .into_iter()
            .map(|server| server.name)
            .chain(own.unread.into_iter().filter_map(|unread| unread.name))
            .collect();
        if use_flow {
            let reserved = override_names(&wanted, &taken);
            let name = free_name("flow", |name| {
                taken.contains(name) || reserved.iter().any(|(existing, _)| existing == name)
            });
            wanted.push(flow_server(
                name,
                &root,
                worktree,
                run_in,
                worktree_directory,
            )?);
        }
        deliver(launch, family, &wanted, &taken, &self.session_folder())
    }

    fn edit(&self, edit: impl FnOnce(&mut Vec<Value>) -> Result<()>) -> Result<()> {
        self.file.change(|settings| {
            let mut changed = entries(settings)?;
            edit(&mut changed)?;
            if changed.is_empty() {
                settings.remove(SETTING);
            } else {
                settings.insert(SETTING.to_owned(), Value::Array(changed));
            }
            Ok(())
        })
    }
}

fn flow_server(
    name: String,
    root: &Path,
    worktree: &Path,
    run_in: &Path,
    directory: Option<&Path>,
) -> Result<ServerDraft> {
    let invalid = |message| Error::new(ErrorCode::InvalidArgument, message);
    let arguments = flow_arguments(root, worktree, run_in, directory)
        .unwrap_or_else(|reason| vec!["--flow-mcp-denied".to_owned(), reason.to_owned()]);
    let executable = std::env::current_exe()
        .map_err(|error| invalid("cannot locate Desk for FLOW MCP").caused_by(error))?;
    let path = |p: &Path| {
        p.to_str()
            .map(str::to_owned)
            .ok_or_else(|| invalid("FLOW MCP requires UTF-8 paths"))
    };
    Ok(ServerDraft {
        name,
        connection: McpConnection::Command {
            program: path(&executable)?,
            arguments,
        },
        environment: BTreeMap::new(),
        headers: BTreeMap::new(),
    })
}

fn flow_arguments(
    root: &Path,
    worktree: &Path,
    run_in: &Path,
    directory: Option<&Path>,
) -> std::result::Result<Vec<String>, &'static str> {
    let canonical = |folder: &Path| folder.canonicalize().map_err(|_| "invalid");
    let root = canonical(root)?;
    let tree = canonical(worktree)?;
    if tree != root {
        let parent = directory.ok_or("unset")?;
        if canonical(parent)? != parent || tree == parent || !tree.starts_with(parent) {
            return Err("outside");
        }
    }
    if tree != worktree || !canonical(run_in)?.starts_with(&tree) {
        return Err("invalid");
    }
    Ok(vec![
        "--flow-mcp".to_owned(),
        root.to_str().ok_or("invalid")?.to_owned(),
        tree.to_str().ok_or("invalid")?.to_owned(),
    ])
}

fn no_server(name: &str) -> String {
    format!("there is no MCP server named {name}")
}

fn entries(settings: &Map<String, Value>) -> Result<Vec<Value>> {
    match settings.get(SETTING) {
        None => Ok(Vec::new()),
        Some(Value::Array(entries)) => Ok(entries.clone()),
        Some(_) => Err(Error::new(
            ErrorCode::InvalidArgument,
            "the mcp_servers part of the settings file is not a list; it was left unchanged",
        )),
    }
}

fn parsed(entries: &[Value]) -> Result<(Vec<SharedServer>, Vec<BrokenServer>)> {
    let mut servers = Vec::new();
    let mut broken = Vec::new();
    for entry in entries {
        match decoded(entry) {
            Ok(server) => servers.push(server),
            Err(error) => broken.push(BrokenServer {
                name: name_in(entry).map(str::to_owned),
                reason: error.to_string(),
            }),
        }
    }
    Ok((servers, broken))
}

fn name_in(entry: &Value) -> Option<&str> {
    entry.get("name")?.as_str()
}

fn decoded(entry: &Value) -> Result<SharedServer> {
    serde_json::from_value(entry.clone()).map_err(|_| {
        Error::new(
            ErrorCode::InvalidArgument,
            "the saved entry has a missing or mistyped field",
        )
    })
}

fn encoded(server: &SharedServer) -> Result<Value> {
    serde_json::to_value(server).map_err(|error| {
        Error::new(ErrorCode::Internal, "cannot encode the MCP server").caused_by(error)
    })
}

fn urgency(server: &SharedServer) -> u8 {
    match server.last_check.as_ref().map(|check| check.state) {
        Some(McpState::NeedsSignIn) => 0,
        Some(McpState::CommandMissing) => 1,
        Some(McpState::Failed) => 2,
        Some(McpState::Unreachable) => 3,
        None => 4,
        Some(McpState::Ready) => 5,
    }
}

fn grouped(own: Vec<OwnServer>) -> Vec<OwnGroup> {
    let mut groups: Vec<OwnGroup> = Vec::new();
    for server in own {
        let same = groups
            .iter_mut()
            .find(|group| group.name == server.name && group.members[0].entry == server.entry);
        match same {
            Some(group) => group.members.push(server),
            None => groups.push(OwnGroup {
                name: server.name.clone(),
                members: vec![server],
            }),
        }
    }
    groups
}

fn shown_group(group: &OwnGroup, servers: &[SharedServer]) -> AgentOwnServer {
    let entry = &group.members[0].entry;
    AgentOwnServer {
        name: group.name.clone(),
        connection: entry.connection.shown(),
        environment: entry.environment.keys().cloned().collect(),
        headers: entry.headers.keys().cloned().collect(),
        ignored: entry.ignored.clone(),
        is_shared: servers
            .iter()
            .any(|server| server.connection.is_same(&entry.connection)),
        declared_in: group
            .members
            .iter()
            .map(|member| AgentConfigFile {
                agent: member.family.name().to_owned(),
                path: shown_path(member.family).to_owned(),
            })
            .collect(),
    }
}
