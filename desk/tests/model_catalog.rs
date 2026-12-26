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
    assert!(nix::sys::signal::kill(nix::unistd::Pid::from_raw(pid), None).is_err());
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
