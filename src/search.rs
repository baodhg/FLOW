use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::LazyLock;

use schemars::JsonSchema;
use serde::Serialize;

use crate::declarations::regions;
use crate::error::{ErrorCode, Result, require};
use crate::page::{Listing, Page};
use crate::text::{query_terms, terms};
use crate::workspace::SourceFile;

const CHUNK_LINES: usize = 40;
const CHUNK_STRIDE: usize = 32;
const PATH_WEIGHT: f64 = 3.0;
const NAME_WEIGHT: f64 = 10.0;
const MODEL_WEIGHT: f64 = 0.85;
const EXPANSION_WEIGHT: f64 = 0.75;
const TRANSLATION_WEIGHT: f64 = 0.10;
const BUILD_WEIGHT: f64 = 0.25;
const RANK_OFFSET: f64 = 3.0;
const SUPPORTING_CODE_WEIGHT: f64 = 0.6;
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
    file_weight: f64,
    similarity: f64,
}

#[derive(Debug)]
pub struct Found {
    pub hits: Vec<Hit>,
    pub page: Page,
    pub capped: usize,
}

#[derive(Debug)]
pub struct Passage<'a> {
    pub path: &'a str,
    pub text: String,
}

#[derive(Debug)]
pub struct Similarity {
    pub model: String,
    pub scores: Vec<f64>,
}

pub struct SearchQuery<'a> {
    similarity: Option<Similarity>,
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
            similarity: None,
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

    pub fn add_similarity(&mut self, similarity: Similarity) {
        self.similarity = Some(similarity);
    }

    pub fn added_terms(&self) -> &[String] {
        &self.wanted[self.expanded_count..]
    }

    pub fn page(&self, files: &[SourceFile], limit: usize, cursor: Option<&str>) -> Result<Found> {
        let listing = match &self.similarity {
            Some(Similarity { model, .. }) => {
                Listing::new(&(self.original, self.added_terms(), model), files)
            }
            None if self.added_terms().is_empty() => Listing::new(self.original, files),
            None => Listing::new(&(self.original, self.added_terms()), files),
        };
        let offset = listing.offset(cursor)?;
        let (ranked, capped) = rank(files, self);
        Ok(Found {
            page: listing.page(offset, limit, ranked.len()),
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

pub fn passages(files: &[SourceFile]) -> Vec<Passage<'_>> {
    files
        .iter()
        .flat_map(|file| {
            regions(&file.path, &file.lines, CHUNK_LINES)
                .into_iter()
                .flat_map(|region| windows(region.lines))
                .map(|lines| Passage {
                    path: &file.path,
                    text: file.lines[lines].join("\n"),
                })
        })
        .collect()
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
    pub capped: usize,
}

pub fn context_hits(
    files: &[SourceFile],
    task: &str,
    paths: &[String],
    limit: usize,
) -> ContextHits {
    let (ranked, capped) = SearchQuery::new(task)
        .map(|query| rank(files, &query))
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
                    .flat_map(|region| windows(region.lines))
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
        capped,
    }
}

fn rank<'a>(files: &'a [SourceFile], query: &SearchQuery<'_>) -> (Vec<(f64, Chunk<'a>)>, usize) {
    let wanted = &query.wanted;
    let positions: HashMap<&str, usize> = wanted
        .iter()
        .enumerate()
        .map(|(at, term)| (term.as_str(), at))
        .collect();
    let builds = build_stems(files);
    let similarities = query
        .similarity
        .iter()
        .flat_map(|similarity| similarity.scores.iter().copied())
        .chain(std::iter::repeat(0.0));
    let prefer_implementation = !SUPPORTING_CODE_TERMS
        .iter()
        .any(|term| positions.contains_key(term.as_str()));
    let chunks: Vec<Chunk> = files
        .iter()
        .flat_map(|file| {
            chunk_file(
                file,
                &positions,
                file_weight(&file.path, &builds, prefer_implementation),
            )
        })
        .zip(similarities)
        .filter_map(|(chunk, similarity)| {
            Some(Chunk {
                similarity,
                ..chunk?
            })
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
    let mut scores: Vec<f64> = chunks
        .iter()
        .map(|chunk| score(chunk, &rarity, average))
        .collect();
    if query.similarity.is_some() {
        scores = fuse(&chunks, &scores);
    }
    let mut scored: Vec<(f64, Chunk)> = scores
        .into_iter()
        .zip(chunks)
        .filter(|(score, _)| *score > 0.0)
        .collect();
    scored.sort_by(|(left_score, left), (right_score, right)| {
        right_score
            .partial_cmp(left_score)
            .unwrap_or(Ordering::Equal)
            .then_with(|| left.file.path.cmp(&right.file.path))
            .then_with(|| left.start.cmp(&right.start))
    });
    select_distinct(scored)
}

fn fuse(chunks: &[Chunk], keywords: &[f64]) -> Vec<f64> {
    let meanings: Vec<f64> = chunks
        .iter()
        .map(|chunk| chunk.file_weight * chunk.similarity.max(0.0))
        .collect();
    let mut fused = vec![0.0; chunks.len()];
    for scores in [keywords, &meanings] {
        for (rank, at) in descending(scores).into_iter().enumerate() {
            fused[at] += chunks[at].file_weight / (RANK_OFFSET + rank as f64 + 1.0);
        }
    }
    fused
}

fn descending(scores: &[f64]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..scores.len()).filter(|at| scores[*at] > 0.0).collect();
    order.sort_by(|left, right| scores[*right].total_cmp(&scores[*left]));
    order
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
    file_weight: f64,
) -> Vec<Option<Chunk<'a>>> {
    let path_terms = terms(&file.path);
    let mut chunks = Vec::new();
    for region in regions(&file.path, &file.lines, CHUNK_LINES) {
        let name_terms = query_terms(&region.names.join(" "));
        for lines in windows(region.lines) {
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
                chunks.push(None);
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
            chunks.push(Some(Chunk {
                file,
                start: lines.start,
                end: lines.end,
                frequencies,
                length,
                file_weight,
                similarity: 0.0,
            }));
        }
    }
    chunks
}

fn windows(lines: Range<usize>) -> impl Iterator<Item = Range<usize>> {
    let mut next = Some(lines.start);
    std::iter::from_fn(move || {
        let start = next?;
        let end = (start + CHUNK_LINES).min(lines.end);
        next = (end < lines.end).then_some(start + CHUNK_STRIDE);
        Some(start..end)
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

fn select_distinct(scored: Vec<(f64, Chunk<'_>)>) -> (Vec<(f64, Chunk<'_>)>, usize) {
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
