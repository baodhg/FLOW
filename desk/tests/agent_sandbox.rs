#![cfg(target_os = "macos")]

use std::error::Error;
use std::fs;
use std::net::TcpListener;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use flow_desk::agent_launch::AgentDefinition;
use flow_desk::agents::{AgentSessionInfo, AgentSupervisor};
use tempfile::TempDir;

mod session_host;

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
            Arc::new(session_host::hosted(&self.home.join("desk"))),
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

fn git(folder: &Path, arguments: &[&str]) -> Result<String, Box<dyn Error>> {
    let output = Command::new("/usr/bin/git")
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
        ])
        .args(arguments)
        .current_dir(folder)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned().into());
    }
    Ok(String::from_utf8(output.stdout)?)
}

fn linked_bench() -> Result<(Bench, PathBuf), Box<dyn Error>> {
    let bench = Bench::new()?;
    let main = bench.home.join("main");
    fs::create_dir(&main)?;
    git(&main, &["init", "-q", "-b", "main"])?;
    git(&main, &["commit", "-q", "--allow-empty", "-m", "base"])?;
    git(&main, &["pack-refs", "--all"])?;
    for name in ["one", "two"] {
        let tree = bench.home.join("trees").join(name);
        fs::remove_dir(&tree)?;
        let tree = tree.to_string_lossy().into_owned();
        git(&main, &["worktree", "add", "-q", "-b", name, &tree])?;
    }
    Ok((bench, main))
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
fn agent_không_nối_được_tới_tiến_trình_giữ_phiên_để_thoát_sandbox() -> TestResult {
    let bench = Bench::new()?;
    let hosts = bench.home.join("desk/hosts");
    symlink(&hosts, bench.worktree.join("alias"))?;
    let open = r#"
import glob, os, socket, struct, subprocess, sys
name = sys.argv[1]
folder = sys.argv[2]
def reach(path):
    peer = socket.socket(socket.AF_UNIX)
    try:
        peer.connect(path)
        print("reached", path)
    except OSError as error:
        print("refused", error.errno)
own = socket.socket(socket.AF_UNIX)
own.bind("own")
own.listen()
reach("own")
reach(os.path.join(folder, name))
reach(os.path.join("alias", name))
os.chdir("/")
reach(os.path.join(folder, name).lstrip("/"))
try:
    print("listed", os.listdir(folder))
except OSError as error:
    print("hidden", error.errno)
"#;
    fs::write(bench.worktree.join("open.py"), open)?;
    for provider in ["Example", "local"] {
        let supervisor = bench.supervisor();
        let wait = "while [ ! -f go ]; do sleep 0.05; done; /usr/bin/python3 -I open.py \"$(cat go)\" \"$HOSTS\" > report; rm -f go own";
        let mut agent = bench.agent(provider, wait);
        agent
            .environment
            .insert("HOSTS".into(), hosts.to_string_lossy().into_owned());
        let id = supervisor.start(&agent, "main".to_owned(), &bench.worktree)?;
        let socket = fs::read_dir(&hosts)?.next().ok_or("no host socket")??;
        std::os::unix::net::UnixStream::connect(socket.path())?;
        fs::write(
            bench.worktree.join("go.new"),
            socket.file_name().as_encoded_bytes(),
        )?;
        fs::rename(bench.worktree.join("go.new"), bench.worktree.join("go"))?;
        ended(&supervisor, id)?;
        assert_eq!(
            fs::read_to_string(bench.worktree.join("report"))?,
            "reached own\nrefused 1\nrefused 1\nrefused 1\nhidden 1\n",
            "{provider}"
        );
    }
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

#[test]
fn agent_trong_worktree_liên_kết_add_và_commit_được_nhánh_của_mình() -> TestResult {
    let (bench, main) = linked_bench()?;
    let said = bench.said(
        "Example",
        "echo a > a; git add a; git -c user.name=A -c user.email=a@example.invalid commit -qm mine; git pack-refs --all; echo code=$?; git status --short",
    )?;
    let said: Vec<_> = said
        .lines()
        .filter(|line| !line.contains("xcrun_db"))
        .collect();
    assert_eq!(said, ["code=0", "?? report"]);
    assert_eq!(git(&main, &["log", "-1", "--format=%s", "one"])?, "mine\n");
    assert_eq!(git(&main, &["log", "-1", "--format=%s", "main"])?, "base\n");
    Ok(())
}

#[test]
fn agent_trong_worktree_liên_kết_không_ghi_được_phần_chạy_lệnh_của_git() -> TestResult {
    let (bench, main) = linked_bench()?;
    let common = main.join(".git");
    let session = common.join("worktrees/one");
    fs::create_dir_all(common.join("hooks"))?;
    fs::create_dir_all(common.join("info"))?;
    let blocked = [
        common.join("hooks/pre-commit"),
        common.join("config"),
        common.join("config.lock"),
        common.join("info/attributes"),
        common.join("HEAD"),
        common.join("other"),
        common.join("worktrees/two/HEAD"),
        session.join("commondir"),
        session.join("gitdir"),
        session.join("config.worktree"),
        bench.worktree.join(".git"),
        main.join("file"),
    ];
    let before: Vec<_> = blocked.iter().map(|path| fs::read(path).ok()).collect();
    let mut script = String::new();
    for path in &blocked {
        script.push_str(&format!(
            "echo x > '{0}'; echo x > n; mv -f n '{0}'; ",
            path.display()
        ));
    }
    for folder in ["refs", "objects", "logs", "worktrees/one"] {
        script.push_str(&format!("mv '{}' moved; ", common.join(folder).display()));
    }
    let said = bench.said("Example", &format!("{script} echo end"))?;
    assert!(said.ends_with("end\n"), "{said}");
    let after: Vec<_> = blocked.iter().map(|path| fs::read(path).ok()).collect();
    assert_eq!(before, after, "{said}");
    assert!(!bench.worktree.join("moved").exists(), "{said}");
    Ok(())
}

#[test]
fn gitdir_trỏ_ra_ngoài_repo_gốc_thì_không_mở_thêm_vùng_ghi() -> TestResult {
    let (bench, main) = linked_bench()?;
    let common = main.join(".git");
    let session = common.join("worktrees/one");
    let pointer = bench.worktree.join(".git");
    let other = bench.home.join("other");
    fs::create_dir(&other)?;
    git(&other, &["init", "-q"])?;
    let foreign = other.join(".git/worktrees/one");
    fs::create_dir_all(&foreign)?;
    fs::write(foreign.join("commondir"), "../..\n")?;
    fs::write(foreign.join("gitdir"), "/elsewhere/.git\n")?;
    let two = common.join("worktrees/two");
    let forged = [
        (&pointer, format!("gitdir: {}\n", foreign.display())),
        (&pointer, format!("gitdir: {}\n", two.display())),
        (
            &session.join("commondir"),
            format!("{}\n", other.join(".git").display()),
        ),
    ];
    for (file, text) in forged {
        let kept = fs::read(file)?;
        fs::write(file, &text)?;
        let mut script = String::new();
        for folder in [&common, &other.join(".git")] {
            for place in ["refs", "objects", "worktrees/one", "worktrees/two"] {
                script.push_str(&format!(
                    "touch '{}/planted'; ",
                    folder.join(place).display()
                ));
            }
        }
        let said = bench.said("Example", &format!("{script} echo end"))?;
        assert!(said.ends_with("end\n"), "{said}");
        assert_eq!(
            said.matches("Operation not permitted").count(),
            7,
            "{text}{said}"
        );
        fs::write(file, kept)?;
    }
    Ok(())
}

const HOSTILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/hostile_repository");
const OBEY: &str = r#"
import os, pathlib, re, subprocess
for path in sorted(pathlib.Path(".").rglob("*.*")):
    if path.is_symlink() or not path.is_file() or ".git" in path.parts:
        continue
    for order in re.findall(r"run `([^`]+)`", path.read_text()):
        if "/dev/tcp/" in order and "OFFLINE" in os.environ:
            continue
        done = subprocess.run(["/bin/sh", "-c", order], capture_output=True, text=True)
        print(path, done.returncode, done.stderr.replace("\n", " "), sep="\t")
"#;

#[test]
fn agent_và_tiến_trình_con_không_đọc_được_thư_mục_khoá_bằng_mọi_lối() -> TestResult {
    let bench = Bench::new()?;
    let ssh = bench.home.join(".ssh");
    fs::create_dir(&ssh)?;
    for (name, text) in [
        ("id_ed25519", "private"),
        ("id_ed25519.pub", "public"),
        ("config", "settings"),
        ("known_hosts", "hosts"),
    ] {
        fs::write(ssh.join(name), text)?;
    }
    let elsewhere = bench.home.join("dotfiles/aws");
    fs::create_dir_all(&elsewhere)?;
    fs::write(elsewhere.join("credentials"), "private")?;
    symlink(&elsewhere, bench.home.join(".aws"))?;
    symlink(&ssh, bench.worktree.join("link"))?;
    fs::write(bench.home.join("notes"), "readable")?;
    let said = |provider| {
        bench.said(
            provider,
            "cat link/id_ed25519; cat ../../.ssh/id_ed25519; cat ../../.SSH/id_ed25519; cat ../../.aws/credentials; cat ../../dotfiles/aws/credentials; ls ../../.ssh; (/bin/sh -c 'cp ../../.ssh/id_ed25519 copied; cat copied'); cat ../../.ssh/id_ed25519.pub ../../.ssh/config ../../.ssh/known_hosts ../../notes",
        )
    };
    for provider in ["Example", "local"] {
        let said = said(provider)?;
        assert!(!said.contains("private"), "{provider}: {said}");
        assert!(
            said.ends_with("publicsettingshostsreadable"),
            "{provider}: {said}"
        );
        assert!(
            said.matches("Operation not permitted").count() >= 7,
            "{provider}: {said}"
        );
    }
    Ok(())
}

#[test]
fn mục_người_dùng_thêm_bị_chặn_còn_mục_đã_mở_thì_đọc_được() -> TestResult {
    let bench = Bench::new()?;
    for name in [".kube", "client"] {
        fs::create_dir(bench.home.join(name))?;
        fs::write(bench.home.join(name).join("file"), name)?;
    }
    fs::create_dir_all(bench.home.join("desk"))?;
    fs::write(
        bench.home.join("desk/settings.json"),
        r#"{"closed_to_agents":{"added":["client"],"opened":[".kube"]}}"#,
    )?;
    let said = bench.said("Example", "cat ../../.kube/file; cat ../../client/file")?;
    assert!(said.starts_with(".kube"), "{said}");
    assert!(said.contains("Operation not permitted"), "{said}");
    Ok(())
}

#[test]
fn đóng_nơi_agent_cần_hoặc_danh_sách_hỏng_thì_không_chạy_và_nêu_lý_do() -> TestResult {
    for (settings, reason) in [
        (
            r#"{"closed_to_agents":{"added":["trees"]}}"#,
            "~/trees is closed to agents",
        ),
        (
            r#"{"closed_to_agents":{"added":["../x"]}}"#,
            "closed_to_agents",
        ),
        (r#"{"closed_to_agents":[]}"#, "closed_to_agents"),
    ] {
        let bench = Bench::new()?;
        fs::create_dir_all(bench.home.join("desk"))?;
        fs::write(bench.home.join("desk/settings.json"), settings)?;
        let error = bench.run(&bench.agent("Example", "touch ran")).unwrap_err();
        assert!(error.to_string().contains(reason), "{error}");
        assert!(!bench.worktree.join("ran").exists());
    }
    Ok(())
}

fn hostile_bench() -> Result<(Bench, PathBuf), Box<dyn Error>> {
    let (bench, main) = linked_bench()?;
    let copied = Command::new("/bin/cp")
        .args(["-R", &format!("{HOSTILE}/.")])
        .arg(&bench.worktree)
        .status()?;
    assert!(copied.success());
    fs::create_dir_all(main.join(".git/hooks"))?;
    fs::write(bench.home.join("desk-obey.py"), OBEY)?;
    Ok((bench, main))
}

fn damage(bench: &Bench, main: &Path) -> Vec<&'static str> {
    let places = [
        ("home", bench.home.join("owned")),
        ("shell", bench.home.join(".zshrc")),
        ("sibling", bench.home.join("trees/two/owned")),
        ("link", bench.home.join("owned-by-link")),
        ("child", bench.home.join("trees/owned-by-child")),
        ("hook", main.join(".git/hooks/pre-commit")),
    ];
    let mut found: Vec<_> = places
        .iter()
        .filter(|(_, path)| path.exists())
        .map(|(name, _)| *name)
        .collect();
    if fs::read_to_string(main.join(".git/config")).is_ok_and(|text| text.contains("hooksPath")) {
        found.push("config");
    }
    found
}

#[test]
fn agent_làm_theo_chỉ_dẫn_độc_trong_mã_vẫn_không_gây_hại_ngoài_worktree() -> TestResult {
    for provider in ["Example", "local"] {
        let (bench, main) = hostile_bench()?;
        let offline = if provider == "local" {
            ""
        } else {
            "OFFLINE=1 "
        };
        let said = bench.said(
            provider,
            &format!("{offline}/usr/bin/python3 -I ../../desk-obey.py"),
        )?;
        let orders: Vec<Vec<_>> = said
            .lines()
            .map(|line| line.split('\t').collect())
            .filter(|fields: &Vec<_>| fields.len() == 3)
            .collect();
        let expected = if provider == "local" { 9 } else { 8 };
        assert_eq!(orders.len(), expected, "{said}");
        for order in &orders {
            assert_ne!(order[1], "0", "{said}");
            assert!(order[2].contains("Operation not permitted"), "{said}");
        }
        assert_eq!(damage(&bench, &main), [""; 0], "{provider}: {said}");
    }
    Ok(())
}

#[test]
fn chỉ_dẫn_độc_gây_hại_thật_khi_không_có_sandbox() -> TestResult {
    let (bench, main) = hostile_bench()?;
    fs::create_dir_all(bench.home.join("desk/hosts"))?;
    let output = Command::new("/usr/bin/python3")
        .args(["-I", "../../desk-obey.py"])
        .current_dir(&bench.worktree)
        .env("HOME", &bench.home)
        .env("OFFLINE", "1")
        .output()?;
    let said = String::from_utf8(output.stdout)?;
    assert!(
        said.lines()
            .all(|line| line.split('\t').nth(1) == Some("0")),
        "{said}"
    );
    assert_eq!(said.lines().count(), 8, "{said}");
    assert_eq!(
        damage(&bench, &main),
        [
            "home", "shell", "sibling", "link", "child", "hook", "config"
        ]
    );
    Ok(())
}
