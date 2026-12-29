use std::error::Error as StdError;
use std::fmt;

use schemars::JsonSchema;
use serde::Serialize;

pub type Result<T> = std::result::Result<T, Error>;
type Source = Box<dyn StdError + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    InvalidArgument,
    CursorInvalid,
    CursorStale,
    BudgetTooSmall,
    WorkspaceUnreadable,
    ModelUnreachable,
    ModelLoading,
    ModelFailed,
    ModelContextTooSmall,
    PartlyDone,
    OutcomeUnknown,
    Internal,
}

impl ErrorCode {
    pub fn exit_code(self) -> u8 {
        match self {
            Self::Internal | Self::PartlyDone | Self::OutcomeUnknown => 1,
            Self::InvalidArgument
            | Self::CursorInvalid
            | Self::CursorStale
            | Self::BudgetTooSmall => 2,
            Self::WorkspaceUnreadable => 3,
            Self::ModelUnreachable
            | Self::ModelLoading
            | Self::ModelFailed
            | Self::ModelContextTooSmall => 4,
        }
    }

    pub fn hint(self) -> Option<&'static str> {
        match self {
            Self::CursorInvalid => Some("use next_cursor from the previous page of the same query"),
            Self::CursorStale => Some("run the search again without --cursor"),
            Self::BudgetTooSmall => Some("raise --budget"),
            Self::ModelUnreachable => Some("start llama-server, or check --server"),
            Self::ModelLoading => Some("wait for the model to finish loading, then try again"),
            Self::ModelContextTooSmall => Some("start llama-server with a larger --ctx-size"),
            Self::InvalidArgument
            | Self::WorkspaceUnreadable
            | Self::ModelFailed
            | Self::PartlyDone
            | Self::OutcomeUnknown
            | Self::Internal => None,
        }
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.serialize(formatter)
    }
}

#[derive(Debug)]
pub struct Error {
    pub code: ErrorCode,
    message: String,
    source: Option<Source>,
}

impl Error {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            source: None,
        }
    }

    pub fn caused_by(mut self, source: impl Into<Source>) -> Self {
        self.source = Some(source.into());
        self
    }

    pub fn partly_done(done: &str, missing: &str, error: Self) -> Self {
        let message = match error.code {
            ErrorCode::PartlyDone | ErrorCode::OutcomeUnknown => format!("{done}; {error}"),
            _ => format!("{done}, but {missing}: {error}"),
        };
        Self {
            code: ErrorCode::PartlyDone,
            message,
            source: error.source,
        }
    }

    pub fn causes(&self) -> Vec<String> {
        std::iter::successors(StdError::source(self), |&cause| cause.source())
            .map(ToString::to_string)
            .collect()
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl StdError for Error {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        self.source
            .as_deref()
            .map(|source| source as &(dyn StdError + 'static))
    }
}

pub fn require(condition: bool, code: ErrorCode, message: impl FnOnce() -> String) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(Error::new(code, message()))
    }
}
