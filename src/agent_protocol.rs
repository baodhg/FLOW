#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Activity {
    Working,
    Waiting { question: Option<String> },
    Done,
}

impl Activity {
    pub fn state(&self) -> &'static str {
        match self {
            Self::Working => "running",
            Self::Waiting { .. } => "waiting",
            Self::Done => "done",
        }
    }

    pub fn question(&self) -> Option<&str> {
        match self {
            Self::Waiting { question } => question.as_deref(),
            Self::Working | Self::Done => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ActivityUpdate {
    pub session: String,
    pub activity: Activity,
    pub at_ms: u64,
}
