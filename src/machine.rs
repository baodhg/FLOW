use std::env;
use std::path::{Path, PathBuf};
use std::time::Duration;

use schemars::JsonSchema;
use serde::Serialize;

use crate::process;

const TIME_LIMIT: Duration = Duration::from_secs(5);
const RUNTIMES: &[&str] = &["llama-server", "ollama", "mlx_lm.server"];

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct Machine {
    pub chip: Option<String>,
    pub memory_bytes: Option<u64>,
    pub swap_used_mb: Option<f64>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Runtime {
    pub name: &'static str,
    pub path: Option<PathBuf>,
}

impl Machine {
    pub fn read() -> Self {
        Self {
            chip: sysctl("machdep.cpu.brand_string"),
            memory_bytes: sysctl("hw.memsize").and_then(|value| value.parse().ok()),
            swap_used_mb: sysctl("vm.swapusage").and_then(|value| parse_swap_used(&value)),
        }
    }
}

pub fn runtimes() -> Vec<Runtime> {
    RUNTIMES
        .iter()
        .map(|name| Runtime {
            name,
            path: find_program(name),
        })
        .collect()
}

fn find_program(name: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?)
        .map(|directory| directory.join(name))
        .find(|candidate| candidate.is_file())
}

pub(crate) fn sysctl(key: &str) -> Option<String> {
    let finished = process::run(
        Path::new("/usr/sbin/sysctl"),
        &["-n", key],
        Path::new("/"),
        TIME_LIMIT,
    )
    .ok()?;
    finished
        .success
        .then(|| finished.stdout.trim().to_owned())
        .filter(|value| !value.is_empty())
}

fn parse_swap_used(value: &str) -> Option<f64> {
    let used = value.split("used = ").nth(1)?.split_whitespace().next()?;
    used.strip_suffix('M')?.replace(',', ".").parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn đọc_được_swap_đang_dùng() {
        let value = "total = 2048.00M  used = 757.38M  free = 1290.62M  (encrypted)";
        assert_eq!(parse_swap_used(value), Some(757.38));
        assert_eq!(parse_swap_used("unknown"), None);
    }
}
