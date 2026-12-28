use std::process::Command;
use std::time::Duration;

use flow_local::agent_usage::subscription_plan;
use serde_json::Value;

#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct AccountStatus {
    pub state: &'static str,
    pub plan: Option<&'static str>,
}

impl AccountStatus {
    pub(crate) fn unknown(reason: &'static str) -> Self {
        Self {
            state: reason,
            plan: None,
        }
    }

    fn known(signed_in: bool, plan: &Value) -> Self {
        if signed_in {
            Self {
                state: "signed_in",
                plan: subscription_plan(plan),
            }
        } else {
            Self {
                state: "signed_out",
                plan: None,
            }
        }
    }
}

fn claude_account(command: &Command) -> AccountStatus {
    let mut auth = Command::new(command.get_program());
    for (key, value) in command.get_envs() {
        if let Some(value) = value {
            auth.env(key, value);
        }
    }
    auth.args(["auth", "status", "--json"])
        .current_dir(std::env::temp_dir());
    let response = probe::run(
        &mut auth,
        ProbeLimits {
            time: Duration::from_secs(3),
            bytes: 16 * 1024,
            grace: Duration::from_millis(100),
        },
        |exchange| exchange.read_to_end(|| false),
    );
    let bytes = match response.result {
        Ok(bytes) => bytes,
        Err(ProbeError::Timeout(_)) => return AccountStatus::unknown("timeout"),
        Err(_) => return AccountStatus::unknown("unavailable"),
    };
    let Ok(data) = serde_json::from_slice::<Value>(&bytes) else {
        return AccountStatus::unknown("invalid_response");
    };
    match data["loggedIn"].as_bool() {
        Some(false) => AccountStatus::known(false, &Value::Null),
        Some(true) if response.status.is_some_and(|status| status.success()) => {
            AccountStatus::known(true, &data["subscriptionType"])
        }
        Some(true) => AccountStatus::unknown("unavailable"),
        None => AccountStatus::unknown("invalid_response"),
    }
}

fn codex_account(exchange: &mut Exchange) -> Result<AccountStatus, ProbeError> {
    exchange.send(concat!(
        r#"{"id":3,"method":"account/read","params":{"refreshToken":false}}"#,
        "\n"
    ))?;
    loop {
        let line = exchange.next_line()?;
        let Ok(reply) = serde_json::from_slice::<Value>(&line) else {
            continue;
        };
        if reply["id"] != 3 {
            continue;
        }
        if reply.get("error").is_some_and(|e| !e.is_null()) {
            return Ok(AccountStatus::unknown("unavailable"));
        }
        return Ok(match reply.pointer("/result/account") {
            Some(Value::Null) => AccountStatus::known(false, &Value::Null),
            Some(account)
                if matches!(
                    account["type"].as_str(),
                    Some("chatgpt" | "chatgptAuthTokens")
                ) =>
            {
                AccountStatus::known(true, &account["planType"])
            }
            Some(account) if account["type"] == "apiKey" => {
                AccountStatus::known(true, &Value::Null)
            }
            _ => AccountStatus::unknown("invalid_response"),
        });
    }
}

use crate::probe::{self, Exchange, ProbeError, ProbeLimits};

pub(crate) type ProgramProbe =
    fn(&mut Command, Option<&mut AccountStatus>) -> Result<Vec<ModelOption>, String>;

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
    probe_claude(&mut Command::new(command), None).map(ids)
}

pub(crate) fn probe_claude(
    command: &mut Command,
    account: Option<&mut AccountStatus>,
) -> Result<Vec<ModelOption>, String> {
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
    if let Some(status) = account {
        *status = claude_account(command);
    }
    Ok(models)
}

pub fn parse_agy_models(output: &str) -> Vec<String> {
    ids(agy_options(output))
}

fn agy_options(output: &str) -> Vec<ModelOption> {
    output
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .filter(|(id, _)| valid_model_id(id))
        .map(|(id, name)| ModelOption {
            display_name: display_name(&serde_json::json!({ "displayName": name })),
            ..ModelOption::named(id.to_owned())
        })
        .collect()
}

pub fn run_agy(command: &std::path::Path) -> Result<Vec<String>, String> {
    probe_agy(&mut Command::new(command), None).map(ids)
}

pub(crate) fn probe_agy(
    command: &mut Command,
    _: Option<&mut AccountStatus>,
) -> Result<Vec<ModelOption>, String> {
    let args = ["--no-server", "models"].map(str::to_owned);
    let output = run_probe(command, &args, |exchange| {
        let bytes = exchange.read_to_end(|| false)?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    })
    .map_err(|error| format!("agy models failed: {error}"))?;
    let models = agy_options(&output);
    if models.is_empty() {
        return Err("agy models listed nothing usable; run it in a terminal to see why".to_owned());
    }
    Ok(models)
}

pub fn run_codex(command: &std::path::Path) -> Result<Vec<String>, String> {
    probe_codex(&mut Command::new(command), None).map(ids)
}

pub(crate) fn probe_codex(
    command: &mut Command,
    account: Option<&mut AccountStatus>,
) -> Result<Vec<ModelOption>, String> {
    let args = codex_arguments().map(str::to_owned);
    let output = run_probe(command, &args, |exchange| {
        exchange.send(CODEX_INITIALIZE)?;
        collect_until(exchange, |value| {
            value.get("id").and_then(Value::as_u64) == Some(1)
                && (value.get("result").is_some() || value.get("error").is_some())
        })?;
        exchange.send(CODEX_INITIALIZED)?;
        exchange.send(CODEX_MODEL_LIST)?;
        let listing = collect_until(exchange, |value| {
            value.get("id").and_then(Value::as_u64) == Some(2)
                && (value.get("result").is_some() || value.get("error").is_some())
        })?;
        if let Some(status) = account {
            *status = codex_account(exchange).unwrap_or_else(|e| match e {
                ProbeError::Timeout(_) => AccountStatus::unknown("timeout"),
                _ => AccountStatus::unknown("unavailable"),
            });
        }
        Ok(listing)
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
    command: &mut Command,
    args: &[String],
    exchange: impl FnOnce(&mut Exchange) -> Result<String, ProbeError>,
) -> Result<String, ProbeError> {
    let limits = ProbeLimits {
        time: PROBE_LIMIT,
        bytes: OUTPUT_LIMIT,
        grace: Duration::ZERO,
    };
    probe::run(
        command.args(args).current_dir(std::env::temp_dir()),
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
