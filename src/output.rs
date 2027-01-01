use std::collections::BTreeMap;
use std::hash::{BuildHasher, RandomState};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use schemars::{JsonSchema, Schema, schema_for};
use serde::Serialize;

use crate::ask::AskReport;
use crate::bench;
use crate::context::ContextPack;
use crate::error::{Error, ErrorCode};
use crate::exact_search::ExactHit;
use crate::git::{DiffReport, RepositoryListing};
use crate::harness::Harness;
use crate::machine::{Machine, Runtime};
use crate::page::Page;
use crate::runtime::ServerState;
use crate::search::Hit;
use crate::workspace::{SkipReason, Workspace};

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Serialize, JsonSchema)]
pub struct Success<T> {
    pub data: T,
    pub meta: Meta,
    pub warnings: Vec<Warning>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SearchSuccess<T> {
    #[serde(flatten)]
    pub result: Success<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model_terms: Option<Vec<String>>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Failure {
    pub error: ErrorBody,
    pub meta: Meta,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct ErrorBody {
    pub code: ErrorCode,
    pub message: String,
    pub hint: Option<String>,
    pub causes: Vec<String>,
}

impl From<&Error> for ErrorBody {
    fn from(error: &Error) -> Self {
        Self {
            code: error.code,
            message: error.to_string(),
            hint: error.code.hint().map(str::to_owned),
            causes: error.causes(),
        }
    }
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct Meta {
    pub schema_version: u32,
    pub tool_version: String,
    pub command: String,
    pub request_id: String,
    pub generated_at: String,
    pub duration_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace: Option<WorkspaceSummary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<Page>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct WorkspaceSummary {
    pub files: usize,
    pub skipped: BTreeMap<SkipReason, usize>,
    pub redacted_lines: usize,
    pub redacted_lines_exact: bool,
}

impl From<&Workspace> for WorkspaceSummary {
    fn from(workspace: &Workspace) -> Self {
        Self {
            files: workspace.files.len(),
            skipped: workspace.skipped.clone(),
            redacted_lines: workspace.redacted_lines,
            redacted_lines_exact: workspace.redacted_lines_exact,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WarningCode {
    FilesSkipped,
    LinesRedacted,
    ResultsCapped,
    ContextOmitted,
    NoCodeFound,
    NoSearchTerms,
    HarnessFailed,
    StatementsUnverified,
    ReasoningMissing,
    CitationsRejected,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct Warning {
    pub code: WarningCode,
    pub message: String,
}

impl Warning {
    pub fn new(code: WarningCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn context_limit(count: usize) -> Option<Self> {
        (count > 0).then(|| {
            Self::new(
                WarningCode::ResultsCapped,
                format!("Ranked excerpts beyond the context limit: {count}"),
            )
        })
    }

    pub fn from_ask(
        report: &AskReport,
        budget: usize,
        omitted: &[String],
        capped: usize,
    ) -> Vec<Self> {
        let mut warnings = Vec::new();
        let mut warn = |code, message: String| warnings.push(Self::new(code, message));
        if let Some(size) = report.reduced_budget() {
            warn(
                WarningCode::ContextOmitted,
                format!(
                    "requested budget of {budget} tokens exceeds the server context; using {size} tokens"
                ),
            );
        }
        if report.omitted_results + report.shortened_lines + report.tool_errors > 0
            || !report.limits.is_empty()
        {
            warn(
                WarningCode::ContextOmitted,
                format!(
                    "{} results omitted, {} lines shortened, {} tool errors, limits: {:?}",
                    report.omitted_results,
                    report.shortened_lines,
                    report.tool_errors,
                    report.limits
                ),
            );
        }
        if report.missing_reasoning() > 0 {
            warn(
                WarningCode::ReasoningMissing,
                format!(
                    "{} subsequent tool calls returned no separate reasoning despite thinking being enabled",
                    report.missing_reasoning()
                ),
            );
        }
        if report.citations_rejected() > 0 {
            warn(
                WarningCode::CitationsRejected,
                format!(
                    "{} invalid citations removed before evidence review",
                    report.citations_rejected()
                ),
            );
        }
        if !report.unverified.is_empty() {
            warn(
                WarningCode::StatementsUnverified,
                format!(
                    "{} statements could not be verified",
                    report.unverified.len()
                ),
            );
        }
        if report.sources.is_empty() {
            warnings.push(no_code_found());
        }
        warnings.extend(omitted_warning(omitted));
        warnings.extend(capped_warning(capped));
        warnings
    }

    pub fn from_scan(workspace: &Workspace) -> Vec<Self> {
        let mut warnings = Vec::new();
        let skipped: usize = workspace.skipped.values().sum();
        if skipped > 0 {
            let reasons = serde_json::to_string(&workspace.skipped).unwrap_or_default();
            let message = format!("{skipped} files or folders were not read: {reasons}");
            warnings.push(Self::new(WarningCode::FilesSkipped, message));
        }
        if workspace.redacted_lines > 0 {
            let message = if workspace.redacted_lines_exact {
                format!(
                    "{} lines that look like secrets were hidden",
                    workspace.redacted_lines
                )
            } else {
                if workspace.redacted_lines == 1 {
                    "at least 1 line that looks like a secret was hidden".to_owned()
                } else {
                    format!(
                        "at least {} lines that look like secrets were hidden",
                        workspace.redacted_lines
                    )
                }
            };
            warnings.push(Self::new(WarningCode::LinesRedacted, message));
        }
        warnings
    }

    pub fn results_capped(capped: usize) -> Self {
        let message = format!("{capped} more matches are hidden in files that already show two");
        Self::new(WarningCode::ResultsCapped, message)
    }
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct DoctorReport {
    pub machine: Machine,
    pub runtimes: Vec<Runtime>,
    pub model_server: ServerState,
    pub harness: Harness,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ContextReport {
    pub harness: Harness,
    pub context: ContextPack,
}

pub struct Request {
    pub command: String,
    pub id: String,
    started: Instant,
}

impl Request {
    pub fn start(command: &str) -> Self {
        Self {
            command: command.to_owned(),
            id: format!("{:016x}", RandomState::new().hash_one(command)),
            started: Instant::now(),
        }
    }

    pub fn meta(&self, workspace: Option<WorkspaceSummary>, page: Option<Page>) -> Meta {
        let since_epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        Meta {
            schema_version: SCHEMA_VERSION,
            tool_version: env!("CARGO_PKG_VERSION").to_owned(),
            command: self.command.clone(),
            request_id: self.id.clone(),
            generated_at: rfc3339(since_epoch.as_secs()),
            duration_ms: u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX),
            workspace,
            page,
        }
    }
}

pub fn schemas() -> [(&'static str, Schema); 13] {
    [
        ("ask", schema_for!(Success<AskReport>)),
        ("bench", schema_for!(Success<bench::Report>)),
        ("branch-diff", schema_for!(crate::branch_trail::LabeledDiff)),
        ("branch-poll", schema_for!(crate::branch_trail::BranchPoll)),
        ("branch-start", schema_for!(crate::branch_trail::StartPoint)),
        (
            "branch-trail",
            schema_for!(crate::branch_trail::BranchTrail),
        ),
        ("context", schema_for!(Success<ContextReport>)),
        ("doctor", schema_for!(Success<DoctorReport>)),
        ("diff", schema_for!(Success<DiffReport>)),
        ("error", schema_for!(Failure)),
        ("find", schema_for!(Success<Vec<ExactHit>>)),
        ("repos", schema_for!(Success<RepositoryListing>)),
        ("search", schema_for!(SearchSuccess<Vec<Hit>>)),
    ]
}

fn rfc3339(seconds: u64) -> String {
    let (hour, minute, second) = (seconds / 3600 % 24, seconds / 60 % 60, seconds % 60);
    let mut day = seconds / 86_400;
    let mut year = 1970;
    while day >= days_in_year(year) {
        day -= days_in_year(year);
        year += 1;
    }
    let february = days_in_year(year) - 337;
    let mut month = 1;
    for length in [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31] {
        if day < length {
            break;
        }
        day -= length;
        month += 1;
    }
    format!(
        "{year:04}-{month:02}-{:02}T{hour:02}:{minute:02}:{second:02}Z",
        day + 1
    )
}

fn days_in_year(year: u64) -> u64 {
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    if leap { 366 } else { 365 }
}

pub fn no_code_found() -> Warning {
    Warning::new(WarningCode::NoCodeFound, "no code matched the words used")
}

pub fn no_search_terms() -> Warning {
    Warning::new(
        WarningCode::NoSearchTerms,
        "the task has no letters or digits, so no code was searched",
    )
}

pub fn omitted_warning(omitted: &[String]) -> Option<Warning> {
    (!omitted.is_empty()).then(|| {
        let message = format!("left out of the budget: {}", omitted.join(", "));
        Warning::new(WarningCode::ContextOmitted, message)
    })
}

pub fn capped_warning(capped: usize) -> Option<Warning> {
    (capped > 0).then(|| {
        Warning::new(
            WarningCode::ResultsCapped,
            format!(
                "Matches excluded by the two-excerpt limit per file across all queries: {capped}"
            ),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn đổi_đúng_ngày_giờ_kể_cả_năm_nhuận() {
        for (seconds, expected) in [
            (0, "1970-01-01T00:00:00Z"),
            (951_782_400, "2000-02-29T00:00:00Z"),
            (1_709_251_199, "2024-02-29T23:59:59Z"),
            (1_735_689_599, "2024-12-31T23:59:59Z"),
            (4_107_542_400, "2100-03-01T00:00:00Z"),
        ] {
            assert_eq!(rfc3339(seconds), expected);
        }
    }
}
