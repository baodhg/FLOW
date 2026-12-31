use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::os::unix::fs::{FileExt, MetadataExt};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

use crate::transcripts::milliseconds;

const WINDOW_BYTES: u64 = 32 * 1024 * 1024;
pub const MAX_LINE_BYTES: u64 = 1024 * 1024;
const SEEN_BYTES: u64 = 256;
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
    pub is_effort_read: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChosenEffort {
    level: String,
    is_read: bool,
}

impl ChosenEffort {
    pub fn requested(level: String) -> Self {
        Self {
            level,
            is_read: false,
        }
    }

    fn read(level: String) -> Self {
        Self {
            level,
            is_read: true,
        }
    }
}

pub struct ModelRecord {
    kind: RecordKind,
    path: PathBuf,
    since_ms: u64,
    cursor: Option<Cursor>,
    is_behind: bool,
    taken: u64,
    chosen_effort: Option<ChosenEffort>,
    current: Option<RunningModel>,
}

struct Cursor {
    file: (u64, u64),
    offset: u64,
    seen: Vec<u8>,
    is_in_long_line: bool,
}

impl Cursor {
    fn at_window(file: &File, id: (u64, u64), length: u64) -> io::Result<Self> {
        let offset = length.saturating_sub(WINDOW_BYTES);
        let mut before = *b"\n";
        if offset > 0 {
            file.read_exact_at(&mut before, offset - 1)?;
        }
        Ok(Self {
            file: id,
            offset,
            seen: Vec::new(),
            is_in_long_line: before != *b"\n",
        })
    }

    fn continues(&self, file: &File, id: (u64, u64), length: u64) -> io::Result<bool> {
        if self.file != id || !(self.offset..=self.offset + WINDOW_BYTES).contains(&length) {
            return Ok(false);
        }
        Ok(seen_before(file, self.offset, self.seen.len() as u64)? == self.seen)
    }
}

fn seen_before(file: &File, offset: u64, length: u64) -> io::Result<Vec<u8>> {
    let mut seen = vec![0; length as usize];
    file.read_exact_at(&mut seen, offset - length)?;
    Ok(seen)
}

fn skip_line(reader: &mut impl BufRead) -> io::Result<(u64, bool)> {
    let mut skipped = 0;
    loop {
        let bytes = reader.fill_buf()?;
        if bytes.is_empty() {
            return Ok((skipped, false));
        }
        let end = bytes.iter().position(|byte| *byte == b'\n');
        let taken = end.map_or(bytes.len(), |end| end + 1);
        reader.consume(taken);
        skipped += taken as u64;
        if end.is_some() {
            return Ok((skipped, true));
        }
    }
}

impl ModelRecord {
    pub fn new(
        kind: RecordKind,
        path: PathBuf,
        since: SystemTime,
        chosen_effort: Option<ChosenEffort>,
    ) -> Self {
        let since = since.duration_since(UNIX_EPOCH).unwrap_or_default();
        Self {
            kind,
            path,
            since_ms: since.as_millis() as u64,
            cursor: None,
            is_behind: false,
            taken: 0,
            chosen_effort,
            current: None,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn chosen_effort(&self) -> Option<&ChosenEffort> {
        self.chosen_effort.as_ref()
    }

    pub fn read(&mut self, limit: u64) -> io::Result<Option<&RunningModel>> {
        self.taken = 0;
        let mut file = File::open(&self.path)?;
        let metadata = file.metadata()?;
        let (id, length) = ((metadata.dev(), metadata.ino()), metadata.len());
        let mut cursor = match self.cursor.take() {
            Some(cursor) if cursor.continues(&file, id, length)? => cursor,
            previous => {
                if previous.is_some() || self.current.is_some() {
                    self.current = None;
                    self.chosen_effort = None;
                }
                Cursor::at_window(&file, id, length)?
            }
        };
        let left = length - cursor.offset;
        self.is_behind = left > limit;
        self.taken = left.min(limit);
        if left > 0 {
            file.seek(SeekFrom::Start(cursor.offset))?;
            self.accept_lines(&mut cursor, BufReader::new((&file).take(self.taken)))?;
            cursor.seen = seen_before(&file, cursor.offset, cursor.offset.min(SEEN_BYTES))?;
        }
        self.cursor = Some(cursor);
        Ok(self.current.as_ref())
    }

    pub fn is_behind(&self) -> bool {
        self.is_behind
    }

    pub fn taken(&self) -> u64 {
        self.taken
    }

    fn accept_lines(&mut self, cursor: &mut Cursor, mut reader: impl BufRead) -> io::Result<()> {
        let mut line = Vec::new();
        loop {
            if cursor.is_in_long_line {
                let (skipped, has_ended) = skip_line(&mut reader)?;
                cursor.offset += skipped;
                cursor.is_in_long_line = !has_ended;
                if !has_ended {
                    return Ok(());
                }
            }
            line.clear();
            (&mut reader)
                .take(MAX_LINE_BYTES)
                .read_until(b'\n', &mut line)?;
            let length = line.len() as u64;
            if line.ends_with(b"\n") {
                self.accept(&line);
            } else if length == MAX_LINE_BYTES {
                cursor.is_in_long_line = true;
            } else {
                return Ok(());
            }
            cursor.offset += length;
        }
    }

    fn is_running(&self, model: &str) -> bool {
        let current = self.current.as_ref();
        current.and_then(|current| current.model.as_deref()) == Some(model)
    }

    fn choose(&mut self, model: String, effort: Option<String>) {
        self.chosen_effort = effort.map(ChosenEffort::read).or(self.chosen_effort.take());
        let chosen = self.chosen_effort.as_ref();
        self.current = Some(RunningModel {
            model: Some(model),
            effort: chosen.map(|effort| effort.level.clone()),
            is_effort_read: chosen.is_some_and(|effort| effort.is_read),
        });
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
            Some(Change::Answer(model)) if self.is_running(&model) => {}
            Some(Change::Answer(model)) => self.choose(model, None),
            Some(Change::Model(model, effort)) => self.choose(model, effort),
            Some(Change::Effort(effort)) => {
                self.chosen_effort = effort.clone().map(ChosenEffort::read);
                let current = self.current.get_or_insert_default();
                current.effort = effort;
                current.is_effort_read = true;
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
    Answer(String),
    Effort(Option<String>),
}

impl Change {
    fn both(model: &str, effort: Option<&str>) -> Self {
        Self::Both(RunningModel {
            model: Some(model.to_owned()),
            effort: effort.map(str::to_owned),
            is_effort_read: true,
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
        let model = claude_name(model);
        return Some(match line["effort"].as_str() {
            Some(effort) => Change::both(&model, Some(effort)),
            None => Change::Answer(model),
        });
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

    const PASS: u64 = 2 * MAX_LINE_BYTES;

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
            let running = self.record.read(PASS).unwrap()?;
            Some((running.model.as_deref(), running.effort.as_deref()))
        }
    }

    impl ModelRecord {
        fn position(&self) -> u64 {
            self.cursor.as_ref().map_or(0, |cursor| cursor.offset)
        }
    }

    fn codex_turn(model: &str) -> String {
        format!(
            "{{\"timestamp\":\"2099-01-01T00:00:00.000Z\",\"type\":\"turn_context\",\"payload\":{{\"model\":\"{model}\",\"effort\":\"low\"}}}}\n"
        )
    }

    fn passes_until_caught_up(record: &mut ModelRecord) -> usize {
        for pass in 1..100 {
            let before = record.position();
            record.read(PASS).unwrap();
            assert!(record.position() - before <= PASS, "{pass}");
            if !record.is_behind() {
                return pass;
            }
            assert!(record.position() > before, "{pass}");
        }
        panic!("the record is never caught up");
    }

    #[test]
    fn nhật_ký_phình_to_thì_mỗi_lượt_chỉ_đọc_một_phần_và_chưa_theo_kịp_thì_nói_rõ() {
        let mut written = Written::new(RecordKind::Codex);
        assert_eq!(
            written.after(&codex_turn("first")),
            Some((Some("first"), Some("low")))
        );
        assert!(!written.record.is_behind());
        let filler = "{}\n".repeat(5 * PASS as usize / 3);
        written.file.write_all(filler.as_bytes()).unwrap();
        written
            .file
            .write_all(codex_turn("second").as_bytes())
            .unwrap();
        assert_eq!(passes_until_caught_up(&mut written.record), 6);
        assert_eq!(written.after(""), Some((Some("second"), Some("low"))));
    }

    #[test]
    fn dòng_quá_dài_bị_bỏ_qua_một_lần_còn_dòng_sau_vẫn_đọc_được() {
        let mut written = Written::new(RecordKind::Codex);
        let long = "x".repeat(3 * PASS as usize);
        written.file.write_all(long.as_bytes()).unwrap();
        assert_eq!(passes_until_caught_up(&mut written.record), 3);
        assert_eq!(written.record.position(), 3 * PASS);
        assert_eq!(written.after("still the same line"), None);
        assert_eq!(
            written.after(&format!("\nnot json\n{}", codex_turn("after"))),
            Some((Some("after"), Some("low")))
        );
    }

    #[test]
    fn dòng_đang_ghi_dở_thì_chờ_đủ_dòng_mới_đọc() {
        let mut written = Written::new(RecordKind::Codex);
        let turn = codex_turn("whole");
        let (start, end) = turn.split_at(40);
        assert_eq!(written.after(start), None);
        assert_eq!(written.after(""), None);
        assert!(!written.record.is_behind());
        assert_eq!(written.record.position(), 0);
        assert_eq!(written.after(end), Some((Some("whole"), Some("low"))));
    }

    #[test]
    fn tệp_bị_thay_hoặc_cắt_thì_bỏ_model_cũ_và_đọc_lại_từ_tệp_mới() {
        let old = format!("{}{}", codex_turn("old"), "{}\n".repeat(50));
        let texts = [
            "{}\n".to_owned(),
            format!("{:width$}\n", "", width = old.len() - 1),
            format!("{:width$}\n{{}}\n", "", width = old.len() * 3),
        ];
        for is_new_file in [true, false] {
            for text in &texts {
                let mut written = Written::new(RecordKind::Codex);
                assert!(written.after(&old).is_some());
                let path = written.record.path().to_owned();
                if is_new_file {
                    let next = path.with_extension("next");
                    std::fs::write(&next, text).unwrap();
                    std::fs::rename(next, &path).unwrap();
                } else {
                    std::fs::write(&path, text).unwrap();
                }
                let context = format!("{is_new_file} {}", text.len());
                assert_eq!(written.record.read(PASS).unwrap(), None, "{context}");
                written.file = File::options().append(true).open(&path).unwrap();
                assert_eq!(
                    written.after(&codex_turn("new")),
                    Some((Some("new"), Some("low"))),
                    "{context}"
                );
            }
        }
    }

    #[test]
    fn tồn_quá_nhiều_thì_nhảy_tới_phần_cuối_và_không_giữ_model_đọc_trước_đó() {
        let mut written = Written::new(RecordKind::Codex);
        written.after(&codex_turn("old"));
        written
            .file
            .set_len(2 * WINDOW_BYTES + written.record.position())
            .unwrap();
        written.file.seek(SeekFrom::End(0)).unwrap();
        written.file.write_all(b"\n").unwrap();
        assert_eq!(written.record.read(PASS).unwrap(), None);
        assert_eq!(
            passes_until_caught_up(&mut written.record),
            (WINDOW_BYTES / PASS) as usize - 1
        );
        assert_eq!(written.after(""), None);
        assert_eq!(
            written.after(&codex_turn("new")),
            Some((Some("new"), Some("low")))
        );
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
        by_flag.record.chosen_effort = Some(ChosenEffort::requested("low".to_owned()));
        assert_eq!(
            by_flag.after(&to_sonnet),
            Some((Some("Sonnet 5.6"), Some("low")))
        );
        let is_effort_read =
            |written: &Written| written.record.current.as_ref().unwrap().is_effort_read;
        assert!(!is_effort_read(&by_flag));
        by_flag.after(&claude_command("Set effort level to low (saved"));
        by_flag.after(&to_sonnet);
        assert!(is_effort_read(&by_flag));
    }

    #[test]
    fn câu_trả_lời_bị_cắt_không_kèm_effort_thì_giữ_effort_của_cùng_model() {
        let cut = |model: &str| {
            let line = claude_answer(model, "low").replace("\"effort\":\"low\",", "");
            assert!(!line.contains("effort"));
            line
        };
        let mut written = Written::new(RecordKind::Claude);
        written.after(&claude_answer("claude-haiku-5-5", "low"));
        assert_eq!(
            written.after(&cut("claude-haiku-5-5")),
            Some((Some("Haiku 5.5"), Some("low")))
        );
        assert_eq!(
            written.after(&cut("claude-sonnet-5-6")),
            Some((Some("Sonnet 5.6"), None))
        );
        assert!(!written.record.current.as_ref().unwrap().is_effort_read);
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
            written.record.read(PASS).unwrap().unwrap().model.as_deref(),
            Some("Opus 5.6")
        );
        std::fs::remove_file(written.record.path()).unwrap();
        assert!(written.record.read(PASS).is_err());
    }

    #[test]
    #[ignore = "measures time; run in release with --ignored --nocapture"]
    fn đo_một_lượt_đọc_bản_ghi() {
        let limit = 8 * MAX_LINE_BYTES;
        let answer = |bytes: usize| {
            let line = serde_json::json!({
                "type": "assistant", "timestamp": "2099-01-01T00:00:00.000Z",
                "requestedModel": "claude-haiku-5-5", "effort": "low",
                "message": { "content": [{ "type": "text", "text": "x".repeat(bytes) }] },
            });
            format!("{line}\n")
        };
        let other = format!(
            "{{\"type\":\"progress\",\"data\":\"{}\"}}\n",
            "x".repeat(3000)
        );
        for (name, line) in [
            ("answers of 0.3 KB", answer(100)),
            ("answers of 3 KB", answer(2800)),
            ("other lines of 3 KB", other),
            ("one long line", "x".repeat(WINDOW_BYTES as usize)),
        ] {
            let mut written = Written::new(RecordKind::Claude);
            let text = line.repeat(WINDOW_BYTES as usize / line.len());
            written.file.write_all(text.as_bytes()).unwrap();
            let mut passes = Vec::new();
            while passes.is_empty() || written.record.is_behind() {
                let started = std::time::Instant::now();
                written.record.read(limit).unwrap();
                passes.push(started.elapsed().as_micros());
            }
            let started = std::time::Instant::now();
            written.record.read(limit).unwrap();
            println!(
                "{name}: passes {passes:?} µs, idle {} µs",
                started.elapsed().as_micros()
            );
        }
    }
}
