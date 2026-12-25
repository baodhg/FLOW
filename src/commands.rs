use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use clap::{Args, Subcommand};
use flow_local::ask::{AskReport, Question, Status, ask_with_counts};
use flow_local::bench;
use flow_local::context::assemble;
use flow_local::error::{Error, ErrorCode, Result, require};
use flow_local::harness::Harness;
use flow_local::machine::{Machine, runtimes};
use flow_local::output::{ContextReport, DoctorReport, Warning, WarningCode, WorkspaceSummary};
use flow_local::page::Page;
use flow_local::runtime::{LlamaServer, LoopbackEndpoint, ServerState};
use flow_local::search::{search_page, search_with_counts};
use flow_local::workspace::Workspace;
use serde::Serialize;

#[derive(Args)]
pub struct Target {
    #[arg(long, default_value = ".", help = "Repository to read")]
    repo: PathBuf,
    #[arg(long, help = "Print JSON")]
    json: bool,
}

#[derive(Args)]
pub struct HarnessProgram {
    #[arg(long, help = "FLOW Harness executable [default: flow, if installed]")]
    harness: Option<PathBuf>,
}

#[derive(Subcommand)]
pub enum Command {
    #[command(about = "Answer a question about the code, citing file and line")]
    Ask {
        question: String,
        #[command(flatten)]
        target: Target,
        #[command(flatten)]
        harness: HarnessProgram,
        #[arg(long, default_value = "127.0.0.1:8080")]
        server: LoopbackEndpoint,
        #[arg(
            long,
            default_value_t = 32_000,
            help = "Total token budget per request, including generation reserve"
        )]
        budget: usize,
        #[arg(
            long,
            default_value_t = 8,
            help = "BM25 excerpts per search (up to 32)"
        )]
        limit: usize,
    },
    #[command(about = "Show the hardware, model runtimes and harness this machine offers")]
    Doctor {
        #[command(flatten)]
        target: Target,
        #[command(flatten)]
        harness: HarnessProgram,
        #[arg(long, default_value = "127.0.0.1:8080")]
        server: LoopbackEndpoint,
    },
    #[command(about = "Find code by keywords, identifiers or a question")]
    Search {
        query: String,
        #[command(flatten)]
        target: Target,
        #[arg(long, default_value_t = 5, value_parser = clap::value_parser!(u8).range(1..=100))]
        limit: u8,
        #[arg(long, help = "next_cursor from the previous page")]
        cursor: Option<String>,
    },
    #[command(about = "Assemble project rules and code for a task within a token budget")]
    Context {
        task: String,
        #[command(flatten)]
        target: Target,
        #[command(flatten)]
        harness: HarnessProgram,
        #[arg(long = "path", help = "File the task touches; repeatable")]
        paths: Vec<String>,
        #[arg(long, default_value_t = 8_000, help = "Estimated token budget")]
        budget: usize,
        #[arg(long, default_value_t = 12)]
        limit: usize,
    },
    #[command(about = "Measure a running llama-server with a prompt taken from real code")]
    Bench {
        #[command(flatten)]
        target: Target,
        #[arg(long, default_value = "127.0.0.1:8080")]
        server: LoopbackEndpoint,
        #[arg(long, default_value_t = 8_192)]
        prompt_tokens: usize,
        #[arg(long, default_value_t = 256)]
        output_tokens: usize,
        #[arg(long, default_value_t = 3)]
        repeats: usize,
    },
}

pub struct Answer {
    pub data: serde_json::Value,
    pub text: String,
    pub workspace: WorkspaceSummary,
    pub page: Option<Page>,
    pub warnings: Vec<Warning>,
}

impl Answer {
    fn new(workspace: &Workspace, data: &impl Serialize, text: String) -> Result<Self> {
        let data = serde_json::to_value(data).map_err(internal)?;
        Ok(Self {
            data,
            text,
            workspace: workspace.into(),
            page: None,
            warnings: scan_warnings(workspace),
        })
    }
}

impl Command {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Ask { .. } => "ask",
            Self::Doctor { .. } => "doctor",
            Self::Search { .. } => "search",
            Self::Context { .. } => "context",
            Self::Bench { .. } => "bench",
        }
    }

    pub fn wants_json(&self) -> bool {
        match self {
            Self::Ask { target, .. }
            | Self::Doctor { target, .. }
            | Self::Search { target, .. }
            | Self::Context { target, .. }
            | Self::Bench { target, .. } => target.json,
        }
    }

    pub fn run(self) -> Result<Answer> {
        match self {
            Self::Ask {
                question,
                target,
                harness,
                server,
                budget,
                limit,
            } => answer(&target, &harness, server, &question, budget, limit),
            Self::Doctor {
                target,
                harness,
                server,
            } => doctor(&target, &harness, server),
            Self::Search {
                query,
                target,
                limit,
                cursor,
            } => find(&target, &query, usize::from(limit), cursor.as_deref()),
            Self::Context {
                task,
                target,
                harness,
                paths,
                budget,
                limit,
            } => context(&target, &harness, &task, &paths, budget, limit),
            Self::Bench {
                target,
                server,
                prompt_tokens,
                output_tokens,
                repeats,
            } => measure(&target, server, prompt_tokens, output_tokens, repeats),
        }
    }
}

fn answer(
    target: &Target,
    program: &HarnessProgram,
    server: LoopbackEndpoint,
    question: &str,
    budget: usize,
    limit: usize,
) -> Result<Answer> {
    require_text(question, "question")?;
    require(limit > 0, ErrorCode::InvalidArgument, || {
        "the excerpt limit must be greater than zero".to_owned()
    })?;
    let mut workspace = Workspace::scan(&target.repo)?;
    let harness = read_harness(&mut workspace, program, &target.repo, question, &[]);
    let (report, omitted, capped) = ask_with_counts(
        &LlamaServer::new(server),
        &Question {
            text: question,
            files: &workspace.files,
            harness: &harness,
            budget_tokens: budget,
            limit,
        },
    )?;
    let mut answer = Answer::new(&workspace, &report, answer_text(&report))?;
    if let Some(size) = report.reduced_budget() {
        answer.warnings.push(Warning::new(WarningCode::ContextOmitted,format!("requested budget of {budget} tokens exceeds the server context; using {size} tokens")));
    }
    if report.sources.is_empty() {
        answer.warnings.push(no_code_found());
    }
    answer.warnings.extend(harness_warning(&harness));
    answer.warnings.extend(omitted_warning(&omitted));
    answer.warnings.extend(capped_warning(capped));
    if report.omitted_results + report.shortened_lines + report.tool_errors > 0
        || !report.limits.is_empty()
    {
        answer.warnings.push(Warning::new(
            WarningCode::ContextOmitted,
            format!(
                "{} results omitted, {} lines shortened, {} tool errors, limits: {:?}",
                report.omitted_results, report.shortened_lines, report.tool_errors, report.limits
            ),
        ));
    }
    if report.missing_reasoning() > 0 {
        answer.warnings.push(Warning::new(WarningCode::ReasoningMissing,format!("{} subsequent tool calls returned no separate reasoning despite thinking being enabled",report.missing_reasoning())));
    }
    if report.citations_rejected() > 0 {
        answer.warnings.push(Warning::new(
            WarningCode::CitationsRejected,
            format!(
                "{} invalid citations removed before evidence review",
                report.citations_rejected()
            ),
        ));
    }
    if !report.unverified.is_empty() {
        let message = format!(
            "{} statements could not be verified",
            report.unverified.len()
        );
        let code = WarningCode::StatementsUnverified;
        answer.warnings.push(Warning::new(code, message));
    }
    Ok(answer)
}

fn answer_text(report: &AskReport) -> String {
    let mut text = String::new();
    for part in &report.missing {
        text.push_str(&format!("Missing: {part}\n"));
    }
    if report.status == Status::Insufficient {
        text.push_str("The code that was found does not answer this question.\n");
    }
    for statement in &report.statements {
        let _ = writeln!(text, "{}", statement.text);
        for citation in &statement.citations {
            let first = citation
                .quote
                .lines()
                .find(|line| line.chars().any(char::is_alphanumeric))
                .unwrap_or_default()
                .trim();
            let _ = writeln!(
                text,
                "  {}:{}-{}  {first}",
                citation.path, citation.start_line, citation.end_line
            );
        }
    }
    if !report.unverified.is_empty() {
        text.push_str("Unverified statements (do not rely on these):\n");
        for (statement, codes) in report.unverified.iter().zip(&report.unverified_reasons) {
            let _ = writeln!(text, "  [{}] {statement}", codes.join(", "));
        }
    }
    text
}

fn require_text(value: &str, name: &str) -> Result<()> {
    require(!value.trim().is_empty(), ErrorCode::InvalidArgument, || {
        format!("the {name} is empty")
    })
}

fn no_code_found() -> Warning {
    Warning::new(WarningCode::NoCodeFound, "no code matched the words used")
}

fn omitted_warning(omitted: &[String]) -> Option<Warning> {
    (!omitted.is_empty()).then(|| {
        let message = format!("left out of the budget: {}", omitted.join(", "));
        Warning::new(WarningCode::ContextOmitted, message)
    })
}

pub fn internal(error: serde_json::Error) -> Error {
    Error::new(ErrorCode::Internal, "cannot encode the result").caused_by(error)
}

fn scan_warnings(workspace: &Workspace) -> Vec<Warning> {
    let mut warnings = Vec::new();
    let skipped: usize = workspace.skipped.values().sum();
    if skipped > 0 {
        let reasons = serde_json::to_string(&workspace.skipped).unwrap_or_default();
        let message = format!("{skipped} files or folders were not read: {reasons}");
        warnings.push(Warning::new(WarningCode::FilesSkipped, message));
    }
    if workspace.redacted_lines > 0 {
        let message = format!(
            "{} lines that look like secrets were hidden",
            workspace.redacted_lines
        );
        warnings.push(Warning::new(WarningCode::LinesRedacted, message));
    }
    warnings
}

fn find(target: &Target, query: &str, limit: usize, cursor: Option<&str>) -> Result<Answer> {
    let workspace = Workspace::scan(&target.repo)?;
    let found = search_page(&workspace.files, query, limit, cursor)?;
    let mut text = String::new();
    for hit in &found.hits {
        let _ = writeln!(
            text,
            "{}:{}-{}  {:.2}",
            hit.path, hit.start_line, hit.end_line, hit.score
        );
    }
    if found.hits.is_empty() {
        text.push_str("No match.\n");
    }
    if let Some(next) = &found.page.next_cursor {
        let _ = writeln!(
            text,
            "{} matches in total; next page: --cursor {next}",
            found.page.total
        );
    }
    let mut answer = Answer::new(&workspace, &found.hits, text)?;
    answer.warnings.extend(capped_warning(found.capped));
    answer.page = Some(found.page);
    Ok(answer)
}

fn capped_warning(capped: usize) -> Option<Warning> {
    (capped > 0).then(|| {
        Warning::new(
            WarningCode::ResultsCapped,
            format!(
                "Matches excluded by the two-excerpt limit per file across all queries: {capped}"
            ),
        )
    })
}

fn context(
    target: &Target,
    program: &HarnessProgram,
    task: &str,
    paths: &[String],
    budget: usize,
    limit: usize,
) -> Result<Answer> {
    require_text(task, "task")?;
    let mut workspace = Workspace::scan(&target.repo)?;
    let harness = read_harness(&mut workspace, program, &target.repo, task, paths);
    let (hits, capped) = search_with_counts(&workspace.files, task, limit);
    let context = assemble(task, &harness, &hits, budget)?;
    tracing::info!(
        used_tokens = context.used_tokens,
        budget_tokens = budget,
        "assembled context"
    );
    let text = format!("{}\n", context.text);
    let mut warnings = harness_warning(&harness);
    if hits.is_empty() {
        warnings.push(no_code_found());
    }
    warnings.extend(omitted_warning(&context.omitted));
    warnings.extend(capped_warning(capped));
    let mut answer = Answer::new(&workspace, &ContextReport { harness, context }, text)?;
    answer.warnings.extend(warnings);
    Ok(answer)
}

fn measure(
    target: &Target,
    server: LoopbackEndpoint,
    prompt_tokens: usize,
    output_tokens: usize,
    repeats: usize,
) -> Result<Answer> {
    let workspace = Workspace::scan(&target.repo)?;
    let server = LlamaServer::new(server);
    let report = bench::run(&server, &workspace, prompt_tokens, output_tokens, repeats)?;
    let text = format!(
        "model        {}\nprompt       {:>10} tokens\nfirst token  {:>10.0} ms\n\
         follow-up    {:>10.0} ms\nprefill      {:>10.1} tok/s\n\
         generation   {:>10.1} tok/s\nswap used    {:>10} MB\n",
        report.model.name,
        report.prompt_tokens,
        report.median_first_token_ms,
        report.median_follow_up_first_token_ms,
        report.median_prompt_per_second,
        report.median_predicted_per_second,
        swap_change(&report.before, &report.after)
    );
    Answer::new(&workspace, &report, text)
}

fn doctor(target: &Target, program: &HarnessProgram, endpoint: LoopbackEndpoint) -> Result<Answer> {
    let mut workspace = Workspace::scan(&target.repo)?;
    let report = DoctorReport {
        machine: Machine::read(),
        runtimes: runtimes(),
        model_server: LlamaServer::new(endpoint).state(),
        harness: read_harness(&mut workspace, program, &target.repo, "", &[]),
    };
    let chip = report.machine.chip.as_deref().unwrap_or("unknown");
    let mut text = format!("chip      {chip}\n");
    let _ = match report.machine.memory_bytes {
        Some(bytes) => writeln!(text, "memory    {} GB", bytes / 1024_u64.pow(3)),
        None => writeln!(text, "memory    unknown"),
    };
    for runtime in &report.runtimes {
        let _ = match &runtime.path {
            Some(path) => writeln!(text, "runtime   {} at {}", runtime.name, path.display()),
            None => writeln!(text, "runtime   {} not found", runtime.name),
        };
    }
    let _ = writeln!(
        text,
        "server    {}\nharness   {}\nfiles     {} readable",
        describe_server(&report.model_server),
        describe_harness(&report.harness),
        workspace.files.len()
    );
    let warnings = harness_warning(&report.harness);
    let mut answer = Answer::new(&workspace, &report, text)?;
    answer.warnings.extend(warnings);
    Ok(answer)
}

fn read_harness(
    workspace: &mut Workspace,
    program: &HarnessProgram,
    repo: &Path,
    task: &str,
    paths: &[String],
) -> Harness {
    let chosen = program
        .harness
        .as_deref()
        .unwrap_or_else(|| Path::new("flow"));
    let mut state = match Harness::read(chosen, repo, task, paths) {
        Harness::Missing if program.harness.is_some() => Harness::Failed {
            reason: format!("{} was not found", chosen.display()),
        },
        state => state,
    };
    workspace.redacted_lines += state.redact();
    state
}

fn harness_warning(state: &Harness) -> Vec<Warning> {
    match state {
        Harness::Failed { .. } | Harness::Unsupported { .. } => {
            let message = format!(
                "project rules are not included, harness {}",
                describe_harness(state)
            );
            vec![Warning::new(WarningCode::HarnessFailed, message)]
        }
        Harness::Missing | Harness::NotInitialised { .. } | Harness::Ready { .. } => Vec::new(),
    }
}

fn describe_harness(state: &Harness) -> String {
    match state {
        Harness::Missing => "not installed (optional)".to_owned(),
        Harness::NotInitialised { version } => format!("{version}, not set up in this repository"),
        Harness::Unsupported { version } => format!("{version} is not supported"),
        Harness::Failed { reason } => format!("failed: {reason}"),
        Harness::Ready { version, .. } => format!("{version}, ready"),
    }
}

fn describe_server(state: &ServerState) -> String {
    match state {
        ServerState::Ready => "ready".to_owned(),
        ServerState::Loading => "loading the model".to_owned(),
        ServerState::Unreachable { reason } => format!("not reachable: {reason}"),
        ServerState::Failed { reason } => format!("failed: {reason}"),
    }
}

fn swap_change(before: &Machine, after: &Machine) -> String {
    match (before.swap_used_mb, after.swap_used_mb) {
        (Some(before), Some(after)) => format!("{before:.0} -> {after:.0}"),
        _ => "unknown".to_owned(),
    }
}
