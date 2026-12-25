use std::io::Read;

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use crate::workspace::{is_sensitive_path, redact, redact_harness};

const MAX_BYTES: u64 = 65536;

#[derive(Serialize)]
#[serde(transparent)]
pub struct Handoff(Document);

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Document {
    version: u8,
    task: Task,
    source: Source,
    decisions: Vec<String>,
    constraints: Vec<String>,
    completed: Vec<String>,
    in_progress: Vec<String>,
    pending: Vec<String>,
    files: Vec<String>,
    attempts: Vec<String>,
    verification: Vec<Verification>,
    unknowns: Vec<String>,
    omissions: Vec<String>,
    next: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Task {
    id: String,
    goal: String,
    status: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Source {
    agent: String,
    project: String,
    worktree: String,
    branch: String,
    commit: String,
    state: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Verification {
    check: String,
    result: String,
    reference: String,
}

fn label(value: &str) -> bool {
    !value.is_empty()
        && !value.starts_with(char::is_whitespace)
        && !value.contains([':', '/', '\\', '\u{2028}', '\u{2029}'])
        && !value.contains(char::is_control)
}

fn commit(value: &str) -> bool {
    matches!(value.len(), 40 | 64)
        && value
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn relative_file(value: &str) -> bool {
    !value.contains(['\\', '\u{2028}', '\u{2029}'])
        && !value.contains(char::is_control)
        && !matches!(value.as_bytes(), [b'A'..=b'Z' | b'a'..=b'z', b':', ..])
        && value
            .split('/')
            .all(|part| !matches!(part, "" | "." | ".."))
        && !is_sensitive_path(value)
}

fn check_values(value: &serde_json::Value) -> Result<()> {
    match value {
        serde_json::Value::String(text) => {
            ensure!(
                !text.trim().is_empty() && text.chars().count() <= 1024,
                "expected 1 to 1024 characters with non-blank text"
            );
            ensure!(
                redact_harness(text).1 == 0 && redact(text, true).1 == 0,
                "possible secret in handoff"
            );
            ensure!(
                !text
                    .lines()
                    .any(|line| line.starts_with("diff --git ") || line.starts_with("@@ -")),
                "remove raw diffs before saving"
            );
        }
        serde_json::Value::Array(items) => {
            ensure!(items.len() <= 64, "handoff list exceeds 64 items");
            for item in items {
                check_values(item)?;
            }
        }
        serde_json::Value::Object(fields) => {
            for (name, item) in fields {
                check_values(item).with_context(|| format!("invalid {name}"))?;
            }
        }
        _ => {}
    }
    Ok(())
}

impl Handoff {
    pub fn read(input: impl Read) -> Result<Self> {
        let mut bytes = Vec::new();
        input.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() <= MAX_BYTES as usize,
            "handoff exceeds 65536 bytes"
        );
        let record: Document = serde_json::from_slice(&bytes).map_err(|error| anyhow::anyhow!(
            "invalid handoff JSON or unexpected, duplicate or missing field at line {}, column {}", error.line(), error.column()
        ))?;
        let fields = serde_json::to_value(&record)?;
        ensure!(
            fields == serde_json::from_slice::<serde_json::Value>(&bytes)?,
            "expected named JSON objects"
        );
        check_values(&fields)?;
        record.validate()?;
        Ok(Self(record))
    }

    pub fn task_id(&self) -> &str {
        &self.0.task.id
    }

    pub fn status(&self) -> &str {
        &self.0.task.status
    }
}

impl Document {
    fn validate(&self) -> Result<()> {
        ensure!(self.version == 1, "unsupported handoff version");
        ensure!(
            matches!(
                self.task.status.as_str(),
                "in_progress" | "blocked" | "done"
            ),
            "invalid task status"
        );
        ensure!(!self.task.id.contains(char::is_control), "invalid task ID");
        ensure!(
            label(&self.source.project) && label(&self.source.worktree),
            "expected project and worktree labels"
        );
        ensure!(
            self.source.commit == "unknown" || commit(&self.source.commit),
            "invalid source commit"
        );
        ensure!(
            matches!(self.source.state.as_str(), "clean" | "dirty" | "unknown"),
            "invalid source state"
        );
        ensure!(
            self.files.iter().all(|file| relative_file(file)),
            "expected non-sensitive project-relative file names"
        );
        for evidence in &self.verification {
            ensure!(
                matches!(
                    evidence.result.as_str(),
                    "passed" | "failed" | "not_run" | "unknown"
                ),
                "invalid verification result"
            );
            let reference = &evidence.reference;
            ensure!(
                reference == "unknown"
                    || reference.strip_prefix("commit:").is_some_and(commit)
                    || reference.strip_prefix("worktree:").is_some_and(label),
                "invalid verification reference"
            );
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    pub(crate) fn sample() -> serde_json::Value {
        json!({
            "version":1, "task":{"id":"renew","goal":"Gia hạn một lần","status":"in_progress"},
            "source":{"agent":"other","project":"library","worktree":"loan-1","branch":"feat/renew","commit":"unknown","state":"dirty"},
            "decisions":[],"constraints":[],"completed":[],"in_progress":["Checking the limit"],
            "pending":[],"files":["src/loan.rs"],"attempts":[],
            "verification":[{"check":"limit","result":"failed","reference":"worktree:loan-1"}],
            "unknowns":[],"omissions":[],"next":"Check renewal"
        })
    }

    #[test]
    fn từ_chối_bản_sai_định_dạng_và_dữ_liệu_nhạy_cảm() {
        let mut bad = sample();
        bad["version"] = json!(2);
        assert!(Handoff::read(bad.to_string().as_bytes()).is_err());
        for (key, value) in [
            ("next", json!(" ")),
            ("permissions", json!("all")),
            ("diff", json!("raw")),
            ("files", json!(["../outside"])),
            ("files", json!([".env"])),
            ("files", json!(["/tmp/path"])),
            ("files", json!(["src//loan"])),
            ("files", json!(["src\u{2028}/../loan"])),
            ("next", json!("a".repeat(1025))),
            ("attempts", json!(vec!["entry"; 65])),
            ("pending", json!([format!("ghp_{}", "Q".repeat(36))])),
        ] {
            let mut record = sample();
            record[key] = value;
            assert!(
                Handoff::read(record.to_string().as_bytes()).is_err(),
                "{key}"
            );
        }
        for pointer in [
            "/source/project",
            "/source/worktree",
            "/task/status",
            "/source/commit",
            "/verification/0/result",
            "/verification/0/reference",
        ] {
            let mut value = sample();
            *value.pointer_mut(pointer).unwrap() = json!("/private/path");
            assert!(
                Handoff::read(value.to_string().as_bytes()).is_err(),
                "{pointer}"
            );
        }
    }

    #[test]
    fn từ_chối_khóa_trùng_và_quá_giới_hạn_không_lộ_giá_trị() {
        let duplicate = sample()
            .to_string()
            .replace("\"id\":", r#""i\u0064":"private-value","id":"#);
        for data in [duplicate, format!("{}{}", sample(), " ".repeat(65536))] {
            let error = Handoff::read(data.as_bytes()).err().unwrap();
            assert!(!error.to_string().contains("private-value"));
        }
    }

    #[test]
    fn trao_đổi_v1_giữ_nguyên_cả_phần_dở_và_kết_quả_lỗi() {
        let value = sample();
        let record = Handoff::read(value.to_string().as_bytes()).unwrap();
        assert_eq!(serde_json::to_value(record).unwrap(), value);
    }
}
