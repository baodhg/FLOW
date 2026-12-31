use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use flow_local::agent_protocol::{Activity, ActivityUpdate, is_session_id};
use flow_local::transcripts::Source;
use flow_local::workspace::{REDACTED, hide_secret_lines};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::agent_launch::{AgentDefinition, Family};
use crate::agent_version::AgentVersion;

const HOOK_FLAG: &str = "--flow-agent-hook";
const CHECKPOINT_BYTES: usize = 128;
const MAX_HOOK_LINE_BYTES: usize = 16 * 1024;
const MAX_HOOK_FILE_BYTES: u64 = 1024 * 1024;

#[derive(Clone, Debug, Serialize)]
pub struct HookStatus {
    pub agent: String,
    pub status: String,
    pub error: Option<String>,
    pub paths: Vec<String>,
    pub limitation: Option<String>,
}

#[derive(Clone, PartialEq)]
enum Interrupts {
    Unchecked,
    Heard,
    Unheard(String),
}

#[derive(Clone)]
struct HookFile {
    path: PathBuf,
    interrupts: Interrupts,
}

impl HookFile {
    fn unchecked(path: PathBuf) -> Self {
        Self {
            path,
            interrupts: Interrupts::Unchecked,
        }
    }
}

#[derive(Clone)]
pub struct HookConfiguration {
    home: PathBuf,
    inherited: BTreeMap<String, OsString>,
    used: BTreeMap<&'static str, Vec<HookFile>>,
    executable: PathBuf,
}

impl HookConfiguration {
    pub fn new(home: PathBuf, executable: PathBuf) -> Self {
        Self {
            home,
            inherited: BTreeMap::new(),
            used: BTreeMap::new(),
            executable,
        }
    }

    pub fn user(executable: PathBuf) -> Self {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let variables = Family::hooked().flat_map(|family| family.state().first());
        let inherited = variables
            .filter_map(|state| {
                Some((state.variable.to_owned(), std::env::var_os(state.variable)?))
            })
            .collect();
        Self {
            inherited,
            ..Self::new(home, executable)
        }
    }

    pub fn used_by(self, agents: &[AgentDefinition]) -> Self {
        self.files_of(agents, |_, _| Interrupts::Unchecked)
    }

    pub(crate) fn checked_for(
        self,
        agents: &[AgentDefinition],
        version: impl Fn(&AgentDefinition) -> Result<AgentVersion, String>,
    ) -> Self {
        self.files_of(agents, |family, agent| {
            let Some(hook) = &family.adapter().interrupt_hook else {
                return Interrupts::Unchecked;
            };
            let name = &agent.name;
            let reason = match version(agent) {
                Ok(version) if version >= hook.since => return Interrupts::Heard,
                Ok(version) => format!("{name} {version} is older than {}", hook.since),
                Err(error) => format!("cannot read the version of {name}: {error}"),
            };
            Interrupts::Unheard(format!("{reason}; interrupted turns still show as running"))
        })
    }

    fn files_of(
        mut self,
        agents: &[AgentDefinition],
        interrupts: impl Fn(Family, &AgentDefinition) -> Interrupts,
    ) -> Self {
        for agent in agents.iter().filter(|agent| agent.enabled) {
            if let Some(family) = Family::of(agent)
                && let Some(path) = self.path_in(family, &agent.environment)
            {
                let interrupts = interrupts(family, agent);
                let files = self.used.entry(family.name()).or_default();
                match files.iter_mut().find(|file| file.path == path) {
                    Some(file) if matches!(file.interrupts, Interrupts::Unheard(_)) => {}
                    Some(file) => file.interrupts = interrupts,
                    None => files.push(HookFile { path, interrupts }),
                }
            }
        }
        self
    }

    pub(crate) fn path_in(
        &self,
        family: Family,
        environment: &BTreeMap<String, String>,
    ) -> Option<PathBuf> {
        let variable = family.state().first()?.variable;
        let chosen = environment
            .get(variable)
            .map(PathBuf::from)
            .or_else(|| self.inherited.get(variable).map(PathBuf::from));
        let home = environment.get("HOME").map(PathBuf::from);
        family.hook_file(chosen, &home.unwrap_or_else(|| self.home.clone()))
    }

    fn files(&self, agent: &str) -> std::io::Result<Vec<HookFile>> {
        if let Some(files) = self.used.get(agent) {
            return Ok(files.clone());
        }
        Family::hooked()
            .find(|family| family.name() == agent)
            .and_then(|family| self.path_in(family, &BTreeMap::new()))
            .map(|path| vec![HookFile::unchecked(path)])
            .ok_or_else(|| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "unsupported agent hook configuration",
                )
            })
    }

    pub fn list(&self) -> Vec<HookStatus> {
        Family::hooked()
            .map(|family| self.status(family.name()))
            .collect()
    }

    pub fn status(&self, agent: &str) -> HookStatus {
        let (files, states) = match self.files(agent) {
            Ok(files) => {
                let states: Vec<_> = files
                    .iter()
                    .map(|file| self.state_at(agent, file))
                    .collect();
                (files, states)
            }
            Err(error) => (Vec::new(), vec![Err(error.to_string())]),
        };
        let is_installed = states.iter().all(|state| *state == Ok(true));
        let errors: Vec<_> = states.into_iter().filter_map(Result::err).collect();
        let status = match (errors.is_empty(), is_installed) {
            (false, _) => "error",
            (true, true) => "installed",
            (true, false) => "missing",
        };
        let limitations: Vec<_> = files
            .iter()
            .filter_map(|file| match &file.interrupts {
                Interrupts::Unheard(reason) => Some(reason.as_str()),
                Interrupts::Unchecked | Interrupts::Heard => None,
            })
            .collect();
        HookStatus {
            agent: agent.to_owned(),
            status: status.to_owned(),
            error: (!errors.is_empty()).then(|| errors.join("\n")),
            paths: files.iter().map(|file| self.shown(&file.path)).collect(),
            limitation: (!limitations.is_empty()).then(|| limitations.join("\n")),
        }
    }

    fn shown(&self, path: &Path) -> String {
        let path = path
            .strip_prefix(&self.home)
            .map_or_else(|_| path.to_owned(), |inside| Path::new("~").join(inside));
        path.to_string_lossy().into_owned()
    }

    fn state_at(&self, agent: &str, file: &HookFile) -> Result<bool, String> {
        let path = file.path.as_path();
        if !path.is_absolute() {
            return Err(not_full(path));
        }
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(format!("cannot read {}: {error}", path.display())),
        };
        let value = serde_json::from_slice::<Value>(&bytes)
            .map_err(|error| format!("{} is invalid JSON: {error}", path.display()))?;
        valid_shape(&value)?;
        Ok(has_all_flow_hooks(
            &value,
            agent,
            &self.executable,
            &file.interrupts,
        ))
    }

    pub fn set(&self, agent: &str, installed: bool) -> std::io::Result<HookStatus> {
        for file in self.files(agent)? {
            self.set_at(agent, &file, installed)?;
        }
        Ok(self.status(agent))
    }

    fn set_at(&self, agent: &str, file: &HookFile, installed: bool) -> std::io::Result<()> {
        let path = file.path.as_path();
        if !path.is_absolute() {
            return Err(std::io::Error::other(not_full(path)));
        }
        let before = match fs::read(path) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => {
                return Err(std::io::Error::other(format!(
                    "cannot read {}: {error}",
                    path.display()
                )));
            }
        };
        let mut value = match &before {
            Some(bytes) => serde_json::from_slice::<Value>(bytes).map_err(|error| {
                std::io::Error::other(format!("cannot parse {}: {error}", path.display()))
            })?,
            None => serde_json::json!({}),
        };
        if !value.is_object() {
            return Err(std::io::Error::other(format!(
                "{} must contain a JSON object",
                path.display()
            )));
        }
        if installed {
            if matches!(file.interrupts, Interrupts::Unheard(_)) {
                remove_flow_hooks(&mut value, interrupt_event(agent));
            }
            add_flow_hooks(&mut value, agent, &self.executable, &file.interrupts).map_err(
                |error| std::io::Error::other(format!("cannot update {}: {error}", path.display())),
            )?;
        } else if !remove_flow_hooks(&mut value, hook_events(agent, &Interrupts::Heard)) {
            return Ok(());
        }
        if !installed
            && let Some(saved) = matching_backup(path, &value).map_err(|error| {
                std::io::Error::other(format!(
                    "cannot read backup for {}: {error}",
                    path.display()
                ))
            })?
        {
            backup_and_replace(path, before.as_deref(), &saved).map_err(|error| {
                std::io::Error::other(format!("cannot restore {}: {error}", path.display()))
            })?;
            return Ok(());
        }
        let mut after = serde_json::to_vec_pretty(&value).map_err(|error| {
            std::io::Error::other(format!("cannot encode {}: {error}", path.display()))
        })?;
        after.push(b'\n');
        if before.as_deref() != Some(after.as_slice()) {
            backup_and_replace(path, before.as_deref(), &after).map_err(|error| {
                std::io::Error::other(format!("cannot update {}: {error}", path.display()))
            })?;
        }
        Ok(())
    }
}

fn not_full(path: &Path) -> String {
    format!("{} is not a full path", path.display())
}

const INTERRUPTED: &str = "interrupted";
const TURN_FAILED: &str = "turn_failed";
const FAILURE_HOOK: &str = "StopFailure";
const HOOK_EVENTS: [(&str, &str); 5] = [
    ("UserPromptSubmit", "working"),
    ("PreToolUse", "tool_progress"),
    ("PostToolUse", "tool_progress"),
    ("PermissionRequest", "waiting"),
    ("Stop", "done"),
];

fn hook_group(command: &str) -> Value {
    serde_json::json!({"matcher":"", "hooks":[{"type":"command", "command": command}]})
}

type EventName = (&'static str, &'static str);

fn interrupt_event(agent: &str) -> Option<EventName> {
    let family = Family::hooked().find(|family| family.name() == agent)?;
    let hook = family.adapter().interrupt_hook.as_ref()?;
    Some((hook.name, INTERRUPTED))
}

fn hook_events(agent: &str, interrupts: &Interrupts) -> impl Iterator<Item = EventName> {
    let family = Family::hooked().find(|family| family.name() == agent);
    let failure = family.and_then(|family| family.adapter().failure_hook);
    let failure = failure.map(|name| (name, "waiting"));
    let interrupt = interrupt_event(agent).filter(|_| *interrupts == Interrupts::Heard);
    HOOK_EVENTS.into_iter().chain(failure).chain(interrupt)
}

fn flow_hooks(
    agent: &str,
    executable: &Path,
    interrupts: &Interrupts,
) -> impl Iterator<Item = (&'static str, Value)> {
    let program = shell_quote(&executable.to_string_lossy());
    hook_events(agent, interrupts).map(move |(name, event)| {
        let command = format!("[ ! -x {program} ] || {program} {HOOK_FLAG} {event}");
        (name, hook_group(&command))
    })
}

fn is_flow_hook(group: &Value) -> bool {
    let command = group["hooks"][0]["command"].as_str().unwrap_or_default();
    let Some((call, event)) = command.rsplit_once(&format!(" {HOOK_FLAG} ")) else {
        return false;
    };
    let program = match call.strip_prefix("[ ! -x ") {
        Some(guarded) => match guarded.split_once(" ] || ") {
            Some((guard, program)) if guard == program => program,
            _ => return false,
        },
        None => call,
    };
    is_quoted(program)
        && (event == INTERRUPTED || HOOK_EVENTS.iter().any(|(_, known)| *known == event))
        && *group == hook_group(command)
}

fn is_quoted(word: &str) -> bool {
    word.strip_prefix('\'')
        .and_then(|rest| rest.strip_suffix('\''))
        .is_some_and(|inner| !inner.replace("'\\''", "").contains('\''))
}

fn has_all_flow_hooks(
    value: &Value,
    agent: &str,
    executable: &Path,
    interrupts: &Interrupts,
) -> bool {
    flow_hooks(agent, executable, interrupts).all(|(name, group)| {
        value["hooks"][name]
            .as_array()
            .is_some_and(|entries| entries.contains(&group))
    })
}

fn valid_shape(value: &Value) -> Result<(), String> {
    let Some(object) = value.as_object() else {
        return Err("agent hook configuration must be a JSON object".to_owned());
    };
    let Some(hooks) = object.get("hooks") else {
        return Ok(());
    };
    let Some(hooks) = hooks.as_object() else {
        return Err("the hooks field must be an object".to_owned());
    };
    for (name, entries) in hooks {
        if !entries.is_array() {
            return Err(format!("the {name} hooks entry must be an array"));
        }
    }
    Ok(())
}

fn add_flow_hooks(
    value: &mut Value,
    agent: &str,
    executable: &Path,
    interrupts: &Interrupts,
) -> std::io::Result<()> {
    let Some(root) = value.as_object_mut() else {
        return Err(std::io::Error::other(
            "agent hook configuration must be a JSON object",
        ));
    };
    let hooks = root.entry("hooks").or_insert_with(|| serde_json::json!({}));
    let Some(hook_map) = hooks.as_object_mut() else {
        return Err(std::io::Error::other("the hooks field must be an object"));
    };
    for (name, group) in flow_hooks(agent, executable, interrupts) {
        let list = hook_map
            .entry(name)
            .or_insert_with(|| serde_json::json!([]));
        if let Some(entries) = list.as_array_mut() {
            entries.retain(|entry| *entry == group || !is_flow_hook(entry));
            if !entries.contains(&group) {
                entries.push(group);
            }
        } else {
            return Err(std::io::Error::other(format!(
                "the {name} hooks entry must be an array"
            )));
        }
    }
    Ok(())
}

fn matching_backup(path: &Path, current_without_flow: &Value) -> std::io::Result<Option<Vec<u8>>> {
    let parent = path.parent().unwrap_or(Path::new("."));
    let prefix = format!(
        "{}.bak-",
        path.file_name().unwrap_or_default().to_string_lossy()
    );
    let mut backups = fs::read_dir(parent)?
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_name().to_string_lossy().starts_with(&prefix))
        .collect::<Vec<_>>();
    backups.sort_by_key(|entry| entry.file_name());
    for entry in backups.into_iter().rev() {
        let bytes = fs::read(entry.path())?;
        if serde_json::from_slice::<Value>(&bytes).ok().as_ref() == Some(current_without_flow) {
            return Ok(Some(bytes));
        }
    }
    Ok(None)
}

fn remove_flow_hooks(value: &mut Value, events: impl IntoIterator<Item = EventName>) -> bool {
    let Some(hooks) = value.get_mut("hooks").and_then(Value::as_object_mut) else {
        return false;
    };
    let mut removed = false;
    for (name, _) in events {
        let Some(entries) = hooks.get_mut(name).and_then(Value::as_array_mut) else {
            continue;
        };
        let before = entries.len();
        entries.retain(|entry| !is_flow_hook(entry));
        if entries.len() != before {
            removed = true;
            if entries.is_empty() {
                hooks.remove(name);
            }
        }
    }
    if removed
        && hooks.is_empty()
        && let Some(root) = value.as_object_mut()
    {
        root.remove("hooks");
    }
    removed
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

fn backup_and_replace(path: &Path, before: Option<&[u8]>, after: &[u8]) -> std::io::Result<()> {
    let parent = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    if let Some(before) = before {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let backup = parent.join(format!("{name}.bak-{stamp}"));
        write_private(&backup, before)?;
    }
    let temporary = path.with_extension(format!("flow-{}.tmp", std::process::id()));
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let result = (|| {
        let mut file = options.open(&temporary)?;
        file.write_all(after)?;
        fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

fn write_private(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(contents)
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct HookEvent {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    pub session: String,
    pub event: String,
    pub question: Option<String>,
    pub at_ms: u64,
}

fn activity_from_hook(event: &str, text: impl FnOnce() -> Option<String>) -> Option<Activity> {
    match event {
        "working" => Some(Activity::Working),
        "tool_progress" => Some(Activity::ToolProgress { turn_ms: None }),
        "waiting" => Some(Activity::Waiting { question: text() }),
        TURN_FAILED => Some(Activity::TurnFailed { reason: text() }),
        "done" => Some(Activity::Done),
        INTERRUPTED => Some(Activity::Interrupted),
        _ => None,
    }
}

impl HookEvent {
    fn into_update(self) -> Option<ActivityUpdate> {
        if self.session.trim().is_empty() {
            return None;
        }
        let activity =
            activity_from_hook(&self.event, || self.question.as_deref().map(safe_question))?;
        Some(ActivityUpdate {
            agent_session_id: self.session_id,
            session: self.session,
            activity,
            at_ms: self.at_ms,
        })
    }
}

#[derive(Debug, Default)]
pub struct HookReport {
    pub events: Vec<ActivityUpdate>,
    pub invalid_lines: usize,
}

#[derive(Clone, Default)]
pub(crate) struct HookCursor {
    pending: u64,
    partial: Vec<u8>,
    offset: u64,
    anchor: Vec<u8>,
    modified: Option<std::time::SystemTime>,
}

impl HookCursor {
    fn accept(
        &mut self,
        chunk: &[u8],
        accept_event: &mut impl FnMut(ActivityUpdate) -> bool,
    ) -> usize {
        let mut invalid = 0;
        let tail = &chunk[chunk.len().saturating_sub(CHECKPOINT_BYTES)..];
        let discard = (self.anchor.len() + tail.len()).saturating_sub(CHECKPOINT_BYTES);
        self.anchor.drain(..discard);
        self.anchor.extend_from_slice(tail);
        self.offset += chunk.len() as u64;

        for bytes in chunk.split_inclusive(|&b| b == b'\n') {
            let complete = bytes.last() == Some(&b'\n');
            let content = &bytes[..bytes.len() - usize::from(complete)];
            self.pending += content.len() as u64;
            let oversized = self.pending > MAX_HOOK_LINE_BYTES as u64;
            if !oversized {
                self.partial.extend_from_slice(content);
            }
            if complete {
                if oversized
                    || (!self.partial.is_empty() && !accept_line(&self.partial, accept_event))
                {
                    invalid += 1;
                }
                self.pending = 0;
                self.partial.clear();
            }
        }
        invalid
    }

    fn resume(&self, file: &mut fs::File, length: u64) -> std::io::Result<u64> {
        if length < self.offset {
            return Ok(0);
        }
        let mut previous = [0; CHECKPOINT_BYTES];
        let bytes = &mut previous[..self.anchor.len()];
        file.seek(SeekFrom::Start(self.offset - bytes.len() as u64))?;
        file.read_exact(bytes)?;
        if bytes != self.anchor {
            file.rewind()?;
            return Ok(0);
        }
        Ok(self.offset)
    }
}

fn accept_line(line: &[u8], accept_event: &mut impl FnMut(ActivityUpdate) -> bool) -> bool {
    let Some(mut event) = serde_json::from_slice::<HookEvent>(line)
        .ok()
        .and_then(HookEvent::into_update)
    else {
        return false;
    };
    let valid = event.agent_session_id.as_deref().is_none_or(is_session_id);
    if !valid {
        event.agent_session_id = None;
    }
    accept_event(event) && valid
}

pub struct HookStore {
    path: PathBuf,
}

impl HookStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn record(&self, event: HookEvent) -> std::io::Result<()> {
        self.append(serde_json::to_vec(&event)?)
    }

    fn append(&self, mut line: Vec<u8>) -> std::io::Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut options = OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&self.path)?;
        if file.metadata()?.len() > MAX_HOOK_FILE_BYTES {
            file.set_len(0)?;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(fs::Permissions::from_mode(0o600))?;
        }
        line.push(b'\n');
        file.write_all(&line)
    }

    pub fn read(&self) -> std::io::Result<HookReport> {
        let mut report = HookReport::default();
        let mut offset = 0;
        self.read_new(&mut offset, &mut report)?;
        Ok(report)
    }

    pub fn reset(&self) -> std::io::Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut options = OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let file = options.open(&self.path)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(fs::Permissions::from_mode(0o600))?;
        }
        Ok(())
    }

    pub fn read_new(&self, offset: &mut u64, report: &mut HookReport) -> std::io::Result<()> {
        let mut cursor = HookCursor {
            offset: *offset,
            ..Default::default()
        };
        self.read_since(&mut cursor, report)?;
        *offset = cursor.offset - cursor.pending;
        Ok(())
    }

    fn read_since(&self, cursor: &mut HookCursor, report: &mut HookReport) -> std::io::Result<()> {
        report.invalid_lines += self.visit_since(cursor, |event| {
            report.events.push(event);
            true
        })?;
        Ok(())
    }

    pub(crate) fn visit_since(
        &self,
        cursor: &mut HookCursor,
        mut accept_event: impl FnMut(ActivityUpdate) -> bool,
    ) -> std::io::Result<usize> {
        let mut invalid = 0;
        let mut file = match fs::File::open(&self.path) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                *cursor = HookCursor::default();
                return Ok(invalid);
            }
            Err(error) => return Err(error),
        };
        let metadata = file.metadata()?;
        let length = metadata.len();
        let modified = metadata.modified().ok();
        if length == cursor.offset && modified.is_some() && modified == cursor.modified {
            return Ok(invalid);
        }
        let offset = cursor.resume(&mut file, length)?;
        let mut next = if offset == 0 {
            HookCursor::default()
        } else {
            cursor.clone()
        };
        let mut reader = BufReader::new(file.take(length - offset));
        loop {
            let chunk = reader.fill_buf()?;
            if chunk.is_empty() {
                break;
            }
            let count = chunk.len();
            invalid += next.accept(chunk, &mut accept_event);
            reader.consume(count);
        }
        next.modified = modified;
        *cursor = next;
        Ok(invalid)
    }
}

pub(crate) fn hook_time_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn hook_source(payload: &Value) -> Option<Source> {
    Source::of_transcript(Path::new(payload.get("transcript_path")?.as_str()?))
}

pub(crate) fn claude_hook_installed(desk: &Path, settings: Option<&Path>) -> bool {
    let config = HookConfiguration::user(desk.to_owned());
    match settings {
        Some(path) => config.state_at("claude", &HookFile::unchecked(path.into())) == Ok(true),
        None => config.status("claude").status == "installed",
    }
}

pub fn record_from_environment(payload: &str, event: &str) -> std::io::Result<()> {
    let (Some(path), Some(session)) = (
        std::env::var_os("FLOW_AGENT_HOOK_STATE"),
        std::env::var("FLOW_AGENT_HOOK_SESSION").ok(),
    ) else {
        return Ok(());
    };
    let store = HookStore::new(PathBuf::from(path));
    let Some(payload) = serde_json::from_str::<Value>(payload)
        .ok()
        .filter(Value::is_object)
    else {
        return store.append(b"{}".to_vec());
    };
    let source = hook_source(&payload);
    let family = session.split_once(':').map(|(name, _)| name);
    if source.is_some_and(|source| family != Some(source.agent())) {
        return store.append(b"{}".to_vec());
    }
    let session_id = match payload.get("session_id") {
        None => None,
        Some(Value::String(id)) if is_session_id(id) => source.map(|_| id.clone()),
        _ => Some(REDACTED.to_owned()),
    };
    if family == Some("claude")
        && let Err(error) = crate::session_impact::forward_claude(&session, &payload)
    {
        eprintln!("Claude file change not verified: {error}");
    }
    let event = event_of(&payload, event);
    let question = || question_from_payload(&payload);
    let activity = activity_from_hook(event, question).ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::InvalidInput, "unknown hook event")
    })?;
    store.record(HookEvent {
        session_id,
        session,
        event: event.to_owned(),
        question: activity
            .question()
            .or(activity.turn_error())
            .map(str::to_owned),
        at_ms: hook_time_ms(),
    })
}

fn event_of<'a>(payload: &Value, event: &'a str) -> &'a str {
    if event == "waiting" && payload["hook_event_name"] == FAILURE_HOOK {
        TURN_FAILED
    } else {
        event
    }
}

fn question_from_payload(value: &Value) -> Option<String> {
    let question = value
        .get("message")
        .or_else(|| value.get("prompt"))
        .or_else(|| value.get("reason"))
        .or_else(|| value.get("last_assistant_message"))
        .or_else(|| value.get("error"))
        .map(|value| {
            value
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| value.to_string())
        })
        .or_else(|| {
            value
                .get("tool_name")
                .and_then(serde_json::Value::as_str)
                .map(|name| {
                    let input = value
                        .get("tool_input")
                        .map_or_else(String::new, summarize_tool_input);
                    if input.is_empty() {
                        name.to_owned()
                    } else {
                        format!("{name}: {input}")
                    }
                })
        })?;
    Some(safe_question(&question))
}

fn safe_question(question: &str) -> String {
    let was_truncated = question.chars().count() > 500;
    let (safe, _) = hide_secret_lines(question);
    if was_truncated {
        let marker = " [truncated]";
        let keep = 500usize.saturating_sub(marker.chars().count());
        format!("{}{}", safe.chars().take(keep).collect::<String>(), marker)
    } else {
        truncate_with_marker(&safe, 500)
    }
}

fn summarize_tool_input(value: &Value) -> String {
    let input = value.to_string();
    let (safe, _) = hide_secret_lines(&input);
    truncate_with_marker(&safe, 300)
}

fn truncate_with_marker(value: &str, limit: usize) -> String {
    let count = value.chars().count();
    if count <= limit {
        return value.to_owned();
    }
    let marker = " [truncated]";
    let keep = limit.saturating_sub(marker.chars().count());
    format!("{}{}", value.chars().take(keep).collect::<String>(), marker)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    use tempfile::tempdir;

    use super::{HookConfiguration, HookEvent, HookStore, question_from_payload, safe_question};
    use crate::agent_version::AgentVersion;

    #[test]
    fn ghi_một_dòng_json_quyền_0600() {
        let directory = tempdir().unwrap();
        let store = HookStore::new(directory.path().join("hooks.jsonl"));
        store
            .record(HookEvent {
                session_id: None,
                session: "session 1".to_owned(),
                event: "waiting".to_owned(),
                question: Some("Run tests?".to_owned()),
                at_ms: 12,
            })
            .unwrap();
        let path = directory.path().join("hooks.jsonl");
        let contents = fs::read_to_string(&path).unwrap();
        assert_eq!(contents.lines().count(), 1);
        assert_eq!(
            serde_json::from_str::<HookEvent>(contents.trim())
                .unwrap()
                .question
                .as_deref(),
            Some("Run tests?")
        );
        assert_eq!(
            fs::metadata(path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }

    #[test]
    fn dòng_json_hỏng_được_đếm_mà_không_làm_sập() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("hooks.jsonl");
        fs::write(
            &path,
            "{broken}\n{\"session\":\"s\",\"event\":\"working\",\"question\":null,\"at_ms\":1}\n",
        )
        .unwrap();
        let report = HookStore::new(path).read().unwrap();
        assert_eq!(report.events.len(), 1);
        assert_eq!(report.invalid_lines, 1);
    }

    #[test]
    fn cài_và_gỡ_đúng_hook_flow_giữ_mục_khác_và_sao_lưu() {
        let directory = tempdir().unwrap();
        let home = directory.path().join("home with space");
        let config = HookConfiguration::new(home.clone(), PathBuf::from("/Applications/FLOW Desk"));
        let path = home.join(".claude/settings.json");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            &path,
            "{\n  \"theme\": \"dark\",\n  \"hooks\": {\"Other\": [{\"matcher\": \"keep\"}]}\n}\n",
        )
        .unwrap();
        let original = fs::read(&path).unwrap();
        assert_eq!(config.set("claude", true).unwrap().status, "installed");
        assert!(fs::read_dir(path.parent().unwrap()).unwrap().any(|entry| {
            entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains(".bak-")
        }));
        assert_eq!(config.set("claude", false).unwrap().status, "missing");
        let restored_bytes = fs::read(&path).unwrap();
        assert_eq!(restored_bytes, original);
        let restored: serde_json::Value = serde_json::from_slice(&restored_bytes).unwrap();
        assert_eq!(restored["theme"], "dark");
        assert_eq!(restored["hooks"]["Other"][0]["matcher"], "keep");
        assert!(restored["hooks"].get("UserPromptSubmit").is_none());
    }

    #[test]
    fn cấu_hình_lỗi_không_bị_ghi_đè() {
        let directory = tempdir().unwrap();
        let home = directory.path().join("home");
        let config = HookConfiguration::new(home.clone(), PathBuf::from("/flow"));
        let path = home.join(".codex/hooks.json");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "broken").unwrap();
        assert_eq!(
            config.set("codex", true).unwrap_err().kind(),
            std::io::ErrorKind::Other
        );
        assert_eq!(fs::read(path).unwrap(), b"broken");
        assert_eq!(config.status("codex").status, "error");
    }

    #[test]
    fn chỉ_cli_có_hook_mới_được_liệt_kê_và_ghi_đúng_tệp() {
        let home = tempdir().unwrap();
        let config = HookConfiguration::new(home.path().into(), "/flow".into());
        let listed = config
            .list()
            .into_iter()
            .map(|item| item.agent)
            .collect::<Vec<_>>();
        assert_eq!(listed, ["claude", "codex"]);
        for agent in ["opencode", "sample-mcp", "stranger", "/bin/claude"] {
            assert_eq!(config.status(agent).status, "error");
            for enabled in [true, false] {
                assert_eq!(
                    config.set(agent, enabled).unwrap_err().kind(),
                    std::io::ErrorKind::InvalidInput
                );
            }
        }
        assert_eq!(fs::read_dir(home.path()).unwrap().count(), 0);
        for (agent, file) in [
            ("claude", ".claude/settings.json"),
            ("codex", ".codex/hooks.json"),
        ] {
            assert_eq!(config.set(agent, true).unwrap().status, "installed");
            assert!(home.path().join(file).is_file());
        }
    }

    #[test]
    fn cấu_hình_giữ_nguyên_thứ_tự_khoá_sau_khi_tắt_hook() {
        let directory = tempdir().unwrap();
        let home = directory.path().join("home");
        let config = HookConfiguration::new(home.clone(), PathBuf::from("/flow"));
        let path = home.join(".claude/settings.json");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let original = b"{\n  \"last\": 1,\n  \"first\": 2\n}\n";
        fs::write(&path, original).unwrap();
        config.set("claude", true).unwrap();
        config.set("claude", false).unwrap();
        assert_eq!(fs::read(path).unwrap(), original);
    }

    #[test]
    fn đổi_cấu_hình_lỗi_thì_nêu_rõ_đường_dẫn() {
        let directory = tempdir().unwrap();
        let home = directory.path().join("home");
        let config = HookConfiguration::new(home.clone(), PathBuf::from("/flow"));
        let path = home.join(".claude/settings.json");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "broken").unwrap();
        assert!(
            config
                .set("claude", true)
                .unwrap_err()
                .to_string()
                .contains(&path.display().to_string())
        );
    }

    #[test]
    fn câu_hỏi_hook_chỉ_giữ_tên_công_cụ_và_input_đã_che_bí_mật() {
        let question = question_from_payload(
            &serde_json::json!({"tool_name":"Read","tool_input":{"file_path":"/secret","secret":"sk-example-secret"}}),
        );
        assert_eq!(question.as_deref(), Some("Read: [redacted]"));
        let question = question_from_payload(
            &serde_json::json!({"tool_name":"Bash","tool_input":{"command":"deploy API_KEY=sample-secret-1234"}}),
        );
        assert_eq!(question.as_deref(), Some("Bash: [redacted]"));
        assert_eq!(
            safe_question("Run with API_KEY=sample-secret-1234?"),
            "[redacted]"
        );
    }

    #[test]
    fn câu_hỏi_hook_bị_cắt_ở_500_ký_tự_và_báo_rõ() {
        let question =
            question_from_payload(&serde_json::json!({"message": "a".repeat(700)})).unwrap();
        assert!(question.chars().count() <= 500);
        assert!(question.ends_with(" [truncated]"));
    }

    #[test]
    fn dòng_hook_quá_16_kb_bị_bỏ_và_đếm() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("hooks.jsonl");
        fs::write(
            &path,
            format!(
                "{}\n{{\"session\":\"s\",\"event\":\"done\",\"question\":null,\"at_ms\":1}}\n",
                "x".repeat(16 * 1024)
            ),
        )
        .unwrap();
        let report = HookStore::new(path).read().unwrap();
        assert_eq!(report.events.len(), 1);
        assert_eq!(report.invalid_lines, 1);
    }

    #[test]
    fn dòng_dở_dang_chỉ_tính_một_lần_khi_đã_nhận_dấu_xuống_dòng() {
        use std::io::Write;
        let directory = tempdir().unwrap();
        let path = directory.path().join("hooks.jsonl");
        let store = HookStore::new(path.clone());
        let mut cursor = super::HookCursor::default();
        let mut report = super::HookReport::default();
        let mut file = std::fs::File::create(path).unwrap();
        file.write_all(&vec![b'x'; super::MAX_HOOK_LINE_BYTES * 3])
            .unwrap();
        store.read_since(&mut cursor, &mut report).unwrap();
        assert_eq!(report.invalid_lines, 0);
        file.write_all(b"\n{\"session\":\"s\",\"event\":\"working\",\"at_ms\":1}")
            .unwrap();
        store.read_since(&mut cursor, &mut report).unwrap();
        assert_eq!(report.invalid_lines, 1);
        assert!(report.events.is_empty());
        file.write_all(b"\n").unwrap();
        store.read_since(&mut cursor, &mut report).unwrap();
        store.read_since(&mut cursor, &mut report).unwrap();
        assert_eq!(report.events.len(), 1);
        assert_eq!(report.invalid_lines, 1);
    }

    #[test]
    fn giữ_mốc_đọc_xuyên_dòng_trống_và_đọc_tiếp_dòng_dở() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("hooks.jsonl");
        let store = HookStore::new(path.clone());
        let mut cursor = super::HookCursor::default();
        let mut report = super::HookReport::default();
        let first = b"{\"session\":\"s\",\"event\":\"working\",\"at_ms\":1}\n\n";
        std::fs::write(&path, first).unwrap();
        store.read_since(&mut cursor, &mut report).unwrap();
        assert_eq!(cursor.anchor, first);
        std::fs::write(
            &path,
            b"{\"session\":\"s\",\"event\":\"waiting\",\"at_ms\":2}\n\n{\"session\":",
        )
        .unwrap();
        store.read_since(&mut cursor, &mut report).unwrap();
        assert_eq!(cursor.offset, std::fs::metadata(&path).unwrap().len());
        assert_eq!(report.events.len(), 2);
        assert_eq!(report.events[1].at_ms, 2);
    }

    #[test]
    fn chỉ_đọc_phần_mới_từ_vị_trí_đã_lưu() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("hooks.jsonl");
        let store = HookStore::new(path.clone());
        store
            .record(HookEvent {
                session_id: None,
                session: "s".to_owned(),
                event: "working".to_owned(),
                question: None,
                at_ms: 1,
            })
            .unwrap();
        let mut offset = 0;
        let mut first = super::HookReport::default();
        store.read_new(&mut offset, &mut first).unwrap();
        assert_eq!(first.events.len(), 1);
        let mut second = super::HookReport::default();
        store.read_new(&mut offset, &mut second).unwrap();
        assert!(second.events.is_empty());
        store
            .record(HookEvent {
                session_id: None,
                session: "s".to_owned(),
                event: "waiting".to_owned(),
                question: None,
                at_ms: 2,
            })
            .unwrap();
        store.read_new(&mut offset, &mut second).unwrap();
        assert_eq!(second.events.len(), 1);
        assert_eq!(
            second.events[0].activity,
            super::Activity::Waiting { question: None }
        );
    }

    #[test]
    fn tệp_hook_được_giới_hạn_khi_nhiều_sự_kiện() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("hooks.jsonl");
        let store = HookStore::new(path.clone());
        for at_ms in 0..100 {
            store
                .record(HookEvent {
                    session_id: None,
                    session: "s".to_owned(),
                    event: "working".to_owned(),
                    question: Some("x".repeat(16 * 1024)),
                    at_ms,
                })
                .unwrap();
        }
        assert!(fs::metadata(path).unwrap().len() <= 1024 * 1024 + 17 * 1024);
    }

    #[test]
    fn thiếu_một_sự_kiện_thì_báo_thiếu_và_chỉ_bổ_sung_mục_đó() {
        for agent in ["claude", "codex"] {
            let home = tempdir().unwrap();
            let config = HookConfiguration::new(home.path().into(), "/flow app/desk".into());
            let path = path_of(&config, agent);
            config.set(agent, true).unwrap();
            let original: serde_json::Value =
                serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            for name in [
                "UserPromptSubmit",
                "PermissionRequest",
                "Stop",
                "PreToolUse",
                "PostToolUse",
            ] {
                let mut partial = original.clone();
                partial["hooks"].as_object_mut().unwrap().remove(name);
                fs::write(&path, partial.to_string()).unwrap();
                assert_eq!(config.status(agent).status, "missing");
                assert_eq!(config.set(agent, true).unwrap().status, "installed");
                assert_eq!(
                    serde_json::from_slice::<serde_json::Value>(&fs::read(&path).unwrap()).unwrap(),
                    original
                );
                fs::write(&path, partial.to_string()).unwrap();
                config.set(agent, false).unwrap();
                let empty: serde_json::Value =
                    serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
                assert!(empty.get("hooks").is_none());
            }
        }
    }

    #[test]
    fn giữ_mục_của_người_dùng_có_chuỗi_giống_lệnh_hook() {
        let home = tempdir().unwrap();
        let config = HookConfiguration::new(home.path().into(), "/flow".into());
        let path = path_of(&config, "claude");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let original = serde_json::json!({"hooks":{"Stop":[{"matcher":"","hooks":[{"type":"command","command":"echo '/flow' --flow-agent-hook done"}]}],"Other":[]}});
        fs::write(&path, original.to_string()).unwrap();
        assert_eq!(config.set("claude", true).unwrap().status, "installed");
        let installed: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let groups = installed["hooks"]["Stop"].as_array().unwrap();
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0], original["hooks"]["Stop"][0]);
        assert_eq!(
            groups[1]["hooks"][0]["command"],
            "[ ! -x '/flow' ] || '/flow' --flow-agent-hook done"
        );
        config.set("claude", false).unwrap();
        let restored: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert_eq!(restored, original);
    }

    #[test]
    fn cài_lại_từ_app_ở_chỗ_khác_thì_thay_hook_cũ_kể_cả_dạng_lệnh_cũ() {
        for agent in ["claude", "codex"] {
            let home = tempdir().unwrap();
            let at = |program: &str| HookConfiguration::new(home.path().into(), program.into());
            let old = at("/old place/it's/desk");
            let path = path_of(&old, agent);
            let read =
                || serde_json::from_slice::<serde_json::Value>(&fs::read(&path).unwrap()).unwrap();
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            let own =
                serde_json::json!({"matcher":"","hooks":[{"type":"command","command":"mine"}]});
            let original = serde_json::json!({"hooks":{"Stop":[own]}});
            let mut before = original.clone();
            before["hooks"]["Stop"].as_array_mut().unwrap().push(serde_json::json!({"matcher":"","hooks":[{"type":"command","command":"'/older/desk' --flow-agent-hook done"}]}));
            fs::write(&path, before.to_string()).unwrap();

            assert_eq!(old.set(agent, true).unwrap().status, "installed");
            assert_eq!(read()["hooks"]["Stop"].as_array().unwrap().len(), 2);
            let new = at("/new/desk");
            assert_eq!(new.status(agent).status, "missing");
            assert_eq!(new.set(agent, true).unwrap().status, "installed");
            assert_eq!(read()["hooks"]["Stop"][0], own);
            for (name, count) in [("Stop", 2), ("PreToolUse", 1), ("UserPromptSubmit", 1)] {
                assert_eq!(read()["hooks"][name].as_array().unwrap().len(), count);
            }
            assert!(!read().to_string().contains("/old"));
            assert_eq!(old.set(agent, false).unwrap().status, "missing");
            assert_eq!(read(), original);
        }
    }

    #[cfg(unix)]
    #[test]
    fn app_bị_xoá_thì_hook_thoát_êm_còn_app_thì_nhận_đúng_tham_số() {
        use std::os::unix::fs::PermissionsExt;
        let home = tempdir().unwrap();
        let program = home.path().join("it's my app");
        let config = HookConfiguration::new(home.path().into(), program.clone());
        config.set("claude", true).unwrap();
        let value: serde_json::Value =
            serde_json::from_slice(&fs::read(path_of(&config, "claude")).unwrap()).unwrap();
        let command = value["hooks"]["Stop"][0]["hooks"][0]["command"]
            .as_str()
            .unwrap();
        let run = || {
            let output = std::process::Command::new("/bin/sh")
                .args(["-c", command])
                .output()
                .unwrap();
            assert!(output.stderr.is_empty());
            (
                output.status.code(),
                String::from_utf8(output.stdout).unwrap(),
            )
        };
        assert_eq!(run(), (Some(0), String::new()));
        fs::write(&program, "#!/bin/sh\necho \"$@\"\nexit 3\n").unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(run(), (Some(3), "--flow-agent-hook done\n".to_owned()));
    }

    #[test]
    fn lượt_dừng_vì_lỗi_api_thì_claude_báo_chờ_kèm_nguyên_nhân_codex_không_có_sự_kiện_này() {
        let home = tempdir().unwrap();
        let config = HookConfiguration::new(home.path().into(), "/flow".into());
        let hooks = |agent: &str| {
            config.set(agent, true).unwrap();
            let value: serde_json::Value =
                serde_json::from_slice(&fs::read(path_of(&config, agent)).unwrap()).unwrap();
            value["hooks"].clone()
        };
        assert_eq!(
            hooks("claude")["StopFailure"][0]["hooks"][0]["command"],
            "[ ! -x '/flow' ] || '/flow' --flow-agent-hook waiting"
        );
        assert!(hooks("codex").get("StopFailure").is_none());
        assert_eq!(config.set("claude", false).unwrap().status, "missing");
        let left = fs::read_to_string(path_of(&config, "claude")).unwrap();
        assert!(!left.contains("StopFailure"));

        let asks = serde_json::json!({"hook_event_name":"Notification"});
        assert_eq!(super::event_of(&asks, "waiting"), "waiting");
        let failure = |extra: serde_json::Value| {
            let mut payload = serde_json::json!({"hook_event_name":"StopFailure"});
            assert_eq!(super::event_of(&payload, "waiting"), "turn_failed");
            payload
                .as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            question_from_payload(&payload).unwrap()
        };
        assert_eq!(
            failure(
                serde_json::json!({"error":"billing_error","last_assistant_message":"Plan ended"})
            ),
            "Plan ended"
        );
        assert_eq!(
            failure(serde_json::json!({"error":"rate_limit"})),
            "rate_limit"
        );
        let hidden = failure(
            serde_json::json!({"last_assistant_message":"API_KEY=sk-example-secret-1234567890"}),
        );
        assert!(!hidden.contains("sk-example"));
    }

    fn path_of(config: &HookConfiguration, agent: &str) -> PathBuf {
        config.files(agent).unwrap().remove(0).path
    }

    fn claude_with(folder: &str) -> crate::agent_launch::AgentDefinition {
        let mut agent = crate::agent_launch::AgentDefinition::new(
            "claude",
            std::path::Path::new("claude"),
            "Anthropic",
        );
        agent.enabled = true;
        agent
            .environment
            .insert("CLAUDE_CONFIG_DIR".into(), folder.into());
        agent
    }

    #[test]
    fn trạng_thái_và_cài_hook_theo_đúng_thư_mục_cấu_hình_agent_dùng() {
        let home = tempdir().unwrap();
        let own = home.path().join("profile");
        let other = home.path().join("other");
        let base = HookConfiguration::new(home.path().into(), "/flow".into());
        base.set("claude", true).unwrap();
        assert_eq!(base.status("claude").paths, ["~/.claude/settings.json"]);
        let settings = fs::read(home.path().join(".claude/settings.json")).unwrap();

        let first = claude_with(own.to_str().unwrap());
        let used = base.clone().used_by(std::slice::from_ref(&first));
        assert_eq!(used.status("claude").status, "missing");
        assert_eq!(used.status("claude").paths, ["~/profile/settings.json"]);
        assert_eq!(used.set("claude", true).unwrap().status, "installed");
        assert!(own.join("settings.json").is_file());

        let second = claude_with(other.to_str().unwrap());
        let both = base.clone().used_by(&[first.clone(), second.clone()]);
        assert_eq!(both.status("claude").status, "missing");
        assert_eq!(both.set("claude", true).unwrap().status, "installed");
        assert!(other.join("settings.json").is_file());
        assert_eq!(both.set("claude", false).unwrap().status, "missing");
        assert_eq!(used.status("claude").status, "missing");
        assert_eq!(
            fs::read(home.path().join(".claude/settings.json")).unwrap(),
            settings
        );

        let mut disabled = second;
        disabled.enabled = false;
        assert_eq!(
            base.clone().used_by(&[disabled]).status("claude").status,
            "installed"
        );
    }

    #[test]
    fn hook_ngắt_chỉ_ghi_khi_claude_đủ_mới_và_nêu_lý_do_khi_không_ghi() {
        let home = tempdir().unwrap();
        let folder = home.path().join("profile");
        let path = folder.join("settings.json");
        let agent = claude_with(folder.to_str().unwrap());
        let base = HookConfiguration::new(home.path().into(), "/flow".into());
        let at = |version: Result<[u32; 3], &str>| {
            let version = version.map(AgentVersion).map_err(str::to_owned);
            base.clone()
                .checked_for(std::slice::from_ref(&agent), |_| version.clone())
        };
        let interrupts = || {
            let value: serde_json::Value =
                serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            value["hooks"]["Interrupt"].clone()
        };

        let old = at(Ok([2, 1, 334])).set("claude", true).unwrap();
        assert_eq!(old.status, "installed");
        let reason = old.limitation.unwrap();
        assert!(reason.contains("2.1.334 is older than 2.1.335"), "{reason}");
        assert!(interrupts().is_null());
        let unread = at(Err("timed out")).status("claude");
        assert_eq!(unread.status, "installed");
        assert!(unread.limitation.unwrap().contains("timed out"));

        let current = at(Ok([2, 1, 335]));
        assert_eq!(current.status("claude").status, "missing");
        let installed = current.set("claude", true).unwrap();
        assert_eq!(installed.status, "installed");
        assert_eq!(installed.limitation, None);
        assert_eq!(
            interrupts()[0]["hooks"][0]["command"],
            "[ ! -x '/flow' ] || '/flow' --flow-agent-hook interrupted"
        );
        let unchecked = base.clone().used_by(std::slice::from_ref(&agent));
        assert_eq!(unchecked.status("claude").status, "installed");
        assert_eq!(unchecked.status("claude").limitation, None);

        let mut value: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let own = serde_json::json!({"matcher":"user","hooks":[]});
        value["hooks"]["Interrupt"]
            .as_array_mut()
            .unwrap()
            .push(own.clone());
        fs::write(&path, value.to_string()).unwrap();
        at(Ok([2, 1, 300])).set("claude", true).unwrap();
        assert_eq!(interrupts(), serde_json::json!([own]));
        current.set("claude", true).unwrap();
        unchecked.set("claude", false).unwrap();
        assert_eq!(interrupts(), serde_json::json!([own]));
    }

    #[test]
    fn hai_agent_chung_tệp_thì_bản_cũ_quyết_định_có_ghi_hook_ngắt() {
        let home = tempdir().unwrap();
        let first = claude_with("/shared");
        let mut second = first.clone();
        second.name = "claude-old".into();
        for agents in [
            [first.clone(), second.clone()],
            [second.clone(), first.clone()],
        ] {
            let config = HookConfiguration::new(home.path().into(), "/flow".into()).checked_for(
                &agents,
                |agent| {
                    let is_old = agent.name == "claude-old";
                    Ok(AgentVersion([2, 1, if is_old { 1 } else { 400 }]))
                },
            );
            let status = config.status("claude");
            assert_eq!(status.paths, ["/shared/settings.json"]);
            assert!(status.limitation.unwrap().contains("claude-old 2.1.1"));
        }
    }

    #[test]
    fn thư_mục_cấu_hình_lấy_từ_môi_trường_desk_khi_agent_không_đặt_riêng() {
        let home = tempdir().unwrap();
        let mut base = HookConfiguration::new(home.path().into(), "/flow".into());
        base.inherited.insert(
            "CLAUDE_CONFIG_DIR".into(),
            home.path().join("shell").into_os_string(),
        );
        assert_eq!(base.status("claude").paths, ["~/shell/settings.json"]);
        assert_eq!(base.status("codex").paths, ["~/.codex/hooks.json"]);
        let chosen = base.clone().used_by(&[claude_with("/set/by/agent")]);
        assert_eq!(
            chosen.status("claude").paths,
            ["/set/by/agent/settings.json"]
        );
        let relative = base.used_by(&[claude_with("profile")]);
        let status = relative.status("claude");
        assert_eq!(status.status, "error");
        assert!(status.error.unwrap().contains("not a full path"));
        assert!(relative.set("claude", true).is_err());
    }

    #[test]
    fn cài_codex_dùng_hooks_json_và_ghi_lệnh_đã_quote() {
        let directory = tempdir().unwrap();
        let home = directory.path().join("home");
        let config = HookConfiguration::new(home.clone(), PathBuf::from("/flow app/flow-desk"));
        let status = config.set("codex", true).unwrap();
        assert_eq!(status.status, "installed");
        let path = home.join(".codex/hooks.json");
        let value: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert!(
            value["hooks"]["PermissionRequest"]
                .to_string()
                .contains("'/flow app/flow-desk'")
        );
        assert!(
            value["hooks"]["Stop"]
                .to_string()
                .contains("--flow-agent-hook done")
        );
    }
}
