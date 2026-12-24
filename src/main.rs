use std::fmt::Write as _;
use std::io::{ErrorKind, Write as _, stdout};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use clap::{ArgAction, Args, CommandFactory, Parser, Subcommand};
use flow_local::bench;
use flow_local::context::assemble;
use flow_local::error::{Error, ErrorCode, Result, require};
use flow_local::exact_search::{ExactOptions, exact_search_page};
use flow_local::git::{self, DiffReport, RepositoryListing};
use flow_local::harness::Harness;
use flow_local::machine::{Machine, runtimes};
use flow_local::output::{
    ContextReport, DoctorReport, Failure, Request, Success, Warning, WarningCode, WorkspaceSummary,
};
use flow_local::page::{Listing, Page};
use flow_local::runtime::{LlamaServer, LoopbackEndpoint, ServerState};
use flow_local::search::{search, search_page};
use flow_local::workspace::Workspace;
use serde::Serialize;
use tracing::level_filters::LevelFilter;

#[derive(Parser)]
#[command(name = "flow-local", version, about)]
struct Cli {
    #[arg(short, long, global = true, action = ArgAction::Count, help = "Log more to stderr; repeat for detail")]
    verbose: u8,
    #[command(subcommand)]
    command: Command,
}

#[derive(Args)]
struct Target {
    #[arg(long, default_value = ".", help = "Repository to read")]
    repo: PathBuf,
    #[arg(long, help = "Print JSON")]
    json: bool,
}

#[derive(Args)]
struct HarnessProgram {
    #[arg(long, help = "FLOW Harness executable [default: flow, if installed]")]
    harness: Option<PathBuf>,
}

#[derive(Subcommand)]
enum Command {
    #[command(about = "Find every exact code match in a folder")]
    Find {
        pattern: String,
        #[arg(long, default_value = ".", help = "Folder to search")]
        root: PathBuf,
        #[arg(long = "repo", help = "Repository name or relative path; repeatable")]
        repos: Vec<String>,
        #[arg(long)]
        case: bool,
        #[arg(long)]
        word: bool,
        #[arg(long)]
        regex: bool,
        #[arg(long, default_value_t = 1000, value_parser = clap::value_parser!(u32).range(1..=100000))]
        limit: u32,
        #[arg(long)]
        json: bool,
        #[arg(long, help = "next_cursor from the previous page")]
        cursor: Option<String>,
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
    #[command(about = "List repositories and worktrees without changing them")]
    Repos {
        directory: PathBuf,
        #[arg(long, default_value_t = 3, value_parser = clap::value_parser!(u8).range(0..=12))]
        depth: u8,
        #[arg(long, default_value_t = 20, value_parser = clap::value_parser!(u8).range(1..=100))]
        limit: u8,
        #[arg(long)]
        cursor: Option<String>,
        #[arg(long)]
        json: bool,
    },
    #[command(about = "Show a read-only diff for a worktree")]
    Diff {
        worktree: PathBuf,
        #[arg(long)]
        base: Option<String>,
        #[arg(long)]
        json: bool,
    },
}

struct Answer {
    data: serde_json::Value,
    text: String,
    workspace: WorkspaceSummary,
    page: Option<Page>,
    warnings: Vec<Warning>,
}

impl Answer {
    fn new(workspace: &Workspace, data: &impl Serialize, text: String) -> Result<Self> {
        let data = serde_json::to_value(data).map_err(internal)?;
        Ok(Self {
            data,
            text,
            workspace: workspace.into(),
            page: None,
            warnings: Warning::from_scan(workspace),
        })
    }
}

impl Command {
    fn name(&self) -> &'static str {
        match self {
            Self::Find { .. } => "find",
            Self::Doctor { .. } => "doctor",
            Self::Search { .. } => "search",
            Self::Context { .. } => "context",
            Self::Bench { .. } => "bench",
            Self::Repos { .. } => "repos",
            Self::Diff { .. } => "diff",
        }
    }

    fn wants_json(&self) -> bool {
        match self {
            Self::Doctor { target, .. }
            | Self::Search { target, .. }
            | Self::Context { target, .. }
            | Self::Bench { target, .. } => target.json,
            Self::Repos { json, .. } | Self::Diff { json, .. } => *json,
            Self::Find { json, .. } => *json,
        }
    }

    fn run(self) -> Result<Answer> {
        match self {
            Self::Find {
                pattern,
                root,
                repos,
                case,
                word,
                regex,
                limit,
                cursor,
                ..
            } => find_exact(
                &pattern,
                &root,
                &repos,
                ExactOptions {
                    case_sensitive: case,
                    whole_word: word,
                    regex,
                },
                limit,
                cursor.as_deref(),
            ),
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
            Self::Repos {
                directory,
                depth,
                limit,
                cursor,
                ..
            } => repositories(
                &directory,
                usize::from(depth),
                usize::from(limit),
                cursor.as_deref(),
            ),
            Self::Diff { worktree, base, .. } => worktree_diff(&worktree, base.as_deref()),
        }
    }
}

fn repositories(
    directory: &Path,
    depth: usize,
    limit: usize,
    cursor: Option<&str>,
) -> Result<Answer> {
    let listing = git::list_repositories(directory, depth)?;
    let page_files: Vec<_> = listing
        .repos
        .iter()
        .map(|repo| flow_local::workspace::SourceFile {
            path: repo.path.clone(),
            lines: repo
                .worktrees
                .iter()
                .map(|worktree| {
                    format!(
                        "{}:{}:{}:{}:{}",
                        worktree.path,
                        worktree.branch.as_deref().unwrap_or("detached"),
                        worktree.changed,
                        worktree.untracked,
                        worktree.ahead.saturating_add(worktree.behind)
                    )
                })
                .collect(),
        })
        .collect();
    let pager = Listing::new(&directory.to_string_lossy(), &page_files);
    let offset = pager.offset(cursor)?;
    let page = pager.page(offset, limit, listing.repos.len());
    let data = RepositoryListing {
        repos: listing.repos.into_iter().skip(offset).take(limit).collect(),
        skipped: listing.skipped,
    };
    let mut answer = Answer::new(&Workspace::default(), &data, format_repositories(&data))?;
    answer.page = Some(page);
    if data.skipped > 0 {
        answer.warnings.push(Warning::new(
            WarningCode::FilesSkipped,
            format!(
                "{} entries were skipped (unreadable repositories or symlinks)",
                data.skipped
            ),
        ));
    }
    Ok(answer)
}

fn format_repositories(listing: &RepositoryListing) -> String {
    let mut text = String::new();
    for repo in &listing.repos {
        let branch = repo.branch.as_deref().unwrap_or("unavailable");
        let _ = writeln!(text, "{} [{}]", repo.path, branch);
        if let Some(reason) = &repo.reason {
            let _ = writeln!(text, "  unreadable: {reason}");
        }
        for worktree in &repo.worktrees {
            let branch = worktree.branch.as_deref().unwrap_or("detached");
            let _ = writeln!(
                text,
                "  {branch}: {} changed, {} untracked",
                worktree.changed, worktree.untracked
            );
        }
    }
    if listing.skipped > 0 {
        let _ = writeln!(
            text,
            "{} entries skipped (unreadable repositories or symlinks)",
            listing.skipped
        );
    }
    text
}

fn worktree_diff(worktree: &Path, base: Option<&str>) -> Result<Answer> {
    let report = git::diff_with_base(worktree, base)?;
    let text = format_diff(&report);
    let mut answer = Answer::new(&Workspace::default(), &report, text)?;
    if report.redacted_lines > 0 {
        answer.warnings.push(Warning::new(
            WarningCode::LinesRedacted,
            format!("{} diff lines were redacted", report.redacted_lines),
        ));
    }
    if !report.omitted.is_empty() {
        answer.warnings.push(Warning::new(
            WarningCode::FilesSkipped,
            format!("{} diff files were omitted", report.omitted.len()),
        ));
    }
    if report.truncated {
        answer.warnings.push(Warning::new(
            WarningCode::ResultsCapped,
            "diff output was truncated at the configured size limit",
        ));
    }
    Ok(answer)
}

fn format_diff(report: &DiffReport) -> String {
    let mut text = format!(
        "Base: {}; merge-base: {}\n",
        report.base_branch, report.merge_base
    );
    for file in &report.files {
        let renamed = file
            .old_path
            .as_ref()
            .map_or_else(String::new, |old| format!(" from {old}"));
        let _ = writeln!(text, "--- {} ({}{renamed})", file.path, file.status);
        for hunk in &file.hunks {
            let _ = writeln!(text, "{}", hunk.header);
            for line in &hunk.lines {
                let old = line
                    .old_line
                    .map_or_else(|| "-".to_owned(), |number| number.to_string());
                let new = line
                    .new_line
                    .map_or_else(|| "-".to_owned(), |number| number.to_string());
                let _ = writeln!(text, "{} {old}:{new} {}", line.kind, line.text);
            }
        }
    }
    for omitted in &report.omitted {
        let _ = writeln!(text, "[omitted {}: {}]", omitted.path, omitted.reason);
    }
    if report.truncated {
        let _ = writeln!(text, "[diff truncated at size limit]");
    }
    text
}

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(error) => return reject(&error),
    };
    start_log(cli.verbose);
    let request = Request::start(cli.command.name());
    let _span = tracing::error_span!("run", request_id = request.id).entered();
    let json = cli.command.wants_json();
    let printed = match cli.command.run() {
        Ok(answer) => succeed(&request, answer, json),
        Err(error) => return fail(&request, &error, json),
    };
    match printed {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => fail(&request, &error, false),
    }
}

fn reject(error: &clap::Error) -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !error.use_stderr() || !args.iter().any(|arg| arg == "--json") {
        error.exit();
    }
    let command = args
        .iter()
        .find(|arg| Cli::command().find_subcommand(arg).is_some())
        .map_or("flow-local", String::as_str);
    let rendered = error.to_string();
    let summary = rendered.split("\n\n").next().unwrap_or(&rendered);
    let message = summary.trim_start_matches("error: ");
    let failure = Error::new(ErrorCode::InvalidArgument, message);
    fail(&Request::start(command), &failure, true)
}

fn start_log(verbose: u8) {
    let level = match verbose {
        0 => LevelFilter::WARN,
        1 => LevelFilter::INFO,
        _ => LevelFilter::DEBUG,
    };
    tracing_subscriber::fmt()
        .with_max_level(level)
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .without_time()
        .init();
}

fn succeed(request: &Request, answer: Answer, json: bool) -> Result<()> {
    if json {
        return print_json(&Success {
            data: answer.data,
            meta: request.meta(Some(answer.workspace), answer.page),
            warnings: answer.warnings,
        });
    }
    print(&answer.text)?;
    for warning in answer.warnings {
        eprintln!("warning: {}", warning.message);
    }
    Ok(())
}

fn fail(request: &Request, error: &Error, json: bool) -> ExitCode {
    let code = ExitCode::from(error.code.exit_code());
    if json {
        let failure = Failure {
            error: error.into(),
            meta: request.meta(None, None),
        };
        if print_json(&failure).is_ok() {
            return code;
        }
    }
    eprintln!("error[{}]: {error}", error.code);
    for cause in error.causes() {
        eprintln!("  caused by: {cause}");
    }
    if let Some(hint) = error.code.hint() {
        eprintln!("  hint: {hint}");
    }
    code
}

fn print_json(value: &impl Serialize) -> Result<()> {
    let text = serde_json::to_string_pretty(value).map_err(internal)?;
    print(&format!("{text}\n"))
}

fn print(text: &str) -> Result<()> {
    let mut out = stdout().lock();
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Err(error) if error.kind() != ErrorKind::BrokenPipe => {
            Err(Error::new(ErrorCode::Internal, "cannot write the result").caused_by(error))
        }
        _ => Ok(()),
    }
}

fn internal(error: serde_json::Error) -> Error {
    Error::new(ErrorCode::Internal, "cannot encode the result").caused_by(error)
}

fn find(target: &Target, query: &str, limit: usize, cursor: Option<&str>) -> Result<Answer> {
    let phase = Instant::now();
    let workspace = Workspace::scan(&target.repo)?;
    tracing::info!(
        elapsed_ms = phase.elapsed().as_millis(),
        files = workspace.files.len(),
        "BM25 phase: workspace scan and redaction"
    );
    let phase = Instant::now();
    let found = search_page(&workspace.files, query, limit, cursor)?;
    tracing::info!(
        elapsed_ms = phase.elapsed().as_millis(),
        returned = found.hits.len(),
        total = found.page.total,
        "BM25 phase: rank"
    );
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
    if found.capped > 0 {
        answer.warnings.push(Warning::results_capped(found.capped));
    }
    answer.page = Some(found.page);
    Ok(answer)
}

fn find_exact(
    pattern: &str,
    root: &Path,
    selected: &[String],
    options: ExactOptions,
    limit: u32,
    cursor: Option<&str>,
) -> Result<Answer> {
    let phase = Instant::now();
    let mut workspace = Workspace::scan_exact(root)?;
    tracing::info!(
        elapsed_ms = phase.elapsed().as_millis(),
        files = workspace.files.len(),
        "exact search phase: workspace scan"
    );
    let phase = Instant::now();
    let listing = if selected.is_empty() {
        None
    } else {
        Some(git::list_repositories(root, 12)?)
    };
    tracing::info!(
        elapsed_ms = phase.elapsed().as_millis(),
        "exact search phase: repository listing"
    );
    let canonical_root = root.canonicalize().map_err(|error| {
        Error::new(ErrorCode::WorkspaceUnreadable, "cannot open search root").caused_by(error)
    })?;
    let repositories: Vec<(String, String)> = listing
        .as_ref()
        .into_iter()
        .flat_map(|listing| listing.repos.iter())
        .map(|repo| {
            let path = PathBuf::from(&repo.path);
            let relative = path
                .strip_prefix(&canonical_root)
                .unwrap_or(path.as_path())
                .to_string_lossy()
                .replace('\\', "/");
            let name = if relative.is_empty() {
                ".".to_owned()
            } else {
                relative.clone()
            };
            (relative, name)
        })
        .collect();
    if !selected.is_empty() {
        let allowed: std::collections::BTreeSet<&str> = repositories
            .iter()
            .filter(|(path, name)| {
                selected.iter().any(|item| {
                    item == name
                        || item == path
                        || item.as_str()
                            == Path::new(path)
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .as_ref()
                })
            })
            .map(|(path, _)| path.as_str())
            .collect();
        workspace.files.retain(|file| {
            allowed.iter().any(|repo| {
                repo.is_empty() || file.path == *repo || file.path.starts_with(&format!("{repo}/"))
            }) || !repositories.iter().any(|(repo, _)| {
                !repo.is_empty()
                    && (file.path == *repo || file.path.starts_with(&format!("{repo}/")))
            })
        });
    }
    let phase = Instant::now();
    let found = exact_search_page(&workspace.files, pattern, options, limit as usize, cursor)?;
    tracing::info!(
        elapsed_ms = phase.elapsed().as_millis(),
        returned = found.hits.len(),
        total = found.total,
        "exact search phase: match"
    );
    let mut found = found;
    workspace.redacted_lines += found.redacted_lines;
    workspace.redacted_lines_exact = found.redacted_lines_exact;
    for hit in &mut found.hits {
        if let Some((_, name)) = repositories
            .iter()
            .filter(|(path, _)| {
                !path.is_empty() && (hit.path == *path || hit.path.starts_with(&format!("{path}/")))
            })
            .max_by_key(|(path, _)| path.len())
        {
            hit.repository = name.clone();
        } else {
            hit.repository = ".".to_owned();
        }
    }
    let mut text = String::new();
    for hit in &found.hits {
        if hit.start_line == hit.end_line {
            let _ = writeln!(
                text,
                "{}:{}:{}-{}",
                hit.path, hit.start_line, hit.start_column, hit.end_column
            );
        } else {
            let _ = writeln!(
                text,
                "{}:{}:{}-{}:{}",
                hit.path, hit.start_line, hit.start_column, hit.end_line, hit.end_column
            );
        }
    }
    if found.total == 0 {
        text.push_str("No match.\n");
    }
    let mut answer = Answer::new(&workspace, &found.hits, text)?;
    if found.capped > 0 {
        answer.warnings.push(Warning::results_capped(found.capped));
    }
    answer.page = found.page;
    Ok(answer)
}

fn context(
    target: &Target,
    program: &HarnessProgram,
    task: &str,
    paths: &[String],
    budget: usize,
    limit: usize,
) -> Result<Answer> {
    require(!task.trim().is_empty(), ErrorCode::InvalidArgument, || {
        "the task is empty".to_owned()
    })?;
    let workspace = Workspace::scan(&target.repo)?;
    let harness = read_harness(program, &target.repo, task, paths);
    let hits = search(&workspace.files, task, limit);
    let context = assemble(task, &harness, &hits, budget)?;
    tracing::info!(
        used_tokens = context.used_tokens,
        budget_tokens = budget,
        "assembled context"
    );
    let text = format!("{}\n", context.text);
    let mut warnings = harness_warning(&harness);
    if hits.is_empty() {
        let message = "no code matched the task";
        warnings.push(Warning::new(WarningCode::NoCodeFound, message));
    }
    if !context.omitted.is_empty() {
        let message = format!("left out of the budget: {}", context.omitted.join(", "));
        warnings.push(Warning::new(WarningCode::ContextOmitted, message));
    }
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
    let workspace = Workspace::scan(&target.repo)?;
    let report = DoctorReport {
        machine: Machine::read(),
        runtimes: runtimes(),
        model_server: LlamaServer::new(endpoint).state(),
        harness: read_harness(program, &target.repo, "", &[]),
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

fn read_harness(program: &HarnessProgram, repo: &Path, task: &str, paths: &[String]) -> Harness {
    let Some(chosen) = &program.harness else {
        return Harness::read(Path::new("flow"), repo, task, paths);
    };
    match Harness::read(chosen, repo, task, paths) {
        Harness::Missing => Harness::Failed {
            reason: format!("{} was not found", chosen.display()),
        },
        state => state,
    }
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
