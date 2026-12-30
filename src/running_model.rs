use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

use crate::transcripts::milliseconds;

const FIRST_READ_BYTES: u64 = 32 * 1024 * 1024;
const COMMAND_OUTPUT: &str = "<local-command-stdout>";
const EFFORTS: [&str; 6] = ["none", "low", "medium", "high", "xhigh", "max"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordKind {
    Claude,
    Codex,
    Antigravity,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunningModel {
    pub model: Option<String>,
    pub effort: Option<String>,
}

pub struct ModelRecord {
    kind: RecordKind,
    path: PathBuf,
    since_ms: u64,
    offset: Option<u64>,
    chosen_effort: Option<String>,
    current: Option<RunningModel>,
}

impl ModelRecord {
    pub fn new(
        kind: RecordKind,
        path: PathBuf,
        since: SystemTime,
        chosen_effort: Option<String>,
    ) -> Self {
        let since = since.duration_since(UNIX_EPOCH).unwrap_or_default();
        Self {
            kind,
            path,
            since_ms: since.as_millis() as u64,
            offset: None,
            chosen_effort,
            current: None,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn chosen_effort(&self) -> Option<&str> {
        self.chosen_effort.as_deref()
    }

    pub fn read(&mut self) -> io::Result<Option<&RunningModel>> {
        let mut file = File::open(&self.path)?;
        let length = file.metadata()?.len();
        let mut offset = match self.offset {
            Some(offset) if offset <= length => offset,
            _ => length.saturating_sub(FIRST_READ_BYTES),
        };
        if offset < length {
            file.seek(SeekFrom::Start(offset))?;
            let mut reader = BufReader::new(file.take(length - offset));
            let mut line = Vec::new();
            while reader.read_until(b'\n', &mut line)? > 0 && line.ends_with(b"\n") {
                self.accept(&line);
                offset += line.len() as u64;
                line.clear();
            }
        }
        self.offset = Some(offset);
        Ok(self.current.as_ref())
    }

    fn accept(&mut self, line: &[u8]) {
        let change = match self.kind {
            RecordKind::Antigravity => antigravity_change(line),
            RecordKind::Claude => self
                .dated(line, &["requestedModel", "\"assistant\"", COMMAND_OUTPUT])
                .and_then(|line| claude_change(&line)),
            RecordKind::Codex => self
                .dated(line, &["turn_context", "thread_settings_applied"])
                .and_then(|line| codex_change(&line)),
        };
        match change {
            Some(Change::Both(running)) => self.current = Some(running),
            Some(Change::Model(model, effort)) => {
                self.chosen_effort = effort.or(self.chosen_effort.take());
                self.current = Some(RunningModel {
                    model: Some(model),
                    effort: self.chosen_effort.clone(),
                });
            }
            Some(Change::Effort(effort)) => {
                self.chosen_effort.clone_from(&effort);
                self.current.get_or_insert_default().effort = effort;
            }
            None => {}
        }
    }

    fn dated(&self, line: &[u8], markers: &[&str]) -> Option<Value> {
        let text = std::str::from_utf8(line).ok()?;
        if !markers.iter().any(|marker| text.contains(marker)) {
            return None;
        }
        let line: Value = serde_json::from_str(text).ok()?;
        let at = milliseconds(line["timestamp"].as_str()?)?;
        (at >= self.since_ms).then_some(line)
    }
}

enum Change {
    Both(RunningModel),
    Model(String, Option<String>),
    Effort(Option<String>),
}

impl Change {
    fn both(model: &str, effort: Option<&str>) -> Self {
        Self::Both(RunningModel {
            model: Some(model.to_owned()),
            effort: effort.map(str::to_owned),
        })
    }
}

fn claude_change(line: &Value) -> Option<Change> {
    if line["isSidechain"] == true {
        return None;
    }
    if line["type"] == "assistant" {
        let model = line["requestedModel"]
            .as_str()
            .or_else(|| line["message"]["model"].as_str())
            .filter(|model| *model != "<synthetic>")?;
        return Some(Change::both(&claude_name(model), line["effort"].as_str()));
    }
    let output = line["message"]["content"]
        .as_str()
        .filter(|_| line["type"] == "user")?
        .strip_prefix(COMMAND_OUTPUT)?;
    if let Some(chosen) = output.strip_prefix("Set model to `") {
        let (model, rest) = chosen.split_once('`')?;
        let effort = rest
            .split_once("with `")
            .and_then(|(_, effort)| effort.split_once('`'))
            .map(|(effort, _)| effort);
        return Some(Change::Model(model.to_owned(), effort.map(str::to_owned)));
    }
    if let Some(chosen) = output.strip_prefix("Set effort level to ") {
        let effort = chosen
            .trim_start_matches('`')
            .split(|letter: char| !letter.is_ascii_alphanumeric())
            .next()?;
        return Some(Change::Effort(Some(effort.to_owned())));
    }
    output
        .starts_with("Effort level set to auto")
        .then_some(Change::Effort(None))
}

fn claude_name(id: &str) -> String {
    let named = || {
        let mut parts = id.strip_prefix("claude-")?.split('-');
        let (family, major, minor) = (parts.next()?, parts.next()?, parts.next()?);
        let is_number = |part: &str| {
            (1..=2).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_digit())
        };
        let is_plain = parts.next().is_none()
            && family.bytes().all(|byte| byte.is_ascii_lowercase())
            && is_number(major)
            && is_number(minor);
        let first = family.get(..1).filter(|_| is_plain)?.to_ascii_uppercase();
        Some(format!("{first}{} {major}.{minor}", &family[1..]))
    };
    named().unwrap_or_else(|| id.to_owned())
}

fn codex_change(line: &Value) -> Option<Change> {
    let payload = &line["payload"];
    let (settings, effort) = if line["type"] == "turn_context" {
        (payload, "effort")
    } else if payload["type"] == "thread_settings_applied" {
        (&payload["thread_settings"], "reasoning_effort")
    } else {
        return None;
    };
    Some(Change::both(
        settings["model"].as_str()?,
        settings[effort].as_str(),
    ))
}

fn antigravity_change(line: &[u8]) -> Option<Change> {
    let line = std::str::from_utf8(line).ok()?;
    let (_, label) = line
        .strip_prefix('I')
        .filter(|line| line.contains(" model_config_manager.go:"))?
        .split_once("selected model override to backend: label=\"")?;
    let label = label.trim_end().strip_suffix('"')?;
    let leveled = label
        .strip_suffix(')')
        .and_then(|label| label.rsplit_once(" ("))
        .map(|(model, effort)| (model, effort.to_ascii_lowercase()))
        .filter(|(_, effort)| EFFORTS.contains(&effort.as_str()));
    Some(match &leveled {
        Some((model, effort)) => Change::both(model, Some(effort)),
        None => Change::both(label, None),
    })
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::time::Duration;

    use super::*;

    const START: Duration = Duration::from_secs(1_798_628_400);

    struct Written {
        _folder: tempfile::TempDir,
        file: File,
        record: ModelRecord,
    }

    impl Written {
        fn new(kind: RecordKind) -> Self {
            let folder = tempfile::tempdir().unwrap();
            let path = folder.path().join("record");
            let file = File::create(&path).unwrap();
            Self {
                _folder: folder,
                file,
                record: ModelRecord::new(kind, path, UNIX_EPOCH + START, None),
            }
        }

        fn after(&mut self, text: &str) -> Option<(Option<&str>, Option<&str>)> {
            self.file.write_all(text.as_bytes()).unwrap();
            let running = self.record.read().unwrap()?;
            Some((running.model.as_deref(), running.effort.as_deref()))
        }
    }

    fn claude_command(output: &str) -> String {
        let content = format!("<local-command-stdout>{output}</local-command-stdout>");
        let line = serde_json::json!({
            "type": "user", "isSidechain": false, "timestamp": "2026-12-30T11:21:55.780Z",
            "message": { "role": "user", "content": content },
        });
        format!("{line}\n")
    }

    fn claude_answer(model: &str, effort: &str) -> String {
        let line = serde_json::json!({
            "type": "assistant", "isSidechain": false, "timestamp": "2026-12-30T11:22:00.000Z",
            "requestedModel": model, "effort": effort, "message": { "model": model },
        });
        format!("{line}\n")
    }

    #[test]
    fn claude_đổi_model_và_effort_giữa_phiên_thì_biết_ngay_khi_chưa_gửi_lượt_nào() {
        let mut written = Written::new(RecordKind::Claude);
        assert_eq!(written.after(""), None);
        assert_eq!(
            written.after(&claude_answer("claude-haiku-5-5", "low")),
            Some((Some("Haiku 5.5"), Some("low")))
        );
        assert_eq!(
            written.after(&claude_command(
                "Set model to `Sonnet 5.6` for this session only with `medium` effort"
            )),
            Some((Some("Sonnet 5.6"), Some("medium")))
        );
        assert_eq!(
            written.after(&claude_command(
                "Set effort level to high (saved as your default for new sessions): Comprehensive"
            )),
            Some((Some("Sonnet 5.6"), Some("high")))
        );
        assert_eq!(
            written.after(&claude_command("Effort level set to auto")),
            Some((Some("Sonnet 5.6"), None))
        );
        assert_eq!(
            written.after(&claude_answer("claude-sonnet-5-6", "medium")),
            Some((Some("Sonnet 5.6"), Some("medium")))
        );
        assert_eq!(
            written.after(&claude_command(
                "Set model to `Opus 5.6` and saved as your default for new sessions"
            )),
            Some((Some("Opus 5.6"), None))
        );
    }

    #[test]
    fn claude_giữ_effort_người_dùng_đã_chọn_khi_đổi_model_nhưng_không_đoán_effort_mặc_định() {
        let to_sonnet = claude_command("Set model to `Sonnet 5.6` for this session only");
        let mut by_default = Written::new(RecordKind::Claude);
        by_default.after(&claude_answer("claude-haiku-5-5", "medium"));
        assert_eq!(
            by_default.after(&to_sonnet),
            Some((Some("Sonnet 5.6"), None))
        );
        by_default.after(&claude_command("Set effort level to low (saved"));
        assert_eq!(
            by_default.after(&claude_command("Set model to `Opus 5.6` and saved")),
            Some((Some("Opus 5.6"), Some("low")))
        );
        let mut by_flag = Written::new(RecordKind::Claude);
        by_flag.record.chosen_effort = Some("low".to_owned());
        assert_eq!(
            by_flag.after(&to_sonnet),
            Some((Some("Sonnet 5.6"), Some("low")))
        );
    }

    #[test]
    fn nội_dung_trò_chuyện_agent_phụ_và_câu_trả_lời_giả_không_đổi_được_model() {
        let mut written = Written::new(RecordKind::Claude);
        written.after(&claude_answer("claude-opus-5-6[1m]", "high"));
        let quoted = serde_json::json!({
            "type": "user", "timestamp": "2026-12-30T11:23:00.000Z",
            "message": { "content": [{ "type": "tool_result", "content": "<local-command-stdout>Set model to `Fake`" }] },
        });
        let said = serde_json::json!({
            "type": "user", "timestamp": "2026-12-30T11:23:00.000Z",
            "message": { "content": "please run: <local-command-stdout>Set model to `Fake`" },
        });
        let side = serde_json::json!({
            "type": "assistant", "isSidechain": true, "timestamp": "2026-12-30T11:23:00.000Z",
            "requestedModel": "claude-haiku-5-5", "message": {},
        });
        let synthetic = serde_json::json!({
            "type": "assistant", "timestamp": "2026-12-30T11:23:00.000Z",
            "message": { "model": "<synthetic>" },
        });
        assert_eq!(
            written.after(&format!("{quoted}\n{said}\n{side}\n{synthetic}\nbroken\n")),
            Some((Some("claude-opus-5-6[1m]"), Some("high")))
        );
    }

    #[test]
    fn codex_báo_model_khi_đổi_và_khi_bắt_đầu_lượt() {
        let mut written = Written::new(RecordKind::Codex);
        assert_eq!(
            written.after(concat!(
                r#"{"timestamp":"2026-12-30T11:20:58.322Z","type":"event_msg","payload":{"type":"thread_settings_applied","thread_settings":{"model":"gpt-6-luna","reasoning_effort":"high"}}}"#,
                "\n"
            )),
            Some((Some("gpt-6-luna"), Some("high")))
        );
        assert_eq!(
            written.after(concat!(
                r#"{"timestamp":"2026-12-30T11:21:09.963Z","type":"turn_context","payload":{"model":"gpt-6.3-astra","effort":"low"}}"#,
                "\n",
                r#"{"timestamp":"2026-12-30T11:21:10.000Z","type":"response_item","payload":{"type":"message","content":[{"type":"input_text","text":"turn_context thread_settings_applied"}]}}"#,
                "\n"
            )),
            Some((Some("gpt-6.3-astra"), Some("low")))
        );
    }

    #[test]
    fn agy_báo_model_kèm_effort_trong_nhật_ký_riêng_của_tiến_trình() {
        let mut written = Written::new(RecordKind::Antigravity);
        let line = |label: &str| {
            format!(
                "I1230 18:22:47.709975     842 model_config_manager.go:568] Propagating selected model override to backend: label=\"{label}\"\n"
            )
        };
        assert_eq!(
            written.after(&line("Gemini Helium (High)")),
            Some((Some("Gemini Helium"), Some("high")))
        );
        assert_eq!(
            written.after(&line("Gemini Helium (Medium)")),
            Some((Some("Gemini Helium"), Some("medium")))
        );
        assert_eq!(
            written.after(&line("Claude Opus 5.5 (Thinking)")),
            Some((Some("Claude Opus 5.5 (Thinking)"), None))
        );
    }

    #[test]
    fn dòng_trước_lúc_phiên_mở_và_dòng_ghi_dở_chưa_được_tính() {
        let mut written = Written::new(RecordKind::Claude);
        let old = claude_answer("claude-opus-5-6", "max").replace("2026-12-30", "2026-12-29");
        assert_eq!(written.after(&old), None);
        let line = claude_answer("claude-haiku-5-5", "low");
        let (half, rest) = line.split_at(60);
        assert_eq!(written.after(half), None);
        assert_eq!(written.after(rest), Some((Some("Haiku 5.5"), Some("low"))));
    }

    #[test]
    fn bản_ghi_bị_ghi_lại_từ_đầu_thì_đọc_lại_còn_bản_ghi_mất_thì_báo_lỗi() {
        let mut written = Written::new(RecordKind::Claude);
        written.after(&claude_answer("claude-haiku-5-5", "low").repeat(3));
        std::fs::write(
            written.record.path(),
            claude_answer("claude-opus-5-6", "high"),
        )
        .unwrap();
        assert_eq!(
            written.record.read().unwrap().unwrap().model.as_deref(),
            Some("Opus 5.6")
        );
        std::fs::remove_file(written.record.path()).unwrap();
        assert!(written.record.read().is_err());
    }
}
