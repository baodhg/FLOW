use super::adapter::{Adapter, LaunchOptions, McpConfig, McpDelivery, Network, StateFolder};
use super::{Choice, CliOption};
use crate::model_catalog;

const DANGER_SANDBOX: &str = "danger-full-access";
const CODEX_PERMISSION_OPTIONS: [&str; 9] = [
    "-a",
    "--ask-for-approval",
    "-s",
    "--sandbox",
    "--approve-for-me",
    "--dangerously-bypass-approvals-and-sandbox",
    "--yolo",
    "--not-so-yolo",
    "--full-auto",
];
const CODEX_PERMISSION_KEYS: [&str; 4] = [
    "approval_policy",
    "sandbox_mode",
    "approvals_reviewer",
    "sandbox_workspace_write",
];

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
        ask: &[],
        auto: &["--approve-for-me"],
        full_access: &["--dangerously-bypass-approvals-and-sandbox"],
        model_flag: "-m",
        effort: |value| vec!["-c".to_owned(), format!("model_reasoning_effort={value}")],
        sets,
        is_unrestricted,
    }),
    probe: Some(model_catalog::run_codex),
    resume: Some(|id| vec!["resume".to_owned(), id.to_owned()]),
    mcp: Some(McpDelivery::TomlOverrides),
    config: Some(McpConfig::Toml("~/.codex/config.toml")),
    network: Network::Cloud,
    state: Some(StateFolder {
        variable: "CODEX_HOME",
        folder: ".codex",
        home_prefixes: &[],
        read_only: &["hooks.json", "packages"],
        temporary_variable: None,
    }),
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
        || (["-s", "--sandbox"].contains(&option.name) && option.value == Some(DANGER_SANDBOX))
        || option.config() == Some(("sandbox_mode", DANGER_SANDBOX))
}
