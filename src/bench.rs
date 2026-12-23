use schemars::JsonSchema;
use serde::Serialize;

use crate::error::{ErrorCode, Result, require};
use crate::machine::Machine;
use crate::runtime::{LlamaServer, Model, Timings};
use crate::workspace::Workspace;

const SAMPLE_BYTES_PER_TOKEN: usize = 8;
const FOLLOW_UP_TOKENS: usize = 256;

#[derive(Debug, Serialize, JsonSchema)]
pub struct Report {
    pub model: Model,
    pub prompt_tokens: usize,
    pub output_tokens: usize,
    pub runs: Vec<Timings>,
    pub follow_ups: Vec<Timings>,
    pub median_first_token_ms: f64,
    pub median_follow_up_first_token_ms: f64,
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
    require(
        prompt_tokens > 0 && output_tokens > 1 && repeats > 0,
        ErrorCode::InvalidArgument,
        || "prompt tokens and repeats must be positive, output tokens at least 2".to_owned(),
    )?;
    let model = server.model()?;
    let sample = sample_tokens(server, workspace, prompt_tokens + FOLLOW_UP_TOKENS)?;
    let (prompt, next_message) = sample.split_at(prompt_tokens);
    let before = Machine::read();
    let mut runs = Vec::with_capacity(repeats);
    let mut follow_ups = Vec::with_capacity(repeats);
    for _ in 0..repeats {
        let completion = server.complete(prompt, output_tokens, false)?;
        let timings = completion.timings;
        require(
            !completion.truncated && timings.prompt_n >= prompt_tokens,
            ErrorCode::ModelContextTooSmall,
            || {
                format!(
                    "server processed {} of {prompt_tokens} prompt tokens",
                    timings.prompt_n
                )
            },
        )?;
        require(
            timings.predicted_n >= output_tokens,
            ErrorCode::ModelFailed,
            || {
                format!(
                    "server generated {} of {output_tokens} tokens",
                    timings.predicted_n
                )
            },
        )?;
        runs.push(timings);
        let conversation = [prompt, &completion.tokens, next_message].concat();
        let follow_up = server.complete(&conversation, output_tokens, true)?;
        require(
            !follow_up.truncated,
            ErrorCode::ModelContextTooSmall,
            || "server truncated the follow-up prompt".to_owned(),
        )?;
        require(
            follow_up.timings.cache_n > 0,
            ErrorCode::ModelFailed,
            || {
                "server did not reuse its prompt cache for the follow-up; check --parallel"
                    .to_owned()
            },
        )?;
        follow_ups.push(follow_up.timings);
    }
    Ok(Report {
        model,
        prompt_tokens,
        output_tokens,
        median_first_token_ms: median(&runs, first_token_ms),
        median_follow_up_first_token_ms: median(&follow_ups, first_token_ms),
        median_prompt_per_second: median(&runs, |run| run.prompt_per_second),
        median_predicted_per_second: median(&runs, |run| run.predicted_per_second),
        runs,
        follow_ups,
        before,
        after: Machine::read(),
    })
}

fn first_token_ms(run: &Timings) -> f64 {
    run.prompt_ms + run.predicted_ms / run.predicted_n as f64
}

fn sample_tokens(server: &LlamaServer, workspace: &Workspace, wanted: usize) -> Result<Vec<u32>> {
    let mut sample = String::new();
    for file in &workspace.files {
        if sample.len() >= wanted * SAMPLE_BYTES_PER_TOKEN {
            break;
        }
        sample.push_str(&file.lines.join("\n"));
        sample.push('\n');
    }
    let tokens = server.tokenize(&sample)?;
    require(tokens.len() >= wanted, ErrorCode::InvalidArgument, || {
        format!(
            "workspace only provides {} of {wanted} prompt tokens; choose a larger --repo",
            tokens.len()
        )
    })?;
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
