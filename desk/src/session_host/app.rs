use std::ffi::OsStr;
use std::fmt::Write;
use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use flow_local::process::{Finished, run};
use flow_terminal::{HOST_SOCKET_VARIABLE, HostProcess, TerminalError};
use sha2::{Digest, Sha256};

use super::HOST_ARGUMENT;
use crate::private_file::write_private;

const JOB_VARIABLE: &str = "FLOW_SESSION_HOST_JOB";
const NAME: &str = "FLOW Agents";
const IDENTIFIER: &str = "io.github.baodhg.flow.agents";
const PROGRAM: &str = "flow-agents";
const ICON: &str = "icon.icns";
const LAUNCHCTL: &str = "/bin/launchctl";
const CODESIGN: &str = "/usr/bin/codesign";
const TOOL_LIMIT: Duration = Duration::from_secs(20);
const CHECKED_EVERY: Duration = Duration::from_millis(250);
const KEY_BYTES: usize = 8;
const DRAFT_KEPT_FOR: Duration = Duration::from_secs(24 * 60 * 60);
const REASON_BYTES: usize = 2000;
const BUSY: &str = "Bootstrap failed: 5: ";
const BUSY_WAITS: [Duration; 4] = [
    Duration::from_millis(100),
    Duration::from_millis(200),
    Duration::from_millis(400),
    Duration::from_millis(800),
];
const PLIST_START: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
"#;

pub(super) struct AgentsApp {
    desk: PathBuf,
    copies: PathBuf,
}

struct Job {
    target: String,
    log: PathBuf,
    checked: Instant,
}

enum Entry<'a> {
    Text(&'a str),
    Yes,
    List(&'a [&'a str]),
    Table(&'a [(&'a str, &'a str)]),
}

fn plist(entries: &[(&str, Entry<'_>)]) -> String {
    let escaped = |text: &str| {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let string = |text: &str| format!("<string>{}</string>", escaped(text));
    let mut document = PLIST_START.to_owned();
    for (key, entry) in entries {
        let value = match entry {
            Entry::Text(text) => string(text),
            Entry::Yes => "<true/>".to_owned(),
            Entry::List(items) => {
                let items: String = items.iter().map(|item| string(item)).collect();
                format!("<array>{items}</array>")
            }
            Entry::Table(rows) => {
                let rows: String = rows
                    .iter()
                    .map(|(name, value)| format!("<key>{}</key>{}", escaped(name), string(value)))
                    .collect();
                format!("<dict>{rows}</dict>")
            }
        };
        let _ = writeln!(document, "<key>{}</key>{value}", escaped(key));
    }
    document + "</dict>\n</plist>\n"
}

fn text(path: &Path) -> io::Result<&str> {
    path.to_str()
        .ok_or_else(|| io::Error::other(format!("{} is not valid UTF-8", path.display())))
}

fn tool(program: &str, arguments: &[&str]) -> io::Result<Finished> {
    let finished = run(Path::new(program), arguments, Path::new("/"), TOOL_LIMIT)
        .map_err(|error| io::Error::other(error.to_string()))?;
    if finished.success {
        return Ok(finished);
    }
    Err(io::Error::other(format!(
        "{program} failed: {}",
        finished.stderr.trim()
    )))
}

fn when_launchd_is_ready<T>(mut start: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    for wait in BUSY_WAITS {
        match start() {
            Err(error) if error.to_string().contains(BUSY) => thread::sleep(wait),
            ended => return ended,
        }
    }
    start()
}

fn key_of(binary: &[u8]) -> String {
    Sha256::digest(binary)
        .iter()
        .take(KEY_BYTES)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

impl AgentsApp {
    pub(super) fn of(desk: &Path, data: &Path) -> Option<Self> {
        let contents = desk.parent()?.parent()?;
        let is_bundled = contents.file_name() == Some(OsStr::new("Contents"))
            && contents.parent()?.extension() == Some(OsStr::new("app"));
        is_bundled.then(|| Self {
            desk: desk.to_owned(),
            copies: data.join("agents"),
        })
    }

    fn copy(&self) -> io::Result<(PathBuf, String)> {
        let binary = fs::read(&self.desk)?;
        let key = key_of(&binary);
        let identifier = format!("{IDENTIFIER}.{key}");
        let kept = self.copies.join(&key);
        let bundle = format!("{NAME}.app");
        let program = kept
            .join(&bundle)
            .join("Contents")
            .join("MacOS")
            .join(PROGRAM);
        if program.is_file() {
            return Ok((program, identifier));
        }
        let draft = self.copies.join(format!(".{key}-{}", std::process::id()));
        if draft.exists() {
            fs::remove_dir_all(&draft)?;
        }
        let built = self
            .build(&draft.join(&bundle), &binary, &identifier)
            .and_then(|()| fs::rename(&draft, &kept));
        if built.is_err() {
            let _ = fs::remove_dir_all(&draft);
        }
        if program.is_file() {
            return Ok((program, identifier));
        }
        built.map(|()| (program, identifier))
    }

    pub(super) fn remove_old_copies(&self) -> io::Result<()> {
        let copies = match fs::read_dir(&self.copies) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            copies => copies?.collect::<io::Result<Vec<_>>>()?,
        };
        if copies.len() < 2 {
            return Ok(());
        }
        let own = key_of(&fs::read(&self.desk)?);
        let jobs = tool(LAUNCHCTL, &["list"])?.stdout;
        for copy in copies {
            let name = copy.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            let is_old = match name.strip_prefix('.') {
                Some(_) => copy
                    .metadata()?
                    .modified()?
                    .elapsed()
                    .is_ok_and(|age| age > DRAFT_KEPT_FOR),
                None => {
                    name.len() == KEY_BYTES * 2
                        && name != own
                        && !jobs.contains(&format!("{IDENTIFIER}.{name}."))
                }
            };
            if is_old && copy.file_type()?.is_dir() {
                fs::remove_dir_all(copy.path())?;
            }
        }
        Ok(())
    }

    fn build(&self, bundle: &Path, binary: &[u8], identifier: &str) -> io::Result<()> {
        let contents = bundle.join("Contents");
        let programs = contents.join("MacOS");
        let resources = contents.join("Resources");
        fs::create_dir_all(&programs)?;
        fs::create_dir_all(&resources)?;
        let program = programs.join(PROGRAM);
        fs::write(&program, binary)?;
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755))?;
        if let Some(own) = self.desk.parent().and_then(Path::parent) {
            let icon = own.join("Resources").join(ICON);
            if icon.is_file() {
                fs::write(resources.join(ICON), fs::read(icon)?)?;
            }
        }
        let version = env!("CARGO_PKG_VERSION");
        let information = plist(&[
            ("CFBundleIdentifier", Entry::Text(identifier)),
            ("CFBundleName", Entry::Text(NAME)),
            ("CFBundleDisplayName", Entry::Text(NAME)),
            ("CFBundleExecutable", Entry::Text(PROGRAM)),
            ("CFBundleIconFile", Entry::Text(ICON)),
            ("CFBundlePackageType", Entry::Text("APPL")),
            ("CFBundleShortVersionString", Entry::Text(version)),
            ("CFBundleVersion", Entry::Text(version)),
            ("LSUIElement", Entry::Yes),
        ]);
        fs::write(contents.join("Info.plist"), information)?;
        tool(CODESIGN, &["--force", "--sign", "-", text(bundle)?]).map(drop)
    }

    pub(super) fn launch(&self, socket: &Path) -> Result<Box<dyn HostProcess>, TerminalError> {
        let (program, identifier) = self.copy().map_err(|error| {
            io::Error::other(format!(
                "cannot prepare {NAME} from {}: {error}",
                self.desk.display()
            ))
        })?;
        let name = socket
            .file_name()
            .and_then(OsStr::to_str)
            .ok_or_else(|| io::Error::other("the socket has no name"))?;
        let label = format!("{identifier}.{name}");
        let target = format!("gui/{}/{label}", nix::unistd::getuid());
        let log = log_of(socket);
        let description = socket.with_extension("plist");
        let from_desk: Vec<_> = ["HOME", "PATH", "TMPDIR"]
            .into_iter()
            .filter_map(|name| Some((name, std::env::var(name).ok()?)))
            .collect();
        let mut environment = vec![
            (HOST_SOCKET_VARIABLE, text(socket)?),
            (JOB_VARIABLE, target.as_str()),
        ];
        environment.extend(
            from_desk
                .iter()
                .map(|(name, value)| (*name, value.as_str())),
        );
        let job = plist(&[
            ("Label", Entry::Text(&label)),
            (
                "ProgramArguments",
                Entry::List(&[text(&program)?, HOST_ARGUMENT]),
            ),
            ("EnvironmentVariables", Entry::Table(&environment)),
            ("StandardErrorPath", Entry::Text(text(&log)?)),
            ("ProcessType", Entry::Text("Interactive")),
            ("RunAtLoad", Entry::Yes),
            ("AbandonProcessGroup", Entry::Yes),
        ]);
        write_private(&description, job.as_bytes())?;
        let domain = format!("gui/{}", nix::unistd::getuid());
        let started = text(&description).and_then(|description| {
            when_launchd_is_ready(|| tool(LAUNCHCTL, &["bootstrap", &domain, description]))
        });
        fs::remove_file(&description)?;
        started?;
        Ok(Box::new(Job {
            target,
            log,
            checked: Instant::now(),
        }))
    }
}

fn log_of(socket: &Path) -> PathBuf {
    socket.with_extension("log")
}

impl Job {
    fn remove(&self) {
        if let Err(error) = tool(LAUNCHCTL, &["bootout", &self.target]) {
            eprintln!("cannot remove {}: {error}", self.target);
        }
        let _ = fs::remove_file(&self.log);
    }
}

impl HostProcess for Job {
    fn ended(&mut self) -> io::Result<Option<String>> {
        if self.checked.elapsed() < CHECKED_EVERY {
            return Ok(None);
        }
        self.checked = Instant::now();
        let state = tool(LAUNCHCTL, &["print", &self.target])?.stdout;
        let Some(code) = state
            .lines()
            .find_map(|line| line.trim().strip_prefix("last exit code = "))
            .filter(|code| *code != "(never exited)")
        else {
            return Ok(None);
        };
        let said = fs::read(&self.log).unwrap_or_default();
        let said = String::from_utf8_lossy(&said[said.len().saturating_sub(REASON_BYTES)..]);
        let reason = format!("exit code {code}: {}", said.trim());
        self.remove();
        Ok(Some(reason))
    }

    fn stop(&mut self) {
        self.remove();
    }

    fn leave(self: Box<Self>) {}
}

pub(super) fn leave_job() {
    let (Some(target), Some(socket)) = (
        std::env::var_os(JOB_VARIABLE),
        std::env::var_os(HOST_SOCKET_VARIABLE),
    ) else {
        return;
    };
    let _ = fs::remove_file(log_of(Path::new(&socket)));
    let removed = std::process::Command::new(LAUNCHCTL)
        .arg("bootout")
        .arg(target)
        .spawn();
    if let Err(error) = removed {
        eprintln!("cannot remove the launchd job: {error}");
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::{BUSY_WAITS, when_launchd_is_ready};

    const BUSY: &str = "/bin/launchctl failed: Bootstrap failed: 5: Input/output error";

    fn tried(failures: usize, reason: &str) -> (usize, Result<(), String>) {
        let mut tries = 0;
        let ended = when_launchd_is_ready(|| {
            tries += 1;
            if tries <= failures {
                return Err(io::Error::other(reason.to_owned()));
            }
            Ok(())
        });
        (tries, ended.map_err(|error| error.to_string()))
    }

    #[test]
    fn launchd_bận_nhất_thời_thì_thử_lại_tới_khi_mở_được() {
        assert_eq!(tried(2, BUSY), (3, Ok(())));
    }

    #[test]
    fn launchd_vẫn_từ_chối_thì_dừng_và_giữ_nguyên_nhân() {
        assert_eq!(
            tried(usize::MAX, BUSY),
            (BUSY_WAITS.len() + 1, Err(BUSY.to_owned()))
        );
    }

    #[test]
    fn lỗi_khác_của_launchd_thì_không_thử_lại() {
        let reason = "/bin/launchctl failed: Bootstrap failed: 125: Domain does not support";
        assert_eq!(tried(1, reason), (1, Err(reason.to_owned())));
    }
}
