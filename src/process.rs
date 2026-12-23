use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};

const POLL_INTERVAL: Duration = Duration::from_millis(10);

#[derive(Debug)]
pub struct Finished {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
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
    })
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
