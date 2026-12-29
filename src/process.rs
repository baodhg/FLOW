use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock, mpsc};
use std::thread;
use std::time::{Duration, Instant};
use std::{sync::Arc, sync::PoisonError};

use anyhow::{Context, Result, anyhow, bail};

const FIRST_POLL: Duration = Duration::from_micros(250);
const POLL_INTERVAL: Duration = Duration::from_millis(10);
const MAX_OUTPUT_BYTES: usize = 1024 * 1024;
pub(crate) const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
static GIT_VERSION_CHECK: OnceLock<std::result::Result<(), String>> = OnceLock::new();
type DriverSlot = Arc<Mutex<Option<CachedDriverOverrides>>>;
static CONFIG_CACHE: OnceLock<Mutex<BTreeMap<std::path::PathBuf, DriverSlot>>> = OnceLock::new();

#[derive(Clone, Debug, PartialEq, Eq)]
struct ConfigFileStamp {
    path: std::path::PathBuf,
    #[cfg(unix)]
    identity: Option<(u64, u64, i64, i64)>,
    length: Option<u64>,
    modified: Option<std::time::SystemTime>,
}

impl ConfigFileStamp {
    fn from_path(path: impl AsRef<Path>) -> Self {
        let path = path.as_ref().to_path_buf();
        Self::metadata(path)
    }

    fn metadata(path: std::path::PathBuf) -> Self {
        let metadata = std::fs::metadata(&path).ok();
        Self {
            path,
            #[cfg(unix)]
            identity: metadata.as_ref().map(|meta| {
                use std::os::unix::fs::MetadataExt;
                (meta.dev(), meta.ino(), meta.ctime(), meta.ctime_nsec())
            }),
            length: metadata.as_ref().map(std::fs::Metadata::len),
            modified: metadata.and_then(|metadata| metadata.modified().ok()),
        }
    }

    fn current(&self) -> Self {
        Self::metadata(self.path.clone())
    }
}

#[derive(Clone)]
struct CachedDriverOverrides {
    origins: Vec<ConfigFileStamp>,
    overrides: Arc<[String]>,
}

#[derive(Debug)]
pub struct Finished {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
    pub stdout_truncated: bool,
}

pub fn run(program: &Path, args: &[&str], directory: &Path, limit: Duration) -> Result<Finished> {
    run_with(program, args, directory, limit, &[])
}

pub fn run_with(
    program: &Path,
    args: &[&str],
    directory: &Path,
    limit: Duration,
    environment: &[(&str, &str)],
) -> Result<Finished> {
    let mut child = Command::new(program)
        .envs(environment.iter().copied())
        .env_remove("FLOW_MCP_LOCAL_KEY")
        .args(args)
        .current_dir(directory)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("cannot start {}", program.display()))?;
    let stdout = collect(child.stdout.take());
    let stderr = collect(child.stderr.take());
    let deadline = Instant::now() + limit;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() >= deadline {
            child.kill()?;
            child.wait()?;
            bail!("{} did not finish within {limit:?}", program.display());
        }
        thread::sleep(POLL_INTERVAL);
    };
    tracing::debug!(
        program = ?program.file_name(),
        success = status.success(),
        "program finished"
    );
    Ok(Finished {
        success: status.success(),
        stdout: join(stdout)?,
        stderr: join(stderr)?,
        stdout_truncated: false,
    })
}

#[derive(Debug)]
pub struct Written {
    pub success: bool,
    pub stdout: Vec<u8>,
    pub stderr: String,
}

pub fn run_git_as_user(
    args: &[&str],
    directory: &Path,
    limit: Duration,
    input: &[u8],
    environment: &[(&str, &str)],
) -> Result<Written> {
    let mut command = Command::new("git");
    command
        .args(["-c", "core.fsmonitor=false", "-c", "color.ui=false"])
        .args(["-c", "core.pager=cat"])
        .args(args.contains(&"--").then_some("--literal-pathspecs"))
        .args(args)
        .current_dir(directory)
        .envs(environment.iter().copied())
        .env_remove("FLOW_MCP_LOCAL_KEY")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_EDITOR", "true")
        .env("GIT_SEQUENCE_EDITOR", "true");
    run_fed(command, "git", limit, input)
}

pub fn run_gh(
    args: &[&str],
    directory: &Path,
    limit: Duration,
    input: &[u8],
    environment: &[(&str, &str)],
) -> Result<Written> {
    let mut command = Command::new("gh");
    command
        .args(args)
        .current_dir(directory)
        .envs(environment.iter().copied())
        .env_remove("FLOW_MCP_LOCAL_KEY")
        .env("GH_PROMPT_DISABLED", "1")
        .env("GH_NO_UPDATE_NOTIFIER", "1")
        .env("NO_COLOR", "1");
    run_fed(command, "gh", limit, input)
}

fn run_fed(mut command: Command, label: &str, limit: Duration, input: &[u8]) -> Result<Written> {
    use std::os::unix::process::CommandExt;
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()
        .with_context(|| format!("cannot start {label}"))?;
    let input = input.to_vec();
    let sink = child.stdin.take();
    let feeding = thread::spawn(move || {
        if let Some(mut sink) = sink {
            let _ = std::io::Write::write_all(&mut sink, &input);
        }
    });
    let stdout = child.stdout.take();
    let reading = thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout.map_or(Ok(0), |mut stream| stream.read_to_end(&mut bytes))?;
        std::io::Result::Ok(bytes)
    });
    let stderr = collect(child.stderr.take());
    let deadline = Instant::now() + limit;
    let mut delay = FIRST_POLL;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() >= deadline {
            let group = format!("-{}", child.id());
            let _ = Command::new("/bin/kill")
                .args(["-TERM", "--", &group])
                .status();
            thread::sleep(POLL_INTERVAL);
            child.kill()?;
            child.wait()?;
            bail!("{label} did not finish within {limit:?}");
        }
        thread::sleep(delay);
        delay = (delay * 2).min(POLL_INTERVAL);
    };
    feeding
        .join()
        .map_err(|_| anyhow!("cannot send input to {label}"))?;
    let stdout = reading
        .join()
        .map_err(|_| anyhow!("cannot read {label} output"))??;
    Ok(Written {
        success: status.success(),
        stdout,
        stderr: join(stderr)?,
    })
}

pub fn run_git(args: &[&str], directory: &Path, limit: Duration) -> Result<Finished> {
    ensure_git_version(directory)?;
    let overrides = cached_driver_overrides(directory, limit)?;
    let mut command = Command::new("git");
    command.args([
        "-c",
        "core.fsmonitor=false",
        "-c",
        "core.attributesFile=/dev/null",
        "-c",
        "core.hooksPath=/dev/null",
        "-c",
        "core.pager=cat",
        "-c",
        "pager.diff=false",
        "-c",
        "diff.external=",
        "-c",
        "color.ui=false",
    ]);
    for setting in overrides.iter() {
        command.arg("-c").arg(setting);
    }
    command
        .arg(format!("--attr-source={EMPTY_TREE}"))
        .args(args)
        .current_dir(directory)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_ATTR_NOSYSTEM", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_PAGER", "cat")
        .env("PAGER", "cat");
    run_command(command, "git", directory, limit)
}

fn cached_driver_overrides(directory: &Path, limit: Duration) -> Result<Arc<[String]>> {
    let cache = CONFIG_CACHE.get_or_init(|| Mutex::new(BTreeMap::new()));
    let slot = {
        let mut entries = cache.lock().unwrap_or_else(PoisonError::into_inner);
        entries.entry(directory.to_path_buf()).or_default().clone()
    };
    let mut entry = slot.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(cached) = entry.as_ref()
        && cached
            .origins
            .iter()
            .all(|origin| origin.current() == *origin)
    {
        return Ok(Arc::clone(&cached.overrides));
    }
    *entry = None;
    let result = load_driver_overrides(directory, limit, &mut entry);
    if entry.is_none() {
        let mut entries = cache.lock().unwrap_or_else(PoisonError::into_inner);
        if Arc::strong_count(&slot) == 2 {
            entries.remove(directory);
        }
    }
    result
}

fn load_driver_overrides(
    directory: &Path,
    limit: Duration,
    entry: &mut Option<CachedDriverOverrides>,
) -> Result<Arc<[String]>> {
    let marker = ConfigFileStamp::from_path(directory.join(".git"));
    let paths = git_config_paths(directory, limit)?;
    let before = config_file_stamps_for_paths(&paths);
    let (output, overrides) = configured_driver_overrides(directory, limit)?;
    let after = config_file_stamps_for_paths(&paths);
    let overrides = Arc::from(overrides);
    if marker.length.is_some()
        && marker.current() == marker
        && let Some(mut cached) = config_cache_entry(
            directory,
            &paths,
            before,
            &output,
            after,
            Arc::clone(&overrides),
        )
    {
        cached.origins.push(marker);
        *entry = Some(cached);
    }
    Ok(overrides)
}

fn git_config_paths(directory: &Path, limit: Duration) -> Result<Vec<std::path::PathBuf>> {
    let mut command = Command::new("git");
    command
        .args([
            "rev-parse",
            "--path-format=absolute",
            "--git-common-dir",
            "--git-dir",
        ])
        .current_dir(directory)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_ATTR_NOSYSTEM", "1")
        .env("GIT_TERMINAL_PROMPT", "0");
    let result = run_command(command, "git rev-parse", directory, limit)?;
    if !result.success || result.stdout_truncated {
        return Err(anyhow!("cannot locate repository git configuration files"));
    }
    let directories = result
        .stdout
        .lines()
        .map(std::path::PathBuf::from)
        .collect::<Vec<_>>();
    if directories.len() != 2 || directories.iter().any(|path| !path.is_absolute()) {
        return Err(anyhow!("cannot locate repository git configuration files"));
    }
    let common_dir = &directories[0];
    let git_dir = &directories[1];
    let paths = BTreeSet::from([common_dir.join("config"), git_dir.join("config.worktree")]);
    Ok(paths.into_iter().collect())
}

fn configured_driver_overrides(directory: &Path, limit: Duration) -> Result<(String, Vec<String>)> {
    let mut command = Command::new("git");
    command
        .args([
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.hooksPath=/dev/null",
            "config",
            "--local",
            "--includes",
            "--null",
            "--show-origin",
            "--name-only",
            "--list",
        ])
        .current_dir(directory)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_ATTR_NOSYSTEM", "1")
        .env("GIT_TERMINAL_PROMPT", "0");
    let config = run_command(command, "git config", directory, limit)?;
    if !config.success || config.stdout_truncated {
        return Err(anyhow!(
            "cannot inspect repository git driver configuration safely"
        ));
    }
    let keys = config_keys(&config.stdout);
    let overrides = keys
        .iter()
        .filter(|key| {
            let key = key.to_ascii_lowercase();
            (key.starts_with("filter.")
                && [".process", ".clean", ".smudge"]
                    .iter()
                    .any(|suffix| key.ends_with(suffix)))
                || (key.starts_with("diff.")
                    && [".textconv", ".command"]
                        .iter()
                        .any(|suffix| key.ends_with(suffix)))
        })
        .map(|key| format!("{key}="))
        .collect();
    Ok((config.stdout, overrides))
}

fn config_keys(output: &str) -> Vec<String> {
    output
        .split('\0')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

fn config_source_paths(output: &str) -> Option<BTreeSet<std::path::PathBuf>> {
    let values = output.split('\0').collect::<Vec<_>>();
    if values.len() % 2 != 1 {
        return None;
    }
    if values.chunks(2).any(|pair| {
        pair.len() == 2
            && (pair[1].to_ascii_lowercase().starts_with("include.")
                || pair[1].to_ascii_lowercase().starts_with("includeif."))
    }) {
        return None;
    }
    let paths = values
        .chunks(2)
        .filter(|pair| pair.len() == 2)
        .map(|pair| pair[0].strip_prefix("file:").map(std::path::PathBuf::from))
        .collect::<Option<BTreeSet<_>>>()?;
    Some(paths)
}

fn config_file_stamps_for_paths(paths: &[std::path::PathBuf]) -> Vec<ConfigFileStamp> {
    paths
        .iter()
        .cloned()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(ConfigFileStamp::from_path)
        .collect()
}

fn config_cache_entry(
    directory: &Path,
    paths: &[std::path::PathBuf],
    before: Vec<ConfigFileStamp>,
    output: &str,
    after: Vec<ConfigFileStamp>,
    overrides: Arc<[String]>,
) -> Option<CachedDriverOverrides> {
    if before != after {
        return None;
    }
    let reported = config_source_paths(output)?;
    if !reported
        .iter()
        .all(|origin| paths.contains(&directory.join(origin)))
    {
        return None;
    }
    if config_file_stamps_for_paths(paths) != after {
        return None;
    }
    Some(CachedDriverOverrides {
        origins: after,
        overrides,
    })
}

fn ensure_git_version(directory: &Path) -> Result<()> {
    let check = GIT_VERSION_CHECK.get_or_init(|| {
        let result = run(
            Path::new("git"),
            &["--version"],
            directory,
            Duration::from_secs(5),
        )
        .map_err(|error| error.to_string())?;
        if !result.success || !supports_attr_source(&result.stdout) {
            return Err(
                "git 2.40 or newer is required for safe repository inspection (--attr-source)"
                    .to_owned(),
            );
        }
        Ok(())
    });
    check.clone().map_err(anyhow::Error::msg)
}

fn supports_attr_source(output: &str) -> bool {
    let Some(version) = output.split_whitespace().nth(2) else {
        return false;
    };
    let mut parts = version
        .split('.')
        .filter_map(|part| part.parse::<u32>().ok());
    let Some(major) = parts.next() else {
        return false;
    };
    let Some(minor) = parts.next() else {
        return false;
    };
    major > 2 || (major == 2 && minor >= 40)
}

fn run_command(
    mut command: Command,
    label: &str,
    directory: &Path,
    limit: Duration,
) -> Result<Finished> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("cannot start {label} in {}", directory.display()))?;
    let (closed, output_closed) = mpsc::channel();
    let stdout = collect_capped(child.stdout.take(), MAX_OUTPUT_BYTES, closed);
    let stderr = collect(child.stderr.take());
    let deadline = Instant::now() + limit;
    let _ = output_closed.recv_timeout(limit);
    let mut delay = FIRST_POLL;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            child.kill()?;
            child.wait()?;
            bail!("{label} did not finish within {limit:?}");
        }
        thread::sleep(delay.min(remaining));
        delay = (delay * 2).min(POLL_INTERVAL);
    };
    let (stdout, stdout_truncated) = join_capped(stdout)?;
    Ok(Finished {
        success: status.success(),
        stdout,
        stderr: join(stderr)?,
        stdout_truncated,
    })
}

fn collect_capped(
    stream: Option<impl Read + Send + 'static>,
    limit: usize,
    closed: mpsc::Sender<()>,
) -> thread::JoinHandle<std::io::Result<(String, bool)>> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let mut truncated = false;
        if let Some(mut stream) = stream {
            let mut chunk = [0; 8192];
            loop {
                let count = stream.read(&mut chunk)?;
                if count == 0 {
                    break;
                }
                let room = limit.saturating_sub(bytes.len());
                let kept = count.min(room);
                bytes.extend_from_slice(&chunk[..kept]);
                truncated |= kept < count;
            }
        }
        let _ = closed.send(());
        Ok((String::from_utf8_lossy(&bytes).into_owned(), truncated))
    })
}

fn join_capped(
    handle: thread::JoinHandle<std::io::Result<(String, bool)>>,
) -> Result<(String, bool)> {
    Ok(handle
        .join()
        .map_err(|_| anyhow!("output reader stopped unexpectedly"))??)
}

fn collect(
    stream: Option<impl Read + Send + 'static>,
) -> thread::JoinHandle<std::io::Result<String>> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut stream) = stream {
            stream.read_to_end(&mut bytes)?;
        }
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    })
}

fn join(handle: thread::JoinHandle<std::io::Result<String>>) -> Result<String> {
    Ok(handle
        .join()
        .map_err(|_| anyhow!("output reader stopped unexpectedly"))??)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn đóng_đầu_ra_sớm_vẫn_chờ_mã_thoát_và_đọc_lỗi() {
        let mut command = Command::new("/bin/sh");
        command.args([
            "-c",
            "printf ready; exec >&-; sleep 0.05; printf failed >&2; exit 7",
        ]);
        let result = run_command(command, "test", Path::new("."), Duration::from_secs(3)).unwrap();
        assert!(!result.success);
        assert_eq!(result.stdout, "ready");
        assert_eq!(result.stderr, "failed");
    }

    #[test]
    fn dừng_khi_quá_hạn_dù_đầu_ra_mở_hay_đóng_sớm() {
        for script in ["exec sleep 3", "exec >&-; exec sleep 3"] {
            let mut command = Command::new("/bin/sh");
            command.args(["-c", script]);
            let result = run_command(command, "test", Path::new("."), Duration::from_millis(100));
            assert!(
                result.unwrap_err().to_string().contains("did not finish"),
                "{script}"
            );
        }
    }

    #[test]
    fn đọc_hết_ống_khi_đầu_ra_vượt_giới_hạn() {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", "head -c 1200000 /dev/zero; printf done >&2"]);
        let result = run_command(command, "test", Path::new("."), Duration::from_secs(5)).unwrap();
        assert!(result.success && result.stdout_truncated);
        assert_eq!(result.stdout.len(), MAX_OUTPUT_BYTES);
        assert_eq!(result.stderr, "done");
    }

    #[test]
    fn yêu_cầu_git_từ_phiên_bản_2_40() {
        assert!(supports_attr_source("git version 2.40.0"));
        assert!(supports_attr_source("git version 2.54.0 (Apple Git-157)"));
        assert!(!supports_attr_source("git version 2.39.9"));
        assert!(!supports_attr_source("unknown"));
    }

    #[test]
    fn git_config_origins_are_paired_with_keys() {
        let output =
            "file:/repo/.git/config\0filter.sample.clean\0file:/tmp/extra\0core.hooksPath\0";
        assert_eq!(
            config_keys(output),
            vec!["filter.sample.clean", "core.hooksPath"]
        );
        assert_eq!(
            config_source_paths(output),
            Some(BTreeSet::from([
                "/repo/.git/config".into(),
                "/tmp/extra".into()
            ]))
        );
    }

    #[test]
    fn include_configs_remain_uncached() {
        let output = "file:/repo/.git/config\0includeif.gitdir:/repo/.git.path\0";
        assert!(config_source_paths(output).is_none());
    }

    #[test]
    fn config_file_changes_invalidate_cached_values() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("config");
        fs::write(&path, "[core]\n\thooksPath = /dev/null\n").unwrap();
        let before = ConfigFileStamp::from_path(&path);
        fs::write(&path, "[core]\n\thooksPath = /tmp/hooks\n").unwrap();
        let after = ConfigFileStamp::from_path(&path);
        assert_ne!(before, after);
    }

    #[test]
    fn config_file_stamp_records_missing_files() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("config");
        let stamp = ConfigFileStamp::from_path(&path);
        assert_eq!(stamp.current(), stamp);
        fs::write(&path, "[core]\n").unwrap();
        assert_ne!(stamp.current(), stamp);
    }

    #[test]
    fn empty_git_config_still_watches_common_and_worktree_config_files() {
        let directory = tempfile::tempdir().unwrap();
        let status = Command::new("git")
            .args(["init", "-q"])
            .current_dir(directory.path())
            .status()
            .unwrap();
        assert!(status.success());
        let paths = git_config_paths(directory.path(), Duration::from_secs(5)).unwrap();
        let before = config_file_stamps_for_paths(&paths);
        let entry = config_cache_entry(
            directory.path(),
            &paths,
            before.clone(),
            "",
            before,
            Arc::from([]),
        )
        .unwrap();
        assert!(
            entry
                .origins
                .iter()
                .any(|origin| origin.path.ends_with("config"))
        );
        assert!(
            entry
                .origins
                .iter()
                .any(|origin| origin.path.ends_with("config.worktree"))
        );
        assert!(
            entry
                .origins
                .iter()
                .any(|origin| origin.path.ends_with("config.worktree") && origin.length.is_none())
        );
    }

    #[test]
    fn đổi_đích_git_thì_không_dùng_lại_cấu_hình_cũ() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().canonicalize().unwrap();
        for name in ["first", "second"] {
            let repo = directory.join(name);
            assert!(
                Command::new("git")
                    .args(["init", "-q"])
                    .arg(&repo)
                    .status()
                    .unwrap()
                    .success()
            );
            let git = repo.join(".git");
            fs::write(
                git.join("config"),
                format!("[filter \"{name}\"]\n clean = disabled\n"),
            )
            .unwrap();
            fs::write(
                directory.join(".git"),
                format!("gitdir: {}\n", git.display()),
            )
            .unwrap();
            let settings = cached_driver_overrides(&directory, Duration::from_secs(5)).unwrap();
            assert_eq!(settings[0], format!("filter.{name}.clean="));
        }
    }

    #[test]
    fn giữ_khóa_một_cây_không_chặn_cây_khác() {
        let root = tempfile::tempdir().unwrap();
        let first = root.path().canonicalize().unwrap().join("one");
        let second = root.path().canonicalize().unwrap().join("two");
        for path in [&first, &second] {
            assert!(
                Command::new("git")
                    .args(["init", "-q"])
                    .arg(path)
                    .status()
                    .unwrap()
                    .success()
            );
        }
        cached_driver_overrides(&first, Duration::from_secs(5)).unwrap();
        let slot = CONFIG_CACHE.get().unwrap().lock().unwrap()[&first].clone();
        let guard = slot.lock().unwrap();
        let (send, receive) = std::sync::mpsc::channel();
        let worker = thread::spawn(move || {
            let _ = send.send(cached_driver_overrides(&second, Duration::from_secs(5)));
        });
        let result = receive.recv_timeout(Duration::from_secs(5));
        drop(guard);
        worker.join().unwrap();
        result.unwrap().unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn hai_agent_dùng_chung_cấu_hình_đến_khi_tệp_đổi() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().canonicalize().unwrap();
        assert!(
            Command::new("git")
                .args(["init", "-q"])
                .current_dir(&directory)
                .status()
                .unwrap()
                .success()
        );
        let config = directory.join(".git/config");
        fs::write(&config, "[filter \"test\"]\n clean = disabled\n").unwrap();
        let load = || cached_driver_overrides(&directory, Duration::from_secs(5)).unwrap();
        let first = load();
        let second = load();
        assert_eq!(first.len(), 1);
        assert!(Arc::ptr_eq(&first, &second));
        let replacement = directory.join("next");
        fs::write(&replacement, "[filter \"next\"]\n clean = disabled\n").unwrap();
        let modified = fs::metadata(&config).unwrap().modified().unwrap();
        fs::File::options()
            .write(true)
            .open(&replacement)
            .unwrap()
            .set_modified(modified)
            .unwrap();
        fs::rename(replacement, &config).unwrap();
        assert_eq!(load()[0], "filter.next.clean=");
        fs::write(&config, "").unwrap();
        assert!(load().is_empty());
        assert_eq!(first[0], "filter.test.clean=");
    }

    #[test]
    fn empty_config_cache_is_invalidated_when_filter_is_added() {
        let directory = tempfile::tempdir().unwrap();
        let status = Command::new("git")
            .args(["init", "-q"])
            .current_dir(directory.path())
            .status()
            .unwrap();
        assert!(status.success());
        fs::write(directory.path().join(".git/config"), "").unwrap();
        assert!(
            cached_driver_overrides(directory.path(), Duration::from_secs(5))
                .unwrap()
                .is_empty()
        );
        fs::write(
            directory.path().join(".git/config"),
            "[filter \"x\"]\n\tclean = evil\n",
        )
        .unwrap();
        assert_eq!(
            cached_driver_overrides(directory.path(), Duration::from_secs(5))
                .unwrap()
                .as_ref(),
            ["filter.x.clean="]
        );
    }

    #[test]
    fn config_changes_during_scan_prevent_cache_creation() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("config");
        fs::write(&path, "[core]\n").unwrap();
        let paths = vec![path.clone()];
        let before = config_file_stamps_for_paths(&paths);
        fs::write(&path, "[filter \"x\"]\n\tclean = evil\n").unwrap();
        let after = config_file_stamps_for_paths(&paths);
        let output = format!("file:{}\0filter.x.clean\0", path.display());
        assert!(
            config_cache_entry(
                directory.path(),
                &paths,
                before,
                &output,
                after,
                Arc::from(["filter.x.clean=".to_owned()])
            )
            .is_none()
        );
    }

    #[test]
    fn linked_worktree_watches_common_and_private_config_files() {
        let directory = tempfile::tempdir().unwrap();
        let repository = directory.path().join("repo");
        let worktree = directory.path().join("linked");
        fs::create_dir(&repository).unwrap();
        let init = Command::new("git")
            .args(["init", "-q", "-b", "main"])
            .current_dir(&repository)
            .status()
            .unwrap();
        assert!(init.success());
        for (key, value) in [
            ("user.name", "Test"),
            ("user.email", "test@example.invalid"),
        ] {
            let status = Command::new("git")
                .args(["config", key, value])
                .current_dir(&repository)
                .status()
                .unwrap();
            assert!(status.success());
        }
        fs::write(repository.join("tracked.txt"), "base\n").unwrap();
        let status = Command::new("git")
            .args(["add", "."])
            .current_dir(&repository)
            .status()
            .unwrap();
        assert!(status.success());
        let status = Command::new("git")
            .args(["commit", "-qm", "base"])
            .current_dir(&repository)
            .status()
            .unwrap();
        assert!(status.success());
        let status = Command::new("git")
            .args(["worktree", "add", "-q", "--detach"])
            .arg(&worktree)
            .arg("main")
            .current_dir(&repository)
            .status()
            .unwrap();
        assert!(status.success());
        let paths = git_config_paths(&worktree, Duration::from_secs(5)).unwrap();
        assert_eq!(paths.len(), 2);
        assert!(paths.iter().any(|path| path.ends_with(".git/config")));
        assert!(paths.iter().any(|path| path.ends_with("config.worktree")));
        assert!(
            !paths
                .iter()
                .any(|path| path.ends_with(".git/worktrees/linked/config"))
        );
    }
}
