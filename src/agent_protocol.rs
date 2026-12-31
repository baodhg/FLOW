use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::workspace::hide_secret_lines;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Activity {
    Working,
    ToolProgress { turn_ms: Option<u64> },
    Waiting { question: Option<String> },
    TurnFailed { reason: Option<String> },
    Done,
    Interrupted,
}

impl Activity {
    pub fn state(&self) -> &'static str {
        match self {
            Self::Working | Self::ToolProgress { .. } => "running",
            Self::Waiting { .. } | Self::TurnFailed { .. } => "waiting",
            Self::Done => "done",
            Self::Interrupted => "interrupted",
        }
    }

    pub fn question(&self) -> Option<&str> {
        match self {
            Self::Waiting { question } => question.as_deref(),
            _ => None,
        }
    }

    pub fn turn_error(&self) -> Option<&str> {
        match self {
            Self::TurnFailed { reason } => reason.as_deref(),
            _ => None,
        }
    }
}

pub fn is_session_id(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(index, byte)| match index {
            8 | 13 | 18 | 23 => byte == b'-',
            _ => byte.is_ascii_hexdigit(),
        })
}

#[derive(Clone, Debug)]
pub struct ActivityUpdate {
    pub agent_session_id: Option<String>,
    pub session: String,
    pub activity: Activity,
    pub at_ms: u64,
}

impl ActivityUpdate {
    pub fn turn_start(&self) -> Option<u64> {
        match self.activity {
            Activity::Working => Some(self.at_ms),
            Activity::ToolProgress { turn_ms } => turn_ms,
            _ => None,
        }
    }

    pub fn link_progress(&mut self, previous: Option<&Self>) -> bool {
        if !matches!(self.activity, Activity::ToolProgress { .. }) {
            return true;
        }
        let Some(last) = previous else {
            return false;
        };
        let Some(start) = last.turn_start() else {
            return false;
        };
        if last
            .agent_session_id
            .as_ref()
            .zip(self.agent_session_id.as_ref())
            .is_some_and(|(a, b)| a != b)
            || self.at_ms < last.at_ms
        {
            return false;
        }
        self.activity = Activity::ToolProgress {
            turn_ms: Some(start),
        };
        true
    }

    pub fn is_current(&self, previous: Option<&Self>, now_ms: u64) -> bool {
        self.at_ms <= now_ms
            && previous.is_none_or(|last| last.at_ms > now_ms || self.at_ms >= last.at_ms)
    }
}

pub const MAX_TURN_CHARACTERS: usize = 64 * 1024;
const MAX_TITLE_CHARACTERS: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Speaker {
    User,
    Agent,
}

#[derive(Debug, Clone, Serialize)]
pub struct Turn {
    pub speaker: Speaker,
    pub text: String,
    pub at: u64,
    pub omitted_characters: usize,
}

#[derive(Debug)]
pub struct Transcript {
    pub title: String,
    pub branch: Option<String>,
    pub last_active_at: u64,
    pub turns: Vec<Turn>,
    pub redacted_lines: usize,
    pub hidden_items: usize,
    pub unread_lines: usize,
}

pub(crate) enum ConversationEvent {
    ActivityAt(u64),
    Branch(String),
    SuggestedTitle(String),
    CustomTitle(String),
    Message { speaker: Speaker, text: String },
    ToolCall,
    ToolResult,
    Reasoning,
    Hidden,
    IncompleteLine,
}

pub(crate) struct Conversation {
    given_title: Option<String>,
    own_title: Option<String>,
    branch: Option<String>,
    last_active_at: Option<u64>,
    modified_at: u64,
    turns: Vec<Turn>,
    redacted_lines: usize,
    hidden_items: usize,
    unread_lines: usize,
}

impl Conversation {
    pub(crate) fn new(modified: Option<SystemTime>) -> Self {
        let modified_at = modified
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .and_then(|elapsed| u64::try_from(elapsed.as_millis()).ok())
            .unwrap_or_default();
        Self {
            given_title: None,
            own_title: None,
            branch: None,
            last_active_at: None,
            modified_at,
            turns: Vec::new(),
            redacted_lines: 0,
            hidden_items: 0,
            unread_lines: 0,
        }
    }

    pub(crate) fn accept(&mut self, event: ConversationEvent) {
        match event {
            ConversationEvent::ActivityAt(at) => {
                self.last_active_at = Some(self.last_active_at.map_or(at, |last| last.max(at)));
            }
            ConversationEvent::Branch(branch) => self.branch = Some(branch),
            ConversationEvent::SuggestedTitle(title) => self.given_title = Some(title),
            ConversationEvent::CustomTitle(title) => self.own_title = Some(title),
            ConversationEvent::Message { speaker, text } => self.say(speaker, &text),
            ConversationEvent::ToolCall
            | ConversationEvent::ToolResult
            | ConversationEvent::Reasoning
            | ConversationEvent::Hidden => self.hidden_items += 1,
            ConversationEvent::IncompleteLine => self.unread_lines += 1,
        }
    }

    fn say(&mut self, speaker: Speaker, text: &str) {
        let (text, redacted) = hide_secret_lines(text.trim());
        self.redacted_lines += redacted;
        let at = self.last_active_at.unwrap_or(self.modified_at);
        match self.turns.last_mut() {
            Some(turn) if speaker == Speaker::Agent && turn.speaker == speaker => {
                turn.text.push_str("\n\n");
                turn.text.push_str(&text);
                turn.at = at;
            }
            _ => self.turns.push(Turn {
                speaker,
                text,
                at,
                omitted_characters: 0,
            }),
        }
    }

    fn filtered_label(&mut self, text: String) -> String {
        let (visible, count) = hide_secret_lines(&text);
        self.redacted_lines += count;
        visible
    }

    pub(crate) fn finish(mut self) -> Transcript {
        let branch = self.branch.take().map(|name| self.filtered_label(name));
        let label = self
            .own_title
            .take()
            .or_else(|| self.given_title.take())
            .map(|title| self.filtered_label(title));
        let first_question = || {
            let mut asked = self
                .turns
                .iter()
                .filter(|turn| turn.speaker == Speaker::User);
            asked.next().map(|turn| turn.text.clone())
        };
        let title = label.or_else(first_question).unwrap_or_default();
        for turn in &mut self.turns {
            keep_end(turn);
        }
        Transcript {
            title: title
                .lines()
                .map(str::trim)
                .find(|line| !line.is_empty())
                .unwrap_or_default()
                .chars()
                .take(MAX_TITLE_CHARACTERS)
                .collect(),
            branch,
            last_active_at: self.last_active_at.unwrap_or(self.modified_at),
            turns: self.turns,
            redacted_lines: self.redacted_lines,
            hidden_items: self.hidden_items,
            unread_lines: self.unread_lines,
        }
    }
}

fn keep_end(turn: &mut Turn) {
    if turn.text.len() <= MAX_TURN_CHARACTERS {
        return;
    }
    let total = turn.text.chars().count();
    turn.omitted_characters = total.saturating_sub(MAX_TURN_CHARACTERS);
    if turn.omitted_characters > 0 {
        turn.text = turn.text.chars().skip(turn.omitted_characters).collect();
    }
}

#[cfg(test)]
mod tests {
    use super::{Conversation, ConversationEvent as Event, Speaker};

    #[test]
    fn nguồn_thứ_ba_chỉ_cần_phát_sự_kiện_để_dựng_hội_thoại_đã_lọc() {
        let secret = format!("ghp_{}", "x".repeat(20));
        let mut conversation = Conversation::new(None);
        for event in [
            Event::Branch(format!("feature/{secret}")),
            Event::CustomTitle(secret.clone()),
            Event::ActivityAt(10),
            Event::Message {
                speaker: Speaker::User,
                text: "Find the setting".to_owned(),
            },
            Event::ToolCall,
            Event::ToolResult,
            Event::Reasoning,
            Event::Message {
                speaker: Speaker::Agent,
                text: secret,
            },
            Event::ActivityAt(20),
            Event::Message {
                speaker: Speaker::Agent,
                text: "Done".to_owned(),
            },
            Event::IncompleteLine,
        ] {
            conversation.accept(event);
        }
        let result = conversation.finish();
        assert_eq!(result.title, "[redacted]");
        assert_eq!(result.branch.as_deref(), Some("[redacted]"));
        assert_eq!(result.redacted_lines, 3);
        assert_eq!(result.hidden_items, 3);
        assert_eq!(result.unread_lines, 1);
        assert_eq!(result.turns.len(), 2);
        assert_eq!(result.turns[0].at, 10);
        assert_eq!(result.turns[1].at, 20);
        assert_eq!(result.turns[1].text, "[redacted]\n\nDone");
    }

    #[test]
    fn bí_mật_nằm_giữa_câu_bị_che_còn_câu_nói_về_token_thì_giữ() {
        let shown = |text: &str| {
            let mut conversation = Conversation::new(None);
            conversation.accept(Event::Message {
                speaker: Speaker::User,
                text: text.to_owned(),
            });
            conversation.finish().turns[0].text.clone()
        };
        for text in [
            "Sửa giới hạn đăng nhập, API_KEY=sample-secret-abcdef123456",
            "Chạy `DB_PASSWORD=sample-value-only npm test`",
            "Đăng nhập bằng mật khẩu: sample12345",
            "curl -H 'x-api-key: sample12345678'",
            "Mở https://example.invalid/?access_token=sample12345678",
        ] {
            assert_eq!(shown(text), "[redacted]", "{text}");
        }
        for text in [
            "Gọi hàm với token = readToken(session)",
            "Lỗi ở phần token: người dùng đăng nhập lại",
            "Đặt max_tokens=128000000 rồi đo",
            "Dùng API_KEY=$SAMPLE_KEY trong script",
            "Đọc token=${SAMPLE_TOKEN} từ môi trường",
        ] {
            assert_eq!(shown(text), text);
        }
    }
}
