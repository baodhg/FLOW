use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::error::Result;
use crate::git::{common_commit, read};

const RECEIVED_LIMIT: usize = 200;
const BRANCH_LIMIT: usize = 50;
const CHECKOUT_LIMIT: usize = 500;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LandedFile {
    pub added: BTreeSet<usize>,
    pub removed: BTreeSet<String>,
}

struct Commit {
    id: String,
    parents: Vec<String>,
    committed: i64,
    written: String,
    email: String,
    name: String,
    paths: BTreeSet<String>,
}

impl Commit {
    fn copied_from(&self, source: &Commit) -> bool {
        source.parents.len() == 1
            && self.written == source.written
            && self.email == source.email
            && self.name == source.name
            && self.paths == source.paths
    }

    fn can_hold(&self, last: &Commit, earlier: &[Commit]) -> bool {
        self.committed >= last.committed
            && earlier
                .iter()
                .any(|commit| commit.email == self.email || commit.name == self.name)
            && self
                .paths
                .iter()
                .all(|path| earlier.iter().any(|commit| commit.paths.contains(path)))
    }
}

fn commits(root: &Path, from: &str, to: &str, limit: usize) -> Result<Vec<Commit>> {
    let limit = format!("--max-count={limit}");
    let range = format!("{from}..{to}");
    let text = read(
        root,
        &[
            "-c",
            "core.quotePath=false",
            "log",
            "--no-show-signature",
            "--no-relative",
            "--topo-order",
            &limit,
            "--no-renames",
            "--name-only",
            "--format=%x01%H%x00%P%x00%ct%x00%at%x00%ae%x00%an",
            &range,
            "--",
        ],
    )?;
    Ok(text
        .split('\u{1}')
        .filter_map(|record| {
            let mut lines = record.lines();
            let mut fields = lines.next()?.split('\0').map(str::to_owned);
            let mut next = || fields.next();
            Some(Commit {
                id: next()?,
                parents: next()?.split_whitespace().map(str::to_owned).collect(),
                committed: next()?.parse().ok()?,
                written: next()?,
                email: next()?,
                name: next()?,
                paths: lines
                    .filter(|line| !line.is_empty())
                    .map(str::to_owned)
                    .collect(),
            })
        })
        .collect())
}

fn patch(root: &Path, from: &str, to: &str) -> Option<String> {
    let args = [
        "diff",
        "--no-ext-diff",
        "--no-textconv",
        "--no-color",
        "--no-renames",
        "--no-relative",
        "--full-index",
        "--unified=3",
        "--inter-hunk-context=0",
        "--src-prefix=a/",
        "--dst-prefix=b/",
        from,
        to,
        "--",
    ];
    read(root, &args).ok().filter(|text| !text.is_empty())
}

fn same_change(text: &str) -> String {
    let sections = text.split("\ndiff --git ").map(|section| {
        let binary = section.contains("\nBinary files ");
        let lines = section.split('\n');
        let lines = lines.filter(|line| binary || !line.starts_with("index "));
        let lines = lines.map(|line| if line.starts_with("@@ ") { "@@" } else { line });
        lines.collect::<Vec<_>>().join("\n")
    });
    sections.collect::<Vec<_>>().join("\ndiff --git ")
}

fn first_row(range: &str) -> Option<usize> {
    let number = range.trim_start_matches('+').split(',').next()?;
    number.parse().ok()
}

fn landed_files(patch: &str, prefix: &str) -> BTreeMap<String, LandedFile> {
    let mut files = BTreeMap::new();
    let mut path = None;
    let mut row = None;
    for line in patch.lines() {
        if line.starts_with("diff --git ") {
            (path, row) = (None, None);
        } else if let Some(header) = line.strip_prefix("@@ ") {
            row = header.split(' ').nth(1).and_then(first_row);
        } else if let Some(next) = &mut row {
            let Some(file) = path.as_ref().and_then(|path| files.get_mut(path)) else {
                continue;
            };
            let file: &mut LandedFile = file;
            if let Some(text) = line.strip_prefix('-') {
                file.removed.insert(text.to_owned());
            } else if line.starts_with('+') {
                file.added.insert(*next);
                *next += 1;
            } else if !line.starts_with('\\') {
                *next += 1;
            }
        } else if let Some(name) = line
            .strip_prefix("--- a/")
            .or_else(|| line.strip_prefix("+++ b/"))
            && let Some(name) = name.trim_end_matches('\t').strip_prefix(prefix)
        {
            files.entry(name.to_owned()).or_default();
            path = Some(name.to_owned());
        }
    }
    files
}

pub fn landed_commits(
    root: &Path,
    tip: &str,
    head: &str,
) -> Result<BTreeMap<String, BTreeMap<String, LandedFile>>> {
    let mut found = BTreeMap::new();
    let Some(fork) = common_commit(root, tip, head) else {
        return Ok(found);
    };
    if fork == tip || fork == head {
        return Ok(found);
    }
    let branch = commits(root, &fork, tip, BRANCH_LIMIT)?;
    let received = commits(root, &fork, head, RECEIVED_LIMIT)?;
    let prefix = read(root, &["rev-parse", "--show-prefix"])?;
    let straight = branch.iter().all(|commit| commit.parents.len() == 1);
    let mut changes = BTreeMap::new();
    let mut change = |from: &str, to: &str| -> Option<String> {
        let key = (from.to_owned(), to.to_owned());
        let read = || patch(root, from, to).map(|text| same_change(&text));
        changes.entry(key).or_insert_with(read).clone()
    };
    for commit in received {
        let [parent] = commit.parents.as_slice() else {
            continue;
        };
        let copied = branch.iter().filter(|source| commit.copied_from(source));
        let copied = copied.map(|source| (source.parents[0].clone(), &source.id));
        let squashed = branch
            .iter()
            .enumerate()
            .filter(|(index, last)| commit.can_hold(last, &branch[*index..]))
            .filter_map(|(_, last)| {
                let base = if straight {
                    Some(fork.clone())
                } else {
                    common_commit(root, parent, &last.id)
                };
                Some((base?, &last.id))
            });
        let mut sources = copied.chain(squashed).peekable();
        if sources.peek().is_none() {
            continue;
        }
        let Some(text) = patch(root, parent, &commit.id) else {
            continue;
        };
        let wanted = same_change(&text);
        if sources.any(|(from, to)| change(&from, to).as_ref() == Some(&wanted)) {
            found.insert(commit.id, landed_files(&text, prefix.trim_end()));
        }
    }
    Ok(found)
}

pub fn last_checkout(root: &Path, branch: &str) -> Option<String> {
    let limit = format!("--max-count={CHECKOUT_LIMIT}");
    let args = ["log", "-g", &limit, "--format=%H %gs", "HEAD", "--"];
    let text = read(root, &args).ok()?;
    let left = format!("checkout: moving from {branch} to ");
    let mut entries = text.lines().filter_map(|line| line.split_once(' '));
    entries.find(|(_, action)| action.starts_with(&left))?;
    entries.next().map(|(commit, _)| commit.to_owned())
}
