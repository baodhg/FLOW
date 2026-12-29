use std::fmt;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use crate::probe::{self, ProbeLimits};

const LIMITS: ProbeLimits = ProbeLimits {
    time: Duration::from_secs(3),
    bytes: 4096,
    grace: Duration::ZERO,
};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct AgentVersion(pub [u32; 3]);

impl fmt::Display for AgentVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [major, minor, patch] = self.0;
        write!(formatter, "{major}.{minor}.{patch}")
    }
}

impl AgentVersion {
    fn parse(output: &str) -> Option<Self> {
        let word = output.split_ascii_whitespace().next()?;
        let mut parts = word.split('.').map(|part| part.parse().ok());
        let version = [parts.next()??, parts.next()??, parts.next()??];
        parts.next().is_none().then_some(Self(version))
    }

    pub fn read(program: &Path) -> Result<Self, String> {
        let mut command = Command::new(program);
        command.arg("--version").current_dir("/tmp");
        let probed = probe::run(&mut command, LIMITS, |exchange| {
            exchange.read_to_end(|| false)
        });
        let output = probed.result.map_err(|error| error.to_string())?;
        Self::parse(&String::from_utf8_lossy(&output))
            .ok_or_else(|| "--version did not print a version number".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn chỉ_nhận_số_phiên_bản_đủ_ba_phần_ở_đầu_dòng() {
        for (output, expected) in [
            ("2.1.358 (Claude Code)\n", Some([2, 1, 358])),
            ("2.1.335", Some([2, 1, 335])),
            ("2.1", None),
            ("2.1.3.4", None),
            ("claude 2.1.358", None),
            ("2.1.x", None),
            ("", None),
        ] {
            assert_eq!(
                AgentVersion::parse(output),
                expected.map(AgentVersion),
                "{output}"
            );
        }
        assert!(AgentVersion([2, 1, 335]) > AgentVersion([2, 1, 99]));
        assert!(AgentVersion([2, 1, 335]) < AgentVersion([10, 0, 0]));
    }

    #[test]
    fn đọc_phiên_bản_từ_chương_trình_và_nêu_lý_do_khi_không_đọc_được() {
        let root = tempfile::tempdir().unwrap();
        let program = root.path().join("claude");
        let read = |script: &str| {
            std::fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
            AgentVersion::read(&program)
        };
        assert_eq!(
            read("[ \"$*\" = --version ] && echo '2.1.358 (Claude Code)'"),
            Ok(AgentVersion([2, 1, 358]))
        );
        assert!(read("echo hello").unwrap_err().contains("version number"));
        assert!(
            read("head -c 9000 /dev/zero")
                .unwrap_err()
                .contains("exceeded")
        );
        let missing = AgentVersion::read(&root.path().join("missing")).unwrap_err();
        assert!(missing.contains("cannot start"));
    }
}
