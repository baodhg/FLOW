use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use flow_local::error::{Error, ErrorCode, Result};
use nix::errno::Errno;
use nix::sys::signal::kill;
use nix::unistd::Pid;
use serde::Serialize;
use serde_json::{Map, Value, json};
use toml_edit::{Array, InlineTable};

use crate::agent_launch::{Family, Launch, McpDelivery};
use crate::mcp_connection::{McpConnection, Transport};
use crate::mcp_paste::{ServerDraft, free_name};
use crate::private_file::write_private;

const SECRET_VARIABLE: &str = "FLOW_MCP_SECRET_";
const FILE_START: &str = "session-";
const OWNER_ONLY_FOLDER: u32 = 0o700;

static NEXT_FILE: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockReason {
    NoServerFlag,
    EventStream,
}

pub fn block_reason(family: Option<Family>, connection: &McpConnection) -> Option<BlockReason> {
    match (family.and_then(Family::mcp_delivery), connection) {
        (None, _) => Some(BlockReason::NoServerFlag),
        (
            Some(McpDelivery::TomlOverrides | McpDelivery::InlineConfig),
            McpConnection::Url {
                transport: Transport::Sse,
                ..
            },
        ) => Some(BlockReason::EventStream),
        _ => None,
    }
}

#[derive(Debug)]
pub struct SessionFile(PathBuf);

impl SessionFile {
    fn create(folder: &Path, contents: &Value) -> Result<Self> {
        let failed = |error: io::Error| {
            Error::new(
                ErrorCode::Internal,
                format!("cannot write the MCP servers in {}", folder.display()),
            )
            .caused_by(error)
        };
        fs::DirBuilder::new()
            .recursive(true)
            .mode(OWNER_ONLY_FOLDER)
            .create(folder)
            .map_err(failed)?;
        let number = NEXT_FILE.fetch_add(1, Ordering::Relaxed);
        let file = Self(folder.join(format!("{FILE_START}{}-{number}.json", std::process::id())));
        write_private(&file.0, contents.to_string().as_bytes()).map_err(failed)?;
        Ok(file)
    }

    pub(crate) fn kept_at(path: PathBuf) -> Self {
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for SessionFile {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_file(&self.0)
            && error.kind() != io::ErrorKind::NotFound
        {
            eprintln!("cannot remove {}: {error}", self.0.display());
        }
    }
}

pub fn remove_stale_files(folder: &Path, kept: &[PathBuf]) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let owner = name.to_str().and_then(|name| {
            let (owner, number) = name
                .strip_prefix(FILE_START)?
                .strip_suffix(".json")?
                .split_once('-')?;
            let pid = owner.parse::<i32>().ok()?;
            let index = number.parse::<u64>().ok()?;
            (pid > 0 && index > 0 && name == format!("{FILE_START}{pid}-{index}.json"))
                .then_some(pid)
        });
        if let Some(owner) = owner
            && !kept.contains(&entry.path())
            && entry.file_type().is_ok_and(|kind| kind.is_file())
            && kill(Pid::from_raw(owner), None) == Err(Errno::ESRCH)
        {
            drop(SessionFile(entry.path()));
        }
    }
}

pub fn deliver(
    launch: &mut Launch,
    family: Family,
    servers: &[ServerDraft],
    own_names: &BTreeSet<String>,
    folder: &Path,
) -> Result<Option<SessionFile>> {
    if servers.is_empty() {
        return Ok(None);
    }
    match family.mcp_delivery() {
        None => Err(Error::new(
            ErrorCode::InvalidArgument,
            "the agent does not support MCP delivery",
        )),
        Some(McpDelivery::JsonFile { flag }) => {
            let file = SessionFile::create(folder, &json_config(servers))?;
            let flag = format!("{flag}={}", file.path().display());
            launch.arguments.insert(0, flag);
            Ok(Some(file))
        }
        Some(McpDelivery::TomlOverrides) => {
            let mut words = Vec::new();
            for (name, server) in override_names(servers, own_names) {
                let value = toml_value(server, &mut launch.environment);
                words.extend([
                    "-c".to_owned(),
                    format!("mcp_servers.{name}={}", value.to_string().trim()),
                ]);
            }
            launch.arguments.splice(0..0, words);
            Ok(None)
        }
        Some(McpDelivery::InlineConfig) => {
            let config = launch.config.as_mut().ok_or_else(|| {
                Error::new(
                    ErrorCode::Internal,
                    "the agent has no configuration to hold the MCP servers",
                )
            })?;
            config.set("mcp", inline_servers(servers))?;
            Ok(None)
        }
    }
}

fn inline_servers(servers: &[ServerDraft]) -> Value {
    servers
        .iter()
        .map(|server| {
            let entry = match &server.connection {
                McpConnection::Command { program, arguments } => {
                    let command: Vec<&String> = std::iter::once(program).chain(arguments).collect();
                    json!({
                        "type": "local",
                        "command": command,
                        "environment": server.environment,
                    })
                }
                McpConnection::Url { url, .. } => json!({
                    "type": "remote",
                    "url": url,
                    "headers": server.headers,
                }),
            };
            (server.name.clone(), entry)
        })
        .collect::<Map<_, _>>()
        .into()
}

fn json_config(servers: &[ServerDraft]) -> Value {
    let entries: Map<String, Value> = servers
        .iter()
        .map(|server| {
            let entry = match &server.connection {
                McpConnection::Command { program, arguments } => json!({
                    "type": "stdio",
                    "command": program,
                    "args": arguments,
                    "env": server.environment,
                }),
                McpConnection::Url { url, transport } => json!({
                    "type": transport,
                    "url": url,
                    "headers": server.headers,
                }),
            };
            (server.name.clone(), entry)
        })
        .collect();
    json!({ "mcpServers": entries })
}

pub(crate) fn override_names<'a>(
    servers: &'a [ServerDraft],
    own_names: &BTreeSet<String>,
) -> Vec<(String, &'a ServerDraft)> {
    let mut named: Vec<(String, &ServerDraft)> = Vec::new();
    for server in servers {
        let name = if own_names.contains(&server.name) {
            free_name(&server.name, |name| {
                own_names.contains(name)
                    || servers.iter().any(|other| other.name == name)
                    || named.iter().any(|(taken, _)| taken == name)
            })
        } else {
            server.name.clone()
        };
        named.push((name, server));
    }
    named
}

fn toml_value(server: &ServerDraft, environment: &mut BTreeMap<String, String>) -> InlineTable {
    let mut value = InlineTable::new();
    match &server.connection {
        McpConnection::Command { program, arguments } if server.environment.is_empty() => {
            value.insert("command", program.as_str().into());
            value.insert("args", Array::from_iter(arguments).into());
        }
        McpConnection::Command { program, arguments } => {
            let mut script = String::new();
            let mut forwarded = Array::new();
            for (name, secret) in &server.environment {
                let variable = keep_secret(environment, secret);
                script.push_str(&format!(
                    "export {name}=\"${variable}\"; unset {variable}; "
                ));
                forwarded.push(variable);
            }
            script.push_str("exec \"$0\" \"$@\"");
            let mut words = Array::from_iter(["-c", &script, program]);
            words.extend(arguments);
            value.insert("command", "/bin/sh".into());
            value.insert("args", words.into());
            value.insert("env_vars", forwarded.into());
        }
        McpConnection::Url { url, .. } => {
            value.insert("url", url.as_str().into());
            if !server.headers.is_empty() {
                let mut headers = InlineTable::new();
                for (name, secret) in &server.headers {
                    headers.insert(name, keep_secret(environment, secret).into());
                }
                value.insert("env_http_headers", headers.into());
            }
        }
    }
    value
}

fn keep_secret(environment: &mut BTreeMap<String, String>, secret: &str) -> String {
    let taken = |name: &str| environment.contains_key(name);
    let mut number = 1_usize;
    while taken(&format!("{SECRET_VARIABLE}{number}")) {
        number += 1;
    }
    let name = format!("{SECRET_VARIABLE}{number}");
    environment.insert(name.clone(), secret.to_owned());
    name
}
