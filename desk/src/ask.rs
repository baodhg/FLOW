use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use flow_local::ask::{AskReport, Question, Step, ask_with_steps};
use flow_local::error::{Error, ErrorCode, Result, require};
use flow_local::harness::{Harness, is_initialised};
use flow_local::output::{Request, Success, Warning, WarningCode};
use flow_local::runtime::{LlamaServer, ServerState, StopHandle};
use flow_local::workspace::Workspace;
use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;

use crate::agents::main_worktree;
use crate::search_path::SearchPath;

const TOKEN_BUDGET: usize = 32_000;
const EXCERPTS_PER_SEARCH: usize = 8;

pub fn model_state(server: &str) -> Result<ServerState> {
    Ok(LlamaServer::new(server.parse()?).state())
}

#[derive(Debug, Deserialize)]
pub struct AskRequest {
    pub query_id: String,
    pub question: String,
    pub worktree: String,
    pub server: String,
    pub harness: bool,
}

#[derive(Debug, Default, Serialize)]
pub struct ProjectContext {
    pub rules: usize,
    pub plans: usize,
    pub memory: usize,
}

impl ProjectContext {
    fn of(harness: &Harness, omitted: &[String]) -> Self {
        let Some(brief) = harness.brief() else {
            return Self::default();
        };
        let kept = |kind: &str, total: usize| {
            let left_out = omitted.iter().filter(|label| label.starts_with(kind));
            total.saturating_sub(left_out.count())
        };
        Self {
            rules: kept("rule ", brief.rules.len()),
            plans: kept("plan ", brief.plans.len()),
            memory: kept("memory ", brief.memory.len()),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AskEvent {
    Step {
        step: Step,
    },
    Complete {
        answer: Box<Success<AskReport>>,
        project: ProjectContext,
    },
    Cancelled,
}

#[derive(Clone)]
struct Run {
    id: String,
    is_cancelled: Arc<AtomicBool>,
    stop: StopHandle,
}

impl Run {
    fn cancel(&self) {
        self.is_cancelled.store(true, Ordering::SeqCst);
        self.stop.stop();
    }
}

#[derive(Default)]
pub struct AskSessions {
    active: Mutex<Option<Run>>,
}

impl AskSessions {
    fn active(&self) -> MutexGuard<'_, Option<Run>> {
        self.active.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn begin(&self, id: &str, server: &LlamaServer) -> Arc<AtomicBool> {
        let run = Run {
            id: id.to_owned(),
            is_cancelled: Arc::default(),
            stop: server.stop_handle(),
        };
        let is_cancelled = Arc::clone(&run.is_cancelled);
        if let Some(previous) = self.active().replace(run) {
            previous.cancel();
        }
        is_cancelled
    }

    pub fn cancel(&self, id: &str) {
        if let Some(run) = self.active().as_ref().filter(|run| run.id == id) {
            run.cancel();
        }
    }

    pub fn cancel_all(&self) {
        if let Some(run) = self.active().take() {
            run.cancel();
        }
    }

    fn finish(&self, id: &str) {
        let mut active = self.active();
        if active.as_ref().is_some_and(|run| run.id == id) {
            *active = None;
        }
    }

    pub fn run(
        &self,
        asked: &AskRequest,
        folder: &Path,
        path: &SearchPath,
        request: &Request,
        output: &Channel<AskEvent>,
    ) -> Result<()> {
        require(
            !asked.question.trim().is_empty(),
            ErrorCode::InvalidArgument,
            || "question must not be empty".to_owned(),
        )?;
        let server = LlamaServer::new(asked.server.parse()?);
        let is_cancelled = self.begin(&asked.query_id, &server);
        let found = answer(asked, folder, path, request, &server, &is_cancelled, output);
        self.finish(&asked.query_id);
        let event = if is_cancelled.load(Ordering::SeqCst) {
            AskEvent::Cancelled
        } else {
            let (answer, project) = found?;
            AskEvent::Complete {
                answer: Box::new(answer),
                project,
            }
        };
        output.send(event).map_err(|error| {
            Error::new(ErrorCode::Internal, "cannot send the answer to the window").caused_by(error)
        })
    }
}

fn project_rules(asked: &AskRequest, folder: &Path, path: &SearchPath) -> (Harness, Vec<Warning>) {
    let root = main_worktree(folder).unwrap_or_else(|_| folder.to_path_buf());
    let (harness, problem) = if asked.harness {
        let harness = path.find("flow").map_or(Harness::Missing, |program| {
            Harness::read_with(&program, path.login(), &root, asked.question.trim(), &[])
        });
        let problem = match &harness {
            Harness::Ready { .. } | Harness::NotInitialised { .. } => None,
            Harness::Missing => Some("flow is not installed".to_owned()),
            Harness::Unsupported { version } => Some(format!("{version} is not supported")),
            Harness::Failed { reason } => Some(reason.clone()),
        };
        (harness, problem)
    } else {
        (Harness::Missing, Some("turned off in settings".to_owned()))
    };
    let warnings = problem
        .filter(|_| is_initialised(&root))
        .map(|reason| {
            let message = format!("project rules are not included, {reason}");
            Warning::new(WarningCode::HarnessFailed, message)
        })
        .into_iter()
        .collect();
    (harness, warnings)
}

fn answer(
    asked: &AskRequest,
    folder: &Path,
    path: &SearchPath,
    request: &Request,
    server: &LlamaServer,
    is_cancelled: &AtomicBool,
    output: &Channel<AskEvent>,
) -> Result<(Success<AskReport>, ProjectContext)> {
    let mut workspace =
        Workspace::scan_with(folder, || is_cancelled.load(Ordering::SeqCst), |_| {})?;
    let (mut harness, missing_rules) = project_rules(asked, folder, path);
    workspace.redacted_lines += harness.redact();
    let (report, omitted, capped) = ask_with_steps(
        server,
        &Question {
            text: &asked.question,
            files: &workspace.files,
            harness: &harness,
            budget_tokens: TOKEN_BUDGET,
            limit: EXCERPTS_PER_SEARCH,
        },
        &|step| {
            if output.send(AskEvent::Step { step }).is_err() {
                self::stop(server, is_cancelled);
            }
        },
    )?;
    let mut warnings = Warning::from_scan(&workspace);
    warnings.extend(missing_rules);
    warnings.extend(Warning::from_ask(&report, TOKEN_BUDGET, &omitted, capped));
    let project = ProjectContext::of(&harness, &omitted);
    let answer = Success {
        data: report,
        meta: request.meta(Some((&workspace).into()), None),
        warnings,
    };
    Ok((answer, project))
}

fn stop(server: &LlamaServer, is_cancelled: &AtomicBool) {
    is_cancelled.store(true, Ordering::SeqCst);
    server.stop_handle().stop();
}
