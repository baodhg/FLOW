use regex::bytes::{Regex, RegexBuilder};
use schemars::JsonSchema;
use serde::Serialize;

use crate::error::{Error, ErrorCode, Result};
use crate::page::{Listing, Page};
use crate::workspace::{self, REDACTED, SourceFile};

const MAX_PATTERN_BYTES: usize = 4096;
const MAX_RESULTS: usize = 100_000;

#[derive(Debug, Clone, Copy, Default)]
pub struct ExactOptions {
    pub case_sensitive: bool,
    pub whole_word: bool,
    pub regex: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct ExactHit {
    pub path: String,
    pub start_line: usize,
    pub end_line: usize,
    pub start_column: usize,
    pub end_column: usize,
    pub text: String,
    pub repository: String,
    pub score: f64,
}

#[derive(Debug)]
pub struct ExactFound {
    pub hits: Vec<ExactHit>,
    pub total: usize,
    pub total_exact: bool,
    pub capped: usize,
    pub page: Option<Page>,
    pub redacted_lines: usize,
    pub redacted_lines_exact: bool,
}

pub struct ExactMatcher {
    regex: Regex,
}

impl ExactMatcher {
    pub fn new(pattern: &str, options: ExactOptions) -> Result<Self> {
        Ok(Self {
            regex: compile(pattern, options)?,
        })
    }

    pub fn search_file(&self, file: &SourceFile, limit: usize) -> Result<ExactFound> {
        collect(std::slice::from_ref(file), &self.regex, 0, limit, None)
    }
}

pub fn exact_search(
    files: &[SourceFile],
    pattern: &str,
    options: ExactOptions,
    limit: usize,
) -> Result<ExactFound> {
    let matcher = ExactMatcher::new(pattern, options)?;
    let mut found = collect(files, &matcher.regex, 0, limit, None)?;
    found.capped = found.total.saturating_sub(limit.min(MAX_RESULTS));
    Ok(found)
}

fn compile(pattern: &str, options: ExactOptions) -> Result<Regex> {
    if pattern.len() > MAX_PATTERN_BYTES {
        return Err(Error::new(
            ErrorCode::InvalidArgument,
            "pattern exceeds 4096 bytes",
        ));
    }
    if pattern.is_empty() {
        return Err(Error::new(
            ErrorCode::InvalidArgument,
            "pattern cannot be empty",
        ));
    }
    let expression = if options.regex {
        pattern.to_owned()
    } else {
        regex::escape(pattern)
    };
    let expression = if options.whole_word {
        format!(r"\b(?:{expression})\b")
    } else {
        expression
    };
    let regex = RegexBuilder::new(&expression)
        .case_insensitive(!options.case_sensitive)
        .multi_line(true)
        .unicode(true)
        .size_limit(8 * 1024 * 1024)
        .dfa_size_limit(8 * 1024 * 1024)
        .build()
        .map_err(|error| {
            let diagnostic = error.to_string();
            let position = diagnostic
                .lines()
                .collect::<Vec<_>>()
                .windows(2)
                .find(|lines| {
                    lines[0].trim() == expression && lines[1].trim_start().starts_with('^')
                })
                .map(|lines| {
                    lines[1]
                        .chars()
                        .take_while(|character| *character == ' ')
                        .count()
                        .saturating_sub(4)
                        + 1
                })
                .unwrap_or(1);
            Error::new(
                ErrorCode::InvalidArgument,
                format!("invalid regular expression at position {position}: {diagnostic}"),
            )
        })?;
    Ok(regex)
}

fn collect(
    files: &[SourceFile],
    regex: &Regex,
    offset: usize,
    limit: usize,
    stop_after: Option<usize>,
) -> Result<ExactFound> {
    let mut hits = Vec::new();
    let mut total = 0;
    let mut redacted_lines = 0;
    let mut stopped_early = false;
    'files: for file in files {
        let mut content = String::with_capacity(
            file.lines.iter().map(String::len).sum::<usize>() + file.lines.len(),
        );
        let mut line_starts = Vec::with_capacity(file.lines.len());
        for line in &file.lines {
            line_starts.push(content.len());
            content.push_str(line);
            content.push('\n');
        }
        if line_starts.is_empty() {
            continue;
        }
        let mut safe_lines = None;
        for found in regex.find_iter(content.as_bytes()) {
            if safe_lines.is_none() {
                let (lines, redacted) =
                    workspace::redact(&content, workspace::is_config_path(&file.path));
                redacted_lines += redacted;
                safe_lines = Some(lines);
            }
            let line_index = line_starts
                .partition_point(|start| *start <= found.start())
                .saturating_sub(1);
            let line_start = line_starts[line_index];
            let lines = safe_lines.as_ref().unwrap_or(&file.lines);
            let line = &lines[line_index];
            let local_start = found.start() - line_start;
            let last_byte = if found.is_empty() {
                found.start()
            } else {
                found.end().saturating_sub(1)
            };
            let end_line_index = line_starts
                .partition_point(|start| *start <= last_byte)
                .saturating_sub(1);
            let end_line_start = line_starts[end_line_index];
            let end_line = &lines[end_line_index];
            let local_end = if end_line_index == line_index {
                found.end().min(line_start + file.lines[line_index].len()) - line_start
            } else {
                found.end() - end_line_start
            };
            if line == REDACTED
                || lines[line_index..=end_line_index]
                    .iter()
                    .any(|line| line == REDACTED)
                || local_start > file.lines[line_index].len()
                || local_end > end_line.len()
                || !file.lines[line_index].is_char_boundary(local_start)
                || !end_line.is_char_boundary(local_end)
            {
                continue;
            }
            total += 1;
            if total > offset && hits.len() < limit.min(MAX_RESULTS) {
                hits.push(ExactHit {
                    path: file.path.clone(),
                    start_line: line_index + 1,
                    end_line: end_line_index + 1,
                    start_column: line[..local_start].chars().count() + 1,
                    end_column: end_line[..local_end].chars().count() + 1,
                    text: line.clone(),
                    repository: ".".to_owned(),
                    score: 0.0,
                });
            }
            if stop_after.is_some_and(|threshold| total >= threshold) {
                stopped_early = true;
                break 'files;
            }
        }
    }
    let capped = 0;
    Ok(ExactFound {
        hits,
        total,
        total_exact: !stopped_early,
        capped,
        page: None,
        redacted_lines,
        redacted_lines_exact: !stopped_early,
    })
}

pub fn exact_search_page(
    files: &[SourceFile],
    pattern: &str,
    options: ExactOptions,
    limit: usize,
    cursor: Option<&str>,
) -> Result<ExactFound> {
    let key = format!(
        "{pattern}\0{}{}{}",
        options.case_sensitive as u8, options.whole_word as u8, options.regex as u8
    );
    let listing = Listing::new(&key, files);
    let offset = listing.offset(cursor)?;
    let regex = compile(pattern, options)?;
    let bounded_limit = limit.min(MAX_RESULTS);
    let stop_after = offset.saturating_add(bounded_limit).saturating_add(1);
    let mut found = collect(files, &regex, offset, bounded_limit, Some(stop_after))?;
    let mut page = listing.page(offset, bounded_limit, found.total.min(MAX_RESULTS));
    page.total_exact = found.total_exact;
    found.capped = found.total.saturating_sub(MAX_RESULTS);
    found.page = Some(page);
    Ok(found)
}
