use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{AgentChoices, Choice, CliOption, Permission};
use crate::agents::AgentDefinition;
use crate::model_catalog;

const DANGER_SANDBOX: &str = "danger-full-access";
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

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Family {
    Claude,
    Codex,
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum McpDelivery {
    JsonFile,
    TomlOverrides,
}

struct Adapter {
    program: &'static str,
    provider: &'static str,
    models: &'static [&'static str],
    efforts: &'static [&'static str],
    probe: fn(&Path) -> Result<Vec<String>, String>,
    resume: &'static str,
    mcp: McpDelivery,
}

const CLAUDE: Adapter = Adapter {
    program: "claude",
    provider: "Anthropic",
    models: &["fable", "opus", "sonnet", "haiku"],
    efforts: &["low", "medium", "high", "xhigh", "max"],
    probe: model_catalog::run_claude,
    resume: "--resume",
    mcp: McpDelivery::JsonFile,
};

const CODEX: Adapter = Adapter {
    program: "codex",
    provider: "OpenAI",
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
    probe: model_catalog::run_codex,
    resume: "resume",
    mcp: McpDelivery::TomlOverrides,
};

impl Family {
    pub(crate) const ALL: [Self; 2] = [Self::Claude, Self::Codex];

    fn adapter(self) -> &'static Adapter {
        match self {
            Self::Claude => &CLAUDE,
            Self::Codex => &CODEX,
        }
    }

    pub fn of(definition: &AgentDefinition) -> Option<Self> {
        let program = definition.program.file_name()?;
        Self::ALL
            .into_iter()
            .find(|family| program == family.name())
    }

    pub fn name(self) -> &'static str {
        self.adapter().program
    }

    pub(crate) fn provider(self) -> &'static str {
        self.adapter().provider
    }

    pub(crate) fn probe_models(self, program: &Path) -> Result<Vec<String>, String> {
        (self.adapter().probe)(program)
    }

    pub(crate) fn mcp_delivery(self) -> McpDelivery {
        self.adapter().mcp
    }

    pub(super) fn choices(self) -> AgentChoices {
        let adapter = self.adapter();
        AgentChoices {
            models: adapter.models.iter().copied().map(str::to_owned).collect(),
            efforts: adapter.efforts,
        }
    }

    pub(super) fn resume_arguments(self, id: &str) -> [String; 2] {
        [self.adapter().resume.to_owned(), id.to_owned()]
    }

    pub(super) fn permission_arguments(self, permission: Permission) -> &'static [&'static str] {
        match (self, permission) {
            (_, Permission::Ask) => &[],
            (Self::Claude, Permission::Auto) => &["--permission-mode", "auto"],
            (Self::Claude, Permission::FullAccess) => &["--dangerously-skip-permissions"],
            (Self::Codex, Permission::Auto) => &["--approve-for-me"],
            (Self::Codex, Permission::FullAccess) => {
                &["--dangerously-bypass-approvals-and-sandbox"]
            }
        }
    }

    pub(super) fn sets(self, choice: Choice, option: &CliOption<'_>) -> bool {
        let key = (self == Self::Codex).then(|| option.config()).flatten();
        let key = key.map(|(key, _)| key);
        match (self, choice) {
            (Self::Claude, Choice::Permission) => CLAUDE_PERMISSION_OPTIONS.contains(&option.name),
            (Self::Claude, Choice::Model) => option.name == "--model",
            (Self::Claude, Choice::Effort) => option.name == "--effort",
            (Self::Codex, Choice::Permission) => {
                CODEX_PERMISSION_OPTIONS.contains(&option.name)
                    || key.is_some_and(|key| CODEX_PERMISSION_KEYS.contains(&key))
            }
            (Self::Codex, Choice::Model) => {
                ["-m", "--model"].contains(&option.name) || key == Some("model")
            }
            (Self::Codex, Choice::Effort) => key == Some("model_reasoning_effort"),
        }
    }

    pub(super) fn is_unrestricted(self, option: &CliOption<'_>) -> bool {
        match self {
            Self::Claude => {
                option.name == "--dangerously-skip-permissions"
                    || (option.name == "--permission-mode"
                        && option.value == Some("bypassPermissions"))
            }
            Self::Codex => {
                ["--dangerously-bypass-approvals-and-sandbox", "--yolo"].contains(&option.name)
                    || (["-s", "--sandbox"].contains(&option.name)
                        && option.value == Some(DANGER_SANDBOX))
                    || option.config() == Some(("sandbox_mode", DANGER_SANDBOX))
            }
        }
    }
}

pub(super) fn option_words(family: Family, choice: Choice, value: Option<&str>) -> Vec<String> {
    let Some(value) = value else {
        return Vec::new();
    };
    match (family, choice) {
        (Family::Claude, Choice::Effort) => vec!["--effort".to_owned(), value.to_owned()],
        (Family::Claude, _) => vec!["--model".to_owned(), value.to_owned()],
        (Family::Codex, Choice::Effort) => {
            vec!["-c".to_owned(), format!("model_reasoning_effort={value}")]
        }
        (Family::Codex, _) => vec!["-m".to_owned(), value.to_owned()],
    }
}
