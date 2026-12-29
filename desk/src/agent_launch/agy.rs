use super::adapter::{
    Adapter, DeskSandbox, FittedArguments, LaunchOptions, ModelProbe, Network, Override,
    StateFolder,
};
use super::{CliOption, Permission};
use crate::command_words::readable;
use crate::model_catalog;

const FULL_ACCESS: &str = "--dangerously-skip-permissions";
const MODE: &str = "--mode";
const NESTED_MODE: &str = "auto";
const NO_SERVER: &str = "--no-server";
const LONG_OPTIONS: [&str; 7] = [
    FULL_ACCESS,
    MODE,
    NO_SERVER,
    "--server",
    "--sandbox",
    "--model",
    "--settings",
];
const ASK: &[&str] = &[
    NO_SERVER,
    "--settings",
    r#"{"agentMode":"","toolPermission":"request-review","enableTerminalSandbox":false}"#,
];
const ACCEPT_EDITS: &[&str] = &[
    NO_SERVER,
    "--settings",
    r#"{"agentMode":"accept-edits","toolPermission":"request-review","enableTerminalSandbox":false}"#,
];

pub(super) const ADAPTER: Adapter = Adapter {
    program: "agy",
    default_provider: Some("Google"),
    options: Some(LaunchOptions {
        models: &[
            "gemini-helium-xhigh",
            "gemini-helium-high",
            "gemini-helium-medium",
            "gemini-helium-low",
            "gemini-4-hydrogen-xhigh",
            "gemini-4-hydrogen-high",
            "gemini-4-hydrogen-medium",
            "gemini-4-hydrogen-low",
        ],
        efforts: &[],
        ask: &[],
        auto: &[],
        full_access: &[FULL_ACCESS],
        model: |value| vec!["--model".to_owned(), value.to_owned()],
        effort: |_| Vec::new(),
        classify,
        speed: None,
        is_unrestricted,
        desk_sandbox: Some(DeskSandbox {
            arguments: |permission| match permission {
                Permission::Ask | Permission::FullAccess => ASK,
                Permission::Auto => ACCEPT_EDITS,
            },
            fit,
        }),
        inline_config: None,
    }),
    hook_file: None,
    failure_hook: None,
    interrupt_hook: None,
    probe: Some(ModelProbe::Program {
        variable: "",
        run: model_catalog::probe_agy,
    }),
    resume: Some(|id| vec!["--conversation".to_owned(), id.to_owned()]),
    mcp: None,
    config: None,
    history: None,
    usage: None,
    network: Network::Cloud,
    state: &[StateFolder {
        folder: ".gemini/antigravity-cli",
        read_only: &[
            "settings.json",
            "updater",
            "builtin",
            "bin",
            "plugin_cli_shims",
        ],
        ..StateFolder::WRITABLE
    }],
};

fn classify(option: CliOption<'_>) -> Override<'_> {
    match option.name {
        "--model" => Override::Model(option.value),
        "--settings" => Override::Settings,
        MODE | FULL_ACCESS => Override::Permission,
        _ => Override::Other,
    }
}

fn is_unrestricted(option: &CliOption<'_>) -> bool {
    option.name == FULL_ACCESS
        || (option.name == "--settings"
            && option
                .value
                .is_some_and(|value| value.contains("always-proceed")))
}

fn with_two_dashes(argument: &str) -> String {
    let long = format!("-{argument}");
    let name = long.split_once('=').map_or(long.as_str(), |(name, _)| name);
    if LONG_OPTIONS.contains(&name) {
        long
    } else {
        argument.to_owned()
    }
}

fn fit(typed: &[String]) -> FittedArguments {
    let mut fitted = FittedArguments::default();
    let mut left = typed.iter().peekable();
    while let Some(argument) = left.next() {
        if argument == "--" {
            fitted.kept.push(argument.clone());
            fitted.kept.extend(left.cloned());
            break;
        }
        let argument = with_two_dashes(argument);
        let (name, value) = match argument.split_once('=') {
            Some((name, value)) => (name, Some(value)),
            None => (argument.as_str(), None),
        };
        if argument == NO_SERVER {
            continue;
        }
        if name == MODE && value.is_none() && left.next_if_eq(&NESTED_MODE).is_some() {
            fitted
                .dropped
                .push(readable(&[argument, NESTED_MODE.to_owned()]));
        } else if [NO_SERVER, "--server", "--sandbox"].contains(&name)
            || (name == MODE && value == Some(NESTED_MODE))
        {
            fitted.dropped.push(readable(&[argument]));
        } else {
            fitted.kept.push(argument);
        }
    }
    fitted
}
