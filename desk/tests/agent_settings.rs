use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;

use flow_desk::agent_launch::AgentDefinition;
use flow_desk::agent_launch::{
    AgentChange, Choice, EnvironmentChange, LaunchReview, Permission, Review,
};
use flow_desk::agents::AgentRegistry;
use flow_desk::command_words::readable;
use flow_desk::language::Language;
use flow_desk::search_path::SearchPath;
use flow_desk::settings::SettingsFile;
use serde_json::{Value, json};
use tempfile::TempDir;

type TestResult = Result<(), Box<dyn Error>>;

struct Bench {
    home: TempDir,
    registry: AgentRegistry,
}

#[cfg(test)]
impl Bench {
    fn new(settings: &Value) -> Self {
        let home = TempDir::new().unwrap();
        let path = home.path().join("settings.json");
        fs::write(&path, settings.to_string()).unwrap();
        Self {
            registry: AgentRegistry::over(SettingsFile::new(path), SearchPath::inherited()),
            home,
        }
    }

    fn saved(&self) -> Value {
        serde_json::from_str(&fs::read_to_string(self.home.path().join("settings.json")).unwrap())
            .unwrap()
    }

    fn save(&self, change: AgentChange) -> flow_local::error::Result<LaunchReview> {
        let mut seen = None;
        self.registry.save_launch(&change, |review| {
            seen = Some(review.clone());
            true
        })?;
        Ok(seen.unwrap())
    }

    fn command(&self, name: &str) -> String {
        let list = self.registry.list().unwrap();
        let agent = list.agents.iter().find(|agent| agent.name == name).unwrap();
        agent.command_line.clone()
    }
}

#[cfg(test)]
fn agent(name: &str) -> AgentChange {
    AgentChange::Agent {
        name: name.to_owned(),
        program: name.to_owned(),
        model: None,
        speed: None,
        effort: None,
        permission: None,
        arguments: Vec::new(),
        environment: Vec::new(),
    }
}

#[cfg(test)]
fn with(change: AgentChange, edit: impl FnOnce(&mut Value)) -> AgentChange {
    let mut value = serde_json::to_value(change).unwrap();
    edit(&mut value);
    serde_json::from_value(value).unwrap()
}

#[test]
fn mặc_định_claude_nhận_cờ_hỏi_từng_lần_và_codex_theo_sandbox_của_desk() {
    let bench = Bench::new(&json!({}));
    assert_eq!(bench.command("claude"), "claude --permission-mode manual");
    assert_eq!(
        bench.command("codex"),
        "codex --sandbox read-only -c approval_policy=on-request -c approvals_reviewer=user"
    );
    assert_eq!(bench.registry.list().unwrap().permission, Permission::Ask);
}

#[test]
fn ba_mức_quyền_ra_đúng_cờ_của_từng_agent() {
    for (permission, claude, codex) in [
        (
            "ask",
            "claude --permission-mode manual",
            "codex --sandbox read-only -c approval_policy=on-request -c approvals_reviewer=user",
        ),
        (
            "auto",
            "claude --permission-mode auto",
            "codex --sandbox danger-full-access -c approval_policy=on-request -c approvals_reviewer=auto_review",
        ),
        (
            "full_access",
            "claude --dangerously-skip-permissions",
            "codex --sandbox danger-full-access --dangerously-bypass-approvals-and-sandbox",
        ),
    ] {
        let bench = Bench::new(&json!({ "agent_permission": permission }));
        assert_eq!(bench.command("claude"), claude);
        assert_eq!(bench.command("codex"), codex);
        let bench = Bench::new(&json!({}));
        for (name, expected) in [("claude", claude), ("codex", codex)] {
            if permission != "ask" {
                bench
                    .save(with(agent(name), |change| {
                        change["permission"] = json!(permission)
                    }))
                    .unwrap();
            }
            assert_eq!(bench.command(name), expected);
        }
    }
}

#[test]
fn quyền_riêng_của_agent_thắng_quyền_chung_và_agent_lạ_không_nhận_cờ() {
    let bench = Bench::new(&json!({
        "agent_permission": "full_access",
        "agents": [
            { "name": "claude", "program": "claude", "arguments": [], "provider": "Anthropic", "enabled": true, "permission": "ask" },
            { "name": "mine", "program": "/bin/echo", "arguments": ["hi there"], "provider": "local", "enabled": true },
        ],
    }));
    assert_eq!(bench.command("claude"), "claude --permission-mode manual");
    assert_eq!(bench.command("mine"), "/bin/echo 'hi there'");
    assert_eq!(
        bench.command("codex"),
        "codex --sandbox danger-full-access --dangerously-bypass-approvals-and-sandbox"
    );
}

#[test]
fn họ_agent_theo_tên_chương_trình_chứ_không_theo_tên_hay_nhà_cung_cấp() {
    let bench = Bench::new(&json!({
        "agents": [
            { "name": "review", "program": "/opt/bin/codex", "arguments": [], "provider": "x", "enabled": true },
            { "name": "imitation", "program": "/bin/echo", "arguments": [], "provider": "Anthropic", "enabled": true },
        ],
    }));
    let list = serde_json::to_value(bench.registry.list().unwrap()).unwrap();
    let families: Vec<(&str, &Value)> = list["agents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|agent| (agent["name"].as_str().unwrap(), &agent["family"]))
        .collect();
    assert_eq!(
        families,
        [
            ("review", &json!("codex")),
            ("imitation", &Value::Null),
            ("claude", &json!("claude")),
            ("codex", &json!("codex")),
            ("opencode", &json!("opencode")),
            ("agy", &json!("agy")),
        ]
    );
    assert!(list["agents"][1].get("family").is_some());
}

#[test]
fn model_và_mức_suy_luận_thành_cờ_đứng_trước_tham_số_người_dùng() {
    let bench = Bench::new(&json!({}));
    bench
        .save(with(agent("claude"), |change| {
            change["model"] = json!("opus");
            change["effort"] = json!("high");
            change["arguments"] = json!(["--add-dir", "/a b"]);
        }))
        .unwrap();
    assert_eq!(
        bench.command("claude"),
        "claude --permission-mode manual --model opus --effort high --add-dir '/a b'"
    );
    bench
        .save(with(agent("codex"), |change| {
            change["model"] = json!("gpt-6-sol");
            change["effort"] = json!("xhigh");
            change["permission"] = json!("auto");
        }))
        .unwrap();
    assert_eq!(
        bench.command("codex"),
        "codex --sandbox danger-full-access -c approval_policy=on-request -c approvals_reviewer=auto_review -m gpt-6-sol -c model_reasoning_effort=xhigh"
    );
}

#[test]
fn tham_số_đã_có_cờ_thì_không_thêm_cờ_nữa() {
    let cases: [(&str, &[&str]); 8] = [
        ("claude", &["--permission-mode", "plan"]),
        ("claude", &["--permission-mode=plan"]),
        ("claude", &["--allowedTools", "Bash"]),
        ("claude", &["--dangerously-skip-permissions"]),
        ("codex", &["-a", "never"]),
        ("codex", &["-anever"]),
        ("codex", &["-c", "approval_policy=never"]),
        ("codex", &["--full-auto"]),
    ];
    for (name, arguments) in cases {
        let bench = Bench::new(&json!({ "agent_permission": "full_access" }));
        bench
            .save(with(agent(name), |change| {
                change["arguments"] = json!(arguments)
            }))
            .unwrap();
        assert_eq!(
            bench.command(name),
            match name {
                "codex" => format!("codex --sandbox danger-full-access {}", arguments.join(" ")),
                _ => format!("{name} {}", arguments.join(" ")),
            }
        );
        let list = bench.registry.list().unwrap();
        let shown = list.agents.iter().find(|agent| agent.name == name).unwrap();
        assert_eq!(
            serde_json::to_value(&shown.capabilities).unwrap()["permissions"],
            json!([]),
            "{arguments:?}"
        );
        assert_eq!(
            shown.set_by_arguments,
            [Choice::Permission],
            "{arguments:?}"
        );
    }
    for arguments in [
        json!(["-c", "model_verbosity=low"]),
        json!(["--", "-a", "never"]),
    ] {
        let bench = Bench::new(&json!({ "agent_permission": "auto" }));
        bench
            .save(with(agent("codex"), |change| {
                change["arguments"] = arguments
            }))
            .unwrap();
        assert!(
            bench
                .command("codex")
                .starts_with("codex --sandbox danger-full-access -c approval_policy=on-request -c approvals_reviewer=auto_review ")
        );
    }
    let bench = Bench::new(&json!({}));
    bench
        .save(with(agent("codex"), |change| {
            change["model"] = json!("gpt-6-sol");
            change["effort"] = json!("low");
            change["arguments"] = json!(["--model=gpt-5.5", "-cmodel_reasoning_effort=high"]);
        }))
        .unwrap();
    assert_eq!(
        bench.command("codex"),
        "codex --sandbox read-only -c approval_policy=on-request -c approvals_reviewer=user --model=gpt-5.5 -cmodel_reasoning_effort=high"
    );
}

#[test]
fn chưa_xác_nhận_thì_không_ghi_gì_và_báo_lý_do() -> TestResult {
    let home = TempDir::new()?;
    let path = home.path().join("settings.json");
    let registry = AgentRegistry::over(SettingsFile::new(path.clone()), SearchPath::inherited());
    for change in [
        with(agent("claude"), |change| {
            change["arguments"] = json!(["--verbose"])
        }),
        AgentChange::AllAgents {
            permission: Permission::FullAccess,
        },
    ] {
        let mut asked = 0;
        let failure = registry
            .save_launch(&change, |_| {
                asked += 1;
                false
            })
            .err()
            .ok_or("the refused change was accepted")?;
        assert_eq!(asked, 1);
        assert!(failure.to_string().contains("not confirmed"), "{failure}");
        assert!(!path.exists());
    }
    Ok(())
}

#[test]
fn không_đổi_gì_thì_không_hỏi_và_không_ghi() -> TestResult {
    let home = TempDir::new()?;
    let path = home.path().join("settings.json");
    let registry = AgentRegistry::over(SettingsFile::new(path.clone()), SearchPath::inherited());
    registry.save_launch(&agent("claude"), |_| unreachable!())?;
    registry.save_launch(
        &AgentChange::AllAgents {
            permission: Permission::Ask,
        },
        |_| unreachable!(),
    )?;
    assert!(!path.exists());
    Ok(())
}

#[test]
fn hộp_xác_nhận_nêu_chương_trình_tham_số_và_chỉ_tên_biến() {
    let bench = Bench::new(&json!({}));
    let program = bench.home.path().join("claude");
    symlink("/bin/echo", &program).unwrap();
    let review = bench
        .save(with(agent("claude"), |change| {
            change["program"] = json!(program.to_string_lossy());
            change["permission"] = json!("full_access");
            change["arguments"] = json!(["--name", "a b"]);
            change["environment"] = json!([{ "name": "API_KEY", "value": "hunter2" }]);
        }))
        .unwrap();
    let text = review.text(Language::Vietnamese);
    assert!(
        text.contains(&format!(
            "{} --dangerously-skip-permissions --name 'a b'",
            program.display()
        )),
        "{text}"
    );
    assert!(text.contains("API_KEY"), "{text}");
    assert!(text.starts_with("Toàn quyền"), "{text}");
    assert!(!text.contains("hunter2"), "{text}");
    let english = review.text(Language::English);
    assert!(english.starts_with("Full access"), "{english}");
    assert_eq!(english.lines().count(), text.lines().count());
    assert!(!english.contains("hunter2"), "{english}");
    assert!(review.is_unrestricted());
    let listed = serde_json::to_string(&bench.registry.list().unwrap()).unwrap();
    assert!(listed.contains("API_KEY") && !listed.contains("hunter2"));
    assert_eq!(
        bench.saved()["agents"][0]["environment"]["API_KEY"],
        "hunter2"
    );
}

#[test]
fn cờ_toàn_quyền_gõ_tay_cũng_bị_cảnh_báo() {
    let bench = Bench::new(&json!({}));
    for (name, arguments) in [
        ("claude", json!(["--dangerously-skip-permissions"])),
        ("claude", json!(["--permission-mode", "bypassPermissions"])),
        ("claude", json!(["--permission-mode=bypassPermissions"])),
        ("codex", json!(["--yolo"])),
        ("codex", json!(["-anever"])),
        ("codex", json!(["-capproval_policy=never"])),
    ] {
        let review = bench
            .save(with(agent(name), |change| {
                change["arguments"] = arguments.clone()
            }))
            .unwrap();
        assert!(review.is_unrestricted(), "{arguments}");
    }
    let review = bench
        .save(with(agent("claude"), |change| {
            change["arguments"] = json!(["--verbose"])
        }))
        .unwrap();
    assert!(!review.is_unrestricted());
}

#[test]
fn đổi_quyền_chung_nêu_mọi_agent_bị_đổi() {
    let bench = Bench::new(&json!({
        "agents": [{ "name": "claude", "program": "claude", "arguments": [], "provider": "Anthropic", "enabled": true, "permission": "ask" }],
    }));
    let review = bench
        .save(AgentChange::AllAgents {
            permission: Permission::FullAccess,
        })
        .unwrap();
    let text = review.text(Language::Vietnamese);
    assert!(
        text.contains("codex --sandbox danger-full-access --dangerously-bypass"),
        "{text}"
    );
    assert!(!text.contains("claude"), "{text}");
    assert_eq!(bench.saved()["agent_permission"], "full_access");
    bench
        .save(AgentChange::AllAgents {
            permission: Permission::Ask,
        })
        .unwrap();
    assert!(bench.saved().get("agent_permission").is_none());
}

#[test]
fn chữ_ẩn_và_xuống_dòng_hiện_thành_mã_để_không_giấu_được_tham_số() {
    let hidden = [
        "a\nb",
        "\u{202e}abc",
        "x\u{200b}y",
        "\u{2028}",
        "\u{a0}",
        "\u{1b}[2K",
    ];
    for text in hidden {
        let shown = readable(&[text.to_owned()]);
        assert!(shown.contains("\\u{"), "{shown}");
        assert!(
            shown.chars().all(|character| !character.is_control()
                && !"\u{202e}\u{200b}\u{2028}\u{a0}".contains(character)),
            "{shown:?}"
        );
    }
    assert_eq!(
        readable(&["đổi tên".into(), "it's".into(), String::new()]),
        r"'đổi tên' 'it'\''s' ''"
    );
}

#[test]
fn cấu_hình_sai_bị_từ_chối_trước_khi_hỏi() {
    let bench = Bench::new(&json!({}));
    let refused = |name: &str, key: &str, value: Value| {
        let change = with(agent(name), |change| change[key] = value.clone());
        let failure = bench
            .registry
            .save_launch(&change, |_| panic!("asked for {key} {value}"));
        assert!(failure.is_err(), "{key} {value}");
    };
    for program in [
        "",
        "bin/claude",
        "../claude",
        "claude --yolo",
        "/no/such/program",
        "/",
        "a\0b",
    ] {
        refused("claude", "program", json!(program));
    }
    for model in ["", "--yolo", "a b", "a\nb"] {
        refused("claude", "model", json!(model));
    }
    refused("claude", "effort", json!("ultra"));
    refused("claude", "arguments", json!(["--effort", "invalid"]));
    refused(
        "codex",
        "arguments",
        json!(["-c", "model_reasoning_effort=invalid"]),
    );
    refused("codex", "effort", json!("high\" -c x"));
    refused("claude", "arguments", json!(["a\0b"]));
    refused("claude", "arguments", json!(["x".repeat(3000)]));
    for name in ["", "1A", "A B", "A=B", "FLOW_TERMINAL_SESSION\n"] {
        refused(
            "claude",
            "environment",
            json!([{ "name": name, "value": "1" }]),
        );
    }
    refused(
        "claude",
        "environment",
        json!([{ "name": "A", "value": "a\0" }]),
    );
    refused(
        "claude",
        "environment",
        json!([{ "name": "MISSING", "value": null }]),
    );
    let many: Vec<Value> = (0..200)
        .map(|index| json!({ "name": format!("LONG_NAME_{index:04}"), "value": "" }))
        .collect();
    refused("claude", "environment", json!(many));
    refused("nobody", "arguments", json!(["a"]));
    assert_eq!(bench.saved(), json!({}));
    let unknown = json!({ "kind": "agent", "name": "claude", "shell": "/bin/sh" });
    assert!(serde_json::from_value::<AgentChange>(unknown).is_err());
}

#[test]
fn biến_môi_trường_giữ_giá_trị_cũ_khi_trang_chỉ_gửi_tên() {
    let bench = Bench::new(&json!({
        "agents": [{ "name": "claude", "program": "claude", "arguments": [], "provider": "Anthropic", "enabled": true, "environment": { "OLD": "secret", "GONE": "x" } }],
    }));
    bench
        .save(with(
            agent("claude"),
            |change| {
                change["environment"] =
                    json!([{ "name": "OLD", "value": null }, { "name": "NEW", "value": "a=b" }])
            },
        ))
        .unwrap();
    assert_eq!(
        bench.saved()["agents"][0]["environment"],
        json!({ "OLD": "secret", "NEW": "a=b" })
    );
}

#[test]
fn lưu_cách_chạy_giữ_mọi_khoá_lạ_và_đặt_lại_hết_thì_trở_về_như_chưa_sửa() {
    let before = json!({
        "future": { "kept": [1, 2] },
        "interface": { "layout": 1 },
        "agents": [
            { "name": "claude", "program": "claude", "arguments": [], "provider": "Anthropic", "enabled": true, "note": "kept" },
            { "name": "two", "program": "/bin/sh", "arguments": [], "provider": "Example", "enabled": false },
        ],
    });
    let bench = Bench::new(&before);
    bench
        .save(with(agent("claude"), |change| {
            change["model"] = json!("opus");
        }))
        .unwrap();
    let mut expected = before.clone();
    expected["agents"][0]["model"] = json!("opus");
    assert_eq!(bench.saved(), expected);
    bench.save(agent("claude")).unwrap();
    assert_eq!(bench.saved(), before);
}

#[test]
fn tệp_cài_đặt_chỉ_chủ_máy_đọc_được_sau_khi_lưu() -> TestResult {
    let mode = |path: &Path| fs::metadata(path).map(|file| file.permissions().mode() & 0o777);
    let secret = with(agent("claude"), |change| {
        change["environment"] = json!([{ "name": "TOKEN", "value": "hunter2" }]);
    });

    let home = TempDir::new()?;
    let path = home.path().join("new/settings.json");
    AgentRegistry::over(SettingsFile::new(path.clone()), SearchPath::inherited())
        .save_launch(&secret, |_| true)?;
    assert_eq!(mode(&path)?, 0o600);

    let bench = Bench::new(&json!({ "future": 1 }));
    let path = bench.home.path().join("settings.json");
    let leftover = path.with_extension(format!("json.{}.tmp", std::process::id()));
    fs::write(&leftover, "left by a crash")?;
    for file in [&path, &leftover] {
        fs::set_permissions(file, fs::Permissions::from_mode(0o644))?;
    }
    bench.save(secret)?;
    assert_eq!(mode(&path)?, 0o600);
    assert_eq!(bench.saved()["future"], 1);
    assert_eq!(fs::read_dir(bench.home.path())?.count(), 1);
    Ok(())
}

#[test]
fn tệp_tạm_không_ghi_xuyên_qua_liên_kết_có_sẵn() -> TestResult {
    let bench = Bench::new(&json!({}));
    let path = bench.home.path().join("settings.json");
    let outside = TempDir::new()?;
    let target = outside.path().join("target");
    fs::write(&target, "kept")?;
    symlink(
        &target,
        path.with_extension(format!("json.{}.tmp", std::process::id())),
    )?;
    bench.save(with(agent("claude"), |change| {
        change["model"] = json!("opus");
    }))?;
    assert_eq!(fs::read_to_string(&target)?, "kept");
    assert!(fs::symlink_metadata(&path)?.is_file());
    Ok(())
}

#[test]
fn cài_đặt_đổi_trong_lúc_đang_hỏi_thì_không_ghi() {
    let bench = Bench::new(&json!({}));
    let change = with(agent("claude"), |change| change["model"] = json!("opus"));
    let failure = bench.registry.save_launch(&change, |_| {
        fs::write(
            bench.home.path().join("settings.json"),
            json!({ "agent_permission": "full_access" }).to_string(),
        )
        .unwrap();
        true
    });
    assert!(failure.err().unwrap().to_string().contains("changed while"));
    assert_eq!(bench.saved(), json!({ "agent_permission": "full_access" }));
}

#[test]
fn định_nghĩa_agent_cũ_không_có_mục_mới_vẫn_đọc_và_ghi_y_nguyên() -> TestResult {
    let old = json!({ "name": "x", "program": "/bin/sh", "arguments": ["-c", "a"], "provider": "p", "enabled": true });
    let definition: AgentDefinition = serde_json::from_value(old.clone())?;
    assert_eq!(serde_json::to_value(&definition)?, old);
    assert_eq!(definition.environment, BTreeMap::new());
    assert!(Path::new(&definition.program).is_absolute());
    let _ = EnvironmentChange {
        name: "A".into(),
        value: None,
    };
    Ok(())
}

#[test]
fn bí_danh_dùng_đúng_model_cờ_tiếp_tục_và_cách_nhận_mcp_của_chương_trình() {
    use flow_desk::agent_launch::{Family, Launch, choices_of};
    use flow_desk::mcp_connection::{McpConnection, Transport};
    use flow_desk::mcp_delivery::{BlockReason, block_reason};

    let connection = |transport| McpConnection::Url {
        url: "https://example.invalid".to_owned(),
        transport,
    };
    for (program, resumed, model, sse) in [
        (
            "/opt/bin/claude",
            &[
                "--resume",
                "session",
                "--permission-mode",
                "manual",
                "--search",
            ][..],
            "opus",
            None,
        ),
        (
            "/opt/bin/codex",
            &[
                "resume",
                "session",
                "--sandbox",
                "read-only",
                "-c",
                "approval_policy=on-request",
                "-c",
                "approvals_reviewer=user",
                "--search",
            ][..],
            "gpt-5.5",
            Some(BlockReason::EventStream),
        ),
    ] {
        let mut agent = AgentDefinition::new("review", Path::new(program), "local");
        agent.arguments.push("--search".to_owned());
        let family = Family::of(&agent).unwrap();
        assert_eq!(family.name(), program.rsplit('/').next().unwrap());
        assert!(agent.default_program().is_none());
        assert!(
            choices_of(&agent)
                .unwrap()
                .models
                .iter()
                .any(|id| id == model)
        );
        let launch = Launch::resuming(&agent, Permission::Ask, "session").unwrap();
        assert_eq!(launch.arguments, resumed);
        assert_eq!(
            block_reason(Some(family), &connection(Transport::Http)),
            None
        );
        assert_eq!(block_reason(Some(family), &connection(Transport::Sse)), sse);
    }
    let agent = AgentDefinition::new("claude", Path::new("/opt/bin/custom"), "Anthropic");
    assert!(choices_of(&agent).is_none());
    assert!(Launch::resuming(&agent, Permission::Ask, "session").is_err());
    assert_eq!(
        block_reason(Family::of(&agent), &connection(Transport::Http)),
        Some(BlockReason::NoServerFlag)
    );
}

#[test]
fn sandbox_của_codex_do_desk_giữ_và_không_bị_báo_toàn_quyền() {
    for (permission, sandbox) in [
        ("ask", "--sandbox read-only"),
        ("auto", "--sandbox danger-full-access"),
    ] {
        let bench = Bench::new(&json!({ "agent_permission": permission }));
        let expected = bench.command("codex");
        for (typed, dropped) in [
            (json!([]), vec![]),
            (json!(["-s", "workspace-write"]), vec!["-s workspace-write"]),
            (
                json!(["--sandbox=danger-full-access", "-sworkspace-write"]),
                vec!["--sandbox=danger-full-access", "-sworkspace-write"],
            ),
        ] {
            let change = with(agent("codex"), |change| change["arguments"] = typed.clone());
            if !dropped.is_empty() {
                let review = bench.save(change).unwrap();
                let text = review.text(Language::Vietnamese);
                assert!(!review.is_unrestricted(), "{text}");
                assert!(text.contains("Sandbox do Desk giữ"), "{text}");
                assert!(dropped.iter().all(|word| text.contains(word)), "{text}");
            }
            assert_eq!(bench.command("codex"), expected);
            let listed = serde_json::to_value(bench.registry.list().unwrap()).unwrap();
            let codex = listed["agents"]
                .as_array()
                .unwrap()
                .iter()
                .find(|agent| agent["name"] == "codex")
                .unwrap();
            assert_eq!(codex["is_unrestricted"], false, "{typed}");
            assert_eq!(codex["desk_sandbox"], sandbox);
            assert_eq!(codex["dropped_arguments"], json!(dropped));
            assert_eq!(codex["set_by_arguments"], json!([]));
        }
    }
}

#[test]
fn cờ_tự_duyệt_gõ_tay_của_codex_được_đổi_vì_không_đi_cùng_cờ_sandbox() {
    for flag in ["--approve-for-me", "--not-so-yolo"] {
        let bench = Bench::new(&json!({ "agent_permission": "auto" }));
        bench
            .save(with(agent("codex"), |change| {
                change["arguments"] = json!([flag, "--search", "--", flag])
            }))
            .unwrap();
        assert_eq!(
            bench.command("codex"),
            format!(
                "codex --sandbox danger-full-access -c approval_policy=on-request -c approvals_reviewer=auto_review --search -- {flag}"
            )
        );
    }
}

#[test]
fn hai_desk_cùng_ghi_cài_đặt_thì_không_mất_thay_đổi_của_nhau() {
    let home = TempDir::new().unwrap();
    let path = home.path().join("settings.json");
    let desks = [(); 2].map(|()| SettingsFile::new(path.clone()));
    std::thread::scope(|scope| {
        for (desk, settings) in desks.iter().enumerate() {
            scope.spawn(move || {
                for round in 0..60 {
                    settings
                        .change(|all| {
                            all.insert(format!("{desk}-{round}"), round.into());
                            Ok(())
                        })
                        .unwrap();
                }
            });
        }
    });
    assert_eq!(desks[0].read().unwrap().len(), 120);
}
