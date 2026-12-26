use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use regex::RegexBuilder;
use serde_json::Value;

fn matches(pattern: &str, text: &str) -> bool {
    RegexBuilder::new(pattern)
        .case_insensitive(true)
        .build()
        .unwrap()
        .is_match(text)
}

fn citations(reply: &Value) -> Vec<&Value> {
    reply["data"]["statements"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|statement| statement["citations"].as_array().unwrap())
        .collect()
}

fn points_at_real_lines(repo: &Path, citation: &Value) -> bool {
    let text = fs::read_to_string(repo.join(citation["path"].as_str().unwrap())).unwrap();
    let start = citation["start_line"].as_u64().unwrap() as usize;
    let end = citation["end_line"].as_u64().unwrap() as usize;
    if start == 0 || end < start || end > text.lines().count() {
        return false;
    }
    text.lines()
        .skip(start - 1)
        .take(end + 1 - start)
        .map(|line| line.replace('\t', " "))
        .eq(citation["quote"].as_str().unwrap().split('\n'))
}

fn suite() -> Value {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("evals/ask.json");
    let chosen = std::env::var_os("FLOW_EVAL_SUITE").map_or(manifest, PathBuf::from);
    serde_json::from_str(&fs::read_to_string(chosen).unwrap()).unwrap()
}

fn is_correct(question: &Value, reply: &Value) -> bool {
    meets_expectations(question, reply, true)
}

fn meets_expectations(question: &Value, reply: &Value, require_source: bool) -> bool {
    let Some(cites) = question["cites"].as_str() else {
        return reply["data"]["status"] == "insufficient";
    };
    let statements = reply["data"]["statements"].as_array().unwrap();
    let says = |statement: &Value, pattern: &Value| {
        matches(
            pattern.as_str().unwrap(),
            statement["text"].as_str().unwrap(),
        )
    };
    let proven: Vec<&Value> = statements
        .iter()
        .filter(|statement| {
            let citations = statement["citations"].as_array().unwrap();
            !require_source
                || citations
                    .iter()
                    .any(|citation| matches(cites, citation["path"].as_str().unwrap()))
        })
        .collect();
    let contradicted =
        question["rejects"].is_string() && statements.iter().any(|s| says(s, &question["rejects"]));
    !contradicted
        && reply["data"]["status"] == "answered"
        && question["expects"]
            .as_array()
            .unwrap()
            .iter()
            .all(|fact| proven.iter().any(|statement| says(statement, fact)))
}

fn reply(text: &str, path: &str) -> Value {
    serde_json::json!({ "data": { "status": "answered", "statements": [
        { "text": text, "citations": [{ "path": path, "quote": "MAX = 512 KiB" }] }
    ] } })
}

#[test]
fn chấm_theo_lời_trả_lời_chứ_không_theo_dòng_được_trích() {
    let question =
        serde_json::json!({ "cites": "limit", "expects": ["512"], "rejects": "not 512" });
    assert!(is_correct(&question, &reply("It is 512 KiB.", "limit.rs")));
    assert!(!is_correct(&question, &reply("It is MAX.", "limit.rs")));
    let wrong_source = reply("It is 512 KiB.", "other.rs");
    assert!(meets_expectations(&question, &wrong_source, false));
    assert!(!is_correct(&question, &wrong_source));
    assert!(!is_correct(
        &question,
        &reply("It is not 512 KiB.", "limit.rs")
    ));
}

#[test]
fn nhắc_lại_câu_hỏi_không_được_tính_là_trả_lời_đúng() {
    for question in suite()["questions"].as_array().unwrap() {
        let facts = question["expects"].as_array().unwrap();
        let text = question["question"].as_str().unwrap();
        let echoed = facts
            .iter()
            .all(|fact| matches(fact.as_str().unwrap(), text));
        assert!(facts.is_empty() || !echoed, "{}", question["id"]);
    }
}

#[test]
#[ignore = "needs a running llama-server and the repositories listed in evals/ask.json"]
fn trả_lời_đúng_từ_tám_mươi_phần_trăm_và_không_có_trích_dẫn_sai() {
    let suite = suite();
    let root = PathBuf::from(std::env::var_os("FLOW_EVAL_ROOT").expect("set FLOW_EVAL_ROOT"));
    let questions = suite["questions"].as_array().unwrap();
    let (mut correct, mut wrong_lines) = (0, 0);
    let mut citations_checked = 0;
    let mut refusals = 0;
    let mut correct_refusals = 0;
    let mut supported = 0;
    let answerable = questions.iter().filter(|q| q["cites"].is_string()).count();
    let mut conclusions = 0;
    for question in questions {
        let repo = root.join(question["repo"].as_str().unwrap());
        let output = Command::new(env!("CARGO_BIN_EXE_flow-local"))
            .args(["ask", question["question"].as_str().unwrap(), "--json"])
            .args(["--harness", "/no/harness", "--repo"])
            .arg(&repo)
            .output()
            .unwrap();
        let reply: Value = serde_json::from_slice(&output.stdout).unwrap();
        if !reply["error"].is_null() {
            println!("FAIL {} {reply}", question["id"].as_str().unwrap());
            continue;
        }
        let passed = is_correct(question, &reply);
        correct += usize::from(passed);
        citations_checked += citations(&reply).len();
        let refused = reply["data"]["status"] == "insufficient";
        refusals += usize::from(refused);
        correct_refusals += usize::from(refused && passed);
        if let Some(cites) = question["cites"].as_str() {
            conclusions += usize::from(meets_expectations(question, &reply, false));
            supported += usize::from(
                citations(&reply)
                    .iter()
                    .any(|c| matches(cites, c["path"].as_str().unwrap())),
            );
        }
        wrong_lines += citations(&reply)
            .iter()
            .filter(|citation| !points_at_real_lines(&repo, citation))
            .count();
        println!(
            "{} {} {}s {}",
            if passed { "PASS" } else { "FAIL" },
            question["id"].as_str().unwrap(),
            reply["meta"]["duration_ms"].as_u64().unwrap() / 1000,
            serde_json::to_string(&reply["data"]).unwrap()
        );
    }
    println!(
        "{correct}/{} correct, {wrong_lines} wrong citations",
        questions.len()
    );
    println!(
        "{conclusions}/{answerable} match expected text, {supported}/{answerable} cite expected source, {}/{citations_checked} exact citations, {correct_refusals}/{refusals} justified refusals, {correct_refusals}/{} unanswerable questions refused",
        citations_checked - wrong_lines,
        questions.len() - answerable
    );
    assert_eq!(wrong_lines, 0);
    assert!(correct * 100 >= questions.len() * 80);
}

#[test]
fn trích_dẫn_vượt_cuối_tệp_dù_khớp_phần_đầu_vẫn_sai() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("limit.rs"), "MAX = 512 KiB\n").unwrap();
    let evidence =
        serde_json::json!({"path":"limit.rs","start_line":1,"end_line":2,"quote":"MAX = 512 KiB"});
    assert!(!points_at_real_lines(root.path(), &evidence));
}

#[test]
fn kết_luận_đảo_điều_kiện_bị_loại_dù_có_từ_khoá_và_trích_dẫn() {
    let cases: Value = serde_json::from_str(include_str!("../evals/ask.json")).unwrap();
    let q = cases["questions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|q| q["id"] == "flow-01")
        .unwrap();
    assert!(is_correct(
        q,
        &reply(
            "No files larger than 512 KiB are scanned.",
            "src/workspace.rs"
        )
    ));
    assert!(!is_correct(
        q,
        &reply("Files larger than 512KiB are scanned.", "src/workspace.rs")
    ));
    assert!(is_correct(
        q,
        &reply(
            "Files larger than 512 KiB are not scanned.",
            "src/workspace.rs"
        )
    ));
    assert!(!is_correct(
        q,
        &reply(
            "Files larger than 512 KiB are always scanned.",
            "src/workspace.rs"
        )
    ));
}

#[test]
fn phân_biệt_khẳng_định_và_phủ_định_ở_các_cách_viết_giới_hạn() {
    let cases: Value = serde_json::from_str(include_str!("../evals/ask.json")).unwrap();
    let q = cases["questions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|q| q["id"] == "flow-01")
        .unwrap();
    for size in [
        "512 * 1024 bytes",
        "512KB",
        "512 kilobytes",
        "524288 bytes",
        "524,288 bytes",
        "524.288 bytes",
    ] {
        let answer = |verb: &str| {
            reply(
                &format!("Files larger than {size} are {verb}."),
                "src/workspace.rs",
            )
        };
        assert!(!is_correct(q, &answer("scanned")), "{size}");
        assert!(is_correct(q, &answer("not scanned")), "{size}");
    }
}
