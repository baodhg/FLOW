use crate::definitions::with_definitions;
use crate::search::{Hit, SearchQuery};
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

const GREP_LIMIT: usize = 30;
const GREP_CONTEXT_RADIUS: usize = 4;
const MIN_CONTEXT_WORDS: usize = 5;
const RESULT_CHARS: usize = 24_000;
const COUNTER_SPACE: usize =
    "\nOmitted: ; capped: ; shortened lines: ".len() + 3 * (usize::MAX.ilog10() as usize + 1);

#[derive(Clone, Copy)]
pub(crate) enum LineMode {
    Preview,
    Evidence,
}

impl LineMode {
    pub fn prefix(self, text: &str) -> &str {
        let limit = match self {
            Self::Preview => 300,
            Self::Evidence => 2_000,
        };
        match text.char_indices().nth(limit) {
            Some((at, _)) => &text[..at],
            None => text,
        }
    }
}

#[derive(Clone, Default)]
pub(crate) struct View {
    pub text: String,
    pub omitted: usize,
    pub shortened: usize,
    pub capped: usize,
    pub query: Option<String>,
    pub read_hints: String,
    pub repeated_match: Option<(String, usize)>,
    supplement_lines: usize,
    lines: BTreeMap<String, BTreeSet<usize>>,
}

impl View {
    fn grep(
        &mut self,
        files: &[SourceFile],
        key: &str,
        needle: &str,
    ) -> Result<usize, &'static str> {
        let prefix = format!("{key}/");
        let mut scope = files
            .iter()
            .filter(|f| key.is_empty() || f.path == key || f.path.starts_with(&prefix))
            .peekable();
        scope.peek().ok_or("path not in scanned workspace")?;
        let mut first = Vec::new();
        let mut matches = 0;
        let mut saturated = false;
        let mut alternative = None;
        let mut best = MIN_CONTEXT_WORDS - 1;
        for file in scope {
            let before = matches;
            for (i, line) in file.lines.iter().enumerate() {
                if !line.to_lowercase().contains(needle) {
                    continue;
                }
                matches += 1;
                if matches <= GREP_LIMIT {
                    first.push((file, i));
                } else if saturated && matches - before <= GREP_LIMIT {
                    let visible = LineMode::Preview.prefix(line).to_lowercase();
                    let words = visible
                        .split_whitespace()
                        .filter(|word| word.chars().all(char::is_alphabetic))
                        .collect::<BTreeSet<_>>();
                    if words.len() > best && visible.contains(needle) {
                        best = words.len();
                        alternative = Some((
                            file,
                            i.saturating_sub(GREP_CONTEXT_RADIUS)
                                ..(i + GREP_CONTEXT_RADIUS + 1).min(file.lines.len()),
                        ));
                    }
                }
            }
            if before == 0 && matches >= GREP_LIMIT {
                saturated = true;
            }
        }
        if let Some((_, range)) = &alternative {
            first.truncate(GREP_LIMIT - range.len());
        }
        self.omitted = matches - first.len();
        for (file, i) in first {
            self.line(file, i + 1, LineMode::Preview);
        }
        if let Some((file, range)) = alternative {
            for i in range {
                if file.lines[i].to_lowercase().contains(needle) {
                    self.omitted -= 1;
                }
                self.line(file, i + 1, LineMode::Preview);
            }
        }
        Ok(matches)
    }

    pub fn track_read(
        &mut self,
        reads: &mut BTreeMap<String, BTreeSet<usize>>,
        repeated_match: Option<(String, usize)>,
    ) {
        if self.omitted != 0 || self.shortened != 0 {
            return;
        }
        if let Some((path, lines)) = self.lines.first_key_value() {
            let previous = reads.entry(path.clone()).or_default();
            if let Some((file, line)) = repeated_match
                && file == *path
                && lines.contains(&line)
                && lines.is_subset(previous)
            {
                self.hint("\nRepeated read. All these lines are already in context. If the evidence is sufficient, answer now. Otherwise look for the missing fact in a different range or file.");
            } else {
                previous.extend(lines);
            }
        }
    }

    fn hint(&mut self, hint: &str) {
        if self.text.chars().count()
            + self.read_hints.chars().count()
            + hint.chars().count()
            + COUNTER_SPACE
            <= RESULT_CHARS
        {
            self.read_hints.push_str(hint);
        }
    }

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
                self.line(file, n, LineMode::Evidence)
            }
        }
    }
    pub fn display(&self) -> String {
        format!(
            "{}\nOmitted: {}; capped: {}; shortened lines: {}",
            self.text, self.omitted, self.capped, self.shortened
        )
    }

    fn line(&mut self, file: &SourceFile, n: usize, mode: LineMode) {
        let text = &file.lines[n - 1];
        let visible = mode.prefix(text);
        let short = visible.len() != text.len();
        let label = if short {
            match mode {
                LineMode::Preview => "… [truncated, use read to see up to 2000 characters]",
                LineMode::Evidence => "… [truncated, cannot cite]",
            }
        } else {
            ""
        };
        let row = format!("{}:{n}|{visible}{label}\n", file.path);
        if self.text.chars().count() + row.chars().count() + COUNTER_SPACE > RESULT_CHARS {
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
    pub fn run(
        self,
        files: &[SourceFile],
        limit: usize,
        greps: &mut BTreeMap<(String, String), View>,
    ) -> Result<View, &'static str> {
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
                let search = SearchQuery::new(&query).map_err(|_| "invalid keyword query")?;
                let mut hints: Vec<(String, std::ops::Range<usize>)> = Vec::new();
                let found = search
                    .page_with_capped(files, limit.min(32), None, |path, lines| {
                        if hints.len() < 2
                            && !hints.iter().any(|(prior, range)| {
                                prior == path && range.start < lines.end && lines.start < range.end
                            })
                        {
                            hints.push((path.to_owned(), lines));
                        }
                    })
                    .map_err(|_| "invalid keyword query")?;
                view.capped = found.capped;
                view.omitted = found.page.total - found.hits.len();
                for hit in with_definitions(files, found.hits) {
                    let file = get(&hit.path)?;
                    let mut lines: Vec<_> = (hit.start_line..=hit.end_line).collect();
                    lines.sort_by_cached_key(|n| {
                        std::cmp::Reverse(search.preview_matches(&file.lines[n - 1]))
                    });
                    view.omitted += lines.len().saturating_sub(5);
                    lines.truncate(5);
                    lines.sort_unstable();
                    for n in lines {
                        view.line(file, n, LineMode::Preview)
                    }
                }
                for (path, lines) in hints {
                    let Some(shown) = view.lines.get(&path) else {
                        continue;
                    };
                    if (lines.start + 1..=lines.end).all(|n| shown.contains(&n)) {
                        continue;
                    }
                    let hint = format!(
                        "\nMore matches (read before citing): {path}:{}-{}",
                        lines.start + 1,
                        lines.end
                    );
                    view.hint(&hint);
                }
                view.query = Some(query);
            }
            Self::Grep { text, path } => {
                if text.trim().is_empty() {
                    return Err("empty literal");
                }
                let key = path_key(&path)?.trim_end_matches('/');
                let query = (key.to_owned(), text.to_lowercase());
                if let Some(previous) = greps.get(&query) {
                    let mut repeated = previous.clone();
                    repeated.query = Some(text);
                    return Ok(repeated);
                }
                let matches = view.grep(files, key, &query.1)?;
                if view.text.is_empty() {
                    view.text = "no matches".into();
                }
                let mut cached = view.clone();
                if matches == 1
                    && view.shortened == 0
                    && view.omitted == 0
                    && let Some((path, lines)) = view.lines.first_key_value()
                    && let Some(&line) = lines.first()
                {
                    cached.repeated_match = Some((path.clone(), line));
                    cached.hint("\nRepeated grep. These results are already in context. Check a different file or search term, read around a relevant match, or answer if the evidence is sufficient.");
                }
                greps.insert(query, cached);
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
                        view.line(f, i + 1, LineMode::Preview)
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
                    view.line(f, n, LineMode::Evidence)
                }
            }
        }
        if view.text.is_empty() {
            view.text = "no matches".into()
        }
        Ok(view)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grep_lặp_dùng_lại_bản_xem_trước_theo_phạm_vi_và_chuỗi_đã_chuẩn_hóa() {
        let files = [SourceFile {
            path: "src/worker.rs".into(),
            lines: vec!["task".repeat(100)],
        }];
        let mut greps = BTreeMap::new();
        let grep = |path: &str, text: &str| Operation::Grep {
            path: path.into(),
            text: text.into(),
        };
        let first = grep("./src/", "Task").run(&files, 1, &mut greps).unwrap();
        let again = grep("src", "task").run(&[], 1, &mut greps).unwrap();
        assert_eq!(again.display(), first.display());
        assert_eq!(again.shortened, 1);
        assert!(again.lines.is_empty());
        assert!(again.read_hints.is_empty());
        assert_eq!(again.query.as_deref(), Some("task"));
        assert!(
            grep("src", "task")
                .run(&[], 1, &mut BTreeMap::new())
                .is_err()
        );
    }

    #[test]
    fn grep_lặp_không_nhắc_khi_nhiều_dòng_hoặc_vượt_ngân_sách_hiển_thị() {
        for (path, count) in [
            ("worker.rs".to_owned(), 2),
            ("x".repeat(RESULT_CHARS - COUNTER_SPACE - 12), 1),
        ] {
            let files = [SourceFile {
                path,
                lines: vec!["hit".into(); count],
            }];
            let mut greps = BTreeMap::new();
            let grep = || Operation::Grep {
                path: String::new(),
                text: "hit".into(),
            };
            let first = grep().run(&files, 1, &mut greps).unwrap();
            let again = grep().run(&files, 1, &mut greps).unwrap();
            assert_eq!(first.omitted, 0);
            assert_eq!(again.display(), first.display());
            assert!(again.read_hints.is_empty(), "{count}");
        }
    }

    fn preview(query: &str, body: &[&str]) -> View {
        let file = SourceFile {
            path: "worker.rs".into(),
            lines: body.iter().map(|line| (*line).to_owned()).collect(),
        };
        Operation::Search {
            query: query.into(),
        }
        .run(&[file], 1, &mut BTreeMap::new())
        .unwrap()
    }

    #[test]
    fn xem_trước_giữ_dòng_khớp_từ_mở_rộng_và_đếm_dòng_bị_bỏ() {
        let body = [
            "fn work() {",
            "    init();",
            "    check();",
            "    prepare();",
            "    load();",
            "    wait();",
            "    [redacted]",
            "    taskQueue.pop();",
            "}",
        ];
        for query in ["hàng đợi", "queue", "taskQueue"] {
            let view = preview(query, &body);
            assert!(
                view.text.contains("worker.rs:8|    taskQueue.pop();"),
                "{query}: {}",
                view.text
            );
            assert_eq!(view.omitted, 4);
            assert_eq!(view.text.lines().count(), 5);
            assert_eq!(view.lines["worker.rs"], BTreeSet::from([1, 2, 3, 4, 8]));
        }
    }

    #[test]
    fn xem_trước_ưu_tiên_từ_gốc_và_không_cho_dẫn_dòng_bị_cắt() {
        let long = format!("    queue.push(\"{}\");", "x".repeat(310));
        let view = preview(
            "hàng đợi",
            &[
                "fn work() {",
                &long,
                "    queue.pop();",
                "    queue.clear();",
                "    queue.len();",
                "    queue.wait();",
                "    log(\"hàng đợi\");",
                "}",
            ],
        );
        assert!(view.text.contains("worker.rs:7|"));
        assert_eq!(view.shortened, 1);
        assert_eq!(view.omitted, 3);
        assert_eq!(view.lines["worker.rs"], BTreeSet::from([3, 4, 5, 7]));
    }

    #[test]
    fn chỉ_gợi_ý_hai_khoảng_không_chồng_lấp_trước_khi_đủ_kết_quả() {
        let file = SourceFile {
            path: "events.rs".into(),
            lines: vec!["event".into(); 296],
        };
        for (limit, expected) in [(1, 0), (2, 0), (3, 2)] {
            let view = Operation::Search {
                query: "event".into(),
            }
            .run(std::slice::from_ref(&file), limit, &mut BTreeMap::new())
            .unwrap();
            assert_eq!(view.read_hints.matches("More matches").count(), expected);
            if limit == 3 {
                assert!(view.read_hints.contains("events.rs:129-168"));
                assert!(
                    view.read_hints.contains("events.rs:193-232"),
                    "{}",
                    view.read_hints
                );
                assert!(!view.lines["events.rs"].contains(&129));
            }
        }
    }

    #[test]
    fn không_gợi_ý_lại_hằng_đã_hiện_đủ_trong_phần_định_nghĩa() {
        let function = format!("fn run() {{\n{}}}\n", "    renew(PLAN_CODE);\n".repeat(19));
        let text = format!("{function}{function}const PLAN_CODE: &str = \"renew\";");
        let file = SourceFile {
            path: "worker.rs".into(),
            lines: text.lines().map(str::to_owned).collect(),
        };
        let view = Operation::Search {
            query: "renew".into(),
        }
        .run(&[file], 8, &mut BTreeMap::new())
        .unwrap();
        assert!(view.lines["worker.rs"].contains(&43));
        assert_eq!(view.capped, 1);
        assert!(view.read_hints.is_empty(), "{}", view.read_hints);
    }
}
