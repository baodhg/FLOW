use std::path::Path;

use flow_local::runtime::LoopbackEndpoint;
use flow_local::transcripts::Source;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{AgentChoices, CliOption, Permission, claude, codex, opencode};
use crate::agents::AgentDefinition;

const LOCAL_PROVIDERS: [&str; 2] = ["local", "tại máy"];

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Family {
    Claude,
    Codex,
    Opencode,
    #[cfg(test)]
    Sample,
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum McpDelivery {
    JsonFile { flag: &'static str },
    TomlOverrides,
    InlineConfig,
}

#[derive(Clone, Copy)]
pub(crate) enum McpConfig {
    Json(&'static str),
    Toml(&'static str),
}

impl McpConfig {
    pub(crate) fn path(self) -> &'static str {
        match self {
            Self::Json(path) | Self::Toml(path) => path,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Network {
    Cloud,
    Local,
}

impl Network {
    pub(crate) fn of(definition: &AgentDefinition) -> Self {
        let provider = definition.provider.trim().to_lowercase();
        if LOCAL_PROVIDERS.contains(&provider.as_str()) {
            return Self::Local;
        }
        Family::of(definition).map_or(Self::Cloud, |family| family.adapter().network)
    }
}

pub(crate) struct StateFolder {
    pub variable: &'static str,
    pub inside: &'static str,
    pub folder: &'static str,
    pub is_writable: bool,
    pub home_prefixes: &'static [&'static str],
    pub read_only: &'static [&'static str],
    pub temporary_variable: Option<&'static str>,
}

impl StateFolder {
    pub(super) const WRITABLE: Self = Self {
        variable: "",
        inside: "",
        folder: "",
        is_writable: true,
        home_prefixes: &[],
        read_only: &[],
        temporary_variable: None,
    };
}

#[derive(Clone, Copy)]
pub(crate) enum ModelProbe {
    Program(fn(&Path) -> Result<Vec<crate::model_catalog::ModelOption>, String>),
    ModelServer,
}

pub(crate) struct Adapter {
    pub program: &'static str,
    pub default_provider: Option<&'static str>,
    pub(super) options: Option<LaunchOptions>,
    pub hook_path: Option<&'static str>,
    pub probe: Option<ModelProbe>,
    pub(super) resume: Option<fn(&str) -> Vec<String>>,
    pub mcp: Option<McpDelivery>,
    pub config: Option<McpConfig>,
    pub history: Option<Source>,
    pub usage: Option<Source>,
    pub network: Network,
    pub state: &'static [StateFolder],
}

pub(super) struct SpeedOptions {
    pub supports_fast: fn(&crate::model_catalog::ModelOption) -> bool,
    pub arguments: fn(bool) -> Vec<String>,
}

pub(super) enum Override<'a> {
    Permission,
    Model(Option<&'a str>),
    Effort(Option<&'a str>),
    Speed,
    Settings,
    Profile,
    Other,
}

pub(super) struct LaunchOptions {
    pub models: &'static [&'static str],
    pub efforts: &'static [&'static str],
    pub ask: &'static [&'static str],
    pub auto: &'static [&'static str],
    pub full_access: &'static [&'static str],
    pub model: fn(&str) -> Vec<String>,
    pub effort: fn(&str) -> Vec<String>,
    pub classify: for<'a> fn(CliOption<'a>) -> Override<'a>,
    pub speed: Option<SpeedOptions>,
    pub is_unrestricted: fn(&CliOption<'_>) -> bool,
    pub desk_sandbox: Option<DeskSandbox>,
    pub inline_config: Option<InlineConfig>,
}

pub(super) struct InlineConfig {
    pub check_permissions:
        fn(&std::collections::BTreeMap<String, String>) -> flow_local::error::Result<()>,
    pub variable: &'static str,
    pub environment: &'static [(&'static str, &'static str)],
    pub ignored_project_files: &'static [&'static str],
    pub permission: fn(Permission) -> Value,
    pub settings: fn(Value, LoopbackEndpoint, &str) -> Value,
}

pub(super) struct DeskSandbox {
    pub arguments: fn(Permission) -> &'static [&'static str],
    pub fit: fn(&[String]) -> FittedArguments,
}

#[derive(Default)]
pub(super) struct FittedArguments {
    pub kept: Vec<String>,
    pub dropped: Vec<String>,
}

impl LaunchOptions {
    pub(super) fn choices(&self) -> AgentChoices {
        AgentChoices {
            model_options: Vec::new(),
            models: self.models.iter().copied().map(str::to_owned).collect(),
            efforts: self.efforts,
        }
    }

    pub(super) fn permission_arguments(&self, permission: Permission) -> &'static [&'static str] {
        match permission {
            Permission::Ask => self.ask,
            Permission::Auto => self.auto,
            Permission::FullAccess => self.full_access,
        }
    }
}

impl Family {
    pub(crate) const ALL: &'static [Self] = &[
        Self::Claude,
        Self::Codex,
        Self::Opencode,
        #[cfg(test)]
        Self::Sample,
    ];

    pub(crate) fn adapter(self) -> &'static Adapter {
        match self {
            Self::Claude => &claude::ADAPTER,
            Self::Codex => &codex::ADAPTER,
            Self::Opencode => &opencode::ADAPTER,
            #[cfg(test)]
            Self::Sample => &tests::SAMPLE,
        }
    }

    pub fn of(definition: &AgentDefinition) -> Option<Self> {
        let program = definition.program.file_name()?;
        Self::ALL
            .iter()
            .copied()
            .find(|family| program == family.name())
    }

    pub fn name(self) -> &'static str {
        self.adapter().program
    }

    pub(crate) fn defaults() -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::ALL.iter().filter_map(|family| {
            let adapter = family.adapter();
            Some((adapter.program, adapter.default_provider?))
        })
    }

    pub(crate) fn hook_configs() -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::ALL.iter().filter_map(|family| {
            let adapter = family.adapter();
            Some((adapter.program, adapter.hook_path?))
        })
    }

    pub(crate) fn mcp_delivery(self) -> Option<McpDelivery> {
        self.adapter().mcp
    }

    pub(crate) fn state(self) -> &'static [StateFolder] {
        self.adapter().state
    }

    pub(crate) fn history_sources() -> impl Iterator<Item = Source> {
        Self::ALL
            .iter()
            .filter_map(|family| family.adapter().history)
    }

    pub(crate) fn usage_sources() -> impl Iterator<Item = Source> {
        Self::ALL.iter().filter_map(|family| family.adapter().usage)
    }

    pub(super) fn options(self) -> Option<&'static LaunchOptions> {
        self.adapter().options.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::fs;
    use std::path::Path;

    use flow_local::error::ErrorCode;

    use super::{Adapter, Family, McpDelivery, Network};
    use crate::agent_launch::{Launch, Permission, choices_of};
    use crate::agent_mcp_config::{OwnServers, plan_removal, read_family};
    use crate::agents::{AgentDefinition, AgentSettings};
    use crate::mcp_connection::McpConnection;
    use crate::mcp_delivery::{block_reason, deliver};
    use crate::mcp_paste::ServerDraft;

    pub(super) const SAMPLE: Adapter = Adapter {
        program: "sample-mcp",
        default_provider: None,
        options: None,
        hook_path: None,
        probe: None,
        resume: None,
        mcp: Some(McpDelivery::JsonFile { flag: "--tools" }),
        config: None,
        history: None,
        usage: None,
        network: Network::Local,
        state: &[],
    };

    #[test]
    fn mỗi_cli_nhận_diện_được_theo_tên_chương_trình_và_không_trùng_nhau() {
        let mut programs = BTreeSet::new();
        for &family in Family::ALL {
            let program = family.name();
            assert!(programs.insert(program), "{program}");
            let agent = AgentDefinition::new("alias", Path::new(program), "local");
            assert_eq!(Family::of(&agent), Some(family));
            let adapter = family.adapter();
            assert!(
                adapter.probe.is_none() || adapter.options.is_some(),
                "{program}"
            );
            assert_eq!(
                Launch::resuming(&agent, Permission::Ask, "session").is_ok(),
                adapter.resume.is_some()
            );
        }
    }

    #[test]
    fn năng_lực_của_cli_độc_lập_với_tên_hiển_thị_và_nhà_cung_cấp() {
        for (family, expected) in [
            (Family::Claude, (true, true, true)),
            (Family::Codex, (true, true, true)),
            (Family::Opencode, (false, false, false)),
        ] {
            let agent = AgentDefinition::new("alias", Path::new(family.name()), "custom");
            let adapter = Family::of(&agent).unwrap().adapter();
            let options = adapter.options.as_ref().unwrap();
            assert!(adapter.probe.is_some());
            assert!(adapter.resume.is_some());
            assert!(adapter.mcp.is_some());
            let has_effort = !options.efforts.is_empty();
            let has_speed = options.speed.is_some();
            let has_hooks = adapter.hook_path.is_some();
            assert_eq!((has_effort, has_speed, has_hooks), expected, "{family:?}");
        }
        let custom = AgentDefinition::new("claude", Path::new("custom"), "Anthropic");
        assert!(Family::of(&custom).is_none());
    }

    #[test]
    fn agent_chỉ_nhận_mcp_không_tự_có_cờ_quyền_model_lịch_sử_hay_tệp_cấu_hình() {
        let mut agent = AgentDefinition::new("review", Path::new("sample-mcp"), "local");
        agent.arguments.push("review".to_owned());
        let family = Family::of(&agent).expect("the test adapter should be registered");
        assert!(
            AgentSettings::default()
                .definitions()
                .iter()
                .all(|item| item.name != family.name())
        );
        assert!(family.adapter().probe.is_none());
        assert!(family.adapter().hook_path.is_none());
        assert!(family.adapter().config.is_none());
        assert!(choices_of(&agent).is_none());
        assert!(Launch::resuming(&agent, Permission::Ask, "session").is_err());
        let mut launch = Launch::of(&agent, Permission::FullAccess);
        assert_eq!(launch.arguments, ["review"]);
        assert!(!launch.is_unrestricted);
        let server = ServerDraft {
            name: "docs".to_owned(),
            connection: McpConnection::Command {
                program: "fixture".to_owned(),
                arguments: vec![],
            },
            environment: Default::default(),
            headers: Default::default(),
        };
        assert_eq!(block_reason(Some(family), &server.connection), None);
        let home = tempfile::tempdir().unwrap();
        fs::write(
            home.path().join(".claude.json"),
            r#"{"mcpServers":{"docs":{"command":"fixture"}}}"#,
        )
        .unwrap();
        fs::create_dir(home.path().join(".codex")).unwrap();
        fs::write(
            home.path().join(".codex/config.toml"),
            r#"[mcp_servers.docs]
command = "fixture"
"#,
        )
        .unwrap();
        let mut own = OwnServers::default();
        read_family(home.path(), family, &mut own);
        assert!(own.servers.is_empty() && own.unread.is_empty());
        let refused = plan_removal(home.path(), family, "docs").err().unwrap();
        assert_eq!(refused.code, ErrorCode::InvalidArgument);
        let file = deliver(
            &mut launch,
            family,
            &[server],
            &BTreeSet::new(),
            home.path(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            launch.arguments,
            [
                format!("--tools={}", file.path().display()),
                "review".to_owned()
            ]
        );
        assert!(file.path().exists());
    }

    #[test]
    fn nguồn_thống_kê_và_lịch_sử_được_khai_báo_độc_lập() {
        use flow_local::agent_usage::AgentUsage;
        use flow_local::past_sessions::PastSessions;
        use flow_local::transcripts::Source;
        let home = tempfile::tempdir().unwrap();
        let sample = Adapter {
            usage: Some(Source::Codex),
            ..SAMPLE
        };
        let history = PastSessions::with_sources(home.path().into(), sample.history);
        assert!(history.list(&[], "", true).unwrap().sources.is_empty());
        let mut usage = AgentUsage::with_sources(home.path().into(), sample.usage);
        let report = usage.read(&[], &[]);
        assert_eq!(report.sources.len(), 1);
        assert_eq!(report.sources[0].agent, "codex");
        assert!(!report.sources[0].enabled);
        assert!(sample.resume.is_none());

        let archive = Adapter {
            history: Some(Source::Claude),
            ..SAMPLE
        };
        let history = PastSessions::with_sources(home.path().into(), archive.history);
        let list = history.list(&[], "", true).unwrap();
        assert_eq!(list.sources.len(), 1);
        assert_eq!(list.sources[0].agent, "claude");
        let mut usage = AgentUsage::with_sources(home.path().into(), archive.usage);
        assert!(usage.read(&Source::ALL, &[]).sources.is_empty());
    }

    #[test]
    fn nguồn_của_từng_năng_lực_khớp_với_cli_đăng_ký() {
        use flow_local::transcripts::Source;

        assert_eq!(
            Family::history_sources().collect::<Vec<_>>(),
            [Source::Claude, Source::Codex]
        );
        assert_eq!(
            Family::usage_sources().collect::<Vec<_>>(),
            [Source::Claude, Source::Codex]
        );
        for &family in Family::ALL {
            let adapter = family.adapter();
            for source in adapter.history.into_iter().chain(adapter.usage) {
                assert_eq!(source.agent(), family.name());
            }
        }
    }
}
