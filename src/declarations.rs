use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use crate::workspace::REDACTED;

type Pattern = LazyLock<Option<Regex>>;

static RUST: Pattern = LazyLock::new(|| {
    Regex::new(
        r#"^\s*(?:(?:pub(?:\([^)]*\))?|default|async|unsafe|const|extern(?:\s+"[^"]*")?)\s+)*(?:(?:(?:fn|struct|enum|union)\s+|macro_rules!\s*)(?<name>\w+)|impl\b(?<header>[^{]*)|(?:mod|trait)\s+(?<module_name>\w+)|(?:const|static|type)\s+(?:mut\s+)?(?<value_name>\w+))"#,
    )
    .ok()
});
static SCRIPT: Pattern = LazyLock::new(|| {
    Regex::new(
        r"^\s*(?:(?:export|default|declare|abstract|async)\s+)*(?:(?:function\b\s*\*?\s*|interface\s+|(?:const\s+)?enum\s+)(?<name>[\w$]*)|class\s+(?<header>[^{]*)|(?:namespace|module)\s+(?<module_name>[\w$.]+)|(?:const|let|var|type)\s+(?<value_name>[\w$]+))|^(?:[\w$]+\.)+(?<assigned_name>[\w$]+)\s*=[^=]",
    )
    .ok()
});
static SCRIPT_MEMBER: Pattern = LazyLock::new(|| {
    Regex::new(
        r"^\s+(?:(?:public|private|protected|static|async|override|readonly|abstract|declare|accessor|get|set)\s+)*\*?\s*#?(?:(?<name>[\w$]+)\s*(?:<.*>)?\(|(?<value_name>[\w$]+)\s*[?!]?\s*[:=;])",
    )
    .ok()
});
static PYTHON: Pattern = LazyLock::new(|| {
    Regex::new(
        r"^\s*(?:(?:async\s+)?def\s+(?<name>\w+)|class\s+(?<header>[^:]*)|(?<value_name>[A-Za-z_]\w*)\s*(?::[^=]+)?=(?:[^=]|$))",
    )
    .ok()
});
static GO: Pattern = LazyLock::new(|| {
    Regex::new(
        r"^(?:(?:func\s+(?:\([^)]*\)\s*)?|type\s+)(?<name>\w+)|(?:const|var)\s+(?<value_name>\w+)|(?:type|const|var)\s*\()",
    )
    .ok()
});

const NAME_GROUPS: &[&str] = &[
    "name",
    "header",
    "module_name",
    "value_name",
    "assigned_name",
];

#[derive(Clone, Copy, PartialEq)]
enum Language {
    Rust,
    Script,
    Python,
    Go,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Type,
    Module,
    Block,
    Value,
}

pub(crate) struct Region {
    pub lines: Range<usize>,
    pub names: Vec<String>,
    pub declaration_line: Option<usize>,
}

struct Declaration {
    kind: Kind,
    name: String,
}

struct Outline<'a> {
    language: Language,
    lines: &'a [String],
    longest: usize,
    regions: Vec<Region>,
    joins_values: bool,
}

pub(crate) fn regions(path: &str, lines: &[String], longest: usize) -> Vec<Region> {
    let whole = 0..lines.len();
    let Some(language) = Language::of(path) else {
        return vec![Region {
            lines: whole,
            names: Vec::new(),
            declaration_line: None,
        }];
    };
    let mut outline = Outline::new(language, lines, longest);
    outline.split(whole.clone(), 0, false);
    if lines.len() > longest {
        return outline.regions;
    }
    vec![Region {
        lines: whole,
        names: outline.names(),
        declaration_line: None,
    }]
}

impl Language {
    fn of(path: &str) -> Option<Self> {
        match path.rsplit_once('.')?.1 {
            "rs" => Some(Self::Rust),
            "ts" | "tsx" | "mts" | "cts" | "js" | "jsx" | "mjs" | "cjs" => Some(Self::Script),
            "py" | "pyi" => Some(Self::Python),
            "go" => Some(Self::Go),
            _ => None,
        }
    }

    fn declaration(self, line: &str, in_type: bool) -> Option<Declaration> {
        let pattern = match self {
            Self::Rust => &RUST,
            Self::Script if in_type => &SCRIPT_MEMBER,
            Self::Script => &SCRIPT,
            Self::Python => &PYTHON,
            Self::Go => &GO,
        };
        let found = pattern.as_ref()?.captures(line)?;
        let kind = if found.name("header").is_some() {
            Kind::Type
        } else if found.name("module_name").is_some() {
            Kind::Module
        } else if found.name("value_name").is_some() {
            Kind::Value
        } else {
            Kind::Block
        };
        let name = NAME_GROUPS
            .iter()
            .find_map(|group| found.name(group))
            .map_or_else(String::new, |name| name.as_str().trim().to_owned());
        Some(Declaration { kind, name })
    }

    fn introduces(self, line: &str) -> bool {
        let line = line.trim_start();
        let marks: &[&str] = match self {
            Self::Rust => &["//", "#["],
            Self::Script => &["//", "/*", "*", "@"],
            Self::Python => &["#", "@"],
            Self::Go => &["//"],
        };
        marks.iter().any(|mark| line.starts_with(mark))
    }
}

impl<'a> Outline<'a> {
    fn new(language: Language, lines: &'a [String], longest: usize) -> Self {
        Self {
            language,
            lines,
            longest,
            regions: Vec::new(),
            joins_values: false,
        }
    }

    fn names(self) -> Vec<String> {
        self.regions
            .into_iter()
            .flat_map(|region| region.names)
            .collect()
    }

    fn split(&mut self, range: Range<usize>, indent: usize, in_type: bool) {
        let mut loose = range.start;
        let mut at = range.start;
        while at < range.end {
            let line = &self.lines[at];
            let declaration = (indentation(line) == indent)
                .then(|| self.language.declaration(line, in_type))
                .flatten();
            let Some(declaration) = declaration else {
                at += 1;
                continue;
            };
            let mut start = at;
            while start > loose && self.language.introduces(&self.lines[start - 1]) {
                start -= 1;
            }
            let end = self.block_end(at, range.end);
            self.push_loose(loose..start);
            self.declare(start, at, end, declaration);
            loose = end;
            at = end;
        }
        self.push_loose(loose..range.end);
    }

    fn declare(&mut self, start: usize, at: usize, end: usize, found: Declaration) {
        let mut names = vec![found.name];
        if matches!(found.kind, Kind::Type | Kind::Module)
            && let Some(first) = self.first_member(at, end)
        {
            let indent = indentation(&self.lines[first]);
            let in_type = found.kind == Kind::Type;
            if end - start > self.longest {
                self.push(start..first, names, Some(at));
                self.split(first..end, indent, in_type);
                self.joins_values = false;
                return;
            }
            let mut members = Self::new(self.language, self.lines, self.longest);
            members.split(first..end, indent, in_type);
            names.extend(members.names());
        }
        let is_value = found.kind == Kind::Value && end - start < self.longest;
        if is_value
            && self.joins_values
            && let Some(last) = self.regions.last_mut()
            && end - last.lines.start <= self.longest
        {
            last.lines.end = end;
            last.names.extend(names);
        } else {
            self.push(start..end, names, Some(at));
        }
        self.joins_values = is_value;
    }

    fn push_loose(&mut self, range: Range<usize>) {
        let first = range
            .clone()
            .find(|at| self.lines[*at].contains(char::is_alphanumeric));
        if let Some(first) = first {
            self.push(first..range.end, Vec::new(), None);
        }
    }

    fn push(&mut self, lines: Range<usize>, names: Vec<String>, declaration_line: Option<usize>) {
        self.joins_values = false;
        self.regions.push(Region {
            lines,
            names,
            declaration_line,
        });
    }

    fn first_member(&self, at: usize, end: usize) -> Option<usize> {
        let indent = indentation(&self.lines[at]);
        (at + 1..end).find(|line| {
            let line = &self.lines[*line];
            !is_blank(line) && indentation(line) > indent
        })
    }

    fn block_end(&self, start: usize, limit: usize) -> usize {
        let indent = indentation(&self.lines[start]);
        let mut end = start + 1;
        for (offset, text) in self.lines[start + 1..limit].iter().enumerate() {
            let line = text.trim();
            if is_blank(line) {
                continue;
            }
            let after = start + offset + 2;
            if indentation(text) > indent {
                end = after;
                continue;
            }
            let closes = line.starts_with(['}', ')', ']', '>']);
            let continues = line.starts_with('{') || line == "where" || line.starts_with("where ");
            if !closes && !continues {
                return end;
            }
            end = after;
            if closes && !line.ends_with(['{', '(', '[', ':', '=', '>']) {
                return end;
            }
        }
        end
    }
}

fn is_blank(line: &str) -> bool {
    let line = line.trim();
    line.is_empty() || line == REDACTED
}

fn indentation(line: &str) -> usize {
    line.chars().take_while(|c| c.is_whitespace()).count()
}
