use super::adapter::{
    Adapter, LaunchOptions, McpConfig, McpDelivery, ModelProbe, Network, StateFolder,
};
use super::{Choice, CliOption};
use crate::model_catalog;

const CLAUDE_PERMISSION_OPTIONS: [&str; 9] = [
    "--permission-mode",
    "--dangerously-skip-permissions",
    "--allow-dangerously-skip-permissions",
    "--permission-prompt-tool",
    "--permission-prompts",
    "--allowedTools",
    "--allowed-tools",
    "--disallowedTools",
    "--disallowed-tools",
];

pub(super) const ADAPTER: Adapter = Adapter {
    program: "claude",
    default_provider: Some("Anthropic"),
    options: Some(LaunchOptions {
        models: &["fable", "opus", "sonnet", "haiku"],
        efforts: &["low", "medium", "high", "xhigh", "max"],
        ask: &["--permission-mode", "manual"],
        auto: &["--permission-mode", "auto"],
        full_access: &["--dangerously-skip-permissions"],
        model: |value| vec!["--model".to_owned(), value.to_owned()],
        effort: |value| vec!["--effort".to_owned(), value.to_owned()],
        sets,
        is_unrestricted,
        desk_sandbox: None,
        inline_config: None,
    }),
    probe: Some(ModelProbe::Program(model_catalog::probe_claude)),
    resume: Some(|id| vec!["--resume".to_owned(), id.to_owned()]),
    mcp: Some(McpDelivery::JsonFile {
        flag: "--mcp-config",
    }),
    config: Some(McpConfig::Json("~/.claude.json")),
    network: Network::Cloud,
    state: &[StateFolder {
        variable: "CLAUDE_CONFIG_DIR",
        folder: ".claude",
        home_prefixes: &[
            ".claude.json",
            "Library/Keychains/login.keychain-db",
            "Library/Keychains/.fl",
        ],
        read_only: &["settings.json"],
        temporary_variable: Some("CLAUDE_CODE_TMPDIR"),
        ..StateFolder::WRITABLE
    }],
};

fn sets(choice: Choice, option: &CliOption<'_>) -> bool {
    match choice {
        Choice::Permission => CLAUDE_PERMISSION_OPTIONS.contains(&option.name),
        Choice::Model => option.name == "--model",
        Choice::Effort => option.name == "--effort",
    }
}

fn is_unrestricted(option: &CliOption<'_>) -> bool {
    option.name == "--dangerously-skip-permissions"
        || (option.name == "--permission-mode" && option.value == Some("bypassPermissions"))
}
