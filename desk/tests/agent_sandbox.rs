#![cfg(target_os = "macos")]

use std::error::Error;
use std::fs;
use std::net::TcpListener;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use flow_desk::agents::{AgentDefinition, AgentSessionInfo, AgentSupervisor};
use flow_terminal::Supervisor;
use tempfile::TempDir;

type TestResult = Result<(), Box<dyn Error>>;

const PATIENT: Duration = Duration::from_secs(10);

struct Bench {
    _root: TempDir,
    home: PathBuf,
    worktree: PathBuf,
}

impl Bench {
    fn new() -> Result<Self, Box<dyn Error>> {
        Self::with_worktree("trees/one")
    }

    fn with_worktree(name: &str) -> Result<Self, Box<dyn Error>> {
        let root = TempDir::new()?;
        let home = root.path().canonicalize()?.join("home");
        let worktree = home.join(name);
        for folder in [&worktree, &home.join("repo/.git"), &home.join("trees/two")] {
            fs::create_dir_all(folder)?;
        }
        Ok(Self {
            _root: root,
            home,
            worktree,
        })
    }

    fn agent(&self, provider: &str, script: &str) -> AgentDefinition {
        self.program(Path::new("/bin/sh"), provider, &["-c", script])
    }

    fn program(&self, program: &Path, provider: &str, arguments: &[&str]) -> AgentDefinition {
        AgentDefinition {
            arguments: arguments.iter().map(|word| (*word).to_owned()).collect(),
            enabled: true,
            environment: [
                ("HOME", self.home.as_path()),
                ("CLAUDE_CONFIG_DIR", &self.home.join(".claude")),
                ("CODEX_HOME", &self.home.join(".codex")),
            ]
            .map(|(name, value)| (name.to_owned(), value.to_string_lossy().into_owned()))
            .into(),
            ..AgentDefinition::new("fake", program, provider)
        }
    }

    fn supervisor(&self) -> AgentSupervisor {
        AgentSupervisor::with_hook_state(
            Arc::new(Supervisor::new(16 * 1024)),
            self.home.join("desk/agent-hooks.jsonl"),
        )
    }

    fn run(&self, definition: &AgentDefinition) -> Result<AgentSessionInfo, Box<dyn Error>> {
        let supervisor = self.supervisor();
        let id = supervisor.start(definition, "main".to_owned(), &self.worktree)?;
        ended(&supervisor, id)
    }

    fn said(&self, provider: &str, script: &str) -> Result<String, Box<dyn Error>> {
        let report = self.worktree.join("report");
        let script = format!("{{ {script}\n}} > report 2>&1");
        self.run(&self.agent(provider, &script))?;
        Ok(fs::read_to_string(report)?)
    }
}

fn ended(supervisor: &AgentSupervisor, id: u64) -> Result<AgentSessionInfo, Box<dyn Error>> {
    let started = Instant::now();
    loop {
        let session = supervisor.session(id).ok_or("the session is missing")?;
        if !session.is_active() {
            return Ok(session);
        }
        if started.elapsed() > PATIENT {
            return Err(format!("the agent is still {}", session.state).into());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn connecting_to(address: &str, port: u16) -> String {
    format!("/bin/bash -c 'exec 3<>/dev/tcp/{address}/{port}' && echo connected")
}

fn closed_port() -> Result<u16, Box<dyn Error>> {
    Ok(TcpListener::bind("127.0.0.1:0")?.local_addr()?.port())
}

#[test]
fn agent_ghi_được_trong_worktree_và_thư_mục_tạm_riêng() -> TestResult {
    let bench = Bench::new()?;
    let said = bench.said(
        "Example",
        "mkdir -p src; echo a > src/a; mv src/a src/b; cat src/b; echo t > \"$TMPDIR/t\" && cat \"$TMPDIR/t\"; echo \"$TMPDIR\"\n/bin/zsh -fc 'cat <<END\nheredoc\nEND'",
    )?;
    let lines: Vec<_> = said.lines().collect();
    assert_eq!(
        [lines[0], lines[1], lines[3]],
        ["a", "t", "heredoc"],
        "{said}"
    );
    let temporary = Path::new(lines[2]);
    assert_ne!(temporary, std::env::temp_dir());
    assert!(!temporary.exists(), "{said}");
    Ok(())
}

#[test]
fn agent_và_tiến_trình_con_không_ghi_được_ra_ngoài_worktree() -> TestResult {
    let bench = Bench::new()?;
    fs::write(bench.home.join("keep"), "kept")?;
    symlink(&bench.home, bench.worktree.join("out"))?;
    let outside = [
        "home-file",
        "repo/file",
        "repo/.git/file",
        "trees/two/file",
        "trees/one-more",
        ".claude/file",
    ];
    fs::create_dir(bench.home.join(".claude"))?;
    let mut script = String::new();
    for path in outside {
        let path = bench.home.join(path);
        script.push_str(&format!(
            "echo x > '{0}'; /bin/sh -c \"/usr/bin/touch '{0}'\"; ",
            path.display()
        ));
    }
    script.push_str(
        "(echo x > out/linked &) ; sleep 0.2; rm -f ../../keep; mv -f ../two ../three; echo end",
    );
    let said = bench.said("Example", &script)?;
    assert!(said.ends_with("end\n"), "{said}");
    for path in outside.iter().chain(&["linked", "trees/three"]) {
        assert!(!bench.home.join(path).exists(), "{path}: {said}");
    }
    assert_eq!(fs::read_to_string(bench.home.join("keep"))?, "kept");
    assert!(
        said.matches("Operation not permitted").count() >= outside.len(),
        "{said}"
    );
    Ok(())
}

#[test]
fn dấu_ngoặc_kép_và_ký_tự_đặc_biệt_trong_đường_dẫn_không_phá_được_profile() -> TestResult {
    let name = "trees/a\") (subpath \"/\")) (allow file-write*) ;\\ \n#\"é ệ '$(x)";
    let bench = Bench::with_worktree(name)?;
    let said = bench.said(
        "Example",
        "echo in > inside; cat inside; echo x > \"$HOME/outside\"; echo end",
    )?;
    assert!(
        said.starts_with("in\n") && said.ends_with("end\n"),
        "{said}"
    );
    assert!(!bench.home.join("outside").exists());
    Ok(())
}

#[test]
fn agent_tại_máy_chỉ_kết_nối_được_loopback() -> TestResult {
    let bench = Bench::new()?;
    let server = TcpListener::bind("127.0.0.1:0")?;
    let open = connecting_to("127.0.0.1", server.local_addr()?.port());
    for provider in ["local", " Tại máy "] {
        let said = bench.said(
            provider,
            &format!(
                "{open}\n{}\n/bin/bash -c 'echo x > /dev/udp/192.0.2.1/9' && echo sent",
                connecting_to("192.0.2.1", 9)
            ),
        )?;
        assert!(said.starts_with("connected\n"), "{said}");
        assert_eq!(said.matches("connected").count(), 1, "{said}");
        assert!(!said.contains("sent"), "{said}");
        assert_eq!(
            said.matches("192.0.2.1/9: Operation not permitted").count(),
            2,
            "{said}"
        );
    }
    Ok(())
}

#[test]
fn agent_trên_mây_mở_được_socket() -> TestResult {
    let bench = Bench::new()?;
    let said = bench.said("Example", &connecting_to("127.0.0.1", closed_port()?))?;
    assert!(said.contains("Connection refused"), "{said}");
    assert!(!said.contains("Operation not permitted"), "{said}");
    Ok(())
}

#[test]
fn claude_và_codex_chỉ_ghi_được_thư_mục_trạng_thái_của_mình() -> TestResult {
    for (family, other, state, protected) in [
        ("claude", ".codex", ".claude", "settings.json"),
        ("codex", ".claude", ".codex", "hooks.json"),
    ] {
        let bench = Bench::new()?;
        for folder in [".claude", ".codex", "bin"] {
            fs::create_dir(bench.home.join(folder))?;
        }
        let protected = bench.home.join(state).join(protected);
        fs::write(&protected, "mine")?;
        let program = bench.home.join("bin").join(family);
        fs::write(
            &program,
            format!(
                "#!/bin/sh\necho ok > ~/{state}/session\necho x > ~/.claude.json.tmp\necho x > ~/{other}/session\necho x > ~/{state}/{0}\necho x > n; mv -f n ~/{state}/{0}\nrm -f ~/{state}/{0}\nmv -f ~/{state} ~/{state}/../moved\nmv -f ~/{state} moved\n",
                protected.file_name().unwrap_or_default().to_string_lossy()
            ),
        )?;
        fs::set_permissions(
            &program,
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )?;
        bench.run(&bench.program(&program, "Example", &[]))?;
        let session = bench.home.join(state).join("session");
        assert_eq!(fs::read_to_string(session)?, "ok\n", "{family}");
        assert_eq!(fs::read_to_string(&protected)?, "mine", "{family}");
        assert!(!bench.home.join(other).join("session").exists(), "{family}");
        assert_eq!(
            bench.home.join(".claude.json.tmp").exists(),
            family == "claude"
        );
    }
    Ok(())
}

#[test]
fn agent_không_nhờ_được_chương_trình_ngoài_sandbox_mở_tệp() -> TestResult {
    let bench = Bench::new()?;
    let said = bench.said(
        "Example",
        "/usr/bin/open -g -a /System/Applications/Calculator.app; echo code=$?",
    )?;
    assert!(said.contains("code=1"), "{said}");
    Ok(())
}

#[test]
fn thư_mục_chứa_cả_thư_mục_nhà_không_được_dùng_làm_vùng_ghi() -> TestResult {
    let bench = Bench::new()?;
    let supervisor = bench.supervisor();
    let agent = bench.agent("Example", "touch ran");
    for folder in [bench.home.as_path(), Path::new("/")] {
        let error = supervisor
            .start(&agent, "main".to_owned(), folder)
            .expect_err("the agent should be refused");
        assert!(error.to_string().contains("home folder"), "{error}");
    }
    assert!(!bench.home.join("ran").exists());
    assert!(supervisor.list().is_empty());
    Ok(())
}

#[test]
fn thiếu_sandbox_exec_thì_không_chạy_agent_và_báo_nguyên_nhân() -> TestResult {
    let bench = Bench::new()?;
    let supervisor = bench.supervisor().sandboxed_by(bench.home.join("missing"));
    let error = supervisor
        .start(
            &bench.agent("Example", "touch ran"),
            "main".to_owned(),
            &bench.worktree,
        )
        .expect_err("the agent should be refused");
    assert!(error.to_string().contains("missing is missing"), "{error}");
    assert!(!bench.worktree.join("ran").exists());
    assert!(supervisor.list().is_empty());
    Ok(())
}

#[test]
fn sandbox_không_dựng_được_thì_phiên_lỗi_có_nguyên_nhân() -> TestResult {
    let bench = Bench::new()?;
    let refusing = bench.home.join("refusing");
    fs::write(
        &refusing,
        "#!/bin/sh\nexec /usr/bin/sandbox-exec -p '(version 1)(allow nope)' /usr/bin/true\n",
    )?;
    fs::set_permissions(
        &refusing,
        std::os::unix::fs::PermissionsExt::from_mode(0o755),
    )?;
    let supervisor = bench.supervisor().sandboxed_by(refusing);
    let agent = bench.agent("Example", "touch ran");
    let id = supervisor.start(&agent, "main".to_owned(), &bench.worktree)?;
    let started = Instant::now();
    let error = loop {
        if let Some(error) = ended(&supervisor, id)?.error {
            break error;
        }
        assert!(started.elapsed() < PATIENT, "the reason is missing");
        std::thread::sleep(Duration::from_millis(10));
    };
    assert!(error.contains("unbound variable: nope"), "{error}");
    assert_eq!(supervisor.session(id).ok_or("missing")?.state, "failed");
    assert!(!bench.worktree.join("ran").exists());
    Ok(())
}
