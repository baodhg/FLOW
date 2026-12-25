use crate::definitions::with_definitions;
use crate::search::{Hit, search_page};
use crate::workspace::SourceFile;
use regex::Regex;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(
    tag = "name",
    content = "arguments",
    rename_all = "lowercase",
    deny_unknown_fields
)]
pub(crate) enum Operation {
    Search {
        query: String,
    },
    Grep {
        text: String,
        #[serde(default)]
        path: String,
    },
    Outline {
        path: String,
    },
    Read {
        path: String,
        start_line: usize,
        end_line: usize,
    },
}

#[derive(Default)]
pub(crate) struct View {
    pub text: String,
    pub omitted: usize,
    pub shortened: usize,
    pub capped: usize,
    pub query: Option<String>,
    supplement_lines: usize,
    lines: BTreeMap<String, BTreeSet<usize>>,
}

impl View {
    pub fn include_range(&mut self, files: &[SourceFile], path: &str, start: usize, end: usize) {
        let Some(file) = files.iter().find(|f| f.path == path) else {
            return;
        };
        if start == 0 || end < start || end > file.lines.len() {
            return;
        }
        for n in start..=end {
            if !self.lines.get(path).is_some_and(|lines| lines.contains(&n)) {
                if self.supplement_lines == 120 {
                    self.omitted += 1;
                    continue;
                }
                self.supplement_lines += 1;
                self.line(file, n)
            }
        }
    }
    pub fn display(&self) -> String {
        format!(
            "{}\nOmitted: {}; capped: {}; shortened lines: {}",
            self.text, self.omitted, self.capped, self.shortened
        )
    }

    fn line(&mut self, file: &SourceFile, n: usize) {
        let text = &file.lines[n - 1];
        let short = text.chars().take(301).count() > 300;
        let row = format!(
            "{}:{n}|{}{}\n",
            file.path,
            text.chars().take(300).collect::<String>(),
            if short { "… [truncated]" } else { "" }
        );
        if self.text.len() + row.len() > 24000 {
            self.omitted += 1;
            return;
        }
        self.text.push_str(&row);
        if short {
            self.shortened += 1
        } else {
            self.lines.entry(file.path.clone()).or_default().insert(n);
        }
    }
    pub fn show(self, seen: &mut BTreeMap<String, BTreeSet<usize>>) {
        for (path, lines) in self.lines {
            seen.entry(path).or_default().extend(lines);
        }
    }
}

pub(crate) fn excerpts(files: &[SourceFile], seen: &BTreeMap<String, BTreeSet<usize>>) -> Vec<Hit> {
    let mut hits: Vec<Hit> = vec![];
    for file in files {
        if let Some(numbers) = seen.get(&file.path) {
            for &n in numbers {
                if let Some(hit) = hits.last_mut()
                    && hit.path == file.path
                    && hit.end_line + 1 == n
                {
                    hit.end_line = n;
                    hit.text.push('\n');
                    hit.text.push_str(&file.lines[n - 1]);
                } else {
                    hits.push(Hit {
                        path: file.path.clone(),
                        start_line: n,
                        end_line: n,
                        text: file.lines[n - 1].clone(),
                        score: 0.0,
                    });
                }
            }
        }
    }
    hits
}

fn path_key(path: &str) -> Result<&str, &'static str> {
    let key = path.strip_prefix("./").unwrap_or(path);
    if key.starts_with('/') || key.contains('\\') || key.split('/').any(|p| p == ".." || p == ".") {
        return Err("invalid repository path");
    }
    Ok(key)
}

impl Operation {
    pub fn run(self, files: &[SourceFile], limit: usize) -> Result<View, &'static str> {
        let mut view = View::default();
        let get = |path: &str| {
            let key = path_key(path)?;
            files
                .iter()
                .find(|f| f.path == key)
                .ok_or("file not in scanned workspace")
        };
        match self {
            Self::Search { query } => {
                let found = search_page(files, &query, limit.min(32), None)
                    .map_err(|_| "invalid keyword query")?;
                view.capped = found.capped;
                view.omitted = found.page.total - found.hits.len();
                let terms = crate::text::query_terms(&query);
                for hit in with_definitions(files, found.hits) {
                    let file = get(&hit.path)?;
                    let mut lines: Vec<_> = (hit.start_line..=hit.end_line).collect();
                    lines.sort_by_cached_key(|n| {
                        let line = file.lines[n - 1].to_lowercase();
                        std::cmp::Reverse(
                            terms
                                .iter()
                                .filter(|word| line.contains(word.as_str()))
                                .count(),
                        )
                    });
                    view.omitted += lines.len().saturating_sub(5);
                    lines.truncate(5);
                    lines.sort_unstable();
                    for n in lines {
                        view.line(file, n)
                    }
                }
                view.query = Some(query);
            }
            Self::Grep { text, path } => {
                if text.trim().is_empty() {
                    return Err("empty literal");
                }
                let key = path_key(&path)?.trim_end_matches('/');
                let prefix = format!("{key}/");
                let mut matches = 0;
                let mut exists = false;
                let needle = text.to_lowercase();
                for f in files
                    .iter()
                    .filter(|f| key.is_empty() || f.path == key || f.path.starts_with(&prefix))
                {
                    exists = true;
                    for (i, line) in f.lines.iter().enumerate() {
                        if line.to_lowercase().contains(&needle) {
                            matches += 1;
                            if matches <= 30 {
                                view.line(f, i + 1)
                            } else {
                                view.omitted += 1
                            }
                        }
                    }
                }
                if !exists {
                    return Err("path not in scanned workspace");
                }
                view.query = Some(text);
            }
            Self::Outline { path } => {
                let f = get(&path)?;
                let declaration=Regex::new(r"^\s*(?:(?:export|default|declare|abstract|public|private|protected|pub(?:\([^)]*\))?|static|async|override|readonly|unsafe)\s+)*(?:fn|function|class|interface|type|enum|struct|trait|impl|mod|const|macro_rules!|let|var)\b|^\s{2,4}(?:async\s+)?[\w$]+\([^)]*\)\s*(?::[^{]+)?\{\s*$|^#+ ").map_err(|_|"invalid declaration pattern")?;
                view.text = format!("{} lines\n", f.lines.len());
                let mut count = 0;
                for (i, line) in f
                    .lines
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| declaration.is_match(s))
                {
                    if line.starts_with("     ")
                        && ["let ", "const ", "var "]
                            .iter()
                            .any(|s| line.trim_start().starts_with(s))
                    {
                        continue;
                    }
                    count += 1;
                    if count <= 150 {
                        view.line(f, i + 1)
                    } else {
                        view.omitted += 1
                    }
                }
            }
            Self::Read {
                path,
                start_line: a,
                end_line: b,
            } => {
                let f = get(&path)?;
                if a == 0 || a > b || a > f.lines.len() {
                    return Err("invalid line range");
                }
                let end = b.min(f.lines.len()).min(a + 119);
                view.text = format!("{} lines; returning through {end}\n", f.lines.len());
                view.omitted = b.min(f.lines.len()) - end;
                for n in a..=end {
                    view.line(f, n)
                }
            }
        }
        if view.text.is_empty() {
            view.text = "no matches".into()
        }
        Ok(view)
    }
}
