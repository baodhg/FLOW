use flow_desk::agents::AgentRegistry;
use flow_desk::model_catalog::{
    claude_arguments, codex_arguments, parse_claude_models, parse_codex_models, run_claude,
    run_codex,
};
use flow_desk::search_path::SearchPath;
use flow_desk::settings::SettingsFile;
use serde_json::json;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::thread;
use std::time::{Duration, Instant};
use tempfile::TempDir;

#[test]
fn agent_khac_bao_khong_ho_tro_va_giu_danh_sach_co_san() {
    let home = TempDir::new().unwrap();
    let settings = home.path().join("settings.json");
    fs::write(
        &settings,
        json!({
            "agents": [{
                "name": "mine",
                "program": "/bin/echo",
                "arguments": [],
                "provider": "local",
                "enabled": false
            }]
        })
        .to_string(),
    )
    .unwrap();
    let registry = AgentRegistry::over(SettingsFile::new(settings), SearchPath::inherited());
    let listed = registry.refresh_model_catalog("mine").unwrap();
    assert_eq!(
        listed.agents[0].model_catalog_error.as_deref(),
        Some("model discovery is not supported for this agent")
    );
    assert_eq!(listed.agents[0].model_catalog_source, "FLOW built-in");
    assert_eq!(listed.agents[0].model_catalog_refreshed_at_ms, None);
}

#[test]
fn ten_agent_claude_khong_duoc_doi_chieu_khi_ten_tep_chuong_trinh_khac() {
    let home = TempDir::new().unwrap();
    let settings = home.path().join("settings.json");
    fs::write(
        &settings,
        json!({
            "agents": [{
                "name": "claude",
                "program": "/bin/echo",
                "arguments": [],
                "provider": "local",
                "enabled": false
            }]
        })
        .to_string(),
    )
    .unwrap();
    let registry = AgentRegistry::over(SettingsFile::new(settings), SearchPath::inherited());
    let listed = registry.refresh_model_catalog("claude").unwrap();
    assert_eq!(
        listed.agents[0].model_catalog_error.as_deref(),
        Some("model discovery is not supported for this agent")
    );
    assert_eq!(listed.agents[0].model_catalog_source, "FLOW built-in");
    assert!(listed.agents[0].choices.is_none());
    let caps = &serde_json::to_value(&listed.agents[0]).unwrap()["capabilities"];
    assert_eq!(caps["permissions"], json!([]));
    assert_eq!(caps["discovery"], "none");
    assert_eq!(caps["resume"], false);
}

#[test]
fn probe_claude_dung_lenh_listing_co_dinh() {
    assert_eq!(
        claude_arguments(),
        [
            "-p",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
            "--strict-mcp-config",
            "--settings",
            "{\"disableAllHooks\":true}"
        ]
    );
}

#[test]
fn probe_codex_dung_lenh_listing_co_dinh() {
    assert_eq!(
        codex_arguments(),
        [
            "-c",
            "approval_policy=on-request",
            "-c",
            "features.plugins=false",
            "app-server"
        ]
    );
}

#[test]
fn danh_sach_claude_chi_nhan_model_hop_le_tu_control_response() {
    let output = concat!(
        "{\"type\":\"control_response\",\"response\":{\"subtype\":\"success\",\"response\":{\"models\":[",
        "{\"value\":\"opus\",\"displayName\":\"Opus\"},",
        "{\"value\":\"\",\"displayName\":\"Invalid\"}]}}}\n"
    );
    assert_eq!(parse_claude_models(output), ["opus"]);
}

#[test]
fn danh_sach_codex_chi_nhan_model_tu_model_list_response() {
    let output = concat!(
        "{\"id\":2,\"result\":{\"data\":[",
        "{\"id\":\"gpt-test\",\"model\":\"gpt-test\",\"displayName\":\"GPT Test\"}]}}\n"
    );
    assert_eq!(parse_codex_models(output), ["gpt-test"]);
}

#[test]
fn danh_sach_khong_hop_le_duoc_bao_la_that_bai() {
    assert!(parse_claude_models("{}\n").is_empty());
    assert!(parse_codex_models("{}\n").is_empty());
}

#[test]
fn probe_claude_dung_pipe_va_doc_tron_dong_json_dai() {
    let temp = TempDir::new().unwrap();
    let script = temp.path().join("claude");
    fs::write(
        &script,
        "#!/bin/sh\n[ ! -t 0 ] || exit 23\nIFS= read -r request || exit 24\nprintf '%s' '{\"type\":\"control_response\",\"response\":{\"subtype\":\"success\",\"response\":{\"models\":[{\"value\":\"opus\"}]},\"padding\":\"'\nsleep 0.1\ni=0\nwhile [ $i -lt 20000 ]; do printf x; i=$((i + 1)); done\nprintf '%s\\n' '\"}}'\n",
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(run_claude(&script).unwrap(), ["opus"]);
}

#[test]
fn probe_codex_doi_den_dong_json_day_du() {
    let temp = TempDir::new().unwrap();
    let script = temp.path().join("codex");
    fs::write(
        &script,
        "#!/bin/sh\n[ ! -t 0 ] || exit 23\nIFS= read -r initialize || exit 24\nprintf '%s\\n' '{\"id\":1,\"result\":{}}'\nIFS= read -r initialized || exit 25\nIFS= read -r request || exit 26\nprintf '%s' '{\"id\":2,\"result\":{\"data\":[{\"id\":\"gpt-test\"}],\"padding\":\"'\nsleep 0.1\ni=0\nwhile [ $i -lt 20000 ]; do printf x; i=$((i + 1)); done\nprintf '%s\\n' '\"}}'\n",
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(run_codex(&script).unwrap(), ["gpt-test"]);
}

#[test]
fn probe_claude_het_han_va_dung_ca_nhom_tien_trinh_khi_qua_han() {
    let temp = TempDir::new().unwrap();
    let script = temp.path().join("claude");
    let child_pid = temp.path().join("child.pid");
    fs::write(
        &script,
        format!(
            "#!/bin/sh\nsleep 60 &\necho $! > '{}'\nwait\n",
            child_pid.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    let error = run_claude(&script).unwrap_err();
    assert!(error.contains("timed out after 8 seconds"));
    let pid: i32 = fs::read_to_string(child_pid)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let child = nix::unistd::Pid::from_raw(pid);
    let deadline = Instant::now() + Duration::from_secs(5);
    while nix::sys::signal::kill(child, None).is_ok() {
        assert!(Instant::now() < deadline, "process {pid} is still there");
        thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(test)]
fn configure_agent(settings: &std::path::Path, program: &std::path::Path) {
    let agent = json!({
        "name": "work", "program": program, "arguments": [],
        "provider": "local", "enabled": false
    });
    fs::write(settings, json!({"agents": [agent]}).to_string()).unwrap();
}

#[cfg(test)]
fn claude_listing(program: &std::path::Path) {
    fs::write(
        program,
        r#"#!/bin/sh
if [ "$1" = auth ]; then echo '{"loggedIn":false}'; exit 0; fi
read -r request
echo '{"type":"control_response","response":{"subtype":"success","response":{"models":[{"value":"test-model"}]}}}'
"#,
    )
    .unwrap();
    fs::set_permissions(program, fs::Permissions::from_mode(0o700)).unwrap();
}

#[test]
fn danh_sách_model_và_lỗi_làm_mới_chỉ_thuộc_chương_trình_đã_hỏi() {
    let home = TempDir::new().unwrap();
    let settings = home.path().join("settings.json");
    let program = home.path().join("claude");
    claude_listing(&program);
    configure_agent(&settings, &program);
    let registry =
        AgentRegistry::over(SettingsFile::new(settings.clone()), SearchPath::inherited());
    let refresh = || {
        registry
            .refresh_model_catalog("work")
            .unwrap()
            .agents
            .remove(0)
    };
    let first = refresh();
    assert_eq!(
        first.choices.as_ref().unwrap().model_options[0].id,
        "test-model"
    );
    assert_eq!(first.choices.unwrap().models, ["test-model"]);
    assert_eq!(first.model_catalog_source, "claude CLI");
    assert!(first.model_catalog_refreshed_at_ms.is_some());
    fs::remove_file(&program).unwrap();
    let failed = refresh();
    assert_eq!(failed.choices.unwrap().models, ["test-model"]);
    assert!(failed.model_catalog_error.is_some());
    assert_eq!(
        failed.model_catalog_refreshed_at_ms,
        first.model_catalog_refreshed_at_ms
    );

    for next in ["codex", "other/claude", "custom"] {
        configure_agent(&settings, &home.path().join(next));
        let listed = registry.list().unwrap().agents.remove(0);
        assert_eq!(listed.model_catalog_source, "FLOW built-in");
        assert!(listed.model_catalog_error.is_none());
        assert!(listed.model_catalog_refreshed_at_ms.is_none());
        let failed = refresh();
        assert!(failed.model_catalog_error.is_some());
        assert_eq!(failed.model_catalog_source, "FLOW built-in");
        if next == "custom" {
            assert!(failed.choices.is_none());
        } else {
            let models = failed.choices.unwrap().models;
            assert!(!models.is_empty());
            assert_eq!(models, listed.choices.unwrap().models);
            assert!(!models.iter().any(|id| id == "test-model"));
        }
    }
}

#[test]
fn cli_cũ_báo_lỗi_muộn_không_xoá_danh_sách_model_của_cli_mới() {
    use std::thread;
    use std::time::{Duration, Instant};

    let home = TempDir::new().unwrap();
    let settings = home.path().join("settings.json");
    let old = home.path().join("codex");
    fs::write(
        &old,
        r#"#!/bin/sh
read -r request
touch "$0.ready"
while [ ! -e "$0.finish" ]; do sleep 0.02; done
exit 1
"#,
    )
    .unwrap();
    fs::set_permissions(&old, fs::Permissions::from_mode(0o700)).unwrap();
    configure_agent(&settings, &old);
    let registry =
        AgentRegistry::over(SettingsFile::new(settings.clone()), SearchPath::inherited());
    let earlier = registry.clone();
    let pending = thread::spawn(move || earlier.refresh_model_catalog("work").unwrap());
    let deadline = Instant::now() + Duration::from_secs(5);
    while !old.with_extension("ready").exists() {
        assert!(Instant::now() < deadline, "the first CLI did not start");
        thread::sleep(Duration::from_millis(20));
    }
    let new = home.path().join("claude");
    claude_listing(&new);
    configure_agent(&settings, &new);
    let current = registry
        .refresh_model_catalog("work")
        .unwrap()
        .agents
        .remove(0);
    assert_eq!(current.choices.unwrap().models, ["test-model"]);
    assert!(!pending.is_finished());
    fs::write(old.with_extension("finish"), "").unwrap();
    let late = pending.join().unwrap().agents.remove(0);
    assert_eq!(late.model_catalog_source, "claude CLI");
    assert_eq!(late.choices.unwrap().models, ["test-model"]);
    assert_eq!(
        late.model_catalog_refreshed_at_ms,
        current.model_catalog_refreshed_at_ms
    );
    assert!(late.model_catalog_error.is_none());
}

#[test]
fn giữ_năng_lực_riêng_của_từng_model_và_phân_biệt_thiếu_với_tắt() {
    let codex = flow_desk::model_catalog::codex_options(&json!({"id":2,"result":{"data":[
        {"id":"luna","supportedReasoningEfforts":[{"reasoningEffort":"max"}],"defaultReasoningEffort":"max","serviceTiers":[{"id":"priority","name":"Fast"}]},
        {"id":"custom"}
    ]}}).to_string());
    assert_eq!(codex[0].efforts.as_deref().unwrap(), ["max"]);
    assert_eq!(codex[0].default_effort.as_deref(), Some("max"));
    assert_eq!(codex[0].service_tiers.as_deref().unwrap(), ["priority"]);
    assert_eq!(codex[1].efforts, None);
    let claude = flow_desk::model_catalog::claude_options(&json!({"type":"control_response","response":{"subtype":"success","response":{"models":[
        {"value":"opus","resolvedModel":"claude-opus-5-6","supportsFastMode":false,"supportsEffort":false},
        {"value":"sonnet","supportedEffortLevels":["medium"]}
    ]}}}).to_string());
    assert_eq!(claude[0].resolved_id.as_deref(), Some("claude-opus-5-6"));
    assert_eq!(claude[0].fast_mode, Some(false));
    assert_eq!(claude[0].efforts, Some(vec![]));
    assert_eq!(claude[1].fast_mode, None);
    assert_eq!(claude[1].efforts.as_deref().unwrap(), ["medium"]);
}

#[test]
fn mức_suy_luận_dựa_trên_model_thực_sự_truyền_và_lỗi_chặn_trước_xác_nhận() {
    let home = TempDir::new().unwrap();
    let settings = home.path().join("settings.json");
    let program = home.path().join("codex");
    fs::write(&program, r#"#!/bin/sh
read -r init
echo '{"id":1,"result":{}}'
read -r initialized
read -r list
echo '{"id":2,"result":{"data":[{"id":"luna","supportedReasoningEfforts":[{"reasoningEffort":"max"}]},{"id":"astra","supportedReasoningEfforts":[{"reasoningEffort":"ultra"}],"serviceTiers":[{"id":"priority"}]}]}}'
"#).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
    configure_agent(&settings, &program);
    let registry = AgentRegistry::over(SettingsFile::new(settings), SearchPath::inherited());
    registry.refresh_model_catalog("work").unwrap();
    let change = |args: Vec<&str>, speed: &str| {
        serde_json::from_value(json!({
            "kind":"agent","name":"work","program":program,"model":"astra","effort":"ultra",
            "arguments":args,"environment":[],"speed":speed
        }))
        .unwrap()
    };
    for args in [
        vec!["-mluna"],
        vec!["-c", "model='luna'"],
        vec!["--model=luna"],
    ] {
        let err = registry
            .save_launch(&change(args, "inherit"), |_| {
                panic!("invalid request reached confirmation")
            })
            .unwrap_err();
        assert!(err.to_string().contains("luna"), "{err}");
    }
    registry
        .save_launch(&change(vec![], "fast"), |_| true)
        .unwrap();
    let listed = registry.list().unwrap().agents.remove(0);
    assert!(listed.command_line.contains("service_tier=priority"));
    let caps = &serde_json::to_value(&listed).unwrap()["capabilities"];
    assert_eq!(caps["model"], "astra");
    assert_eq!(caps["verified"], true);
    assert_eq!(caps["efforts"], json!(["ultra"]));
    assert_eq!(caps["speeds"], json!(["inherit", "standard", "fast"]));
    assert_eq!(caps["permissions"], json!(["ask", "auto", "full_access"]));
    assert_eq!(caps["discovery"], "program");
    assert_eq!(caps["resume"], true);
    assert_eq!(caps["discovery_recovery"], "manual");
    let mut overridden = serde_json::to_value(change(vec!["--model=luna"], "inherit")).unwrap();
    overridden["effort"] = json!("max");
    registry
        .save_launch(&serde_json::from_value(overridden).unwrap(), |_| true)
        .unwrap();
    let overridden = serde_json::to_value(&registry.list().unwrap().agents[0]).unwrap();
    assert_eq!(overridden["model"], "astra");
    assert_eq!(overridden["capabilities"]["model"], "luna");
    assert_eq!(overridden["capabilities"]["efforts"], json!(["max"]));
    assert_eq!(
        overridden["capabilities"]["speeds"],
        json!(["inherit", "standard"])
    );
    registry
        .save_launch(&change(vec![], "fast"), |_| true)
        .unwrap();
    for profile in [vec!["--profile=other"], vec!["-p", "other"]] {
        assert!(
            registry
                .save_launch(&change(profile, "fast"), |_| true)
                .is_err()
        );
    }
    assert!(
        registry
            .save_launch(&change(vec!["-mluna", "-c", "model=astra"], "fast"), |_| {
                true
            })
            .is_err()
    );
    let mut filtered =
        serde_json::to_value(change(vec!["--sandbox", "--model=astra"], "fast")).unwrap();
    filtered["model"] = json!("luna");
    assert!(
        registry
            .save_launch(&serde_json::from_value(filtered).unwrap(), |_| true)
            .is_err()
    );
    let mut switched = serde_json::to_value(change(vec![], "fast")).unwrap();
    switched["environment"] = json!([{"name":"CODEX_HOME","value":"/tmp/other"}]);
    assert!(
        registry
            .save_launch(&serde_json::from_value(switched.clone()).unwrap(), |_| true)
            .is_err()
    );
    switched["environment"] = json!([]);
    switched["model"] = json!("luna");
    switched["effort"] = json!("max");
    switched.as_object_mut().unwrap().remove("speed");
    registry
        .save_launch(&serde_json::from_value(switched).unwrap(), |_| true)
        .unwrap();
    assert!(
        !registry.list().unwrap().agents[0]
            .command_line
            .contains("priority")
    );
    assert!(
        registry
            .save_launch(&change(vec!["-c", "service_tier=default"], "fast"), |_| {
                true
            })
            .is_err()
    );
}

#[test]
fn claude_chỉ_bật_nhanh_khi_model_công_bố_hỗ_trợ() {
    let home = TempDir::new().unwrap();
    let settings = home.path().join("settings.json");
    let program = home.path().join("claude");
    claude_listing(&program);
    configure_agent(&settings, &program);
    let registry = AgentRegistry::over(SettingsFile::new(settings), SearchPath::inherited());
    let change = serde_json::from_value(json!({
        "kind":"agent","name":"work","program":program,"model":"test-model",
        "arguments":[],"environment":[],"speed":"fast"
    }))
    .unwrap();
    registry.refresh_model_catalog("work").unwrap();
    assert!(registry.save_launch(&change, |_| true).is_err());
    let script = fs::read_to_string(&program).unwrap().replace(
        r#""value":"test-model""#,
        r#""value":"test-model","supportsFastMode":true"#,
    );
    fs::write(&program, script).unwrap();
    registry.refresh_model_catalog("work").unwrap();
    registry.save_launch(&change, |_| true).unwrap();
    assert!(
        registry.list().unwrap().agents[0]
            .command_line
            .contains("fastMode")
    );
    let caps = &serde_json::to_value(&registry.list().unwrap().agents[0]).unwrap()["capabilities"];
    assert_eq!(caps["speeds"], json!(["inherit", "standard", "fast"]));
    let mut print = serde_json::to_value(&change).unwrap();
    print["arguments"] = json!(["-p"]);
    registry
        .save_launch(&serde_json::from_value(print).unwrap(), |_| true)
        .unwrap();
    fs::write(&program, "#!/bin/sh\nexit 1\n").unwrap();
    let listed = registry.list().unwrap().agents.remove(0);
    assert!(listed.selection_error.is_some());
    let caps = &serde_json::to_value(&listed).unwrap()["capabilities"];
    assert_eq!(caps["verified"], false);
    assert_eq!(caps["speeds"], json!(["inherit", "standard"]));
    assert!(listed.choices.unwrap().model_options.is_empty());
}

#[test]
fn tám_lượt_làm_mới_đồng_thời_dùng_chung_một_lần_dò_và_lượt_sau_dò_lại() {
    kiểm_tra_gộp_lượt_dò(&["test-model"], 1);
}

#[test]
fn nhiều_tên_agent_chỉ_dùng_chung_lượt_dò_khi_trùng_hồ_sơ() {
    kiểm_tra_gộp_lượt_dò(&["personal", "personal", "team", "team"], 2);
}

#[cfg(test)]
fn kiểm_tra_gộp_lượt_dò(profiles: &[&str], expected: usize) {
    use std::sync::{Arc, Barrier};
    let home = TempDir::new().unwrap();
    let program = home.path().join("claude");
    claude_listing(&program);
    let script = fs::read_to_string(&program).unwrap().replace(
        "read -r request",
        "read -r request\necho run >> \"$0.count\"\nsleep 0.5",
    );
    let script = if profiles.len() > 1 {
        script.replace("test-model", r#"'"${CLAUDE_CONFIG_DIR##*/}"'"#)
    } else {
        script
    };
    fs::write(&program, script).unwrap();
    let settings = home.path().join("settings.json");
    let agents: Vec<_> = profiles
        .iter()
        .enumerate()
        .map(|(index, profile)| {
            let mut agent = json!({
                "name": format!("work{index}"), "program": program, "arguments": [],
                "provider": "local", "enabled": false
            });
            if profiles.len() == 1 {
                return agent;
            }
            let directory = home.path().join(profile);
            fs::create_dir_all(&directory).unwrap();
            agent["environment"] = json!({"CLAUDE_CONFIG_DIR": directory});
            agent
        })
        .collect();
    fs::write(&settings, json!({"agents": agents}).to_string()).unwrap();
    let registry = AgentRegistry::over(SettingsFile::new(settings), SearchPath::inherited());
    let barrier = Arc::new(Barrier::new(8));
    let jobs: Vec<_> = (0..8)
        .map(|index| {
            let slot = index % profiles.len();
            let registry = registry.clone();
            let barrier = barrier.clone();
            std::thread::spawn(move || {
                barrier.wait();
                registry
                    .refresh_model_catalog(&format!("work{slot}"))
                    .unwrap()
                    .agents
                    .remove(slot)
            })
        })
        .collect();
    let results: Vec<_> = jobs.into_iter().map(|job| job.join().unwrap()).collect();
    let count = || {
        fs::read_to_string(program.with_extension("count"))
            .unwrap()
            .lines()
            .count()
    };
    assert_eq!(count(), expected);
    for (index, agent) in results.into_iter().enumerate() {
        assert_eq!(
            agent.choices.unwrap().models,
            [profiles[index % profiles.len()]]
        );
    }
    registry.refresh_model_catalog("work0").unwrap();
    assert_eq!(count(), expected + 1);
}

#[test]
fn từ_chối_danh_mục_trùng_mã_model_để_không_chọn_nhầm_năng_lực() {
    let home = TempDir::new().unwrap();
    let program = home.path().join("claude");
    claude_listing(&program);
    let script=fs::read_to_string(&program).unwrap().replace(r#"{"value":"test-model"}"#,r#"{"value":"test-model","supportsFastMode":true},{"value":"test-model","supportsFastMode":false}"#);
    fs::write(&program, script).unwrap();
    let settings = home.path().join("settings.json");
    configure_agent(&settings, &program);
    let registry = AgentRegistry::over(SettingsFile::new(settings), SearchPath::inherited());
    let agent = registry
        .refresh_model_catalog("work")
        .unwrap()
        .agents
        .remove(0);
    assert!(agent.model_catalog_error.unwrap().contains("duplicate"));
    assert!(agent.choices.unwrap().model_options.is_empty());
}

#[test]
fn hồ_sơ_cách_ly_danh_mục_và_kết_quả_đến_muộn() {
    let dir = TempDir::new().unwrap();
    let settings = dir.path().join("settings.json");
    let cli = dir.path().join("claude");
    fs::write(&cli,r#"#!/bin/sh
read -r request
if [ -n "$FLOW_PRIVATE_TEST" ]; then exit 1; fi
model=${CLAUDE_CONFIG_DIR##*/}
if [ "$model" = slow ]; then
 touch "$0.ready"
 while [ ! -f "$0.finish" ]; do sleep 0.02; done
fi
printf '{"type":"control_response","response":{"subtype":"success","response":{"models":[{"value":"%s","supportsFastMode":true}]}}}\n' "${model:-default}"
"#).unwrap();
    fs::set_permissions(&cli, fs::Permissions::from_mode(0o700)).unwrap();
    let registry =
        AgentRegistry::over(SettingsFile::new(settings.clone()), SearchPath::inherited());
    let select = |name: &str, extra: bool| {
        let path = dir.path().join(name);
        fs::create_dir_all(&path).unwrap();
        let mut env = json!({"CLAUDE_CONFIG_DIR":path});
        if extra {
            env["FLOW_PRIVATE_TEST"] = json!("private");
        }
        let agent = json!({"name":"work","program":cli,"arguments":[],"environment":env,"provider":"Anthropic","enabled":false});
        fs::write(&settings, json!({"agents":[agent]}).to_string()).unwrap();
    };
    select("pro", false);
    let first = registry
        .refresh_model_catalog("work")
        .unwrap()
        .agents
        .remove(0);
    let choices = first.choices.unwrap();
    assert_eq!(choices.models, ["pro"]);
    assert_eq!(choices.model_options[0].fast_mode, Some(true));
    select("slow", false);
    assert!(
        registry.list().unwrap().agents[0]
            .model_catalog_refreshed_at_ms
            .is_none()
    );
    let other = registry.clone();
    let pending = std::thread::spawn(move || other.refresh_model_catalog("work").unwrap());
    let until = std::time::Instant::now() + std::time::Duration::from_secs(4);
    while !cli.with_extension("ready").exists() {
        assert!(std::time::Instant::now() < until);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    select("team", true);
    let current = registry
        .refresh_model_catalog("work")
        .unwrap()
        .agents
        .remove(0);
    fs::write(cli.with_extension("finish"), "").unwrap();
    pending.join().unwrap();
    let choices = current.choices.unwrap();
    assert_eq!(choices.models, ["team"]);
    assert!(choices.model_options.is_empty());
    assert_eq!(
        registry
            .list()
            .unwrap()
            .agents
            .remove(0)
            .choices
            .unwrap()
            .models,
        ["team"]
    );
}

#[test]
fn hồ_sơ_codex_dùng_đúng_thư_mục_và_từ_chối_đường_dẫn_tương_đối() {
    let dir = TempDir::new().unwrap();
    let program = dir.path().join("codex");
    let settings = dir.path().join("settings.json");
    fs::write(
        &program,
        r#"#!/bin/sh
touch "$0.invoked"
read -r init
echo '{"id":1,"result":{}}'
read -r initialized
read -r list
printf '{"id":2,"result":{"data":[{"id":"%s"}]}}\n' "${CODEX_HOME##*/}"
"#,
    )
    .unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
    let registry =
        AgentRegistry::over(SettingsFile::new(settings.clone()), SearchPath::inherited());
    let refresh = |path: &std::path::Path, provider: &str| {
        fs::write(&settings,json!({"agents":[{"name":"work","program":program,"provider":provider,"enabled":false,"arguments":[],"environment":{"CODEX_HOME":path}}]}).to_string()).unwrap();
        registry
            .refresh_model_catalog("work")
            .unwrap()
            .agents
            .remove(0)
    };
    let invalid = refresh(std::path::Path::new("private-profile"), "OpenAI");
    assert!(!program.with_extension("invoked").exists());
    let error = invalid.model_catalog_error.unwrap();
    assert!(error.contains("CODEX_HOME") && !error.contains("private-profile"));
    let path = dir.path().join("personal");
    fs::create_dir(&path).unwrap();
    let valid = refresh(&path, "OpenAI");
    assert_eq!(valid.choices.unwrap().models, ["personal"]);
    let text = fs::read_to_string(&settings)
        .unwrap()
        .replace("OpenAI", "other");
    fs::write(&settings, text).unwrap();
    assert!(
        registry.list().unwrap().agents[0]
            .model_catalog_refreshed_at_ms
            .is_none()
    );
}

#[test]
fn cờ_hồ_sơ_riêng_không_được_dò_bằng_tài_khoản_mặc_định() {
    let dir = TempDir::new().unwrap();
    for (name, flag) in [
        ("codex", "--profile=other"),
        ("claude", "--setting-sources=user"),
    ] {
        let program = dir.path().join(name);
        let settings = dir.path().join("settings.json");
        fs::write(&program, "#!/bin/sh\ntouch \"$0.called\"\n").unwrap();
        fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
        fs::write(&settings,json!({"agents":[{"name":"work","program":program,"provider":"cloud","enabled":false,"arguments":[flag]}]}).to_string()).unwrap();
        let registry = AgentRegistry::over(SettingsFile::new(settings), SearchPath::inherited());
        let entry = registry
            .refresh_model_catalog("work")
            .unwrap()
            .agents
            .remove(0);
        assert!(!program.with_extension("called").exists());
        assert!(entry.model_catalog_error.unwrap().contains("profile"));
    }
}

#[test]
fn mở_và_tiếp_tục_phiên_giữ_thư_mục_hồ_sơ_của_đúng_cli() {
    use flow_desk::agent_launch::AgentDefinition;
    use flow_desk::agent_launch::{Launch, Permission};
    for (name, key) in [("claude", "CLAUDE_CONFIG_DIR"), ("codex", "CODEX_HOME")] {
        let mut agent = AgentDefinition::new("personal", std::path::Path::new(name), "cloud");
        let directory = "/tmp/Private profile";
        agent.environment.insert(key.into(), directory.into());
        let fresh = Launch::of(&agent, Permission::Ask);
        let resumed = Launch::resuming(&agent, Permission::Ask, "session").unwrap();
        for launch in [fresh, resumed] {
            assert_eq!(launch.environment[key], directory);
            assert!(!launch.command_line().contains(directory));
        }
    }
}

#[test]
fn chỉ_khi_làm_mới_mới_đọc_tài_khoản_đúng_hồ_sơ_và_không_lộ_email() {
    for (name, key, script, plan) in [
        (
            "claude",
            "CLAUDE_CONFIG_DIR",
            r#"#!/bin/sh
if [ "$*" = "auth status --json" ]; then
    echo check >> "$0.auth"
    [ "${CLAUDE_CONFIG_DIR##*/}" = personal ] || exit 1
    printf '{\n "loggedIn": true, "subscriptionType": "pro", "email":"private@example.org", "token":"never-return"\n}\n'
    exit 0
fi
read -r req
echo '{"type":"control_response","response":{"subtype":"success","response":{"models":[{"value":"test-model"}]}}}'
"#,
            "pro",
        ),
        (
            "codex",
            "CODEX_HOME",
            r#"#!/bin/sh
read -r init
echo '{"id":1,"result":{}}'
read -r initialized
read -r list
echo '{"id":2,"result":{"data":[{"id":"test-model"}]}}'
read -r req
[ "${CODEX_HOME##*/}" = personal ] || exit 1
echo "$req" >> "$0.auth"
echo '{"id":3,"result":{"account":{"type":"chatgpt","planType":"team","email":"private@example.org","token":"never-return"}}}'
"#,
            "team",
        ),
    ] {
        let d = TempDir::new().unwrap();
        let cli = d.path().join(name);
        let cfg = d.path().join("settings.json");
        let personal = d.path().join("personal");
        fs::create_dir(&personal).unwrap();
        fs::write(&cli, script).unwrap();
        fs::set_permissions(&cli, fs::Permissions::from_mode(0o700)).unwrap();
        let settings = json!({"agents":[{"name":"work","program":cli,"arguments":[],"environment":{(key):personal},"provider":"cloud","model":"test-model","enabled":true}]});
        fs::write(&cfg, settings.to_string()).unwrap();
        let reg = AgentRegistry::over(SettingsFile::new(cfg.clone()), SearchPath::inherited());
        let before = serde_json::to_value(reg.list().unwrap()).unwrap();
        assert!(before["agents"][0]["account"].is_null());
        assert!(!cli.with_extension("auth").exists());
        reg.refresh_model_catalog("work").unwrap();
        let report = serde_json::to_value(reg.list().unwrap()).unwrap();
        let agent = &report["agents"][0];
        assert_eq!(agent["account"]["state"], "signed_in");
        assert_eq!(agent["account"]["plan"], plan);
        assert_eq!(agent["model_listing"], "listed");
        assert!(
            !report.to_string().contains("private@")
                && !report.to_string().contains("never-return")
        );
        let calls = fs::read_to_string(cli.with_extension("auth")).unwrap();
        assert_eq!(calls.lines().count(), 1);
        if name == "codex" {
            let req: serde_json::Value = serde_json::from_str(&calls).unwrap();
            assert_eq!(req["method"], "account/read");
            assert_eq!(req["params"]["refreshToken"], false);
        }
        assert_eq!(fs::read_to_string(&cfg).unwrap(), settings.to_string());
        fs::write(&cfg, settings.to_string().replace("personal", "changed")).unwrap();
        let changed = serde_json::to_value(reg.list().unwrap()).unwrap();
        assert!(changed["agents"][0]["account"].is_null());
    }
}

#[test]
fn lỗi_tài_khoản_không_làm_mất_model_hay_giữ_gói_cũ() {
    let d = TempDir::new().unwrap();
    let cli = d.path().join("claude");
    let cfg = d.path().join("settings.json");
    configure_agent(&cfg, &cli);
    claude_listing(&cli);
    let base = fs::read_to_string(&cli).unwrap();
    let reg = AgentRegistry::over(SettingsFile::new(cfg), SearchPath::inherited());
    for (answer, state) in [
        (
            r#"{"loggedIn":true,"subscriptionType":"untrusted@example.com"}"#,
            "signed_in",
        ),
        (
            r#"{"loggedIn":false,"subscriptionType":"team"}"#,
            "signed_out",
        ),
        ("not-json", "invalid_response"),
    ] {
        fs::write(&cli, base.replace(r#"{"loggedIn":false}"#, answer)).unwrap();
        let list = serde_json::to_value(reg.refresh_model_catalog("work").unwrap()).unwrap();
        let a = &list["agents"][0];
        assert_eq!(a["account"]["state"], state);
        assert!(a["account"]["plan"].is_null());
        assert_eq!(a["choices"]["models"][0], "test-model");
        assert!(!a.to_string().contains("untrusted"));
    }
}
