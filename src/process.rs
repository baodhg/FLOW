use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};

const POLL_INTERVAL: Duration = Duration::from_millis(10);
const MAX_OUTPUT_BYTES: usize = 1024 * 1024;
const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
static GIT_VERSION_CHECK: OnceLock<std::result::Result<(), String>> = OnceLock::new();

#[derive(Debug)]
pub struct Finished {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
    pub stdout_truncated: bool,
}

pub fn run(program: &Path, args: &[&str], directory: &Path, limit: Duration) -> Result<Finished> {
    let mut child = Command::new(program)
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

pub fn run_git(args: &[&str], directory: &Path, limit: Duration) -> Result<Finished> {
    ensure_git_version(directory)?;
    let overrides = configured_driver_overrides(directory, limit)?;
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
    for setting in overrides {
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

fn configured_driver_overrides(directory: &Path, limit: Duration) -> Result<Vec<String>> {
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
    Ok(config
        .stdout
        .split('\0')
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
        .collect())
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
    let stdout = collect_capped(child.stdout.take(), MAX_OUTPUT_BYTES);
    let stderr = collect(child.stderr.take());
    let deadline = Instant::now() + limit;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if Instant::now() >= deadline {
            child.kill()?;
            child.wait()?;
            bail!("{label} did not finish within {limit:?}");
        }
        thread::sleep(POLL_INTERVAL);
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
    use super::*;

    #[test]
    fn yêu_cầu_git_từ_phiên_bản_2_40() {
        assert!(supports_attr_source("git version 2.40.0"));
        assert!(supports_attr_source("git version 2.54.0 (Apple Git-157)"));
        assert!(!supports_attr_source("git version 2.39.9"));
        assert!(!supports_attr_source("unknown"));
    }
}
