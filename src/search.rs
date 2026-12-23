use std::cmp::Ordering;
use std::collections::HashMap;

use serde::Serialize;

use crate::text::{query_terms, terms};
use crate::workspace::SourceFile;

const CHUNK_LINES: usize = 40;
const CHUNK_STRIDE: usize = 32;
const PATH_WEIGHT: f64 = 3.0;
const MAX_HITS_PER_FILE: usize = 2;
const K1: f64 = 1.2;
const B: f64 = 0.75;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Hit {
    pub path: String,
    pub start_line: usize,
    pub end_line: usize,
    pub score: f64,
    pub text: String,
}

struct Chunk<'a> {
    file: &'a SourceFile,
    start: usize,
    end: usize,
    frequencies: Vec<f64>,
    length: f64,
}

pub fn search(files: &[SourceFile], query: &str, limit: usize) -> Vec<Hit> {
    let wanted = query_terms(query);
    if wanted.is_empty() || limit == 0 {
        return Vec::new();
    }
    let positions: HashMap<&str, usize> = wanted
        .iter()
        .enumerate()
        .map(|(at, term)| (term.as_str(), at))
        .collect();
    let chunks: Vec<Chunk> = files
        .iter()
        .flat_map(|file| chunk_file(file, &positions))
        .collect();
    if chunks.is_empty() {
        return Vec::new();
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
    let mut scored: Vec<(f64, &Chunk)> = chunks
        .iter()
        .map(|chunk| (score(chunk, &rarity, average), chunk))
        .filter(|(score, _)| *score > 0.0)
        .collect();
    scored.sort_by(|(left_score, left), (right_score, right)| {
        right_score
            .partial_cmp(left_score)
            .unwrap_or(Ordering::Equal)
            .then_with(|| left.file.path.cmp(&right.file.path))
            .then_with(|| left.start.cmp(&right.start))
    });
    select_distinct(&scored, limit)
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

fn select_distinct(scored: &[(f64, &Chunk)], limit: usize) -> Vec<Hit> {
    let mut taken: HashMap<&str, Vec<(usize, usize)>> = HashMap::new();
    let mut hits = Vec::new();
    for (score, chunk) in scored {
        let ranges = taken.entry(&chunk.file.path).or_default();
        let overlaps = ranges
            .iter()
            .any(|(start, end)| chunk.start < *end && *start < chunk.end);
        if overlaps || ranges.len() == MAX_HITS_PER_FILE {
            continue;
        }
        ranges.push((chunk.start, chunk.end));
        hits.push(Hit {
            path: chunk.file.path.clone(),
            start_line: chunk.start + 1,
            end_line: chunk.end,
            score: *score,
            text: chunk.file.lines[chunk.start..chunk.end].join("\n"),
        });
        if hits.len() == limit {
            break;
        }
    }
    hits
}
