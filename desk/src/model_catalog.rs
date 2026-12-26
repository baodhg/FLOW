use std::process::Command;
use std::time::Duration;

use serde_json::Value;

use crate::probe::{self, Exchange, ProbeError, ProbeLimits};

pub const PROBE_LIMIT: Duration = Duration::from_secs(8);
const OUTPUT_LIMIT: usize = 64 * 1024;
const CLAUDE_REQUEST: &str = "{\"type\":\"control_request\",\"request_id\":\"flow-model-discovery\",\"request\":{\"subtype\":\"list_models\"}}\n";
const CODEX_INITIALIZE: &str = concat!(
    "{\"id\":1,\"method\":\"initialize\",\"params\":{\"clientInfo\":{\"name\":\"flow\",\"title\":\"FLOW\",\"version\":\"",
    env!("CARGO_PKG_VERSION"),
    "\"},\"capabilities\":{}}}\n"
);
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

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct ModelOption {
    pub id: String,
    pub display_name: Option<String>,
    pub resolved_id: Option<String>,
    pub efforts: Option<Vec<String>>,
    pub default_effort: Option<String>,
    pub service_tiers: Option<Vec<String>>,
    pub default_service_tier: Option<String>,
    pub fast_mode: Option<bool>,
    pub auto_mode: Option<bool>,
}

impl ModelOption {
    pub(crate) fn named(id: String) -> Self {
        Self {
            id,
            ..Self::default()
        }
    }
}

fn identifier(value: &Value) -> Option<String> {
    value
        .as_str()
        .filter(|id| valid_model_id(id))
        .map(str::to_owned)
}

fn labels(value: &Value, field: Option<&str>) -> Option<Vec<String>> {
    value
        .as_array()?
        .iter()
        .map(|entry| {
            identifier(match field {
                Some(key) => entry.get(key)?,
                None => entry,
            })
        })
        .collect()
}

fn display_name(model: &Value) -> Option<String> {
    model["displayName"]
        .as_str()
        .filter(|s| s.len() <= 256 && !s.contains(char::is_control))
        .map(str::to_owned)
}

fn ids(models: Vec<ModelOption>) -> Vec<String> {
    models.into_iter().map(|model| model.id).collect()
}

pub fn parse_claude_models(output: &str) -> Vec<String> {
    ids(claude_options(output))
}

pub fn claude_options(output: &str) -> Vec<ModelOption> {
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
            Some(ModelOption {
                id: identifier(&model["value"])?,
                resolved_id: identifier(&model["resolvedModel"]),
                display_name: display_name(&model),
                efforts: if model["supportsEffort"] == false {
                    Some(vec![])
                } else {
                    labels(&model["supportedEffortLevels"], None)
                },
                default_effort: identifier(&model["defaultEffort"]),
                fast_mode: model["supportsFastMode"].as_bool(),
                auto_mode: model["supportsAutoMode"].as_bool(),
                ..ModelOption::default()
            })
        })
        .collect()
}

pub fn parse_codex_models(output: &str) -> Vec<String> {
    ids(codex_options(output))
}

pub fn codex_options(output: &str) -> Vec<ModelOption> {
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
        .filter_map(|model| {
            Some(ModelOption {
                id: identifier(&model["id"])?,
                display_name: display_name(&model),
                efforts: labels(&model["supportedReasoningEfforts"], Some("reasoningEffort")),
                default_effort: identifier(&model["defaultReasoningEffort"]),
                service_tiers: labels(&model["serviceTiers"], Some("id")),
                default_service_tier: identifier(&model["defaultServiceTier"]),
                ..ModelOption::default()
            })
        })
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

pub(crate) fn valid_model_id(value: &str) -> bool {
    value.starts_with(|first: char| first.is_ascii_alphanumeric())
        && value.len() <= 128
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_.:/[]".contains(&byte))
}

pub fn run_claude(command: &std::path::Path) -> Result<Vec<String>, String> {
    probe_claude(command).map(ids)
}

pub(crate) fn probe_claude(command: &std::path::Path) -> Result<Vec<ModelOption>, String> {
    let args = claude_arguments().map(str::to_owned);
    let output = run_probe(command, &args, |exchange| {
        exchange.send(CLAUDE_REQUEST)?;
        collect_until(exchange, |value| {
            value.get("type").and_then(Value::as_str) == Some("control_response")
        })
    })
    .map_err(|error| format!("Claude model listing failed: {error}"))?;
    let models = claude_options(&output);
    if models.is_empty() {
        return Err(claude_error(&output)
            .map(|error| format!("Claude model listing failed: {error}"))
            .unwrap_or_else(|| "Claude returned no usable models".to_owned()));
    }
    Ok(models)
}

pub fn run_codex(command: &std::path::Path) -> Result<Vec<String>, String> {
    probe_codex(command).map(ids)
}

pub(crate) fn probe_codex(command: &std::path::Path) -> Result<Vec<ModelOption>, String> {
    let args = codex_arguments().map(str::to_owned);
    let output = run_probe(command, &args, |exchange| {
        exchange.send(CODEX_INITIALIZE)?;
        collect_until(exchange, |value| {
            value.get("id").and_then(Value::as_u64) == Some(1)
                && (value.get("result").is_some() || value.get("error").is_some())
        })?;
        exchange.send(CODEX_INITIALIZED)?;
        exchange.send(CODEX_MODEL_LIST)?;
        collect_until(exchange, |value| {
            value.get("id").and_then(Value::as_u64) == Some(2)
                && (value.get("result").is_some() || value.get("error").is_some())
        })
    })
    .map_err(|error| format!("Codex model listing failed: {error}"))?;
    if output
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .any(|value| value["id"] == 2 && !value["result"]["nextCursor"].is_null())
    {
        return Err("Codex returned an incomplete model list (more pages available)".to_owned());
    }
    let models = codex_options(&output);
    if models.is_empty() {
        return Err(codex_error(&output)
            .map(|error| format!("Codex model listing failed: {error}"))
            .unwrap_or_else(|| "Codex returned no usable models".to_owned()));
    }
    Ok(models)
}

fn run_probe(
    command: &std::path::Path,
    args: &[String],
    exchange: impl FnOnce(&mut Exchange) -> Result<String, ProbeError>,
) -> Result<String, ProbeError> {
    let limits = ProbeLimits {
        time: PROBE_LIMIT,
        bytes: OUTPUT_LIMIT,
        grace: Duration::ZERO,
    };
    probe::run(
        Command::new(command)
            .args(args)
            .current_dir(std::env::temp_dir()),
        limits,
        exchange,
    )
    .result
}

fn collect_until(
    exchange: &mut Exchange,
    matches: impl Fn(&Value) -> bool,
) -> Result<String, ProbeError> {
    let mut output_text = String::new();
    loop {
        let line = exchange.next_line()?;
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
