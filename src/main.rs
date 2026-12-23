use std::path::PathBuf;

use anyhow::Result;
use clap::{Args, Parser, Subcommand};
use flow_local::bench;
use flow_local::context::assemble;
use flow_local::harness::Harness;
use flow_local::machine::{Machine, runtimes};
use flow_local::runtime::{LlamaServer, LoopbackEndpoint};
use flow_local::search::search;
use flow_local::workspace::Workspace;
use serde::Serialize;
use serde_json::json;

#[derive(Parser)]
#[command(name = "flow-local", version, about)]
struct Cli {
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
    #[arg(
        long,
        default_value = "flow",
        help = "FLOW Harness executable; optional"
    )]
    harness: PathBuf,
}

#[derive(Subcommand)]
enum Command {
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
        #[arg(long, default_value_t = 5)]
        limit: usize,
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
        #[arg(long, default_value_t = 12_000, help = "Estimated token budget")]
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

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Doctor {
            target,
            harness,
            server,
        } => doctor(&target, &harness, server),
        Command::Search {
            query,
            target,
            limit,
        } => {
            let workspace = scan(&target)?;
            let hits = search(&workspace.files, &query, limit);
            if target.json {
                return print_json(&hits);
            }
            if hits.is_empty() {
                println!("No match.");
            }
            for hit in hits {
                println!(
                    "{}:{}-{}  {:.2}",
                    hit.path, hit.start_line, hit.end_line, hit.score
                );
            }
            Ok(())
        }
        Command::Context {
            task,
            target,
            harness,
            paths,
            budget,
            limit,
        } => {
            let workspace = scan(&target)?;
            let state = Harness::read(&harness.harness, &target.repo, &task, &paths);
            if let Harness::Failed { reason } = &state {
                eprintln!("harness: {reason}");
            }
            let hits = search(&workspace.files, &task, limit);
            let pack = assemble(&task, &state, &hits, budget)?;
            if target.json {
                return print_json(&json!({ "harness": state, "context": pack }));
            }
            println!("{}", pack.text);
            eprintln!(
                "{} of {} estimated tokens; omitted: {}",
                pack.used_tokens,
                pack.budget_tokens,
                if pack.omitted.is_empty() {
                    "nothing".to_owned()
                } else {
                    pack.omitted.join(", ")
                }
            );
            Ok(())
        }
        Command::Bench {
            target,
            server,
            prompt_tokens,
            output_tokens,
            repeats,
        } => {
            let workspace = scan(&target)?;
            let server = LlamaServer::new(server);
            let report = bench::run(&server, &workspace, prompt_tokens, output_tokens, repeats)?;
            if target.json {
                return print_json(&report);
            }
            println!("model        {}", report.model.name);
            println!("prompt       {:>10} tokens", report.prompt_tokens);
            println!("first token  {:>10.0} ms", report.median_first_token_ms);
            println!(
                "follow-up    {:>10.0} ms",
                report.median_follow_up_first_token_ms
            );
            println!(
                "prefill      {:>10.1} tok/s",
                report.median_prompt_per_second
            );
            println!(
                "generation   {:>10.1} tok/s",
                report.median_predicted_per_second
            );
            println!(
                "swap used    {:>10} MB",
                swap_change(&report.before, &report.after)
            );
            Ok(())
        }
    }
}

fn doctor(target: &Target, harness: &HarnessProgram, endpoint: LoopbackEndpoint) -> Result<()> {
    let workspace = scan(target)?;
    let machine = Machine::read();
    let runtimes = runtimes();
    let healthy = LlamaServer::new(endpoint).is_healthy();
    let state = Harness::read(&harness.harness, &target.repo, "", &[]);
    if target.json {
        return print_json(&json!({
            "machine": machine,
            "runtimes": runtimes,
            "model_server_ready": healthy,
            "harness": state,
            "files": workspace.files.len(),
            "skipped": workspace.skipped,
            "redacted_lines": workspace.redacted_lines,
        }));
    }
    println!("chip      {}", machine.chip.as_deref().unwrap_or("unknown"));
    match machine.memory_bytes {
        Some(bytes) => println!("memory    {} GB", bytes / 1024_u64.pow(3)),
        None => println!("memory    unknown"),
    }
    for runtime in runtimes {
        match runtime.path {
            Some(path) => println!("runtime   {} at {}", runtime.name, path.display()),
            None => println!("runtime   {} not found", runtime.name),
        }
    }
    println!(
        "server    {}",
        if healthy { "ready" } else { "not running" }
    );
    println!("harness   {}", describe(&state));
    println!(
        "files     {} readable, skipped {:?}, {} secret lines hidden",
        workspace.files.len(),
        workspace.skipped,
        workspace.redacted_lines
    );
    Ok(())
}

fn describe(state: &Harness) -> String {
    match state {
        Harness::Missing => "not installed (optional)".to_owned(),
        Harness::NotInitialised { version } => format!("{version}, not set up in this repository"),
        Harness::Unsupported { version } => format!("{version} is not supported"),
        Harness::Failed { reason } => format!("failed: {reason}"),
        Harness::Ready { version, .. } => format!("{version}, ready"),
    }
}

fn swap_change(before: &Machine, after: &Machine) -> String {
    match (before.swap_used_mb, after.swap_used_mb) {
        (Some(before), Some(after)) => format!("{before:.0} -> {after:.0}"),
        _ => "unknown".to_owned(),
    }
}

fn scan(target: &Target) -> Result<Workspace> {
    Workspace::scan(&target.repo)
}

fn print_json(value: &impl Serialize) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}
