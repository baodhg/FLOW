use anyhow::{Result, ensure};
use serde::Serialize;

use crate::machine::Machine;
use crate::runtime::{LlamaServer, Timings};
use crate::workspace::Workspace;

const SAMPLE_BYTES_PER_TOKEN: usize = 8;

#[derive(Debug, Serialize)]
pub struct Report {
    pub prompt_tokens: usize,
    pub output_tokens: usize,
    pub runs: Vec<Timings>,
    pub median_first_token_ms: f64,
    pub median_prompt_per_second: f64,
    pub median_predicted_per_second: f64,
    pub before: Machine,
    pub after: Machine,
}

pub fn run(
    server: &LlamaServer,
    workspace: &Workspace,
    prompt_tokens: usize,
    output_tokens: usize,
    repeats: usize,
) -> Result<Report> {
    ensure!(
        prompt_tokens > 0 && output_tokens > 1 && repeats > 0,
        "prompt tokens and repeats must be positive, output tokens at least 2"
    );
    let prompt = sample_prompt(server, workspace, prompt_tokens)?;
    let before = Machine::read();
    let mut runs = Vec::with_capacity(repeats);
    for _ in 0..repeats {
        let completion = server.complete(&prompt, output_tokens)?;
        let timings = completion.timings;
        ensure!(
            !completion.truncated && timings.prompt_n >= prompt_tokens,
            "server processed {} of {prompt_tokens} prompt tokens; start it with a larger --ctx-size",
            timings.prompt_n
        );
        ensure!(
            timings.predicted_n >= output_tokens,
            "server generated {} of {output_tokens} tokens",
            timings.predicted_n
        );
        runs.push(timings);
    }
    Ok(Report {
        prompt_tokens,
        output_tokens,
        median_first_token_ms: median(&runs, |run| {
            run.prompt_ms + run.predicted_ms / run.predicted_n as f64
        }),
        median_prompt_per_second: median(&runs, |run| run.prompt_per_second),
        median_predicted_per_second: median(&runs, |run| run.predicted_per_second),
        runs,
        before,
        after: Machine::read(),
    })
}

fn sample_prompt(server: &LlamaServer, workspace: &Workspace, wanted: usize) -> Result<Vec<u32>> {
    let mut sample = String::new();
    for file in &workspace.files {
        if sample.len() >= wanted * SAMPLE_BYTES_PER_TOKEN {
            break;
        }
        sample.push_str(&file.lines.join("\n"));
        sample.push('\n');
    }
    let tokens = server.tokenize(&sample)?;
    ensure!(
        tokens.len() >= wanted,
        "workspace only provides {} of {wanted} prompt tokens; choose a larger --repo",
        tokens.len()
    );
    Ok(tokens[..wanted].to_vec())
}

fn median(runs: &[Timings], value: impl Fn(&Timings) -> f64) -> f64 {
    let mut values: Vec<f64> = runs.iter().map(value).collect();
    values.sort_by(f64::total_cmp);
    let middle = values.len() / 2;
    if values.len().is_multiple_of(2) {
        (values[middle - 1] + values[middle]) / 2.0
    } else {
        values[middle]
    }
}
