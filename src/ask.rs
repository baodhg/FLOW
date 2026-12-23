use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::context::assemble;
use crate::definitions::with_definitions;
use crate::error::{Error, ErrorCode, Result, require};
use crate::harness::Harness;
use crate::runtime::{LlamaServer, Model, Timings};
use crate::search::{Hit, search};
use crate::workspace::SourceFile;

const MAX_ANSWER_TOKENS: usize = 1_024;
const MAX_STATEMENTS: usize = 5;
const MAX_EVIDENCE: usize = 2;
const MAX_SEARCH_WORDS: usize = 6;
const MAX_SEARCH_CHARS: usize = 40;
const MIN_QUOTE_SIGNS: usize = 4;
const MIN_QUOTE_WORDS: usize = 3;
const COMMENT_MARKS: &[&str] = &["///", "//!", "//", "/**", "/*", "*", "#", ">", "--"];
pub const MAX_QUOTE_CHARS: usize = 240;
const INSTRUCTIONS: &str = "You answer questions about a code repository using only the excerpts you are given.
Return JSON. Each statement is one fact that answers the question, written in the language of the question. Answer every part of the question, with the actual values.
Support every statement with evidence: the heading of the excerpt it comes from, and a quote, which is the shortest passage that proves the fact, copied exactly from that excerpt without line numbers.
If the excerpts do not answer the question, set answered to false, return no statements, and list in search up to six English words or identifiers that the code or documents holding the answer would contain. Never guess.";

#[derive(Debug, Deserialize)]
pub struct Draft {
    pub answered: bool,
    pub statements: Vec<DraftStatement>,
    #[serde(default)]
    pub search: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct DraftStatement {
    pub text: String,
    pub evidence: Vec<Evidence>,
}

#[derive(Debug, Deserialize)]
pub struct Evidence {
    pub source: String,
    pub quote: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Answered,
    Insufficient,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct AskReport {
    pub status: Status,
    pub statements: Vec<Statement>,
    pub unverified: Vec<String>,
    pub sources: Vec<String>,
    pub searched: Vec<String>,
    pub model: Option<Model>,
    pub timings: Vec<Timings>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Statement {
    pub text: String,
    pub citations: Vec<Citation>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Citation {
    pub path: String,
    pub start_line: usize,
    pub end_line: usize,
    pub quote: String,
}

impl Draft {
    pub fn parse(reply: &str) -> Result<Self> {
        serde_json::from_str(reply).map_err(|error| {
            let message = "the model did not finish a well-formed answer";
            Error::new(ErrorCode::ModelFailed, message).caused_by(error)
        })
    }
}

impl AskReport {
    pub fn insufficient() -> Self {
        Self {
            status: Status::Insufficient,
            statements: Vec::new(),
            unverified: Vec::new(),
            sources: Vec::new(),
            searched: Vec::new(),
            model: None,
            timings: Vec::new(),
        }
    }
}

pub struct Question<'a> {
    pub text: &'a str,
    pub files: &'a [SourceFile],
    pub harness: &'a Harness,
    pub budget_tokens: usize,
    pub limit: usize,
}

struct Round {
    report: AskReport,
    search: Vec<String>,
    omitted: Vec<String>,
}

pub fn ask(server: &LlamaServer, question: &Question) -> Result<(AskReport, Vec<String>)> {
    let hits = search(question.files, question.text, question.limit);
    if hits.is_empty() {
        return Ok((AskReport::insufficient(), Vec::new()));
    }
    let model = server.model()?;
    let first = read(server, question, hits)?;
    let mut report = first.report;
    let mut omitted = first.omitted;
    let more = if report.status == Status::Insufficient {
        unseen(question, &first.search, &report.sources)
    } else {
        Vec::new()
    };
    if !more.is_empty() {
        tracing::info!(words = first.search.len(), "searching once more");
        let second = read(server, question, more)?;
        report = AskReport {
            sources: [report.sources, second.report.sources].concat(),
            timings: [report.timings, second.report.timings].concat(),
            searched: first.search,
            unverified: [report.unverified, second.report.unverified].concat(),
            ..second.report
        };
        omitted = second.omitted;
    }
    report.model = Some(model);
    tracing::info!(
        statements = report.statements.len(),
        unverified = report.unverified.len(),
        "verified answer"
    );
    Ok((report, omitted))
}

fn unseen(question: &Question, words: &[String], shown: &[String]) -> Vec<Hit> {
    let mut hits = search(
        question.files,
        &words.join(" "),
        question.limit + shown.len(),
    );
    hits.retain(|hit| !shown.contains(&hit.location()));
    hits.truncate(question.limit);
    hits
}

fn read(server: &LlamaServer, question: &Question, hits: Vec<Hit>) -> Result<Round> {
    let hits = with_definitions(question.files, hits);
    let context = assemble(
        question.text,
        question.harness,
        &hits,
        question.budget_tokens,
    )?;
    let shown: Vec<Hit> = hits
        .into_iter()
        .filter(|hit| {
            context
                .included
                .contains(&format!("code {}", hit.location()))
        })
        .collect();
    require(!shown.is_empty(), ErrorCode::BudgetTooSmall, || {
        "no code excerpt fits in the budget".to_owned()
    })?;
    let sources: Vec<String> = shown.iter().map(Hit::location).collect();
    let reply = server.chat(
        INSTRUCTIONS,
        &context.text,
        &answer_schema(&sources),
        MAX_ANSWER_TOKENS,
    )?;
    let draft = Draft::parse(&reply.content)?;
    let search = draft.search.iter().map(|word| printable(word)).collect();
    Ok(Round {
        report: AskReport {
            sources,
            timings: vec![reply.timings],
            ..verify(draft, &shown)
        },
        search,
        omitted: context.omitted,
    })
}

pub fn verify(draft: Draft, hits: &[Hit]) -> AskReport {
    let mut report = AskReport::insufficient();
    if !draft.answered {
        return report;
    }
    for statement in draft.statements {
        let text = printable(&statement.text);
        let mut citations: Vec<Citation> = Vec::new();
        for citation in statement.evidence.iter().filter_map(|e| locate(e, hits)) {
            if !citations.contains(&citation) {
                citations.push(citation);
            }
        }
        if citations.is_empty() {
            report.unverified.push(text);
        } else {
            report.statements.push(Statement { text, citations });
        }
    }
    if !report.statements.is_empty() {
        report.status = Status::Answered;
    }
    report
}

fn locate(evidence: &Evidence, hits: &[Hit]) -> Option<Citation> {
    let hit = hits.iter().find(|hit| hit.location() == evidence.source)?;
    let mut wanted: Vec<&str> = evidence
        .quote
        .lines()
        .flat_map(|line| words(without_line_number(line)))
        .collect();
    if evidence.quote.chars().count() >= MAX_QUOTE_CHARS {
        wanted.pop();
    }
    let signs = wanted.iter().flat_map(|word| word.chars());
    if signs.filter(|c| c.is_alphanumeric()).count() < MIN_QUOTE_SIGNS {
        return None;
    }
    let lines: Vec<&str> = hit.text.lines().collect();
    let shown: Vec<(usize, &str)> = lines
        .iter()
        .enumerate()
        .flat_map(|(at, line)| words(line).map(move |word| (at, word)))
        .collect();
    let mut places = shown
        .windows(wanted.len())
        .filter(|window| same_words(window, &wanted))
        .map(|window| (window[0].0, window[window.len() - 1].0))
        .filter(|(first, last)| {
            let whole: usize = lines[*first..=*last]
                .iter()
                .map(|line| words(line).count())
                .sum();
            wanted.len() >= MIN_QUOTE_WORDS || wanted.len() == whole
        });
    let (first, last) = places.next()?;
    if places.next().is_some() {
        return None;
    }
    Some(Citation {
        path: hit.path.clone(),
        start_line: hit.start_line + first,
        end_line: hit.start_line + last,
        quote: lines[first..=last]
            .iter()
            .map(|line| printable(line))
            .collect::<Vec<_>>()
            .join("\n"),
    })
}

fn same_words(shown: &[(usize, &str)], wanted: &[&str]) -> bool {
    let last = wanted.len() - 1;
    shown
        .iter()
        .zip(wanted)
        .enumerate()
        .all(|(at, ((_, shown), wanted))| {
            shown == wanted || (at == last && without_ending(shown) == without_ending(wanted))
        })
}

fn without_ending(word: &str) -> &str {
    word.trim_end_matches([',', ';', '.', ':'])
}

fn words(line: &str) -> impl Iterator<Item = &str> {
    let mut words = line.split_whitespace().peekable();
    words.next_if(|word| COMMENT_MARKS.contains(word));
    words
}

fn without_line_number(line: &str) -> &str {
    match line.split_once(" |") {
        Some((number, rest)) if number.trim().parse::<usize>().is_ok() => rest,
        _ => line,
    }
}

fn printable(text: &str) -> String {
    text.replace(['\n', '\t'], " ")
        .chars()
        .filter(|c| !c.is_control())
        .collect()
}

fn answer_schema(sources: &[String]) -> serde_json::Value {
    json!({
        "type": "object",
        "required": ["answered", "statements", "search"],
        "properties": {
            "answered": { "type": "boolean" },
            "statements": { "type": "array", "maxItems": MAX_STATEMENTS, "items": {
                "type": "object",
                "required": ["text", "evidence"],
                "properties": {
                    "text": { "type": "string" },
                    "evidence": { "type": "array", "minItems": 1, "maxItems": MAX_EVIDENCE, "items": {
                        "type": "object",
                        "required": ["source", "quote"],
                        "properties": {
                            "source": { "enum": sources },
                            "quote": { "type": "string", "maxLength": MAX_QUOTE_CHARS }
                        }
                    } }
                }
            } },
            "search": { "type": "array", "maxItems": MAX_SEARCH_WORDS,
                "items": { "type": "string", "maxLength": MAX_SEARCH_CHARS } }
        }
    })
}
