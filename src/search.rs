use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;
use schemars::JsonSchema;
use serde::Serialize;

use crate::declarations::regions;
use crate::error::{ErrorCode, Result, require};
use crate::page::{Listing, Page};
use crate::text::{query_terms, terms};
use crate::workspace::SourceFile;

const CHUNK_LINES: usize = 40;
const CHUNK_STRIDE: usize = 32;
const MAX_START_SHIFT: usize = 4;
const PATH_WEIGHT: f64 = 3.0;
const NAME_WEIGHT: f64 = 10.0;
const MODEL_WEIGHT: f64 = 0.85;
const EXPANSION_WEIGHT: f64 = 0.75;
const TRANSLATION_WEIGHT: f64 = 0.10;
const BUILD_WEIGHT: f64 = 0.25;
const SUPPORTING_CODE_WEIGHT: f64 = 0.6;
static IDENTIFIER: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"^[\w$]+$").ok());
static SUPPORTING_CODE_TERMS: LazyLock<Vec<String>> =
    LazyLock::new(|| query_terms("test spec example bench benchmark"));
const MAX_HITS_PER_FILE: usize = 2;
const K1: f64 = 1.2;
const B: f64 = 0.75;

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Hit {
    pub path: String,
    pub start_line: usize,
    pub end_line: usize,
    pub score: f64,
    pub text: String,
}

impl Hit {
    pub fn location(&self) -> String {
        format!("{}:{}-{}", self.path, self.start_line, self.end_line)
    }
}

struct Chunk<'a> {
    file: &'a SourceFile,
    start: usize,
    end: usize,
    frequencies: Vec<f64>,
    length: f64,
    exact_declaration: bool,
    declaration_line: Option<usize>,
    file_weight: f64,
}

#[derive(Debug)]
pub struct Found {
    pub hits: Vec<Hit>,
    pub page: Page,
    pub capped: usize,
}

pub struct SearchQuery<'a> {
    original: &'a str,
    wanted: Vec<String>,
    original_count: usize,
    expanded_count: usize,
}

impl<'a> SearchQuery<'a> {
    pub fn new(original: &'a str) -> Result<Self> {
        let mut wanted = query_terms(original);
        require(!wanted.is_empty(), ErrorCode::InvalidArgument, || {
            "the query has no letters or digits to search for".to_owned()
        })?;
        let original_count = wanted.len();
        crate::vietnamese::expand(original, &mut wanted);
        let expanded_count = wanted.len();
        Ok(Self {
            original,
            wanted,
            original_count,
            expanded_count,
        })
    }

    pub fn add_keywords(&mut self, keywords: &[String]) {
        for term in query_terms(&keywords.join(" ")) {
            if !self.wanted.contains(&term) {
                self.wanted.push(term);
            }
        }
    }

    pub fn terms(&self) -> &[String] {
        &self.wanted
    }

    pub fn added_terms(&self) -> &[String] {
        &self.wanted[self.expanded_count..]
    }

    pub fn page(&self, files: &[SourceFile], limit: usize, cursor: Option<&str>) -> Result<Found> {
        self.page_with_capped(files, limit, cursor, |_, _| {})
    }

    pub(crate) fn page_with_capped(
        &self,
        files: &[SourceFile],
        limit: usize,
        cursor: Option<&str>,
        on_capped: impl FnMut(&str, Range<usize>),
    ) -> Result<Found> {
        let listing = if self.added_terms().is_empty() {
            Listing::new(self.original, files)
        } else {
            Listing::new(&(self.original, self.added_terms()), files)
        };
        let (offset, order) = listing.ordered_offset(cursor)?;
        let (ranked, capped) = rank(files, self, limit, on_capped);
        Ok(Found {
            page: listing.page(offset, limit, ranked.len()).bind_order(
                order,
                ranked
                    .iter()
                    .map(|(_, chunk)| (&chunk.file.path, chunk.start, chunk.end)),
            )?,
            hits: ranked.iter().skip(offset).take(limit).map(hit).collect(),
            capped,
        })
    }

    pub(crate) fn preview_matches(&self, line: &str) -> (usize, usize) {
        let words: HashSet<_> = terms(line).into_iter().collect();
        let (original, expanded) = self.wanted[..self.expanded_count].split_at(self.original_count);
        let count = |group: &[String]| group.iter().filter(|word| words.contains(*word)).count();
        (count(original), count(expanded))
    }

    fn weight(&self, at: usize) -> f64 {
        if at < self.original_count {
            1.0
        } else if at < self.expanded_count {
            EXPANSION_WEIGHT
        } else {
            MODEL_WEIGHT
        }
    }
}

pub fn search_page(
    files: &[SourceFile],
    query: &str,
    limit: usize,
    cursor: Option<&str>,
) -> Result<Found> {
    SearchQuery::new(query)?.page(files, limit, cursor)
}

pub fn search(files: &[SourceFile], query: &str, limit: usize) -> Vec<Hit> {
    search_with_counts(files, query, limit).0
}

pub fn search_with_counts(files: &[SourceFile], query: &str, limit: usize) -> (Vec<Hit>, usize) {
    let found = context_hits(files, query, &[], limit);
    (found.hits, found.capped)
}

pub struct ContextHits {
    pub hits: Vec<Hit>,
    pub priority: usize,
    pub unavailable: usize,
    pub over_limit: usize,
    pub ranked_over_limit: usize,
    pub capped: usize,
    pub has_terms: bool,
}

pub fn context_hits(
    files: &[SourceFile],
    task: &str,
    paths: &[String],
    limit: usize,
) -> ContextHits {
    let query = SearchQuery::new(task).ok();
    let has_terms = query.is_some();
    let (ranked, capped) = query
        .map(|query| rank(files, &query, 0, |_, _| {}))
        .unwrap_or_default();
    let mut hits = Vec::new();
    let mut unavailable = 0;
    let mut over_limit = 0;
    let mut selected = HashSet::new();
    if !paths.is_empty() {
        let sources: HashMap<_, _> = files.iter().map(|f| (f.path.as_str(), f)).collect();
        let mut best = HashMap::new();
        for (index, (_, chunk)) in ranked.iter().enumerate() {
            best.entry(chunk.file.path.as_str()).or_insert(index);
        }
        let mut seen = HashSet::new();
        for raw in paths {
            let path = raw.trim_start_matches("./");
            if !seen.insert(path) {
                continue;
            }
            let Some(file) = sources
                .get(path)
                .filter(|file| file.lines.iter().any(|line| !line.trim().is_empty()))
            else {
                unavailable += 1;
                continue;
            };
            if hits.len() == limit {
                over_limit += 1;
                continue;
            }
            if let Some(&index) = best.get(path) {
                selected.insert(index);
                hits.push(hit(&ranked[index]));
            } else {
                let Some(range) = regions(&file.path, &file.lines, CHUNK_LINES)
                    .into_iter()
                    .flat_map(|region| windows(&file.lines, region.lines))
                    .find(|lines| {
                        file.lines[lines.clone()]
                            .iter()
                            .any(|line| !line.trim().is_empty())
                    })
                else {
                    unavailable += 1;
                    continue;
                };
                hits.push(Hit {
                    path: file.path.clone(),
                    start_line: range.start + 1,
                    end_line: range.end,
                    score: 0.0,
                    text: file.lines[range].join("\n"),
                });
            }
        }
    }
    let priority = hits.len();
    hits.extend(
        ranked
            .iter()
            .enumerate()
            .filter(|(i, _)| !selected.contains(i))
            .take(limit - priority)
            .map(|(_, item)| hit(item)),
    );
    ContextHits {
        hits,
        priority,
        unavailable,
        over_limit,
        ranked_over_limit: (ranked.len() - selected.len()).saturating_sub(limit - priority),
        capped,
        has_terms,
    }
}

fn rank<'a>(
    files: &'a [SourceFile],
    query: &SearchQuery<'_>,
    limit: usize,
    on_capped: impl FnMut(&str, Range<usize>),
) -> (Vec<(f64, Chunk<'a>)>, usize) {
    let wanted = &query.wanted;
    let positions: HashMap<&str, usize> = wanted
        .iter()
        .enumerate()
        .map(|(at, term)| (term.as_str(), at))
        .collect();
    let builds = build_stems(files);
    let prefer_implementation = !SUPPORTING_CODE_TERMS
        .iter()
        .any(|term| positions.contains_key(term.as_str()));
    let original = query.original.trim();
    let identifier = IDENTIFIER
        .as_ref()
        .filter(|pattern| pattern.is_match(original))
        .map(|_| original);
    let chunks: Vec<Chunk> = files
        .iter()
        .flat_map(|file| {
            chunk_file(
                file,
                &positions,
                identifier,
                file_weight(&file.path, &builds, prefer_implementation),
            )
        })
        .collect();
    if chunks.is_empty() {
        return (Vec::new(), 0);
    }
    let average = chunks.iter().map(|chunk| chunk.length).sum::<f64>() / chunks.len() as f64;
    let rarity: Vec<f64> = (0..wanted.len())
        .map(|at| {
            let containing = chunks
                .iter()
                .filter(|chunk| chunk.frequencies[at] > 0.0)
                .count() as f64;
            let rarity = (1.0 + (chunks.len() as f64 - containing + 0.5) / (containing + 0.5)).ln();
            query.weight(at) * rarity
        })
        .collect();
    let mut scored: Vec<(f64, Chunk)> = chunks
        .into_iter()
        .map(|chunk| (score(&chunk, &rarity, average), chunk))
        .filter(|(score, _)| *score > 0.0)
        .collect();
    if identifier.is_some() {
        let highest = scored.iter().map(|(score, _)| *score).fold(0.0, f64::max);
        for (score, chunk) in &mut scored {
            if chunk.exact_declaration {
                *score += highest;
            }
        }
    } else if prefer_implementation {
        for file in scored.chunk_by_mut(|a, b| std::ptr::eq(a.1.file, b.1.file)) {
            if file.len() > MAX_HITS_PER_FILE
                && file[0].1.file_weight == 1.0
                && file[0].1.file.path.ends_with(".rs")
            {
                prefer_tested_function(file);
            }
        }
    }
    scored.sort_by(rank_order);
    select_distinct(scored, limit, on_capped)
}

fn rank_order((left_score, left): &(f64, Chunk), (right_score, right): &(f64, Chunk)) -> Ordering {
    right_score
        .partial_cmp(left_score)
        .unwrap_or(Ordering::Equal)
        .then_with(|| left.file.path.cmp(&right.file.path))
        .then_with(|| left.start.cmp(&right.start))
}

fn prefer_tested_function(chunks: &mut [(f64, Chunk)]) {
    let (first, second, rest) = chunks.select_nth_unstable_by(1, rank_order);
    let best = &mut first[0];
    let Some(called) = test_call(&best.1) else {
        return;
    };
    if best.1.declaration_line == second.1.declaration_line || test_call(&second.1) != Some(called)
    {
        return;
    }
    let mut targets = rest
        .iter_mut()
        .filter(|(_, chunk)| rust_function(chunk) == Some((called, false)));
    if let Some(target) = targets.next()
        && targets.next().is_none()
    {
        (target.0, best.0, second.0) = (best.0, second.0, target.0);
    }
}

fn rust_function<'a>(chunk: &Chunk<'a>) -> Option<(&'a str, bool)> {
    let at = chunk.declaration_line?;
    let lines = &chunk.file.lines;
    let (_, signature) = lines[at].split_once("fn ")?;
    let name = signature
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .next()?;
    let test = lines[chunk.start..at]
        .iter()
        .any(|line| line.trim() == "#[test]");
    Some((name, test))
}

fn test_call<'a>(chunk: &Chunk<'a>) -> Option<&'a str> {
    let (name, true) = rust_function(chunk)? else {
        return None;
    };
    let case = name.strip_prefix("test_").unwrap_or(name);
    let at = chunk.declaration_line?;
    let lines = &chunk.file.lines;
    let inline = lines[at].split_once('{').map(|(_, body)| body);
    inline
        .into_iter()
        .chain(lines[at + 1..chunk.end].iter().map(String::as_str))
        .find_map(|line| {
            let (called, _) = line.trim_start().split_once('(')?;
            let suffix = case.strip_prefix(called)?;
            (!called.is_empty() && (suffix.is_empty() || suffix.starts_with('_'))).then_some(called)
        })
}

fn build_stems(files: &[SourceFile]) -> HashSet<String> {
    let mut builds = HashSet::new();
    for file in files {
        let Some((stem, "ts" | "tsx" | "cts" | "mts")) = file.path.rsplit_once('.') else {
            continue;
        };
        if let Some(relative) = stem.strip_prefix("src/") {
            builds.insert(relative.to_owned());
        } else if let Some((package, relative)) = stem.rsplit_once("/src/") {
            builds.insert(format!("{package}/{relative}"));
        }
    }
    builds
}

fn is_supporting_code(dir: &str, name: &str) -> bool {
    if dir.split('/').any(|part| {
        matches!(
            part,
            "tests" | "test" | "__tests__" | "examples" | "benches" | "benchmarks"
        )
    }) {
        return true;
    }
    let Some((stem, ext)) = name.rsplit_once('.') else {
        return false;
    };
    match ext {
        "go" => stem.ends_with("_test"),
        "rs" => stem == "tests",
        "py" => stem.starts_with("test_") || stem.ends_with("_test"),
        "js" | "jsx" | "ts" | "tsx" => stem.ends_with(".test") || stem.ends_with(".spec"),
        _ => false,
    }
}

fn file_weight(path: &str, builds: &HashSet<String>, prefer_implementation: bool) -> f64 {
    let (dir, name) = path.rsplit_once('/').unwrap_or(("", path));
    let mut weight = 1.0;
    if prefer_implementation && is_supporting_code(dir, name) {
        weight *= SUPPORTING_CODE_WEIGHT;
    }
    if name.starts_with("messages.")
        || dir
            .split('/')
            .any(|part| matches!(part, "locales" | "locale" | "i18n" | "lang"))
    {
        weight *= TRANSLATION_WEIGHT;
    }
    if let Some((stem, "js" | "cjs" | "mjs")) = path.rsplit_once('.')
        && builds.contains(stem)
    {
        weight *= BUILD_WEIGHT;
    }
    weight
}

fn chunk_file<'a>(
    file: &'a SourceFile,
    positions: &HashMap<&str, usize>,
    identifier: Option<&str>,
    file_weight: f64,
) -> Vec<Chunk<'a>> {
    let path_terms = terms(&file.path);
    let mut chunks = Vec::new();
    for region in regions(&file.path, &file.lines, CHUNK_LINES) {
        let name_terms = query_terms(&region.names.join(" "));
        let exact_name = file_weight == 1.0
            && identifier.is_some_and(|id| region.names.iter().any(|name| name == id));
        for lines in windows(&file.lines, region.lines) {
            let mut frequencies = vec![0.0; positions.len()];
            let mut length = 0.0;
            for line in &file.lines[lines.clone()] {
                for term in terms(line) {
                    length += 1.0;
                    if let Some(&at) = positions.get(term.as_str()) {
                        frequencies[at] += 1.0;
                    }
                }
            }
            if length == 0.0 {
                continue;
            }
            let weighted = [(&path_terms, PATH_WEIGHT), (&name_terms, NAME_WEIGHT)];
            for (terms, weight) in weighted {
                for term in terms {
                    if let Some(&at) = positions.get(term.as_str()) {
                        frequencies[at] += weight;
                    }
                }
            }
            chunks.push(Chunk {
                file,
                start: lines.start,
                end: lines.end,
                frequencies,
                length,
                declaration_line: region.declaration_line.filter(|at| lines.contains(at)),
                exact_declaration: exact_name
                    && region.declaration_line.is_none_or(|at| lines.contains(&at)),
                file_weight,
            });
        }
    }
    chunks
}

fn windows(lines: &[String], region: Range<usize>) -> impl Iterator<Item = Range<usize>> {
    let mut next = Some(region.start);
    std::iter::from_fn(move || {
        let anchor = next?;
        let end = (anchor + CHUNK_LINES).min(region.end);
        next = (end < region.end).then_some(anchor + CHUNK_STRIDE);
        let mut earliest = region.start.max(anchor.saturating_sub(MAX_START_SHIFT));
        if end == region.end {
            earliest = earliest.max(end.saturating_sub(CHUNK_LINES));
        }
        let start = (earliest..=anchor)
            .rev()
            .find(|&at| at > region.start && lines[at - 1].trim().is_empty())
            .unwrap_or(anchor);
        Some(start..(start + CHUNK_LINES).min(region.end))
    })
}

fn score(chunk: &Chunk, rarity: &[f64], average: f64) -> f64 {
    let matched = chunk
        .frequencies
        .iter()
        .filter(|count| **count > 0.0)
        .count();
    let relevance: f64 = chunk
        .frequencies
        .iter()
        .zip(rarity)
        .map(|(count, rarity)| {
            rarity * count * (K1 + 1.0) / (count + K1 * (1.0 - B + B * chunk.length / average))
        })
        .sum();
    chunk.file_weight * relevance * (1.0 + matched as f64 / rarity.len() as f64)
}

fn select_distinct(
    scored: Vec<(f64, Chunk<'_>)>,
    limit: usize,
    mut on_capped: impl FnMut(&str, Range<usize>),
) -> (Vec<(f64, Chunk<'_>)>, usize) {
    let mut taken: HashMap<&str, Vec<(usize, usize)>> = HashMap::new();
    let mut kept = Vec::new();
    let mut capped = 0;
    for (score, chunk) in scored {
        let ranges = taken.entry(&chunk.file.path).or_default();
        let overlaps = ranges
            .iter()
            .any(|(start, end)| chunk.start < *end && *start < chunk.end);
        if overlaps {
            continue;
        }
        if ranges.len() == MAX_HITS_PER_FILE {
            if kept.len() < limit {
                on_capped(&chunk.file.path, chunk.start..chunk.end);
            }
            capped += 1;
            continue;
        }
        ranges.push((chunk.start, chunk.end));
        kept.push((score, chunk));
    }
    (kept, capped)
}

fn hit((score, chunk): &(f64, Chunk)) -> Hit {
    Hit {
        path: chunk.file.path.clone(),
        start_line: chunk.start + 1,
        end_line: chunk.end,
        score: *score,
        text: chunk.file.lines[chunk.start..chunk.end].join("\n"),
    }
}
