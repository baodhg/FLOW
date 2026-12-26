use super::adapter::{
    Adapter, DeskSandbox, FittedArguments, LaunchOptions, McpConfig, McpDelivery, ModelProbe,
    Network, StateFolder,
};
use super::{Choice, CliOption, Permission, readable};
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
        sets,
        is_unrestricted,
        desk_sandbox: Some(DeskSandbox {
            arguments: sandbox,
            fit,
        }),
        inline_config: None,
    }),
    probe: Some(ModelProbe::Program(model_catalog::probe_codex)),
    resume: Some(|id| vec!["resume".to_owned(), id.to_owned()]),
    mcp: Some(McpDelivery::TomlOverrides),
    config: Some(McpConfig::Toml("~/.codex/config.toml")),
    network: Network::Cloud,
    state: &[StateFolder {
        variable: "CODEX_HOME",
        folder: ".codex",
        read_only: &["hooks.json", "packages"],
        ..StateFolder::WRITABLE
    }],
};

impl<'a> CliOption<'a> {
    pub(super) fn config(&self) -> Option<(&'a str, &'a str)> {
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

fn sets(choice: Choice, option: &CliOption<'_>) -> bool {
    let key = option.config().map(|(key, _)| key);
    match choice {
        Choice::Permission => {
            CODEX_PERMISSION_OPTIONS.contains(&option.name)
                || key.is_some_and(|key| CODEX_PERMISSION_KEYS.contains(&key))
        }
        Choice::Model => ["-m", "--model"].contains(&option.name) || key == Some("model"),
        Choice::Effort => key == Some("model_reasoning_effort"),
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
