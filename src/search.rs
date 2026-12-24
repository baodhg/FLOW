use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use schemars::JsonSchema;
use serde::Serialize;

use crate::error::{ErrorCode, Result, require};
use crate::page::{Listing, Page};
use crate::text::{query_terms, terms};
use crate::workspace::SourceFile;

const CHUNK_LINES: usize = 40;
const CHUNK_STRIDE: usize = 32;
const PATH_WEIGHT: f64 = 3.0;
const MAX_HITS_PER_FILE: usize = 2;
const MAX_JOINED_LINES: usize = 72;
const MIN_NEIGHBOUR_SHARE: f64 = 0.5;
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

    fn overlaps(&self, other: &Self) -> bool {
        self.path == other.path
            && self.start_line <= other.end_line
            && other.start_line <= self.end_line
    }

    fn absorb(&mut self, next: &Self, start: usize, end: usize) -> bool {
        let first = self.start_line.min(start);
        let last = self.end_line.max(end);
        if last - first >= MAX_JOINED_LINES {
            return false;
        }
        let lines = |from: usize, to: usize| {
            next.text
                .split('\n')
                .skip(from.saturating_sub(next.start_line))
                .take(to.saturating_sub(from))
        };
        let joined: Vec<&str> = lines(first, self.start_line)
            .chain(self.text.split('\n'))
            .chain(lines(self.end_line + 1, last + 1))
            .collect();
        self.text = joined.join("\n");
        self.start_line = first;
        self.end_line = last;
        true
    }
}

struct Chunk<'a> {
    file: &'a SourceFile,
    start: usize,
    end: usize,
    frequencies: Vec<f64>,
    length: f64,
}

struct Ranked<'a> {
    kept: Vec<(f64, Chunk<'a>)>,
    neighbours: Vec<(f64, Chunk<'a>)>,
    capped: usize,
}

pub(crate) struct Matches {
    pub(crate) hits: Vec<Hit>,
    pub(crate) neighbours: Vec<Hit>,
}

#[derive(Debug)]
pub struct Found {
    pub hits: Vec<Hit>,
    pub page: Page,
    pub capped: usize,
}

pub fn search_page(
    files: &[SourceFile],
    query: &str,
    limit: usize,
    cursor: Option<&str>,
) -> Result<Found> {
    require(
        !query_terms(query).is_empty(),
        ErrorCode::InvalidArgument,
        || "the query has no letters or digits to search for".to_owned(),
    )?;
    let listing = Listing::new(query, files);
    let offset = listing.offset(cursor)?;
    let ranked = rank(files, query, &[]);
    Ok(Found {
        page: listing.page(offset, limit, ranked.kept.len()),
        hits: ranked
            .kept
            .iter()
            .skip(offset)
            .take(limit)
            .map(hit)
            .collect(),
        capped: ranked.capped,
    })
}

pub fn search(files: &[SourceFile], query: &str, limit: usize) -> Vec<Hit> {
    search_with_counts(files, query, limit).0
}

pub fn search_with_counts(files: &[SourceFile], query: &str, limit: usize) -> (Vec<Hit>, usize) {
    let ranked = rank(files, query, &[]);
    let hits = ranked.kept.iter().take(limit).map(hit).collect();
    (hits, ranked.capped)
}

pub(crate) fn search_unseen<'a>(
    files: impl IntoIterator<Item = &'a SourceFile>,
    query: &str,
    limit: usize,
    shown: &[Hit],
    capped: &mut usize,
) -> Vec<Hit> {
    let mut matches = search_matches(files, query, limit, shown, capped);
    *capped += join_neighbours(&mut matches.hits, matches.neighbours);
    matches.hits
}

pub(crate) fn search_matches<'a>(
    files: impl IntoIterator<Item = &'a SourceFile>,
    query: &str,
    limit: usize,
    shown: &[Hit],
    capped: &mut usize,
) -> Matches {
    let ranked = rank(files, query, shown);
    *capped += ranked.capped;
    let hits: Vec<Hit> = ranked.kept.iter().take(limit).map(hit).collect();
    let neighbours = ranked
        .neighbours
        .iter()
        .filter(|(_, chunk)| {
            hits.iter().any(|hit| {
                hit.path == chunk.file.path
                    && hit.start_line <= chunk.end
                    && chunk.start < hit.end_line
            })
        })
        .map(hit)
        .collect();
    Matches { hits, neighbours }
}

pub(crate) fn join_neighbours(hits: &mut [Hit], mut neighbours: Vec<Hit>) -> usize {
    neighbours.sort_by(|left, right| right.score.total_cmp(&left.score));
    for next in &neighbours {
        if next.score < MIN_NEIGHBOUR_SHARE {
            break;
        }
        for at in 0..hits.len() {
            if !hits[at].overlaps(next) {
                continue;
            }
            let (mut start, mut end) = (next.start_line, next.end_line);
            for other in hits.iter().filter(|other| other.path == next.path) {
                if other.start_line > hits[at].end_line {
                    end = end.min(other.start_line - 1);
                } else if other.end_line < hits[at].start_line {
                    start = start.max(other.end_line + 1);
                }
            }
            if hits[at].absorb(next, start, end) {
                break;
            }
        }
    }
    let mut seen = HashSet::new();
    neighbours.retain(|next| seen.insert(next.location()));
    neighbours
        .iter()
        .filter(|next| {
            (next.start_line..=next.end_line).any(|line| {
                !hits.iter().any(|hit| {
                    hit.path == next.path && (hit.start_line..=hit.end_line).contains(&line)
                })
            })
        })
        .count()
}

fn rank<'a>(
    files: impl IntoIterator<Item = &'a SourceFile>,
    query: &str,
    shown: &[Hit],
) -> Ranked<'a> {
    let wanted = query_terms(query);
    if wanted.is_empty() {
        return select_distinct(Vec::new());
    }
    let positions: HashMap<&str, usize> = wanted
        .iter()
        .enumerate()
        .map(|(at, term)| (term.as_str(), at))
        .collect();
    let chunks: Vec<Chunk> = files
        .into_iter()
        .flat_map(|file| chunk_file(file, &positions))
        .collect();
    if chunks.is_empty() {
        return select_distinct(Vec::new());
    }
    let average = chunks.iter().map(|chunk| chunk.length).sum::<f64>() / chunks.len() as f64;
    let rarity: Vec<f64> = (0..wanted.len())
        .map(|at| {
            let containing = chunks
                .iter()
                .filter(|chunk| chunk.frequencies[at] > 0.0)
                .count() as f64;
            (1.0 + (chunks.len() as f64 - containing + 0.5) / (containing + 0.5)).ln()
        })
        .collect();
    let mut scored: Vec<(f64, Chunk)> = chunks
        .into_iter()
        .map(|chunk| (score(&chunk, &rarity, average), chunk))
        .filter(|(score, _)| *score > 0.0)
        .filter(|(_, chunk)| {
            shown.is_empty()
                || (chunk.start + 1..=chunk.end).any(|line| {
                    !shown.iter().any(|previous| {
                        previous.path == chunk.file.path
                            && (previous.start_line..=previous.end_line).contains(&line)
                    })
                })
        })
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

fn chunk_file<'a>(file: &'a SourceFile, positions: &HashMap<&str, usize>) -> Vec<Chunk<'a>> {
    let path_terms = terms(&file.path);
    let mut chunks = Vec::new();
    let mut start = 0;
    while start < file.lines.len() {
        let end = (start + CHUNK_LINES).min(file.lines.len());
        let mut frequencies = vec![0.0; positions.len()];
        let mut length = 0.0;
        for line in &file.lines[start..end] {
            for term in terms(line) {
                length += 1.0;
                if let Some(&at) = positions.get(term.as_str()) {
                    frequencies[at] += 1.0;
                }
            }
        }
        if length > 0.0 {
            for term in &path_terms {
                if let Some(&at) = positions.get(term.as_str()) {
                    frequencies[at] += PATH_WEIGHT;
                }
            }
            chunks.push(Chunk {
                file,
                start,
                end,
                frequencies,
                length,
            });
        }
        if end == file.lines.len() {
            break;
        }
        start += CHUNK_STRIDE;
    }
    chunks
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
    relevance * (1.0 + matched as f64 / rarity.len() as f64)
}

fn select_distinct(scored: Vec<(f64, Chunk<'_>)>) -> Ranked<'_> {
    let mut taken: HashMap<&str, Vec<(usize, usize, f64)>> = HashMap::new();
    let mut kept = Vec::new();
    let mut neighbours = Vec::new();
    let mut capped = 0;
    for (score, chunk) in scored {
        let ranges = taken.entry(&chunk.file.path).or_default();
        let overlapped = ranges
            .iter()
            .find(|(start, end, _)| chunk.start < *end && *start < chunk.end);
        if let Some((_, _, best)) = overlapped {
            neighbours.push((score / best, chunk));
            continue;
        }
        if ranges.len() == MAX_HITS_PER_FILE {
            capped += 1;
            continue;
        }
        ranges.push((chunk.start, chunk.end, score));
        kept.push((score, chunk));
    }
    Ranked {
        kept,
        neighbours,
        capped,
    }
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
