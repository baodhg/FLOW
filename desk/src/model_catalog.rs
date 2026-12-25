use std::time::{Duration, Instant};

use nix::sys::signal::{Signal, killpg};
use nix::unistd::Pid;
use serde_json::Value;
use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;

pub const PROBE_LIMIT: Duration = Duration::from_secs(8);
const OUTPUT_LIMIT: usize = 64 * 1024;
const CLAUDE_REQUEST: &str = "{\"type\":\"control_request\",\"request_id\":\"flow-model-discovery\",\"request\":{\"subtype\":\"list_models\"}}\n";
const CODEX_INITIALIZE: &str = "{\"id\":1,\"method\":\"initialize\",\"params\":{\"clientInfo\":{\"name\":\"flow\",\"title\":\"FLOW\",\"version\":\"0.1.0\"},\"capabilities\":{}}}\n";
const CODEX_INITIALIZED: &str = "{\"method\":\"initialized\",\"params\":{}}\n";
const CODEX_MODEL_LIST: &str = "{\"id\":2,\"method\":\"model/list\",\"params\":{}}\n";

pub fn claude_arguments() -> [&'static str; 9] {
    [
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
        "--strict-mcp-config",
        "--settings",
        "{\"disableAllHooks\":true}",
    ]
}

pub fn codex_arguments() -> [&'static str; 5] {
    [
        "-c",
        "approval_policy=on-request",
        "-c",
        "features.plugins=false",
        "app-server",
    ]
}

pub fn parse_claude_models(output: &str) -> Vec<String> {
    output
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|value| {
            value.get("type").and_then(Value::as_str) == Some("control_response")
                && value.pointer("/response/subtype").and_then(Value::as_str) == Some("success")
        })
        .filter_map(|value| {
            value
                .pointer("/response/response/models")
                .and_then(Value::as_array)
                .cloned()
        })
        .flat_map(|models| models.into_iter())
        .filter_map(|model| {
            model
                .get("value")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .filter(|model| valid_model_id(model))
        .collect()
}

pub fn parse_codex_models(output: &str) -> Vec<String> {
    output
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(|value| {
            value.get("id").and_then(Value::as_u64) == Some(2) && value.get("result").is_some()
        })
        .and_then(|value| {
            value
                .pointer("/result/data")
                .and_then(Value::as_array)
                .cloned()
        })
        .unwrap_or_default()
        .into_iter()
        .filter_map(|model| model.get("id").and_then(Value::as_str).map(str::to_owned))
        .filter(|model| valid_model_id(model))
        .collect()
}

fn claude_error(output: &str) -> Option<String> {
    output
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(|value| value.get("type").and_then(Value::as_str) == Some("control_response"))
        .map(|value| {
            value
                .pointer("/response/error/message")
                .and_then(Value::as_str)
                .or_else(|| value.pointer("/response/subtype").and_then(Value::as_str))
                .unwrap_or("Claude rejected the model listing request")
                .to_owned()
        })
}

fn codex_error(output: &str) -> Option<String> {
    output
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(|value| {
            value.get("id").and_then(Value::as_u64) == Some(2) && value.get("error").is_some()
        })
        .map(|value| {
            value
                .pointer("/error/message")
                .and_then(Value::as_str)
                .unwrap_or("Codex rejected the model listing request")
                .to_owned()
        })
}

fn valid_model_id(value: &str) -> bool {
    value.starts_with(|first: char| first.is_ascii_alphanumeric())
        && value.len() <= 128
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_.:/[]".contains(&byte))
}

pub fn run_claude(command: &std::path::Path) -> Result<Vec<String>, String> {
    let args = claude_arguments().map(str::to_owned);
    let output = run_probe(command, &args, |stdin, output, deadline| {
        stdin
            .write_all(CLAUDE_REQUEST.as_bytes())
            .and_then(|()| stdin.flush())
            .map_err(|error| format!("cannot request Claude model listing: {error}"))?;
        collect_until(output, deadline, |value| {
            value.get("type").and_then(Value::as_str) == Some("control_response")
        })
    })
    .map_err(|error| format!("Claude model listing failed: {error}"))?;
    let models = parse_claude_models(&output);
    if models.is_empty() {
        return Err(claude_error(&output)
            .map(|error| format!("Claude model listing failed: {error}"))
            .unwrap_or_else(|| "Claude returned no usable models".to_owned()));
    }
    Ok(models)
}

pub fn run_codex(command: &std::path::Path) -> Result<Vec<String>, String> {
    let args = codex_arguments().map(str::to_owned);
    let output = run_probe(command, &args, |stdin, output, deadline| {
        stdin
            .write_all(CODEX_INITIALIZE.as_bytes())
            .and_then(|()| stdin.flush())
            .map_err(|error| format!("cannot initialize Codex model listing: {error}"))?;
        collect_until(output, deadline, |value| {
            value.get("id").and_then(Value::as_u64) == Some(1)
                && (value.get("result").is_some() || value.get("error").is_some())
        })?;
        stdin
            .write_all(CODEX_INITIALIZED.as_bytes())
            .and_then(|()| stdin.write_all(CODEX_MODEL_LIST.as_bytes()))
            .and_then(|()| stdin.flush())
            .map_err(|error| format!("cannot request Codex model listing: {error}"))?;
        collect_until(output, deadline, |value| {
            value.get("id").and_then(Value::as_u64) == Some(2)
                && (value.get("result").is_some() || value.get("error").is_some())
        })
    })
    .map_err(|error| format!("Codex model listing failed: {error}"))?;
    let models = parse_codex_models(&output);
    if models.is_empty() {
        return Err(codex_error(&output)
            .map(|error| format!("Codex model listing failed: {error}"))
            .unwrap_or_else(|| "Codex returned no usable models".to_owned()));
    }
    Ok(models)
}

fn run_probe<T>(
    command: &std::path::Path,
    args: &[String],
    request: impl FnOnce(&mut std::process::ChildStdin, &mut ProbeOutput, Instant) -> Result<T, String>,
) -> Result<T, String> {
    let mut child = Command::new(command)
        .args(args)
        .current_dir(std::env::temp_dir())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()
        .map_err(|error| format!("cannot start model listing: {error}"))?;
    let Some(stdout) = child.stdout.take() else {
        stop_process_group(&mut child);
        return Err("cannot read model listing stdout".to_owned());
    };
    let Some(stderr) = child.stderr.take() else {
        stop_process_group(&mut child);
        return Err("cannot read model listing stderr".to_owned());
    };
    let Some(mut stdin) = child.stdin.take() else {
        stop_process_group(&mut child);
        return Err("cannot write model listing request".to_owned());
    };
    let (sender, receiver) = mpsc::channel();
    let stdout_reader = thread::spawn(move || {
        let mut reader = stdout;
        loop {
            let mut buffer = [0; 4096];
            match reader.read(&mut buffer) {
                Ok(0) => break,
                Ok(length) => {
                    if sender.send(buffer[..length].to_vec()).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });
    let stderr_reader = thread::spawn(move || {
        let mut stderr = stderr;
        let mut buffer = [0; 4096];
        while stderr.read(&mut buffer).unwrap_or(0) > 0 {}
    });
    let deadline = Instant::now() + PROBE_LIMIT;
    let mut output = ProbeOutput {
        receiver,
        pending: Vec::new(),
        bytes_read: 0,
    };
    let result = request(&mut stdin, &mut output, deadline);
    drop(stdin);
    stop_process_group(&mut child);
    let _ = stdout_reader.join();
    let _ = stderr_reader.join();
    result
}

struct ProbeOutput {
    receiver: Receiver<Vec<u8>>,
    pending: Vec<u8>,
    bytes_read: usize,
}

fn collect_until(
    output: &mut ProbeOutput,
    deadline: Instant,
    matches: impl Fn(&Value) -> bool,
) -> Result<String, String> {
    let mut output_text = String::new();
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(format!(
                "model listing timed out after {} seconds",
                PROBE_LIMIT.as_secs()
            ));
        }
        let chunk = output
            .receiver
            .recv_timeout(remaining)
            .map_err(|error| match error {
                mpsc::RecvTimeoutError::Timeout => {
                    format!(
                        "model listing timed out after {} seconds",
                        PROBE_LIMIT.as_secs()
                    )
                }
                mpsc::RecvTimeoutError::Disconnected => {
                    "model listing process closed stdout before a complete response".to_owned()
                }
            })?;
        output.bytes_read += chunk.len();
        if output.bytes_read > OUTPUT_LIMIT {
            return Err("model listing output exceeded 64 KiB".to_owned());
        }
        output.pending.extend(chunk);
        while let Some(end) = output.pending.iter().position(|byte| *byte == b'\n') {
            let line: Vec<u8> = output.pending.drain(..=end).collect();
            let Ok(text) = std::str::from_utf8(&line) else {
                continue;
            };
            if let Ok(value) = serde_json::from_str::<Value>(text) {
                output_text.push_str(text);
                if matches(&value) {
                    return Ok(output_text);
                }
            }
        }
    }
}

fn stop_process_group(child: &mut Child) {
    if let Ok(pid) = i32::try_from(child.id()) {
        let _ = killpg(Pid::from_raw(pid), Signal::SIGKILL);
    }
    let _ = child.wait();
}
