use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::Instant;

use regex::RegexBuilder;
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
#[serde(untagged)]
enum Suite {
    Ask { questions: Vec<Question> },
    Development(Vec<Question>),
}

#[derive(Deserialize)]
struct Question {
    repo: String,
    language: String,
    question: String,
    cites: Option<String>,
    answerable: Option<bool>,
    #[serde(default)]
    evidence: Vec<Evidence>,
}

#[derive(Deserialize)]
struct Evidence {
    path: String,
    primary: bool,
}

#[derive(Default)]
struct Results {
    hits: usize,
    times: Vec<u128>,
}

fn latency(times: &[u128]) -> (f64, u128) {
    let mut sorted = times.to_vec();
    sorted.sort_unstable();
    let n = sorted.len();
    let median = (sorted[(n - 1) / 2] + sorted[n / 2]) as f64 / 2.0;
    (median, sorted[(n * 95).div_ceil(100) - 1])
}

fn enabled(variable: &str) -> bool {
    match std::env::var(variable).as_deref() {
        Ok("1") => true,
        Ok("0") | Err(std::env::VarError::NotPresent) => false,
        _ => panic!("set {variable} to 0 or 1"),
    }
}

#[test]
#[ignore = "needs the repositories in FLOW_EVAL_ROOT"]
fn đo_tỉ_lệ_tìm_thấy_tệp_bằng_chứng_trong_năm_đoạn_đầu() {
    let root = PathBuf::from(std::env::var_os("FLOW_EVAL_ROOT").expect("set FLOW_EVAL_ROOT"));
    let path = std::env::var_os("FLOW_EVAL_SUITE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("evals/ask.json"));
    let suite: Suite = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let questions = match suite {
        Suite::Ask { questions } | Suite::Development(questions) => questions,
    };
    let rewrite = enabled("FLOW_EVAL_REWRITE");
    let semantic = enabled("FLOW_EVAL_SEMANTIC");
    let home = semantic.then(|| {
        std::env::var_os("FLOW_EVAL_HOME").expect("set FLOW_EVAL_HOME to a temporary folder")
    });
    let mut results = BTreeMap::new();
    let mut skipped = 0;
    for q in questions {
        let cites = q.cites.map(|pattern| {
            RegexBuilder::new(&pattern)
                .case_insensitive(true)
                .build()
                .unwrap()
        });
        let primary: Vec<_> = q.evidence.iter().filter(|e| e.primary).collect();
        if cites.is_none() && primary.is_empty() {
            assert_ne!(q.answerable, Some(true), "missing primary evidence");
            skipped += 1;
            continue;
        }
        let mut command = Command::new(env!("CARGO_BIN_EXE_flow-local"));
        command.args(["search", "--json", "--limit", "5"]);
        if rewrite {
            command.arg("--rewrite");
        }
        if let Some(home) = &home {
            command.arg("--semantic").env("HOME", home);
        }
        let start = Instant::now();
        let output = command
            .arg("--repo")
            .arg(root.join(&q.repo))
            .arg("--")
            .arg(q.question)
            .output()
            .unwrap();
        let elapsed = start.elapsed().as_micros();
        assert!(
            output.status.success(),
            "search failed for {}: {:?}",
            q.repo,
            output
        );
        let reply: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(reply["model_terms"].is_array(), rewrite);
        let hit = reply["data"].as_array().unwrap().iter().any(|item| {
            let path = item["path"].as_str().unwrap();
            cites.as_ref().is_some_and(|pattern| pattern.is_match(path))
                || primary.iter().any(|e| e.path == path)
        });
        let row = results
            .entry((q.repo, q.language))
            .or_insert_with(Results::default);
        row.hits += usize::from(hit);
        row.times.push(elapsed);
    }
    assert!(!results.is_empty(), "no questions with evidence");
    println!(
        "Rewrite {rewrite}, semantic {semantic}, skipped {skipped} questions without evidence"
    );
    let all: Vec<_> = results
        .values()
        .flat_map(|row| row.times.iter().copied())
        .collect();
    let (median, p95) = latency(&all);
    println!(
        "All {} queries: median {median} µs, p95 {p95} µs",
        all.len()
    );
    for ((repo, language), row) in results {
        let (median, p95) = latency(&row.times);
        println!(
            "{repo} {language}: {}/{} hit@5, median {median} µs, p95 {p95} µs, times (µs): {:?}",
            row.hits,
            row.times.len(),
            row.times
        );
    }
}

#[test]
fn trung_vị_lấy_trung_bình_cặp_giữa_và_p95_lấy_hạng_làm_tròn_lên() {
    assert_eq!(latency(&[18, 9, 5]), (9.0, 18));
    assert_eq!(latency(&(1..=20).rev().collect::<Vec<_>>()), (10.5, 19));
}
