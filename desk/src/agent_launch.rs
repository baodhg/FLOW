use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};

use flow_local::error::{Error, ErrorCode, Result, require};
use flow_local::runtime::LoopbackEndpoint;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::agents::AgentDefinition;
use crate::language::Language;
use crate::search_path::SearchPath;

mod adapter;
mod agy;
mod capabilities;
pub use capabilities::{Discovery, DiscoveryRecovery, ProviderCapabilities};
mod claude;
mod codex;
mod opencode;
mod selection;
pub use selection::{Selection, Speed};

pub use adapter::Family;
use adapter::{FittedArguments, InlineConfig};
pub(crate) use adapter::{McpConfig, McpDelivery, ModelProbe, Network, StateFolder};

#[derive(Clone, PartialEq)]
pub(crate) struct AgentProfile {
    provider: String,
    pub(crate) covered: bool,
    profile_arguments: bool,
    directory: Option<(&'static str, String)>,
}

impl AgentProfile {
    fn configured(agent: &AgentDefinition) -> Option<(&'static str, &str)> {
        if agent.environment.is_empty() {
            return None;
        }
        let ModelProbe::Program { variable, .. } = Family::of(agent)?.adapter().probe? else {
            return None;
        };
        Some((variable, agent.environment.get(variable)?.as_str()))
    }

    pub(crate) fn of(agent: &AgentDefinition) -> Self {
        Self {
            provider: agent.provider.clone(),
            covered: Self::covers(agent),
            profile_arguments: !agent.arguments.is_empty()
                && selection::Overrides::parse(
                    Family::of(agent).and_then(Family::options),
                    &agent.arguments,
                )
                .profile,
            directory: Self::configured(agent).map(|(key, value)| (key, value.to_owned())),
        }
    }

    pub(crate) fn covers(agent: &AgentDefinition) -> bool {
        agent.environment.is_empty()
            || (agent.environment.len() == 1 && Self::configured(agent).is_some())
    }

    fn validate(directory: Option<(&str, &str)>) -> Result<()> {
        if let Some((key, value)) = directory {
            require(
                Path::new(value).is_absolute() && !value.contains('\0'),
                ErrorCode::InvalidArgument,
                || format!("{key} requires an absolute profile directory"),
            )?;
        }
        Ok(())
    }

    pub(crate) fn command(
        &self,
        program: &Path,
    ) -> std::result::Result<std::process::Command, String> {
        if self.profile_arguments {
            return Err("model discovery cannot reproduce custom profile arguments".into());
        }

        let mut command = std::process::Command::new(program);
        if let Some((key, value)) = &self.directory {
            Self::validate(Some((key, value))).map_err(|e| e.to_string())?;
            if !Path::new(value).is_dir() {
                return Err(format!("{key} profile directory is unavailable"));
            }
            command.env(key, value);
        }
        Ok(command)
    }
}

const MAX_REVIEW_CHARACTERS: usize = 2000;
const PROJECT_RULES: &str = "AGENTS.md";
const MAX_ENVIRONMENT_BYTES: usize = 8 * 1024;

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
    pub model_options: Vec<crate::model_catalog::ModelOption>,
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
        speed: Option<Speed>,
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

struct CliOption<'a> {
    name: &'a str,
    value: Option<&'a str>,
}

fn options(arguments: &[String]) -> impl Iterator<Item = CliOption<'_>> {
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
}

pub(crate) struct LaunchConfig {
    source: &'static InlineConfig,
    permission: Value,
    model: Option<String>,
    settings: Option<Value>,
}

impl LaunchConfig {
    pub(crate) fn variable(&self) -> &'static str {
        self.source.variable
    }

    pub(crate) fn set(&mut self, name: &str, value: Value) -> Result<()> {
        self.settings
            .as_mut()
            .and_then(Value::as_object_mut)
            .ok_or_else(no_model_server)?
            .insert(name.to_owned(), value);
        Ok(())
    }

    pub(crate) fn text(&self) -> Result<String> {
        let text = self
            .settings
            .as_ref()
            .ok_or_else(no_model_server)?
            .to_string();
        Ok(text
            .replace("{env:", "\\u007benv:")
            .replace("{file:", "\\u007bfile:"))
    }

    fn shown(&self, choice: Choice) -> Option<String> {
        match choice {
            Choice::Permission => Some(format!("permission {}", self.permission)),
            Choice::Model => {
                let model = std::slice::from_ref(self.model.as_ref()?);
                Some(format!("model {}", readable(model)))
            }
            Choice::Effort => None,
        }
    }

    fn summary(&self) -> String {
        [Choice::Permission, Choice::Model]
            .into_iter()
            .filter_map(|choice| self.shown(choice))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

fn personal_config_error(variable: &str) -> Error {
    Error::new(
        ErrorCode::InvalidArgument,
        format!("cannot start agent: {variable} can override Desk permissions"),
    )
}

fn no_model_server() -> Error {
    Error::new(
        ErrorCode::Internal,
        "the agent has no model server, so it was not started",
    )
}

pub struct Launch {
    pub(crate) codex_stdio: bool,
    pub selection: Selection,
    pub program: PathBuf,
    pub arguments: Vec<String>,
    pub environment: BTreeMap<String, String>,
    pub added: Vec<AddedArguments>,
    pub set_by_arguments: Vec<Choice>,
    pub is_unrestricted: bool,
    pub desk_sandbox: Option<String>,
    pub dropped_arguments: Vec<String>,
    pub replaced_environment: Vec<&'static str>,
    pub ignored_project_files: &'static [&'static str],
    pub(crate) config: Option<LaunchConfig>,
}

impl Launch {
    pub fn of(definition: &AgentDefinition, all_agents: Permission) -> Self {
        let flags = Family::of(definition).and_then(Family::options);
        let permission = definition.permission.unwrap_or(all_agents);
        let mut arguments = Vec::new();
        let mut added = Vec::new();
        let mut set_by_arguments = Vec::new();
        let inline = flags.and_then(|flags| flags.inline_config.as_ref());
        let config = inline.map(|source| LaunchConfig {
            source,
            permission: (source.permission)(permission),
            model: definition.model.clone(),
            settings: None,
        });
        let desk_sandbox = flags.and_then(|flags| flags.desk_sandbox.as_ref());
        let fitted = match desk_sandbox {
            Some(sandbox) => (sandbox.fit)(&definition.arguments),
            None => FittedArguments {
                kept: definition.arguments.clone(),
                dropped: Vec::new(),
            },
        };
        let desk_sandbox = desk_sandbox.map(|sandbox| {
            let words: Vec<String> = (sandbox.arguments)(permission)
                .iter()
                .map(|word| (*word).to_owned())
                .collect();
            let text = readable(&words);
            arguments.extend(words);
            text
        });
        let typed = selection::Overrides::parse(flags, &fitted.kept);
        if let Some(flags) = flags {
            for choice in [Choice::Permission, Choice::Model, Choice::Effort] {
                if typed.sets(choice) {
                    set_by_arguments.push(choice);
                    continue;
                }
                let words = match choice {
                    Choice::Permission => flags
                        .permission_arguments(permission)
                        .iter()
                        .map(|word| (*word).to_owned())
                        .collect(),
                    Choice::Model => definition
                        .model
                        .as_deref()
                        .map(flags.model)
                        .unwrap_or_default(),
                    Choice::Effort => definition
                        .effort
                        .as_deref()
                        .map(flags.effort)
                        .unwrap_or_default(),
                };
                let in_config = config.as_ref().and_then(|config| config.shown(choice));
                let text: Vec<String> = (!words.is_empty())
                    .then(|| readable(&words))
                    .into_iter()
                    .chain(in_config)
                    .collect();
                if !text.is_empty() {
                    added.push(AddedArguments {
                        choice,
                        text: text.join(" "),
                    });
                }
                arguments.extend(words);
            }
        }
        if !definition.speed.inherited()
            && let Some(speed) = flags.and_then(|f| f.speed.as_ref())
        {
            arguments.extend((speed.arguments)(definition.speed == Speed::Fast));
        }
        let selection = Selection::from_definition(definition, permission, typed, flags.is_some());
        arguments.extend(fitted.kept);
        let is_unrestricted = flags.is_some_and(|flags| {
            options(&arguments).any(|option| (flags.is_unrestricted)(&option))
        });
        let mut environment = definition.environment.clone();
        let mut replaced_environment = Vec::new();
        if let Some(inline) = inline {
            let typed = |name: &str| {
                environment
                    .get(name)
                    .map(OsString::from)
                    .or_else(|| std::env::var_os(name))
            };
            if typed(inline.variable).is_some() {
                replaced_environment.push(inline.variable);
            }
            replaced_environment.extend(
                inline
                    .environment
                    .iter()
                    .filter(|(name, value)| typed(name).is_some_and(|typed| typed != *value))
                    .map(|(name, _)| *name),
            );
            environment.remove(inline.variable);
            environment.extend(
                inline
                    .environment
                    .iter()
                    .map(|(name, value)| ((*name).to_owned(), (*value).to_owned())),
            );
        }
        Self {
            selection,
            codex_stdio: false,
            program: definition.program.clone(),
            arguments,
            environment,
            added,
            set_by_arguments,
            is_unrestricted,
            desk_sandbox,
            dropped_arguments: fitted.dropped,
            replaced_environment,
            ignored_project_files: inline.map_or(&[], |inline| inline.ignored_project_files),
            config,
        }
    }

    fn personal_config(&self) -> Option<&'static str> {
        let variable = self.config.as_ref()?.variable();
        self.replaced_environment
            .contains(&variable)
            .then_some(variable)
    }

    pub(crate) fn permission_check(&self) -> impl FnOnce() -> Result<()> + Send + 'static {
        let personal = self.personal_config();
        let check = self
            .config
            .as_ref()
            .map(|config| (config.source.check_permissions, self.environment.clone()));
        move || match (personal, check) {
            (Some(variable), _) => Err(personal_config_error(variable)),
            (None, Some((validate, environment))) => validate(&environment),
            (None, None) => Ok(()),
        }
    }

    pub(crate) fn connect_model(
        &mut self,
        endpoint: impl FnOnce() -> Result<LoopbackEndpoint>,
        models: impl FnOnce(LoopbackEndpoint) -> Result<Vec<String>>,
    ) -> Result<()> {
        if let Some(variable) = self.personal_config() {
            return Err(personal_config_error(variable));
        }
        let Some(config) = &mut self.config else {
            return Ok(());
        };
        (config.source.check_permissions)(&self.environment)?;
        let endpoint = endpoint()?;
        let model = match &config.model {
            Some(model) => model.clone(),
            None => models(endpoint)?.swap_remove(0),
        };
        check_served_model(&model)?;
        config.settings = Some((config.source.settings)(
            config.permission.clone(),
            endpoint,
            &model,
        ));
        Ok(())
    }

    pub(crate) fn load_rules(&mut self, worktree: &Path) -> Result<()> {
        let rules = worktree.join(PROJECT_RULES);
        match &mut self.config {
            Some(config) if rules.is_file() => {
                config.set("instructions", serde_json::json!([rules]))
            }
            _ => Ok(()),
        }
    }

    pub(crate) fn is_same_as(&self, other: &Self) -> bool {
        let summary = |launch: &Self| launch.config.as_ref().map(LaunchConfig::summary);
        self.command_line() == other.command_line() && summary(self) == summary(other)
    }

    pub fn resuming(
        definition: &AgentDefinition,
        all_agents: Permission,
        id: &str,
    ) -> Result<Self> {
        let resume = Family::of(definition)
            .and_then(|family| family.adapter().resume)
            .ok_or_else(|| {
                Error::new(
                    ErrorCode::InvalidArgument,
                    format!(
                        "FLOW does not know how {} resumes a session",
                        definition.program.display()
                    ),
                )
            })?;
        let mut launch = Self::of(definition, all_agents);
        launch.arguments.splice(0..0, resume(id));
        Ok(launch)
    }

    pub fn command_line(&self) -> String {
        let mut words = vec![self.program.to_string_lossy().into_owned()];
        words.extend(self.arguments.iter().cloned());
        readable(&words)
    }
}

pub fn choices_of(definition: &AgentDefinition) -> Option<AgentChoices> {
    Family::of(definition)
        .and_then(Family::options)
        .map(|options| options.choices())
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

pub trait Review {
    fn confirmation_label(&self, language: Language) -> &'static str {
        language.pick("Save", "Lưu")
    }
    fn title(&self, language: Language) -> String;
    fn text(&self, language: Language) -> String;
    fn is_unrestricted(&self) -> bool;

    fn check_length(&self) -> Result<()> {
        require(
            Language::ALL
                .iter()
                .all(|language| self.text(*language).chars().count() <= MAX_REVIEW_CHARACTERS),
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
    is_sandboxed_by_desk: bool,
    dropped_arguments: Vec<String>,
    config: Option<String>,
    replaced_environment: Vec<&'static str>,
    ignored_project_files: &'static [&'static str],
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
                    is_sandboxed_by_desk: launch.desk_sandbox.is_some(),
                    dropped_arguments: launch.dropped_arguments,
                    config: launch.config.as_ref().map(LaunchConfig::summary),
                    replaced_environment: launch.replaced_environment,
                    ignored_project_files: launch.ignored_project_files,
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

    fn title(&self, language: Language) -> String {
        match self.agents.as_slice() {
            [agent] => {
                let name = readable(std::slice::from_ref(&agent.name));
                language.pick(
                    format!("Save how {name} runs?"),
                    format!("Lưu cách chạy {name}?"),
                )
            }
            _ => language
                .pick(
                    "Save the permission for all agents?",
                    "Lưu quyền của mọi agent?",
                )
                .to_owned(),
        }
    }

    fn text(&self, language: Language) -> String {
        if self.agents.is_empty() {
            return language
                .pick(
                    "No agent changes its command.",
                    "Không agent nào đổi lệnh chạy.",
                )
                .to_owned();
        }
        let agents: Vec<String> = self
            .agents
            .iter()
            .map(|agent| agent.text(language))
            .collect();
        agents.join("\n\n")
    }
}

impl ReviewedAgent {
    fn text(&self, language: Language) -> String {
        let mut lines = Vec::new();
        if self.is_unrestricted {
            lines.push(
                language
                    .pick(
                        "Full access: runs commands and edits files without asking.",
                        "Toàn quyền: chạy lệnh và sửa tệp mà không hỏi.",
                    )
                    .to_owned(),
            );
        }
        let mut name = |label: &str, value: &str| lines.push(format!("{label}: {value}"));
        name(language.pick("Command", "Lệnh"), &self.command_line);
        if let Some(config) = &self.config {
            name(language.pick("Configuration", "Cấu hình"), config);
        }
        if self.is_sandboxed_by_desk {
            lines.push(
                language
                    .pick("Sandboxed by Desk.", "Sandbox do Desk giữ.")
                    .to_owned(),
            );
        }
        if !self.dropped_arguments.is_empty() {
            lines.push(format!(
                "{}: {}",
                language.pick("Skipped sandbox arguments", "Bỏ qua tham số sandbox"),
                self.dropped_arguments.join(", ")
            ));
        }
        if !self.is_found {
            lines.push(
                language
                    .pick(
                        "Program not found in PATH.",
                        "Không tìm thấy chương trình trong PATH.",
                    )
                    .to_owned(),
            );
        }
        for (label, names) in [
            (
                language.pick("Environment variables", "Biến môi trường"),
                self.variables.join(", "),
            ),
            (
                language.pick("Variables replaced by Desk", "Desk thay biến"),
                self.replaced_environment.join(", "),
            ),
            (
                language.pick("Not read from the repo", "Không đọc từ repo"),
                self.ignored_project_files.join(", "),
            ),
        ] {
            if !names.is_empty() {
                lines.push(format!("{label}: {names}"));
            }
        }
        lines.join("\n")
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
        speed,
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
        speed: speed.unwrap_or_else(|| {
            if current.speed == Speed::Fast
                && (current.program != Path::new(program)
                    || current.model != *model
                    || current.arguments != *arguments
                    || !environment.is_empty())
            {
                Speed::Inherit
            } else {
                current.speed
            }
        }),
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

pub(crate) fn uses_model_server(definition: &AgentDefinition) -> bool {
    Family::of(definition)
        .and_then(Family::options)
        .is_some_and(|options| options.inline_config.is_some())
}

fn check_choices(definition: &AgentDefinition) -> Result<()> {
    let choices = Family::of(definition).and_then(Family::options);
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
    let is_served = uses_model_server(definition);
    if let Some(model) = &definition.model {
        if is_served {
            return check_served_model(model);
        }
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
            !choices.efforts.is_empty() && crate::model_catalog::valid_model_id(effort),
            ErrorCode::InvalidArgument,
            || format!("{} does not have this effort level", definition.name),
        )?;
    }
    Ok(())
}

fn check_served_model(model: &str) -> Result<()> {
    require(
        !model.is_empty() && !model.contains('#') && !model.chars().any(is_hidden),
        ErrorCode::InvalidArgument,
        || {
            format!(
                "the model name {} is invalid",
                readable(&[model.to_owned()])
            )
        },
    )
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
