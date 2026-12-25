use std::collections::HashSet;

use crate::search::Hit;
use crate::workspace::SourceFile;

const MAX_DEFINITION_LINES: usize = 8;
const KEYWORDS: &[&str] = &["const", "static", "final", "let", "var", "#define"];

pub fn with_definitions(files: &[SourceFile], hits: Vec<Hit>) -> Vec<Hit> {
    let mut seen = HashSet::new();
    let mut out: Vec<Hit> = Vec::new();
    for hit in hits {
        let names: Vec<String> = constant_names(&hit.text)
            .filter(|name| seen.insert(((*name).to_owned(), hit.path.clone())))
            .map(str::to_owned)
            .collect();
        let path = hit.path.clone();
        out.push(hit);
        let mut found: Vec<Hit> = names
            .iter()
            .filter_map(|name| define(files, &path, name))
            .filter(|found| !out.iter().any(|shown| covers(shown, found)))
            .collect();
        found.sort_by(|a, b| (&a.path, a.start_line).cmp(&(&b.path, b.start_line)));
        out.extend(join_neighbours(found));
    }
    out
}

fn join_neighbours(sorted: Vec<Hit>) -> Vec<Hit> {
    let mut joined: Vec<Hit> = Vec::new();
    for next in sorted {
        match joined.last_mut() {
            Some(last) if last.path == next.path && last.end_line + 1 == next.start_line => {
                last.end_line = next.end_line;
                last.text = format!("{}\n{}", last.text, next.text);
            }
            Some(last) if covers(last, &next) => {}
            _ => joined.push(next),
        }
    }
    joined
}

fn covers(shown: &Hit, found: &Hit) -> bool {
    shown.path == found.path
        && shown.start_line <= found.start_line
        && found.end_line <= shown.end_line
}

fn define(files: &[SourceFile], path: &str, name: &str) -> Option<Hit> {
    let own = files.iter().filter(|file| file.path == path);
    if let Some(found) = own.flat_map(|file| places(file, name)).next() {
        return Some(found);
    }
    let mut elsewhere = files.iter().flat_map(|file| places(file, name));
    let found = elsewhere.next()?;
    elsewhere.next().is_none().then_some(found)
}

fn places<'a>(file: &'a SourceFile, name: &'a str) -> impl Iterator<Item = Hit> + 'a {
    file.lines
        .iter()
        .enumerate()
        .filter(move |(_, line)| defines(line, name))
        .map(move |(at, _)| {
            let end = last_line(&file.lines, at);
            Hit {
                path: file.path.clone(),
                start_line: at + 1,
                end_line: end + 1,
                score: 0.0,
                text: file.lines[at..=end].join("\n"),
            }
        })
}

fn last_line(lines: &[String], start: usize) -> usize {
    if !lines[start].trim_end().ends_with(['=', '[', '(', '{']) {
        return start;
    }
    let limit = (start + MAX_DEFINITION_LINES).min(lines.len());
    (start..limit)
        .find(|at| lines[*at].trim_end().ends_with(';'))
        .unwrap_or(limit - 1)
}

fn defines(line: &str, name: &str) -> bool {
    let Some((before, after)) = line.split_once(name) else {
        return false;
    };
    if !before.is_empty() && !before.ends_with(char::is_whitespace) {
        return false;
    }
    let mut before = before.split_whitespace();
    let is_macro = line.trim_start().starts_with("#define");
    let declared = before.clone().next().is_none() || before.any(|word| KEYWORDS.contains(&word));
    let after = after.trim_start();
    let assigned = (after.starts_with(':') && !after.starts_with("::") && after.contains('='))
        || (after.starts_with('=') && !after.starts_with("=="));
    declared && (assigned || is_macro)
}

fn constant_names(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|word| {
            word.contains('_')
                && word.starts_with(|c: char| c.is_ascii_uppercase())
                && word
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        })
}
