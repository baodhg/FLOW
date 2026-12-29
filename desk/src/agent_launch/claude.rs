use super::CliOption;
use super::adapter::{
    Adapter, LaterHook, LaunchOptions, McpConfig, McpDelivery, ModelProbe, Network, Override,
    SpeedOptions, StateFolder,
};
use crate::agent_version::AgentVersion;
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

const PROFILE_DIRECTORY: &str = "CLAUDE_CONFIG_DIR";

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
        classify,
        speed: Some(SpeedOptions {
            supports_fast: |model| model.fast_mode == Some(true),
            arguments: |fast| vec!["--settings".into(), format!(r#"{{"fastMode":{fast}}}"#)],
        }),
        is_unrestricted,
        desk_sandbox: None,
        inline_config: None,
    }),
    hook_file: Some("settings.json"),
    failure_hook: Some("StopFailure"),
    interrupt_hook: Some(LaterHook {
        name: "Interrupt",
        since: AgentVersion([2, 1, 335]),
    }),
    probe: Some(ModelProbe::Program {
        variable: PROFILE_DIRECTORY,
        run: model_catalog::probe_claude,
    }),
    resume: Some(|id| vec!["--resume".to_owned(), id.to_owned()]),
    mcp: Some(McpDelivery::JsonFile {
        flag: "--mcp-config",
    }),
    config: Some(McpConfig::Json("~/.claude.json")),
    history: Some(flow_local::transcripts::Source::Claude),
    usage: Some(flow_local::transcripts::Source::Claude),
    network: Network::Cloud,
    state: &[StateFolder {
        variable: PROFILE_DIRECTORY,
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

fn classify(option: CliOption<'_>) -> Override<'_> {
    match option.name {
        "--model" => Override::Model(option.value),
        "--effort" => Override::Effort(option.value),
        "--settings" => Override::Settings,
        "--setting-sources" | "--profile" => Override::Profile,
        name if CLAUDE_PERMISSION_OPTIONS.contains(&name) => Override::Permission,
        _ => Override::Other,
    }
}

fn is_unrestricted(option: &CliOption<'_>) -> bool {
    option.name == "--dangerously-skip-permissions"
        || (option.name == "--permission-mode" && option.value == Some("bypassPermissions"))
}
