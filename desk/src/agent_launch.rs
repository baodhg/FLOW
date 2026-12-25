use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use flow_local::error::{Error, ErrorCode, Result, require};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::agents::AgentDefinition;
use crate::search_path::SearchPath;

const MAX_REVIEW_CHARACTERS: usize = 2000;
const MAX_ENVIRONMENT_BYTES: usize = 8 * 1024;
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

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, JsonSchema, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    #[default]
    Ask,
    Auto,
    FullAccess,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Choice {
    Permission,
    Model,
    Effort,
}

#[derive(Clone, Debug, Serialize)]
pub struct AddedArguments {
    pub choice: Choice,
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct AgentChoices {
    pub models: Vec<String>,
    pub efforts: &'static [&'static str],
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum AgentChange {
    Agent {
        name: String,
        program: String,
        model: Option<String>,
        effort: Option<String>,
        permission: Option<Permission>,
        arguments: Vec<String>,
        environment: Vec<EnvironmentChange>,
    },
    AllAgents {
        permission: Permission,
    },
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EnvironmentChange {
    pub name: String,
    pub value: Option<String>,
}

impl fmt::Debug for EnvironmentChange {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("EnvironmentChange")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Family {
    Claude,
    Codex,
}

impl Family {
    pub fn of(definition: &AgentDefinition) -> Option<Self> {
        match definition.program.file_name()?.to_str()? {
            "claude" => Some(Self::Claude),
            "codex" => Some(Self::Codex),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
        }
    }

    fn choices(self) -> AgentChoices {
        match self {
            Self::Claude => AgentChoices {
                models: ["fable", "opus", "sonnet", "haiku"]
                    .into_iter()
                    .map(str::to_owned)
                    .collect(),
                efforts: &["low", "medium", "high", "xhigh", "max"],
            },
            Self::Codex => AgentChoices {
                models: [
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
                ]
                .into_iter()
                .map(str::to_owned)
                .collect(),
                efforts: &["low", "medium", "high", "xhigh", "max", "ultra"],
            },
        }
    }

    fn permission_arguments(self, permission: Permission) -> &'static [&'static str] {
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

    fn resume_arguments(self, id: &str) -> [String; 2] {
        let word = match self {
            Self::Claude => "--resume",
            Self::Codex => "resume",
        };
        [word.to_owned(), id.to_owned()]
    }

    fn sets(self, choice: Choice, option: &CliOption<'_>) -> bool {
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

    fn is_unrestricted(self, option: &CliOption<'_>) -> bool {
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

struct CliOption<'a> {
    name: &'a str,
    value: Option<&'a str>,
}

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

fn options(arguments: &[String]) -> Vec<CliOption<'_>> {
    let end = arguments
        .iter()
        .position(|argument| argument == "--")
        .unwrap_or(arguments.len());
    let arguments = &arguments[..end];
    arguments
        .iter()
        .enumerate()
        .filter(|(_, argument)| argument.starts_with('-') && argument.len() > 1)
        .map(|(index, argument)| {
            let next = arguments.get(index + 1).map(String::as_str);
            if argument.starts_with("--") {
                return match argument.split_once('=') {
                    Some((name, value)) => CliOption {
                        name,
                        value: Some(value),
                    },
                    None => CliOption {
                        name: argument,
                        value: next,
                    },
                };
            }
            let split = argument
                .char_indices()
                .nth(2)
                .map_or(argument.len(), |(at, _)| at);
            let (name, packed) = argument.split_at(split);
            CliOption {
                name,
                value: match packed {
                    "" => next,
                    packed => Some(packed.strip_prefix('=').unwrap_or(packed)),
                },
            }
        })
        .collect()
}

pub struct Launch {
    pub program: PathBuf,
    pub arguments: Vec<String>,
    pub environment: BTreeMap<String, String>,
    pub added: Vec<AddedArguments>,
    pub set_by_arguments: Vec<Choice>,
    pub is_unrestricted: bool,
}

impl Launch {
    pub fn of(definition: &AgentDefinition, all_agents: Permission) -> Self {
        let family = Family::of(definition);
        let mut arguments = Vec::new();
        let mut added = Vec::new();
        let mut set_by_arguments = Vec::new();
        if let Some(family) = family {
            let typed = options(&definition.arguments);
            let permission = definition.permission.unwrap_or(all_agents);
            for (choice, words) in [
                (
                    Choice::Permission,
                    family
                        .permission_arguments(permission)
                        .iter()
                        .map(|word| (*word).to_owned())
                        .collect(),
                ),
                (
                    Choice::Model,
                    option_words(family, Choice::Model, definition.model.as_deref()),
                ),
                (
                    Choice::Effort,
                    option_words(family, Choice::Effort, definition.effort.as_deref()),
                ),
            ] {
                if typed.iter().any(|option| family.sets(choice, option)) {
                    set_by_arguments.push(choice);
                } else if !words.is_empty() {
                    added.push(AddedArguments {
                        choice,
                        text: readable(&words),
                    });
                    arguments.extend(words);
                }
            }
        }
        arguments.extend(definition.arguments.iter().cloned());
        let is_unrestricted = family.is_some_and(|family| {
            options(&arguments)
                .iter()
                .any(|option| family.is_unrestricted(option))
        });
        Self {
            program: definition.program.clone(),
            arguments,
            environment: definition.environment.clone(),
            added,
            set_by_arguments,
            is_unrestricted,
        }
    }

    pub fn resuming(
        definition: &AgentDefinition,
        all_agents: Permission,
        id: &str,
    ) -> Result<Self> {
        let family = Family::of(definition).ok_or_else(|| {
            Error::new(
                ErrorCode::InvalidArgument,
                format!(
                    "FLOW does not know how {} resumes a session",
                    definition.program.display()
                ),
            )
        })?;
        let mut launch = Self::of(definition, all_agents);
        launch.arguments.splice(0..0, family.resume_arguments(id));
        Ok(launch)
    }

    pub fn command_line(&self) -> String {
        let mut words = vec![self.program.to_string_lossy().into_owned()];
        words.extend(self.arguments.iter().cloned());
        readable(&words)
    }
}

fn option_words(family: Family, choice: Choice, value: Option<&str>) -> Vec<String> {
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

pub fn choices_of(definition: &AgentDefinition) -> Option<AgentChoices> {
    Family::of(definition).map(Family::choices)
}

pub fn readable(words: &[String]) -> String {
    words
        .iter()
        .map(|word| quoted(word))
        .collect::<Vec<_>>()
        .join(" ")
}

fn quoted(word: &str) -> String {
    let is_plain = !word.is_empty()
        && word
            .chars()
            .all(|character| character.is_alphanumeric() || "-_=+:,./@%~".contains(character));
    if is_plain && !word.chars().any(is_hidden) {
        return word.to_owned();
    }
    let mut shown = String::from("'");
    for character in word.chars() {
        match character {
            '\'' => shown.push_str(r"'\''"),
            hidden if is_hidden(hidden) => shown.extend(hidden.escape_unicode()),
            character => shown.push(character),
        }
    }
    shown.push('\'');
    shown
}

fn is_hidden(character: char) -> bool {
    character.is_control()
        || (character.is_whitespace() && character != ' ')
        || matches!(
            u32::from(character),
            0xAD | 0x34F
                | 0x61C
                | 0x115F..=0x1160
                | 0x17B4..=0x17B5
                | 0x180B..=0x180F
                | 0x200B..=0x200F
                | 0x202A..=0x202E
                | 0x2060..=0x206F
                | 0x2800
                | 0x3164
                | 0xFE00..=0xFE0F
                | 0xFEFF
                | 0xFFA0
                | 0xFFF0..=0xFFFB
                | 0xE0000..=0xE0FFF
        )
}

pub trait Review: fmt::Display {
    fn title(&self) -> String;
    fn is_unrestricted(&self) -> bool;

    fn check_length(&self) -> Result<()> {
        require(
            self.to_string().chars().count() <= MAX_REVIEW_CHARACTERS,
            ErrorCode::InvalidArgument,
            || {
                format!(
                    "the change is longer than the {MAX_REVIEW_CHARACTERS} characters a confirmation can show"
                )
            },
        )
    }
}

#[derive(Clone, Debug)]
pub struct ReviewedAgent {
    name: String,
    command_line: String,
    is_found: bool,
    variables: Vec<String>,
    is_unrestricted: bool,
}

#[derive(Clone, Debug)]
pub struct LaunchReview {
    agents: Vec<ReviewedAgent>,
}

impl LaunchReview {
    pub fn new<'a>(
        definitions: impl IntoIterator<Item = &'a AgentDefinition>,
        all_agents: Permission,
        path: &SearchPath,
    ) -> Self {
        let agents = definitions
            .into_iter()
            .map(|definition| {
                let mut launch = Launch::of(definition, all_agents);
                let located = path.locate(&launch.program);
                let is_found = located.is_some();
                if let Some(program) = located {
                    launch.program = program;
                }
                ReviewedAgent {
                    name: definition.name.clone(),
                    command_line: launch.command_line(),
                    is_found,
                    variables: launch.environment.keys().cloned().collect(),
                    is_unrestricted: launch.is_unrestricted,
                }
            })
            .collect();
        Self { agents }
    }
}

impl Review for LaunchReview {
    fn is_unrestricted(&self) -> bool {
        self.agents.iter().any(|agent| agent.is_unrestricted)
    }

    fn title(&self) -> String {
        match self.agents.as_slice() {
            [agent] => format!(
                "Lưu cách chạy {}?",
                readable(std::slice::from_ref(&agent.name))
            ),
            _ => "Lưu quyền của mọi agent?".to_owned(),
        }
    }
}

impl fmt::Display for LaunchReview {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.agents.is_empty() {
            return formatter.write_str("Không agent nào đổi lệnh chạy.");
        }
        for (index, agent) in self.agents.iter().enumerate() {
            if index > 0 {
                formatter.write_str("\n\n")?;
            }
            if agent.is_unrestricted {
                formatter.write_str("Toàn quyền: chạy lệnh và sửa tệp mà không hỏi.\n")?;
            }
            write!(formatter, "Lệnh: {}", agent.command_line)?;
            if !agent.is_found {
                formatter.write_str("\nKhông tìm thấy chương trình trong PATH.")?;
            }
            if !agent.variables.is_empty() {
                write!(
                    formatter,
                    "\nBiến môi trường: {}",
                    agent.variables.join(", ")
                )?;
            }
        }
        Ok(())
    }
}

pub fn changed_definition(
    current: &AgentDefinition,
    change: &AgentChange,
    path: &SearchPath,
) -> Result<AgentDefinition> {
    let AgentChange::Agent {
        program,
        model,
        effort,
        permission,
        arguments,
        environment,
        ..
    } = change
    else {
        return Ok(current.clone());
    };
    let changed = AgentDefinition {
        program: PathBuf::from(program),
        model: model.clone(),
        effort: effort.clone(),
        permission: *permission,
        arguments: arguments.clone(),
        environment: changed_environment(&current.environment, environment)?,
        ..current.clone()
    };
    if changed.program != current.program {
        check_program(&changed, path)?;
    }
    check_choices(&changed)?;
    require(
        changed
            .arguments
            .iter()
            .all(|argument| !argument.contains('\0')),
        ErrorCode::InvalidArgument,
        || "an argument contains a null character".to_owned(),
    )?;
    Ok(changed)
}

fn check_program(definition: &AgentDefinition, path: &SearchPath) -> Result<()> {
    let program = &definition.program;
    let is_default = definition.default_program().as_ref() == Some(program);
    require(
        is_default || path.locate(program).is_some(),
        ErrorCode::InvalidArgument,
        || {
            let program = readable(&[program.to_string_lossy().into_owned()]);
            format!("{program} is neither a full path to a program nor a program in PATH")
        },
    )
}

fn check_choices(definition: &AgentDefinition) -> Result<()> {
    let choices = choices_of(definition);
    require(
        choices.is_some()
            || (definition.model.is_none()
                && definition.effort.is_none()
                && definition.permission.is_none()),
        ErrorCode::InvalidArgument,
        || {
            format!(
                "{} has no model, effort or permission choice",
                definition.name
            )
        },
    )?;
    if let Some(model) = &definition.model {
        require(
            model.starts_with(|first: char| first.is_ascii_alphanumeric())
                && model.chars().all(|character| {
                    character.is_ascii_alphanumeric() || "-_.:/[]".contains(character)
                }),
            ErrorCode::InvalidArgument,
            || "the model name is invalid".to_owned(),
        )?;
    }
    if let (Some(effort), Some(choices)) = (&definition.effort, choices) {
        require(
            choices.efforts.contains(&effort.as_str()),
            ErrorCode::InvalidArgument,
            || format!("{} does not have this effort level", definition.name),
        )?;
    }
    Ok(())
}

fn changed_environment(
    current: &BTreeMap<String, String>,
    change: &[EnvironmentChange],
) -> Result<BTreeMap<String, String>> {
    let mut environment = BTreeMap::new();
    for EnvironmentChange { name, value } in change {
        let is_name = name.starts_with(|first: char| first.is_ascii_alphabetic() || first == '_')
            && name
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '_');
        require(is_name, ErrorCode::InvalidArgument, || {
            "an environment variable name is invalid".to_owned()
        })?;
        let value = value
            .as_ref()
            .or_else(|| current.get(name))
            .ok_or_else(|| {
                Error::new(
                    ErrorCode::InvalidArgument,
                    format!("the environment variable {name} has no value"),
                )
            })?;
        require(!value.contains('\0'), ErrorCode::InvalidArgument, || {
            format!("the value of {name} contains a null character")
        })?;
        environment.insert(name.clone(), value.clone());
    }
    let size: usize = environment
        .iter()
        .map(|(name, value)| name.len() + value.len())
        .sum();
    require(
        size <= MAX_ENVIRONMENT_BYTES,
        ErrorCode::InvalidArgument,
        || format!("the environment is larger than {MAX_ENVIRONMENT_BYTES} bytes"),
    )?;
    Ok(environment)
}

pub fn is_bare_name(program: &Path) -> bool {
    program.components().count() == 1
        && program
            .to_str()
            .is_some_and(|name| !name.contains(['/', '\0']) && !name.contains(char::is_whitespace))
        && program.file_name().is_some()
}
