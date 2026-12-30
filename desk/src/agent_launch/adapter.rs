use std::path::{Path, PathBuf};

use flow_local::runtime::LoopbackEndpoint;
use flow_local::transcripts::Source;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{AgentChoices, CliOption, Permission, agy, claude, codex, opencode};
use crate::agent_launch::AgentDefinition;
use crate::agent_version::AgentVersion;

const LOCAL_PROVIDERS: [&str; 2] = ["local", "tại máy"];

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Family {
    Claude,
    Codex,
    Opencode,
    Agy,
    #[cfg(test)]
    Sample,
    #[cfg(test)]
    Trial,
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

    pub(crate) fn chosen(&self, value: Option<PathBuf>, home: &Path) -> PathBuf {
        value
            .filter(|folder| !folder.as_os_str().is_empty())
            .map_or_else(|| home.join(self.folder), |folder| folder.join(self.inside))
    }
}

pub(crate) struct LaterHook {
    pub name: &'static str,
    pub since: AgentVersion,
}

#[derive(Clone, Copy)]
pub(crate) enum ModelProbe {
    Program {
        variable: &'static str,
        run: crate::model_catalog::ProgramProbe,
    },
    ModelServer,
}

pub(crate) struct Adapter {
    pub program: &'static str,
    pub default_provider: Option<&'static str>,
    pub(super) options: Option<LaunchOptions>,
    pub hook_file: Option<&'static str>,
    pub failure_hook: Option<&'static str>,
    pub interrupt_hook: Option<LaterHook>,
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
    #[cfg(test)]
    pub(crate) fn supports_resume(self) -> bool {
        self.adapter().resume.is_some()
    }

    pub(crate) const ALL: &'static [Self] = &[
        Self::Claude,
        Self::Codex,
        Self::Opencode,
        Self::Agy,
        #[cfg(test)]
        Self::Sample,
        #[cfg(test)]
        Self::Trial,
    ];

    pub(crate) fn adapter(self) -> &'static Adapter {
        match self {
            Self::Claude => &claude::ADAPTER,
            Self::Codex => &codex::ADAPTER,
            Self::Opencode => &opencode::ADAPTER,
            Self::Agy => &agy::ADAPTER,
            #[cfg(test)]
            Self::Sample => &tests::SAMPLE,
            #[cfg(test)]
            Self::Trial => &compatibility::TRIAL,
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

    pub(crate) fn hooked() -> impl Iterator<Item = Self> {
        let families = Self::ALL.iter().copied();
        families.filter(|family| family.adapter().hook_file.is_some())
    }

    pub(crate) fn hook_file(self, chosen: Option<PathBuf>, home: &Path) -> Option<PathBuf> {
        let adapter = self.adapter();
        let folder = adapter.state.first()?.chosen(chosen, home);
        Some(folder.join(adapter.hook_file?))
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
mod compatibility {
    use super::{Adapter, Family, LaunchOptions, Override};
    use crate::agent_launch::{AgentDefinition, AgentSettings};
    use crate::agent_launch::{Choice, Launch, Permission, Speed, choices_of};
    use std::path::Path;

    pub(super) const TRIAL: Adapter = Adapter {
        program: "trial-cli",
        options: Some(LaunchOptions {
            models: &["unit", "unit-pro"],
            efforts: &[],
            ask: &["--guard", "ask"],
            auto: &["--guard", "auto"],
            full_access: &["--guard", "full"],
            model: |id| vec![format!("--engine={id}")],
            effort: |_| Vec::new(),
            classify: |option| match option.name {
                "--engine" => Override::Model(option.value),
                "--guard" => Override::Permission,
                _ => Override::Other,
            },
            speed: None,
            is_unrestricted: |option| option.name == "--guard" && option.value == Some("full"),
            desk_sandbox: None,
            inline_config: None,
        }),
        resume: Some(|id| vec![format!("--continue={id}")]),
        mcp: None,
        ..super::tests::SAMPLE
    };

    #[test]
    fn mọi_adapter_giữ_lựa_chọn_và_quyền_khi_tiếp_tục_hoặc_báo_rõ_lỗi() {
        let id = "11111111-2222-4333-8444-555555555555";
        for &family in Family::ALL {
            let adapter = family.adapter();
            let mut agent = AgentDefinition::new("alias", Path::new(family.name()), "local");
            assert_eq!(Family::of(&agent), Some(family));
            let flags = adapter.options.as_ref();
            let models = flags.map_or(&[][..], |options| options.models);
            let efforts = flags.map_or(&[][..], |options| options.efforts);
            for model in std::iter::once(None).chain(models.iter().copied().map(Some)) {
                agent.model = model.map(str::to_owned);
                for effort in std::iter::once(None).chain(efforts.iter().copied().map(Some)) {
                    agent.effort = effort.map(str::to_owned);
                    for permission in [Permission::Ask, Permission::Auto, Permission::FullAccess] {
                        check_resume(family, &agent, permission, id);
                    }
                }
            }
        }
    }

    fn check_resume(family: Family, agent: &AgentDefinition, permission: Permission, id: &str) {
        use flow_local::error::ErrorCode;
        let adapter = family.adapter();
        let flags = adapter.options.as_ref();
        let model = agent.model.as_deref();
        let effort = agent.effort.as_deref();
        let fresh = Launch::of(agent, permission);
        let context = format!("{family:?} {model:?} {effort:?} {permission:?}");
        assert_eq!(fresh.selection.model, agent.model, "{context}");
        assert_eq!(fresh.selection.effort, agent.effort, "{context}");
        assert_eq!(
            fresh.selection.permission,
            flags.map(|_| permission),
            "{context}"
        );
        assert_eq!(
            fresh.is_unrestricted,
            flags.is_some() && permission == Permission::FullAccess,
            "{context}"
        );
        for (choice, value) in [(Choice::Model, model), (Choice::Effort, effort)] {
            if let Some(value) = value {
                assert!(
                    fresh
                        .added
                        .iter()
                        .any(|entry| entry.choice == choice && entry.text.contains(value)),
                    "{context} {choice:?}"
                );
            }
        }
        let result = Launch::resuming(agent, permission, id);
        if adapter.resume.is_none() {
            let err = result.err().expect("unsupported resume must fail");
            assert_eq!(err.code, ErrorCode::InvalidArgument, "{context}");
            assert!(err.to_string().contains(family.name()), "{context}");
            return;
        }
        let resumed = result.unwrap();
        assert_eq!(resumed.program, fresh.program, "{context}");
        assert_eq!(resumed.is_unrestricted, fresh.is_unrestricted, "{context}");
        assert_eq!(resumed.environment, fresh.environment, "{context}");
        assert_eq!(
            resumed.config.as_ref().map(|config| config.summary()),
            fresh.config.as_ref().map(|config| config.summary()),
            "{context}"
        );
        assert_eq!(
            serde_json::to_value(&resumed.selection).unwrap(),
            serde_json::to_value(&fresh.selection).unwrap(),
            "{context}"
        );
        let prefix = resumed
            .arguments
            .strip_suffix(fresh.arguments.as_slice())
            .expect("resume must preserve launch arguments");
        assert_eq!(
            prefix
                .iter()
                .map(|arg| arg.matches(id).count())
                .sum::<usize>(),
            1,
            "{context}"
        );
    }

    #[test]
    fn mọi_cli_chỉ_cung_cấp_lựa_chọn_và_mcp_theo_khai_báo() {
        let command = crate::mcp_connection::McpConnection::Command {
            program: "fixture".into(),
            arguments: vec![],
        };
        for &family in Family::ALL {
            let mut agent = AgentDefinition::new("alias", Path::new(family.name()), "local");
            let adapter = family.adapter();
            let choices = choices_of(&agent);
            assert_eq!(choices.is_some(), adapter.options.is_some(), "{family:?}");
            if let (Some(choices), Some(options)) = (choices, &adapter.options) {
                assert_eq!(choices.models, options.models, "{family:?}");
                assert_eq!(choices.efforts, options.efforts, "{family:?}");
                agent.model = choices.models.first().cloned();
            }
            assert_eq!(
                crate::mcp_delivery::block_reason(Some(family), &command).is_none(),
                adapter.mcp.is_some(),
                "{family:?}"
            );
            for permission in [Permission::Ask, Permission::Auto, Permission::FullAccess] {
                let launch = Launch::of(&agent, permission);
                assert_eq!(
                    launch.selection.permission,
                    adapter.options.as_ref().map(|_| permission),
                    "{family:?}"
                );
                assert_eq!(launch.selection.model, agent.model, "{family:?}");
                assert_eq!(
                    launch.selection.model_origin,
                    crate::agent_launch::Origin::Requested,
                    "{family:?}"
                );
                assert!(launch.selection.check(&agent, None).is_ok(), "{family:?}");
            }
            agent.speed = Speed::Standard;
            assert_eq!(
                Launch::of(&agent, Permission::Ask)
                    .selection
                    .check(&agent, None)
                    .is_ok(),
                adapter
                    .options
                    .as_ref()
                    .is_some_and(|flags| flags.speed.is_some()),
                "{family:?}"
            );
            agent.speed = Speed::Fast;
            assert!(
                Launch::of(&agent, Permission::Ask)
                    .selection
                    .check(&agent, None)
                    .is_err(),
                "{family:?}"
            );
        }
    }

    #[test]
    fn cli_thử_nghiệm_tôn_trọng_cờ_nhập_tay_khi_tiếp_tục_phiên() {
        assert!(
            AgentSettings::default()
                .definitions()
                .iter()
                .all(|item| Family::of(item) != Some(Family::Trial))
        );
        let mut agent = AgentDefinition::new("alias", Path::new(TRIAL.program), "local");
        agent.model = Some("unit".into());
        agent.arguments = vec!["--engine=unit-pro".into(), "--guard=full".into()];
        let launch = Launch::resuming(&agent, Permission::Ask, "abc").unwrap();
        assert_eq!(
            launch.arguments,
            ["--continue=abc", "--engine=unit-pro", "--guard=full"]
        );
        assert_eq!(launch.selection.model.as_deref(), Some("unit-pro"));
        assert_eq!(launch.selection.permission, None);
        assert_eq!(launch.set_by_arguments, [Choice::Permission, Choice::Model]);
        assert!(launch.is_unrestricted);
        agent.effort = Some("medium".into());
        assert!(
            Launch::of(&agent, Permission::Ask)
                .selection
                .check(&agent, None)
                .is_err()
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn cli_thử_nghiệm_nhận_đúng_từng_đối_số_qua_pty() -> Result<(), Box<dyn std::error::Error>> {
        use crate::agents::AgentSupervisor;
        use std::{fs, os::unix::fs::PermissionsExt, sync::Arc, time::Duration};

        let temp = tempfile::tempdir()?;
        let root = temp.path().canonicalize()?;
        let program = root.join(TRIAL.program);
        fs::write(
            &program,
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > received\nprintf READY\nexec /bin/sleep 15\n",
        )?;
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755))?;
        let mut agent = AgentDefinition::new("alias", &program, "local");
        agent.enabled = true;
        agent.model = Some("unit".into());
        agent.arguments = vec!["--".into(), "--guard=full".into(), "two words".into()];
        let pty = Arc::new(flow_terminal::Supervisor::new(16384));
        let supervisor =
            AgentSupervisor::with_hook_state(Arc::clone(&pty), root.join("events.jsonl"));
        agent.speed = Speed::Fast;
        assert!(supervisor.start(&agent, "main".into(), &root).is_err());
        assert!(supervisor.list().is_empty());
        agent.speed = Speed::Inherit;
        let id = supervisor.start(&agent, "main".into(), &root)?;
        pty.terminal(id)?
            .read_until(b"READY", Duration::from_secs(10))?;
        let info = supervisor.session(id).unwrap();
        supervisor.stop(id)?;
        supervisor.forget(id)?;
        assert!(supervisor.list().is_empty());
        assert_eq!(info.family, Some(Family::Trial));
        assert_eq!(info.selection.model, agent.model);
        assert_eq!(info.selection.permission, Some(Permission::Ask));
        assert_eq!(
            fs::read_to_string(root.join("received"))?,
            "--guard\nask\n--engine=unit\n--\n--guard=full\ntwo words\n"
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::fs;
    use std::path::Path;

    use flow_local::error::ErrorCode;

    use super::{Adapter, Family, McpDelivery, Network};
    use crate::agent_launch::{AgentDefinition, AgentSettings};
    use crate::agent_launch::{Launch, Permission, choices_of};
    use crate::agent_mcp_config::{OwnServers, plan_removal, read_family};
    use crate::mcp_connection::McpConnection;
    use crate::mcp_delivery::{block_reason, deliver};
    use crate::mcp_paste::ServerDraft;

    pub(super) const SAMPLE: Adapter = Adapter {
        program: "sample-mcp",
        default_provider: None,
        options: None,
        hook_file: None,
        failure_hook: None,
        interrupt_hook: None,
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
            (Family::Agy, (false, false, false)),
        ] {
            let agent = AgentDefinition::new("alias", Path::new(family.name()), "custom");
            let adapter = Family::of(&agent).unwrap().adapter();
            let options = adapter.options.as_ref().unwrap();
            assert!(adapter.probe.is_some());
            assert!(adapter.resume.is_some());
            assert_eq!(adapter.mcp.is_some(), family != Family::Agy);
            let has_effort = !options.efforts.is_empty();
            let has_speed = options.speed.is_some();
            let has_hooks = adapter.hook_file.is_some();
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
        assert!(family.adapter().hook_file.is_none());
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
