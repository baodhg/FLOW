use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::io::{self, Read, Write};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use rustix::process::{Pid, Signal, kill_process, kill_process_group};

const FIRST_POLL: Duration = Duration::from_micros(250);
const POLL_INTERVAL: Duration = Duration::from_millis(10);
const OUTPUT_SETTLE: Duration = Duration::from_secs(1);
const STOP_GRACE: Duration = Duration::from_secs(2);
const MIB: usize = 1024 * 1024;
const MAX_OUTPUT_BYTES: usize = MIB;
const MAX_REASON_BYTES: usize = MIB;
pub const MAX_ANSWER_BYTES: usize = 64 * MIB;
pub(crate) const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
static GIT_VERSION_CHECK: OnceLock<std::result::Result<(), String>> = OnceLock::new();
type DriverSlot = Arc<Mutex<Option<CachedDriverOverrides>>>;
static CONFIG_CACHE: OnceLock<Mutex<ConfigCache>> = OnceLock::new();
const MAX_CACHED_CONFIGS: usize = 1_024;

struct ConfigCache {
    entries: BTreeMap<std::path::PathBuf, (DriverSlot, u64)>,
    most: usize,
    turn: u64,
}

impl ConfigCache {
    fn new(most: usize) -> Self {
        Self {
            entries: BTreeMap::new(),
            most,
            turn: 0,
        }
    }

    fn slot(&mut self, directory: &Path) -> DriverSlot {
        self.turn += 1;
        let (slot, used) = self.entries.entry(directory.to_path_buf()).or_default();
        *used = self.turn;
        let slot = Arc::clone(slot);
        while self.entries.len() > self.most {
            let oldest = self
                .entries
                .iter()
                .filter(|(_, (slot, _))| Arc::strong_count(slot) == 1)
                .min_by_key(|(_, (_, used))| *used)
                .map(|(path, _)| path.clone());
            let Some(oldest) = oldest else { break };
            self.entries.remove(&oldest);
        }
        slot
    }
}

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
    let mut command = Command::new(program);
    command
        .envs(environment.iter().copied())
        .env_remove("FLOW_MCP_LOCAL_KEY")
        .args(args)
        .current_dir(directory);
    let ended = Job {
        label: &program.display().to_string(),
        limit,
        input: None,
        most: MAX_ANSWER_BYTES,
        is_cut: false,
        has_group: false,
    }
    .run(command)?;
    tracing::debug!(
        program = ?program.file_name(),
        success = ended.success,
        "program finished"
    );
    Ok(ended.into())
}

#[derive(Debug)]
pub struct Written {
    pub success: bool,
    pub stdout: Vec<u8>,
    pub stderr: String,
    pub stderr_skipped: usize,
}

pub fn run_git_as_user(
    args: &[&str],
    directory: &Path,
    limit: Duration,
    input: &[u8],
    environment: &[(&str, &str)],
) -> Result<Written> {
    read_git_as_user(args, directory, limit, input, environment, MAX_ANSWER_BYTES)
}

pub(crate) fn read_git_as_user(
    args: &[&str],
    directory: &Path,
    limit: Duration,
    input: &[u8],
    environment: &[(&str, &str)],
    most: usize,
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
    run_fed(command, "git", limit, input, most)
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
    run_fed(command, "gh", limit, input, MAX_ANSWER_BYTES)
}

fn run_fed(
    command: Command,
    label: &str,
    limit: Duration,
    input: &[u8],
    most: usize,
) -> Result<Written> {
    let ended = Job {
        label,
        limit,
        input: Some(input),
        most,
        is_cut: false,
        has_group: true,
    }
    .run(command)?;
    Ok(Written {
        success: ended.success,
        stdout: ended.stdout.bytes.into(),
        stderr: ended.stderr.text(),
        stderr_skipped: ended.stderr.skipped,
    })
}

pub fn run_git(args: &[&str], directory: &Path, limit: Duration) -> Result<Finished> {
    run_git_over(args, directory, limit, None)
}

pub(crate) fn run_git_over(
    args: &[&str],
    directory: &Path,
    limit: Duration,
    index: Option<&Path>,
) -> Result<Finished> {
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
        .env_remove("FLOW_MCP_LOCAL_KEY")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_ATTR_NOSYSTEM", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_PAGER", "cat")
        .env("PAGER", "cat");
    if let Some(index) = index {
        command.env("GIT_INDEX_FILE", index);
    }
    run_command(command, "git", limit)
}

fn cached_driver_overrides(directory: &Path, limit: Duration) -> Result<Arc<[String]>> {
    let cache = CONFIG_CACHE.get_or_init(|| Mutex::new(ConfigCache::new(MAX_CACHED_CONFIGS)));
    let slot = cache
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .slot(directory);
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
        let mut cache = cache.lock().unwrap_or_else(PoisonError::into_inner);
        if Arc::strong_count(&slot) == 2 {
            cache.entries.remove(directory);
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
        .env_remove("FLOW_MCP_LOCAL_KEY")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_ATTR_NOSYSTEM", "1")
        .env("GIT_TERMINAL_PROMPT", "0");
    let result = run_command(command, "git rev-parse", limit)?;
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
        .env_remove("FLOW_MCP_LOCAL_KEY")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_ATTR_NOSYSTEM", "1")
        .env("GIT_TERMINAL_PROMPT", "0");
    let config = run_command(command, "git config", limit)?;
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

fn run_command(command: Command, label: &str, limit: Duration) -> Result<Finished> {
    let ended = Job {
        label,
        limit,
        input: None,
        most: MAX_OUTPUT_BYTES,
        is_cut: true,
        has_group: false,
    }
    .run(command)?;
    Ok(ended.into())
}

struct Job<'a> {
    label: &'a str,
    limit: Duration,
    input: Option<&'a [u8]>,
    most: usize,
    is_cut: bool,
    has_group: bool,
}

struct Ended {
    success: bool,
    stdout: Held,
    stderr: Held,
}

impl From<Ended> for Finished {
    fn from(ended: Ended) -> Self {
        let mut stderr = ended.stderr.text();
        if ended.stderr.skipped > 0 {
            stderr.insert_str(0, &format!("[{} bytes omitted]\n", ended.stderr.skipped));
        }
        Self {
            success: ended.success,
            stdout: ended.stdout.text(),
            stderr,
            stdout_truncated: ended.stdout.skipped > 0,
        }
    }
}

impl Job<'_> {
    fn run(&self, mut command: Command) -> Result<Ended> {
        let label = self.label;
        if self.has_group {
            command.process_group(0);
        }
        let mut child = command
            .stdin(self.input.map_or_else(Stdio::null, |_| Stdio::piped()))
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .with_context(|| match command.get_current_dir() {
                Some(directory) => format!("cannot start {label} in {}", directory.display()),
                None => format!("cannot start {label}"),
            })?;
        if let (Some(mut sink), Some(input)) = (child.stdin.take(), self.input) {
            let input = input.to_vec();
            thread::spawn(move || sink.write_all(&input));
        }
        let (changed, news) = mpsc::channel();
        let stdout = Pipe::read(child.stdout.take(), Keep::Start(self.most), &changed);
        let stderr = Pipe::read(child.stderr.take(), Keep::End(MAX_REASON_BYTES), &changed);
        let deadline = Instant::now() + self.limit;
        let mut delay = FIRST_POLL;
        let mut exit = None;
        let status = loop {
            let size = self.check_size(&stdout.held());
            if size.is_err() {
                self.stop(&mut child)?;
                size?;
            }
            if exit.is_none() {
                exit = child.try_wait()?.map(|status| (status, Instant::now()));
            }
            let settled = exit.is_none_or(|(_, at)| at.elapsed() >= OUTPUT_SETTLE);
            if let Some((status, _)) = exit
                && (stdout.is_closed() && stderr.is_closed() || settled && stdout.is_quiet())
            {
                break status;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() && settled {
                self.stop(&mut child)?;
                if exit.is_some() {
                    bail!(
                        "{label} ended but a program it started kept writing past {:?}",
                        self.limit
                    );
                }
                bail!("{label} did not finish within {:?}", self.limit);
            }
            let pause = if left.is_zero() {
                delay
            } else {
                delay.min(left)
            };
            delay = match news.recv_timeout(pause) {
                Ok(()) => FIRST_POLL,
                Err(_) => (delay * 2).min(POLL_INTERVAL),
            };
        };
        let stdout = stdout.take(label)?;
        self.check_size(&stdout)?;
        Ok(Ended {
            success: status.success(),
            stdout,
            stderr: stderr.take(label)?,
        })
    }

    fn check_size(&self, stdout: &Held) -> Result<()> {
        if self.is_cut || stdout.skipped == 0 {
            return Ok(());
        }
        bail!("{} wrote more than {} MiB", self.label, self.most / MIB)
    }

    fn stop(&self, child: &mut Child) -> Result<()> {
        let id = Pid::from_child(child);
        if self.has_group {
            let _ = kill_process_group(id, Signal::TERM);
        } else if child.try_wait()?.is_none() {
            let _ = kill_process(id, Signal::TERM);
        }
        let deadline = Instant::now() + STOP_GRACE;
        while child.try_wait()?.is_none() && Instant::now() < deadline {
            thread::sleep(POLL_INTERVAL);
        }
        if self.has_group {
            let _ = kill_process_group(id, Signal::KILL);
        }
        child.kill()?;
        child.wait()?;
        Ok(())
    }
}

#[derive(Clone, Copy)]
enum Keep {
    Start(usize),
    End(usize),
}

struct Held {
    bytes: VecDeque<u8>,
    skipped: usize,
    read_at: Instant,
    is_closed: bool,
    is_taken: bool,
    failure: Option<io::Error>,
}

impl Held {
    fn new() -> Self {
        Self {
            bytes: VecDeque::new(),
            skipped: 0,
            read_at: Instant::now(),
            is_closed: false,
            is_taken: false,
            failure: None,
        }
    }

    fn add(&mut self, chunk: &[u8], keep: Keep) {
        self.read_at = Instant::now();
        if self.is_taken {
            return;
        }
        match keep {
            Keep::Start(most) => {
                let kept = chunk.len().min(most - self.bytes.len());
                self.bytes.extend(&chunk[..kept]);
                self.skipped += chunk.len() - kept;
            }
            Keep::End(most) => {
                self.bytes.extend(chunk);
                let extra = self.bytes.len().saturating_sub(most);
                self.bytes.drain(..extra);
                self.skipped += extra;
            }
        }
    }

    fn text(&self) -> String {
        let (start, end) = self.bytes.as_slices();
        String::from_utf8_lossy(&[start, end].concat()).into_owned()
    }
}

struct Pipe(Arc<Mutex<Held>>);

impl Pipe {
    fn read(
        stream: Option<impl Read + Send + 'static>,
        keep: Keep,
        changed: &mpsc::Sender<()>,
    ) -> Self {
        let pipe = Self(Arc::new(Mutex::new(Held::new())));
        let (writer, changed) = (Self(Arc::clone(&pipe.0)), changed.clone());
        thread::spawn(move || {
            let ended = stream.map_or(Ok(()), |stream| writer.fill(stream, keep, &changed));
            let mut held = writer.held();
            held.failure = ended.err();
            held.is_closed = true;
            drop(held);
            let _ = changed.send(());
        });
        pipe
    }

    fn fill(
        &self,
        mut stream: impl Read,
        keep: Keep,
        changed: &mpsc::Sender<()>,
    ) -> io::Result<()> {
        let mut chunk = [0; 8192];
        loop {
            let count = match stream.read(&mut chunk) {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                count => count?,
            };
            if count == 0 {
                return Ok(());
            }
            let mut held = self.held();
            let was_whole = held.skipped == 0;
            held.add(&chunk[..count], keep);
            if was_whole && held.skipped > 0 {
                let _ = changed.send(());
            }
        }
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn is_closed(&self) -> bool {
        self.held().is_closed
    }

    fn is_quiet(&self) -> bool {
        let held = self.held();
        held.is_closed || held.read_at.elapsed() >= OUTPUT_SETTLE
    }

    fn take(&self, label: &str) -> Result<Held> {
        let mut held = self.held();
        if let Some(error) = held.failure.take() {
            return Err(anyhow!(error).context(format!("cannot read the output of {label}")));
        }
        let mut taken = Held::new();
        std::mem::swap(&mut taken, &mut held);
        held.is_taken = true;
        Ok(taken)
    }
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
        let result = run_command(command, "test", Duration::from_secs(3)).unwrap();
        assert!(!result.success);
        assert_eq!(result.stdout, "ready");
        assert_eq!(result.stderr, "failed");
    }

    #[test]
    fn dừng_khi_quá_hạn_dù_đầu_ra_mở_hay_đóng_sớm() {
        for script in ["exec sleep 3", "exec >&-; exec sleep 3"] {
            let mut command = Command::new("/bin/sh");
            command.args(["-c", script]);
            let result = run_command(command, "test", Duration::from_millis(100));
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
        let result = run_command(command, "test", Duration::from_secs(5)).unwrap();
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
        let slot = CONFIG_CACHE.get().unwrap().lock().unwrap().slot(&first);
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

    fn repositories(root: &Path, count: usize) -> Vec<std::path::PathBuf> {
        let root = root.canonicalize().unwrap();
        (0..count)
            .map(|index| {
                let git = root.join(index.to_string()).join(".git");
                fs::create_dir_all(git.join("objects")).unwrap();
                fs::create_dir(git.join("refs")).unwrap();
                fs::write(git.join("HEAD"), "ref: refs/heads/main\n").unwrap();
                fs::write(
                    git.join("config"),
                    "[core]\n repositoryformatversion = 0\n[filter \"lfs\"]\n clean = git-lfs clean\n smudge = git-lfs smudge\n process = git-lfs filter-process\n",
                )
                .unwrap();
                root.join(index.to_string())
            })
            .collect()
    }

    #[test]
    fn bộ_nhớ_cấu_hình_có_trần_và_bỏ_cây_lâu_không_dùng_trước() {
        let root = tempfile::tempdir().unwrap();
        let trees = repositories(root.path(), 5);
        let mut cache = ConfigCache::new(3);
        let slots: Vec<_> = trees[..3].iter().map(|tree| cache.slot(tree)).collect();
        drop(slots);
        cache.slot(&trees[0]);
        cache.slot(&trees[3]);
        assert_eq!(cache.entries.len(), 3);
        assert!(!cache.entries.contains_key(&trees[1]));
        assert!(cache.entries.contains_key(&trees[0]));

        let held: Vec<_> = [0, 2, 3]
            .map(|index| cache.slot(&trees[index]))
            .into_iter()
            .collect();
        cache.slot(&trees[4]);
        for index in [0, 2, 3] {
            assert!(
                cache.entries.contains_key(&trees[index]),
                "a tree being read was dropped"
            );
        }
        drop(held);
        cache.slot(&trees[1]);
        assert_eq!(cache.entries.len(), 3);
    }

    #[test]
    #[ignore = "opens two hundred small repositories and measures the configuration cache"]
    fn đo_bộ_nhớ_cấu_hình_sau_200_repo() {
        let resident = || {
            let output = Command::new("/bin/ps")
                .args(["-o", "rss=", "-p", &std::process::id().to_string()])
                .output()
                .unwrap();
            String::from_utf8(output.stdout)
                .unwrap()
                .trim()
                .parse::<u64>()
                .unwrap()
        };
        let entries = || {
            CONFIG_CACHE
                .get()
                .map_or(0, |cache| cache.lock().unwrap().entries.len())
        };
        let root = tempfile::tempdir().unwrap();
        let trees = repositories(root.path(), 200);
        cached_driver_overrides(&trees[0], Duration::from_secs(5)).unwrap();
        let before = resident();
        let started = Instant::now();
        for tree in &trees {
            assert_eq!(
                cached_driver_overrides(tree, Duration::from_secs(5))
                    .unwrap()
                    .len(),
                3
            );
        }
        let first = started.elapsed();
        let (opened, opened_entries) = (resident(), entries());
        let started = Instant::now();
        for tree in &trees {
            cached_driver_overrides(tree, Duration::from_secs(5)).unwrap();
        }
        let again = started.elapsed();
        drop(root);
        println!(
            "budget git-config-200 entries={opened_entries} rss_added_kib={} first_ms={} again_ms={} entries_after={}",
            opened.saturating_sub(before),
            first.as_millis(),
            again.as_millis(),
            entries()
        );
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
