use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use flow_local::workspace::redact;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::mcp_connection::{McpConnection, Transport};
use crate::mcp_paste::ServerDraft;
use crate::probe::{self, Exchange, ProbeError, ProbeLimits};
use crate::search_path::SearchPath;

const CURL: &str = "/usr/bin/curl";
const COMMAND_LIMITS: ProbeLimits = ProbeLimits {
    time: Duration::from_secs(30),
    bytes: 256 * 1024,
    grace: Duration::from_secs(1),
};
const URL_LIMITS: ProbeLimits = ProbeLimits {
    time: Duration::from_secs(10),
    bytes: 256 * 1024,
    grace: Duration::ZERO,
};
const PROTOCOL_VERSION: &str = "2025-06-18";
const REASON_LINES: usize = 4;
const REASON_LINE_LENGTH: usize = 200;
const SHORTEST_HIDDEN: usize = 4;
const MASK: &str = "•••";

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum McpState {
    Ready,
    NeedsSignIn,
    CommandMissing,
    Unreachable,
    Failed,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct McpCheck {
    pub state: McpState,
    pub reason: Option<String>,
    pub checked_at_ms: u64,
}

struct Finding {
    state: McpState,
    reason: Option<String>,
}

impl Finding {
    fn ready() -> Self {
        Self {
            state: McpState::Ready,
            reason: None,
        }
    }

    fn problem(state: McpState, reason: impl Into<String>) -> Self {
        Self {
            state,
            reason: Some(reason.into()),
        }
    }
}

pub fn check(server: &ServerDraft, path: &SearchPath) -> McpCheck {
    check_within(server, path, COMMAND_LIMITS)
}

pub fn check_within(server: &ServerDraft, path: &SearchPath, limits: ProbeLimits) -> McpCheck {
    let finding = match &server.connection {
        McpConnection::Command { program, arguments } => {
            check_command(program, arguments, &server.environment, path, limits)
        }
        McpConnection::Url { url, transport } => check_url(url, *transport, &server.headers),
    };
    McpCheck {
        state: finding.state,
        reason: finding.reason.map(|reason| cleaned(&reason, server)),
        checked_at_ms: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| {
                u64::try_from(time.as_millis()).unwrap_or(u64::MAX)
            }),
    }
}

fn cleaned(reason: &str, server: &ServerDraft) -> String {
    let mut hidden = server.connection.hidden_values();
    hidden.extend(server.environment.values().cloned());
    hidden.extend(server.headers.values().cloned());
    hidden.retain(|value| value.len() >= SHORTEST_HIDDEN);
    hidden.sort_by_key(|value| std::cmp::Reverse(value.len()));
    let mut text = reason.to_owned();
    for value in hidden {
        text = text.replace(&value, MASK);
    }
    let (lines, _) = redact(&text, true);
    lines.join("\n")
}

fn initialize() -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": PROTOCOL_VERSION,
            "capabilities": {},
            "clientInfo": { "name": "flow", "version": env!("CARGO_PKG_VERSION") },
        },
    })
}

fn answer_to_initialize(value: &Value) -> Option<Finding> {
    if value.get("id").and_then(Value::as_u64) != Some(1) {
        return None;
    }
    if let Some(error) = value.get("error") {
        let message = error.get("message").and_then(Value::as_str);
        return Some(Finding::problem(
            McpState::Failed,
            format!(
                "the server refused initialize: {}",
                message.unwrap_or("no message")
            ),
        ));
    }
    value
        .pointer("/result/protocolVersion")
        .map(|_| Finding::ready())
}

fn check_command(
    program: &str,
    arguments: &[String],
    environment: &BTreeMap<String, String>,
    path: &SearchPath,
    limits: ProbeLimits,
) -> Finding {
    let Some(located) = path.locate(Path::new(program)) else {
        return Finding::problem(
            McpState::CommandMissing,
            if program.contains('/') {
                format!("{program}: no such program; use a full path or a name in PATH")
            } else {
                format!("{program}: not found in PATH")
            },
        );
    };
    let mut command = Command::new(located);
    command.args(arguments).current_dir(std::env::temp_dir());
    if let Some(login) = path.login() {
        command.env("PATH", login);
    }
    command.envs(environment);
    let probed = probe::run(&mut command, limits, |exchange| {
        exchange.send(&format!("{}\n", initialize()))?;
        loop {
            let line = exchange.next_line()?;
            if let Ok(value) = serde_json::from_slice::<Value>(&line)
                && let Some(finding) = answer_to_initialize(&value)
            {
                return Ok(finding);
            }
        }
    });
    match probed.result {
        Ok(finding) => finding,
        Err(error) => {
            let said = last_lines(&probed.diagnostics);
            let ended = match (&error, probed.status) {
                (ProbeError::Closed | ProbeError::Write(_), Some(status)) => {
                    format!("stopped before answering initialize ({status})")
                }
                _ => error.to_string(),
            };
            Finding::problem(McpState::Failed, [ended, said].join("\n").trim_end())
        }
    }
}

fn last_lines(text: &str) -> String {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    lines[lines.len().saturating_sub(REASON_LINES)..]
        .iter()
        .map(|line| {
            line.chars()
                .filter(|character| !character.is_control())
                .take(REASON_LINE_LENGTH)
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn curl_arguments() -> Vec<String> {
    let seconds = URL_LIMITS.time.as_secs().to_string();
    [
        "--disable",
        "--config",
        "-",
        "--silent",
        "--show-error",
        "--include",
        "--no-buffer",
        "--globoff",
        "--proto",
        "=https,http",
        "--noproxy",
        "*",
        "--max-redirs",
        "0",
        "--max-time",
        &seconds,
    ]
    .map(str::to_owned)
    .to_vec()
}

fn curl_config(url: &str, transport: Transport, headers: &BTreeMap<String, String>) -> String {
    let mut lines = vec![format!("url = {}", curl_text(url))];
    let mut header = |text: &str| lines.push(format!("header = {}", curl_text(text)));
    match transport {
        Transport::Sse => header("Accept: text/event-stream"),
        Transport::Http => {
            header("Accept: application/json, text/event-stream");
            header("Content-Type: application/json");
        }
    }
    for (name, value) in headers {
        header(&format!("{name}: {value}"));
    }
    if transport == Transport::Http {
        lines.push(format!(
            "data-raw = {}",
            curl_text(&initialize().to_string())
        ));
    }
    lines.push(String::new());
    lines.join("\n")
}

fn curl_text(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

fn check_url(url: &str, transport: Transport, headers: &BTreeMap<String, String>) -> Finding {
    let mut command = Command::new(CURL);
    command
        .args(curl_arguments())
        .current_dir(std::env::temp_dir());
    let probed = probe::run(&mut command, URL_LIMITS, |exchange| {
        exchange.send(&curl_config(url, transport, headers))?;
        exchange.finish_input();
        let (status, content_type) = read_head(exchange)?;
        match status {
            401 => Ok(Finding::problem(McpState::NeedsSignIn, "HTTP 401")),
            300..=399 => Ok(Finding::problem(
                McpState::Unreachable,
                format!("HTTP {status}: the server redirects elsewhere; FLOW does not follow"),
            )),
            200..=299 if transport == Transport::Sse => {
                if content_type.starts_with("text/event-stream") {
                    Ok(Finding::ready())
                } else {
                    Ok(not_mcp(status))
                }
            }
            200..=299 => read_answer(exchange, status),
            _ => Ok(Finding::problem(
                McpState::Unreachable,
                format!("HTTP {status}"),
            )),
        }
    });
    probed.result.unwrap_or_else(|error| {
        let said = last_lines(&probed.diagnostics);
        Finding::problem(
            McpState::Unreachable,
            if said.is_empty() {
                error.to_string()
            } else {
                said
            },
        )
    })
}

fn not_mcp(status: u16) -> Finding {
    Finding::problem(
        McpState::Unreachable,
        format!("HTTP {status}, but the answer is not from an MCP server"),
    )
}

fn read_head(exchange: &mut Exchange) -> Result<(u16, String), ProbeError> {
    loop {
        let line = exchange.next_line()?;
        let line = String::from_utf8_lossy(&line);
        let status = line
            .strip_prefix("HTTP/")
            .and_then(|rest| rest.split_whitespace().nth(1))
            .and_then(|status| status.parse::<u16>().ok())
            .ok_or(ProbeError::Closed)?;
        let mut content_type = String::new();
        loop {
            let line = exchange.next_line()?;
            let line = String::from_utf8_lossy(&line).trim().to_ascii_lowercase();
            if line.is_empty() {
                break;
            }
            if let Some(value) = line.strip_prefix("content-type:") {
                content_type = value.trim().to_owned();
            }
        }
        if !(100..=199).contains(&status) {
            return Ok((status, content_type));
        }
    }
}

fn read_answer(exchange: &mut Exchange, status: u16) -> Result<Finding, ProbeError> {
    let mut body = Vec::new();
    loop {
        let (line, is_last) = match exchange.next_line() {
            Ok(line) => (line, false),
            Err(ProbeError::Closed) => (exchange.unfinished_line(), true),
            Err(error) => return Err(error),
        };
        let event = line.strip_prefix(b"data:").unwrap_or(&line);
        body.extend_from_slice(&line);
        let answer = [event, body.as_slice()]
            .into_iter()
            .filter_map(|text| serde_json::from_slice::<Value>(text).ok())
            .find_map(|value| answer_to_initialize(&value));
        if let Some(finding) = answer {
            return Ok(finding);
        }
        if is_last {
            return Ok(not_mcp(status));
        }
    }
}
