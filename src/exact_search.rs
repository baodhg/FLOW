use regex::bytes::{Regex, RegexBuilder};
use schemars::JsonSchema;
use serde::Serialize;

use crate::error::{Error, ErrorCode, Result};
use crate::page::{Listing, Page};
use crate::workspace::SourceFile;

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
    pub capped: usize,
    pub page: Option<Page>,
    pub redacted_lines: usize,
}

pub fn exact_search(
    files: &[SourceFile],
    pattern: &str,
    options: ExactOptions,
    limit: usize,
) -> Result<ExactFound> {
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
    let regex = compile(pattern, options)?;
    let mut found = collect(files, pattern, &regex, options, 0, limit)?;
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
    let regex = RegexBuilder::new(&expression)
        .case_insensitive(!options.case_sensitive)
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
    pattern: &str,
    regex: &Regex,
    options: ExactOptions,
    offset: usize,
    limit: usize,
) -> Result<ExactFound> {
    let mut hits = Vec::new();
    let mut total = 0;
    let mut redacted_lines = 0;
    for file in files {
        for (line_index, line) in file.lines.iter().enumerate() {
            if line == "[redacted]" {
                continue;
            }
            let mut matches = regex.find_iter(line.as_bytes()).peekable();
            if matches.peek().is_none() {
                continue;
            }
            if crate::workspace::matching_line_is_secret(&file.path, line) {
                redacted_lines += 1;
                continue;
            }
            if !options.regex && pattern.is_ascii() && line.is_ascii() {
                let present = line.as_bytes().windows(pattern.len()).any(|window| {
                    if options.case_sensitive {
                        window == pattern.as_bytes()
                    } else {
                        window.eq_ignore_ascii_case(pattern.as_bytes())
                    }
                });
                if !present {
                    continue;
                }
            }
            for found in matches {
                let (Ok(start), Ok(end)) = (
                    std::str::from_utf8(&line.as_bytes()[..found.start()]),
                    std::str::from_utf8(&line.as_bytes()[..found.end()]),
                ) else {
                    continue;
                };
                if options.whole_word && !whole_word(line, found.start(), found.end()) {
                    continue;
                }
                total += 1;
                if total > offset && hits.len() < limit.min(MAX_RESULTS) {
                    hits.push(ExactHit {
                        path: file.path.clone(),
                        start_line: line_index + 1,
                        end_line: line_index + 1,
                        start_column: start.chars().count() + 1,
                        end_column: end.chars().count() + 1,
                        text: line.clone(),
                        repository: ".".to_owned(),
                        score: 0.0,
                    });
                }
            }
        }
    }
    let capped = 0;
    Ok(ExactFound {
        hits,
        total,
        capped,
        page: None,
        redacted_lines,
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
    let mut found = collect(
        files,
        pattern,
        &regex,
        options,
        offset,
        limit.min(MAX_RESULTS),
    )?;
    let page = listing.page(offset, limit.min(MAX_RESULTS), found.total.min(MAX_RESULTS));
    found.capped = found.total.saturating_sub(MAX_RESULTS);
    found.page = Some(page);
    Ok(found)
}

fn whole_word(line: &str, start: usize, end: usize) -> bool {
    let before = line[..start].chars().next_back();
    let after = line[end..].chars().next();
    !before.is_some_and(is_word) && !after.is_some_and(is_word)
}

fn is_word(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}
