use std::collections::BTreeMap;
use std::path::PathBuf;

use flow_local::error::{Error, ErrorCode, Result};
use flow_local::runtime::LoopbackEndpoint;
use serde_json::{Value, json};

use super::adapter::{
    Adapter, DeskSandbox, FittedArguments, InlineConfig, LaunchOptions, McpDelivery, ModelProbe,
    Network, Override, StateFolder,
};
use super::{CliOption, Permission};
use crate::command_words::readable;

const PROVIDER: &str = "flowlocal";
const STANDALONE: &str = "--standalone";
const SERVER: &str = "--server";
const UNRESTRICTED_OPTIONS: [&str; 3] = ["--auto", "--yolo", "--dangerously-skip-permissions"];

pub(super) const ADAPTER: Adapter = Adapter {
    program: "opencode",
    default_provider: Some("local"),
    options: Some(LaunchOptions {
        models: &[],
        efforts: &[],
        ask: &[],
        auto: &[],
        full_access: &["--auto"],
        model: |_| Vec::new(),
        effort: |_| Vec::new(),
        classify,
        speed: None,
        is_unrestricted,
        desk_sandbox: Some(DeskSandbox {
            arguments: |_| &[STANDALONE],
            fit,
        }),
        inline_config: Some(InlineConfig {
            check_permissions,
            variable: "OPENCODE_CONFIG_CONTENT",
            environment: &[
                ("OPENCODE_CONFIG_PROJECT_DISABLE", "1"),
                ("OPENCODE_DISABLE_PROJECT_CONFIG", "1"),
                ("OPENCODE_DISABLE_MODELS_FETCH", "1"),
                ("OPENCODE_DISABLE_AUTOUPDATE", "1"),
                ("OPENCODE_DISABLE_CLAUDE_CODE", "1"),
                ("OPENCODE_DISABLE_FREE_MODELS", "1"),
            ],
            ignored_project_files: &["opencode.json", "opencode.jsonc", ".opencode"],
            permission,
            settings,
        }),
    }),
    hook_file: None,
    failure_hook: None,
    interrupt_hook: None,
    probe: Some(ModelProbe::ModelServer),
    resume: Some(|id| vec!["--session".to_owned(), id.to_owned()]),
    mcp: Some(McpDelivery::InlineConfig),
    config: None,
    history: None,
    usage: None,
    network: Network::Local,
    state: &[
        StateFolder {
            variable: "XDG_DATA_HOME",
            inside: "opencode",
            folder: ".local/share/opencode",
            ..StateFolder::WRITABLE
        },
        StateFolder {
            variable: "XDG_STATE_HOME",
            inside: "opencode",
            folder: ".local/state/opencode",
            ..StateFolder::WRITABLE
        },
        StateFolder {
            variable: "XDG_CACHE_HOME",
            inside: "opencode/bin",
            folder: ".cache/opencode/bin",
            is_writable: false,
            ..StateFolder::WRITABLE
        },
        StateFolder {
            variable: "XDG_CONFIG_HOME",
            inside: "opencode",
            folder: ".config/opencode",
            is_writable: false,
            ..StateFolder::WRITABLE
        },
    ],
};

fn check_permissions(environment: &BTreeMap<String, String>) -> Result<()> {
    let variable = |name: &str| {
        environment
            .get(name)
            .map(std::ffi::OsString::from)
            .or_else(|| std::env::var_os(name))
            .filter(|value| !value.is_empty())
    };
    let conflict = |source: &str| {
        Error::new(
            ErrorCode::InvalidArgument,
            format!("cannot start OpenCode: {source} can override Desk permissions"),
        )
    };
    for name in [
        "OPENCODE_CONFIG",
        "OPENCODE_CONFIG_DIR",
        "OPENCODE_CLI_CONFIG_CONTENT",
        "OPENCODE_TEST_HOME",
    ] {
        if variable(name).is_some() {
            return Err(conflict(name));
        }
    }
    let home = super::home(environment)?;
    let config = variable("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".config"));
    if !config.is_absolute() {
        return Err(Error::new(
            ErrorCode::InvalidArgument,
            "cannot verify OpenCode permissions: XDG_CONFIG_HOME is not a full path",
        ));
    }
    for folder in [config.join("opencode"), home.join(".opencode")] {
        for name in [
            "config.json",
            "config.jsonc",
            "opencode.json",
            "opencode.jsonc",
            "agent",
            "agents",
            "mode",
            "modes",
            "plugin",
            "plugins",
        ] {
            let path = folder.join(name);
            match std::fs::symlink_metadata(&path) {
                Ok(_) => return Err(conflict(&path.display().to_string())),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => {
                    return Err(Error::new(
                        ErrorCode::InvalidArgument,
                        format!("cannot verify OpenCode permissions at {}", path.display()),
                    )
                    .caused_by(error));
                }
            }
        }
    }
    Ok(())
}

fn permission(permission: Permission) -> Value {
    match permission {
        Permission::Ask => json!({ "edit": "ask", "bash": "ask", "webfetch": "deny" }),
        Permission::Auto => json!({ "edit": "allow", "bash": "ask", "webfetch": "deny" }),
        Permission::FullAccess => json!({ "webfetch": "deny" }),
    }
}

fn settings(permission: Value, endpoint: LoopbackEndpoint, model: &str) -> Value {
    let file = model.rsplit('/').next().unwrap_or(model);
    let name = file.strip_suffix(".gguf").unwrap_or(file);
    json!({
        "autoupdate": false,
        "share": "disabled",
        "permission": permission,
        "provider": { PROVIDER: {
            "npm": "@ai-sdk/openai-compatible",
            "name": "Local",
            "options": { "baseURL": format!("http://{endpoint}/v1") },
            "models": { model: { "name": name, "tool_call": true } },
        } },
        "model": format!("{PROVIDER}/{model}"),
    })
}

fn classify(option: CliOption<'_>) -> Override<'_> {
    match option.name {
        "-m" | "--model" => Override::Model(option.value),
        _ if is_unrestricted(&option) => Override::Permission,
        _ => Override::Other,
    }
}

fn is_unrestricted(option: &CliOption<'_>) -> bool {
    UNRESTRICTED_OPTIONS.contains(&option.name)
}

fn fit(typed: &[String]) -> FittedArguments {
    let mut fitted = FittedArguments::default();
    let mut left = typed.iter();
    while let Some(argument) = left.next() {
        let name = argument
            .split_once('=')
            .map_or(argument.as_str(), |(name, _)| name);
        if argument == "--" {
            fitted.kept.push(argument.clone());
            fitted.kept.extend(left.cloned());
            break;
        }
        if argument == SERVER {
            let words: Vec<_> = std::iter::once(argument)
                .chain(left.next())
                .cloned()
                .collect();
            fitted.dropped.push(readable(&words));
        } else if [SERVER, STANDALONE, "--no-standalone"].contains(&name) {
            if argument != STANDALONE {
                fitted
                    .dropped
                    .push(readable(std::slice::from_ref(argument)));
            }
        } else {
            fitted.kept.push(argument.clone());
        }
    }
    fitted
}
