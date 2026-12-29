use super::adapter::{
    Adapter, DeskSandbox, FittedArguments, LaunchOptions, McpConfig, McpDelivery, ModelProbe,
    Network, Override, SpeedOptions, StateFolder,
};
use super::{CliOption, Permission};
use crate::command_words::readable;
use crate::model_catalog;

const ASK_USER: &[&str] = &[
    "-c",
    "approval_policy=on-request",
    "-c",
    "approvals_reviewer=user",
];
const SANDBOX_OPTIONS: [&str; 2] = ["-s", "--sandbox"];
const AUTO_REVIEW: &[&str] = &[
    "-c",
    "approval_policy=on-request",
    "-c",
    "approvals_reviewer=auto_review",
];
const AUTO_REVIEW_OPTIONS: [&str; 2] = ["--approve-for-me", "--not-so-yolo"];
const CODEX_PERMISSION_OPTIONS: [&str; 5] = [
    "-a",
    "--ask-for-approval",
    "--dangerously-bypass-approvals-and-sandbox",
    "--yolo",
    "--full-auto",
];
const CODEX_PERMISSION_KEYS: [&str; 2] = ["approval_policy", "approvals_reviewer"];

const PROFILE_DIRECTORY: &str = "CODEX_HOME";

pub(super) const ADAPTER: Adapter = Adapter {
    program: "codex",
    default_provider: Some("OpenAI"),
    options: Some(LaunchOptions {
        models: &[
            "gpt-6.3-astra",
            "gpt-6.2-sol",
            "gpt-6.2-astra",
            "gpt-6-astra",
            "gpt-6.1-sol",
            "gpt-6.1-terra",
            "gpt-6-sol",
            "gpt-6-luna",
            "gpt-5.6-sol",
            "gpt-5.6-terra",
            "gpt-5.6-luna",
            "gpt-5.5",
        ],
        efforts: &["low", "medium", "high", "xhigh", "max", "ultra"],
        ask: ASK_USER,
        auto: AUTO_REVIEW,
        full_access: &["--dangerously-bypass-approvals-and-sandbox"],
        model: |value| vec!["-m".to_owned(), value.to_owned()],
        effort: |value| vec!["-c".to_owned(), format!("model_reasoning_effort={value}")],
        classify,
        speed: Some(SpeedOptions {
            supports_fast: |model| {
                model
                    .service_tiers
                    .as_ref()
                    .is_some_and(|tiers| tiers.iter().any(|t| t == "priority"))
            },
            arguments: |fast| {
                let tier = if fast { "priority" } else { "default" };
                vec!["-c".into(), format!("service_tier={tier}")]
            },
        }),
        is_unrestricted,
        desk_sandbox: Some(DeskSandbox {
            arguments: sandbox,
            fit,
        }),
        inline_config: None,
    }),
    hook_file: Some("hooks.json"),
    failure_hook: None,
    interrupt_hook: None,
    probe: Some(ModelProbe::Program {
        variable: PROFILE_DIRECTORY,
        run: model_catalog::probe_codex,
    }),
    resume: Some(|id| vec!["resume".to_owned(), id.to_owned()]),
    mcp: Some(McpDelivery::TomlOverrides),
    config: Some(McpConfig::Toml("~/.codex/config.toml")),
    history: Some(flow_local::transcripts::Source::Codex),
    usage: Some(flow_local::transcripts::Source::Codex),
    network: Network::Cloud,
    state: &[StateFolder {
        variable: PROFILE_DIRECTORY,
        folder: ".codex",
        read_only: &["hooks.json", "packages"],
        ..StateFolder::WRITABLE
    }],
};

impl<'a> CliOption<'a> {
    fn config(&self) -> Option<(&'a str, &'a str)> {
        if !["-c", "--config"].contains(&self.name) {
            return None;
        }
        let (key, value) = self.value?.split_once('=')?;
        let quotes = |character: char| character.is_whitespace() || "'\"".contains(character);
        Some((
            key.split('.').next()?.trim_matches(quotes),
            value.trim_matches(quotes),
        ))
    }
}

fn classify(option: CliOption<'_>) -> Override<'_> {
    match option.name {
        "-m" | "--model" => Override::Model(option.value),
        "-p" | "--profile" | "--oss" | "--local-provider" => Override::Profile,
        name if CODEX_PERMISSION_OPTIONS.contains(&name) => Override::Permission,
        _ => match option.config() {
            Some(("model", v)) => Override::Model(Some(v)),
            Some(("model_reasoning_effort", v)) => Override::Effort(Some(v)),
            Some(("service_tier", _)) => Override::Speed,
            Some(("model_provider" | "profile" | "model_providers", _)) => Override::Profile,
            Some((key, _)) if CODEX_PERMISSION_KEYS.contains(&key) => Override::Permission,
            _ => Override::Other,
        },
    }
}

fn is_unrestricted(option: &CliOption<'_>) -> bool {
    ["--dangerously-bypass-approvals-and-sandbox", "--yolo"].contains(&option.name)
        || (["-a", "--ask-for-approval"].contains(&option.name) && option.value == Some("never"))
        || option.config() == Some(("approval_policy", "never"))
}

fn sandbox(permission: Permission) -> &'static [&'static str] {
    match permission {
        Permission::Ask => &["--sandbox", "read-only"],
        Permission::Auto | Permission::FullAccess => &["--sandbox", "danger-full-access"],
    }
}

fn fit(typed: &[String]) -> FittedArguments {
    let mut fitted = FittedArguments::default();
    let mut left = typed.iter();
    while let Some(argument) = left.next() {
        if argument == "--" {
            fitted.kept.push(argument.clone());
            fitted.kept.extend(left.cloned());
            break;
        }
        if AUTO_REVIEW_OPTIONS.contains(&argument.as_str()) {
            let words = AUTO_REVIEW.iter().map(|word| (*word).to_owned());
            fitted.kept.extend(words);
        } else if SANDBOX_OPTIONS.contains(&argument.as_str()) {
            let words: Vec<_> = std::iter::once(argument)
                .chain(left.next())
                .cloned()
                .collect();
            fitted.dropped.push(readable(&words));
        } else if argument.starts_with("--sandbox=")
            || (argument.starts_with("-s") && !argument.starts_with("--"))
        {
            fitted
                .dropped
                .push(readable(std::slice::from_ref(argument)));
        } else {
            fitted.kept.push(argument.clone());
        }
    }
    fitted
}
