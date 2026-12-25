use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::{Map, Value};

use crate::mcp_connection::{McpConnection, ShownConnection, Transport, is_loopback, web_address};

const KNOWN_FIELDS: [&str; 8] = [
    "type",
    "transport",
    "command",
    "args",
    "env",
    "url",
    "headers",
    "http_headers",
];
const RUNNERS: [&str; 13] = [
    "npx", "bunx", "uvx", "pnpx", "pipx", "npm", "pnpm", "yarn", "node", "python", "python3", "uv",
    "docker",
];
const RUNNER_WORDS: [&str; 4] = ["exec", "dlx", "run", "x"];
const COMMON_LABELS: [&str; 3] = ["www", "mcp", "api"];
const FALLBACK_NAME: &str = "server";

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryProblem {
    NotJson,
    NotABlock,
    EmptyBlock,
    NotAnObject,
    NeedsConnection,
    InvalidUrl,
    ArgumentsNotText,
    EnvironmentNotText,
    HeadersNotText,
    InvalidVariableName,
    InvalidHeaderName,
    ControlCharacter,
    UnknownTransport,
    UnclosedQuote,
    TrailingBackslash,
    CurlyQuote,
    LongDash,
    MissingCommand,
    AgentCommand,
    Unreadable,
}

#[derive(Clone, Eq, PartialEq)]
pub struct ServerDraft {
    pub name: String,
    pub connection: McpConnection,
    pub environment: BTreeMap<String, String>,
    pub headers: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct McpPaste {
    pub found: Vec<FoundServer>,
    pub unread: Vec<UnreadServer>,
    pub problem: Option<EntryProblem>,
}

#[derive(Clone, Debug, Serialize)]
pub struct FoundServer {
    pub name: String,
    pub connection: ShownConnection,
    pub environment: Vec<String>,
    pub headers: Vec<String>,
    pub ignored: Vec<String>,
    pub is_added: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct UnreadServer {
    pub name: Option<String>,
    pub line: Option<usize>,
    pub problem: EntryProblem,
}

#[derive(Default)]
pub struct Reading {
    pub found: Vec<Found>,
    pub unread: Vec<UnreadServer>,
    pub problem: Option<EntryProblem>,
}

pub struct Found {
    pub draft: ServerDraft,
    pub ignored: Vec<String>,
    pub is_added: bool,
}

#[derive(Eq, PartialEq)]
pub struct Entry {
    pub connection: McpConnection,
    pub environment: BTreeMap<String, String>,
    pub headers: BTreeMap<String, String>,
    pub ignored: Vec<String>,
}

impl Reading {
    fn refused(problem: EntryProblem) -> Self {
        Self {
            problem: Some(problem),
            ..Self::default()
        }
    }

    pub fn shown(&self) -> McpPaste {
        let found = self.found.iter().map(|found| FoundServer {
            name: found.draft.name.clone(),
            connection: found.draft.connection.shown(),
            environment: found.draft.environment.keys().cloned().collect(),
            headers: found.draft.headers.keys().cloned().collect(),
            ignored: found.ignored.clone(),
            is_added: found.is_added,
        });
        McpPaste {
            found: found.collect(),
            unread: self.unread.clone(),
            problem: self.problem,
        }
    }
}

pub fn read_paste<'a>(
    source: &str,
    existing: impl IntoIterator<Item = (&'a str, &'a McpConnection)>,
) -> Reading {
    let text = source.trim();
    if text.is_empty() {
        return Reading::default();
    }
    let mut unread = Vec::new();
    let mut entries = Vec::new();
    if text.starts_with(['{', '[', '"']) {
        let block = match read_block(text) {
            Ok(block) => block,
            Err(problem) => return Reading::refused(problem),
        };
        for (name, value) in block {
            match read_entry(&value) {
                Ok(entry) => entries.push((Some(name), entry)),
                Err(problem) => unread.push(UnreadServer {
                    name: Some(name),
                    line: None,
                    problem,
                }),
            }
        }
    } else {
        let joined = text.replace("\\\r\n", " ").replace("\\\n", " ");
        let lines: Vec<&str> = joined
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect();
        for (index, line) in lines.iter().enumerate() {
            match read_line(line) {
                Ok(entry) => entries.push((None, entry)),
                Err(problem) if lines.len() == 1 => return Reading::refused(problem),
                Err(problem) => unread.push(UnreadServer {
                    name: None,
                    line: Some(index + 1),
                    problem,
                }),
            }
        }
    }
    Reading {
        found: named(entries, existing.into_iter().collect()),
        unread,
        problem: None,
    }
}

fn named(
    entries: Vec<(Option<String>, Entry)>,
    existing: Vec<(&str, &McpConnection)>,
) -> Vec<Found> {
    let mut found: Vec<Found> = Vec::new();
    let mut taken: BTreeSet<String> = existing
        .iter()
        .map(|(name, _)| (*name).to_owned())
        .collect();
    for (given, entry) in entries {
        let same = existing
            .iter()
            .map(|(name, connection)| (*name, *connection))
            .chain(
                found
                    .iter()
                    .map(|found| (found.draft.name.as_str(), &found.draft.connection)),
            )
            .find(|(_, connection)| connection.is_same(&entry.connection))
            .map(|(name, _)| name.to_owned());
        let given = given.map(|name| slug(&name));
        let holder = given
            .clone()
            .filter(|name| existing.iter().any(|(taken, _)| taken == name));
        let is_added = same.is_some() || holder.is_some();
        let name = same.or(holder).unwrap_or_else(|| {
            free_name(
                &given.unwrap_or_else(|| name_of(&entry.connection)),
                |name| taken.contains(name),
            )
        });
        taken.insert(name.clone());
        found.push(Found {
            draft: ServerDraft {
                name,
                connection: entry.connection,
                environment: entry.environment,
                headers: entry.headers,
            },
            ignored: entry.ignored,
            is_added,
        });
    }
    found
}

fn read_block(text: &str) -> Result<Map<String, Value>, EntryProblem> {
    let is_open = text.starts_with('"');
    let wrapped = is_open.then(|| format!("{{{}}}", text.trim_end().trim_end_matches(',')));
    let root: Value = serde_json::from_str(wrapped.as_deref().unwrap_or(text)).map_err(|_| {
        if text.starts_with('[') {
            EntryProblem::NotABlock
        } else {
            EntryProblem::NotJson
        }
    })?;
    let Value::Object(mut root) = root else {
        return Err(EntryProblem::NotABlock);
    };
    let block = match root.remove("mcpServers") {
        Some(Value::Object(block)) => block,
        Some(_) => return Err(EntryProblem::NotABlock),
        None => root,
    };
    if block.is_empty() {
        return Err(EntryProblem::EmptyBlock);
    }
    Ok(block)
}

pub fn read_entry(value: &Value) -> Result<Entry, EntryProblem> {
    let Value::Object(fields) = value else {
        return Err(EntryProblem::NotAnObject);
    };
    let environment = texts(fields.get("env"), EntryProblem::EnvironmentNotText)?;
    let mut headers = texts(fields.get("headers"), EntryProblem::HeadersNotText)?;
    headers.extend(texts(
        fields.get("http_headers"),
        EntryProblem::HeadersNotText,
    )?);
    let arguments = match fields.get("args") {
        None => Vec::new(),
        Some(Value::Array(words)) => words
            .iter()
            .map(|word| word.as_str().map(str::to_owned))
            .collect::<Option<_>>()
            .ok_or(EntryProblem::ArgumentsNotText)?,
        Some(_) => return Err(EntryProblem::ArgumentsNotText),
    };
    let connection = match (fields.get("command"), fields.get("url")) {
        (Some(Value::String(program)), None) if !program.is_empty() => McpConnection::Command {
            program: program.clone(),
            arguments,
        },
        (None, Some(Value::String(url))) => McpConnection::Url {
            url: checked_url(url)?,
            transport: transport_of(fields, url)?,
        },
        _ => return Err(EntryProblem::NeedsConnection),
    };
    let entry = Entry {
        connection,
        environment,
        headers,
        ignored: fields
            .keys()
            .filter(|field| !KNOWN_FIELDS.contains(&field.as_str()))
            .cloned()
            .collect(),
    };
    entry.checked()
}

impl Entry {
    fn checked(self) -> Result<Self, EntryProblem> {
        if !self.environment.keys().all(|name| is_variable_name(name)) {
            return Err(EntryProblem::InvalidVariableName);
        }
        if !self.headers.keys().all(|name| is_header_name(name)) {
            return Err(EntryProblem::InvalidHeaderName);
        }
        let words = match &self.connection {
            McpConnection::Command { program, arguments } => std::iter::once(program)
                .chain(arguments)
                .any(|word| word.contains('\0')),
            McpConnection::Url { .. } => false,
        };
        if words
            || self.environment.values().any(|value| value.contains('\0'))
            || self
                .headers
                .values()
                .any(|value| value.contains(char::is_control))
        {
            return Err(EntryProblem::ControlCharacter);
        }
        Ok(self)
    }
}

fn checked_url(url: &str) -> Result<String, EntryProblem> {
    web_address(url)
        .map(|_| url.to_owned())
        .ok_or(EntryProblem::InvalidUrl)
}

fn transport_of(fields: &Map<String, Value>, url: &str) -> Result<Transport, EntryProblem> {
    match fields.get("type").or_else(|| fields.get("transport")) {
        None => Ok(guessed_transport(url)),
        Some(Value::String(name)) => match name.as_str() {
            "http" | "streamable-http" | "streamable_http" | "streamableHttp" => {
                Ok(Transport::Http)
            }
            "sse" => Ok(Transport::Sse),
            _ => Err(EntryProblem::UnknownTransport),
        },
        Some(_) => Err(EntryProblem::UnknownTransport),
    }
}

fn guessed_transport(url: &str) -> Transport {
    match web_address(url) {
        Some(url) if url.path().trim_end_matches('/').ends_with("/sse") => Transport::Sse,
        _ => Transport::Http,
    }
}

fn texts(
    value: Option<&Value>,
    problem: EntryProblem,
) -> Result<BTreeMap<String, String>, EntryProblem> {
    match value {
        None => Ok(BTreeMap::new()),
        Some(Value::Object(pairs)) => pairs
            .iter()
            .map(|(name, value)| Some((name.clone(), value.as_str()?.to_owned())))
            .collect::<Option<_>>()
            .ok_or(problem),
        Some(_) => Err(problem),
    }
}

fn read_line(line: &str) -> Result<Entry, EntryProblem> {
    let is_address = line.split_once("://").is_some_and(|(scheme, _)| {
        scheme.starts_with(|first: char| first.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || "+.-".contains(character))
    });
    if is_address {
        return Ok(Entry {
            connection: McpConnection::Url {
                url: checked_url(line)?,
                transport: guessed_transport(line),
            },
            environment: BTreeMap::new(),
            headers: BTreeMap::new(),
            ignored: Vec::new(),
        });
    }
    let mut words = split_words(line)?.into_iter().peekable();
    let mut environment = BTreeMap::new();
    while let Some((name, value)) = words
        .peek()
        .and_then(|word| word.split_once('='))
        .filter(|(name, _)| is_variable_name(name))
    {
        environment.insert(name.to_owned(), value.to_owned());
        words.next();
    }
    let program = words
        .next()
        .filter(|program| !program.is_empty())
        .ok_or(EntryProblem::MissingCommand)?;
    let arguments: Vec<String> = words.collect();
    if ["claude", "codex"].contains(&program.as_str())
        && arguments.first().is_some_and(|word| word == "mcp")
    {
        return Err(EntryProblem::AgentCommand);
    }
    Entry {
        connection: McpConnection::Command { program, arguments },
        environment,
        headers: BTreeMap::new(),
        ignored: Vec::new(),
    }
    .checked()
}

fn split_words(line: &str) -> Result<Vec<String>, EntryProblem> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut quote = None;
    let mut rest = line.chars().peekable();
    while let Some(character) = rest.next() {
        match (quote, character) {
            (Some(open), close) if open == close => quote = None,
            (Some('"'), '\\') if rest.peek().is_some_and(|next| "\"\\$`".contains(*next)) => {
                word.get_or_insert_default().extend(rest.next());
            }
            (Some(_), character) => word.get_or_insert_default().push(character),
            (None, '"' | '\'') => {
                quote = Some(character);
                word.get_or_insert_default();
            }
            (None, '\\') => {
                let next = rest.next().ok_or(EntryProblem::TrailingBackslash)?;
                word.get_or_insert_default().push(next);
            }
            (None, space) if space.is_whitespace() => words.extend(word.take()),
            (None, '“' | '”' | '‘' | '’' | '„' | '«' | '»') => {
                return Err(EntryProblem::CurlyQuote);
            }
            (None, '–' | '—') if word.is_none() => return Err(EntryProblem::LongDash),
            (None, character) => word.get_or_insert_default().push(character),
        }
    }
    if quote.is_some() {
        return Err(EntryProblem::UnclosedQuote);
    }
    words.extend(word);
    Ok(words)
}

fn is_variable_name(name: &str) -> bool {
    name.starts_with(|first: char| first.is_ascii_alphabetic() || first == '_')
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_')
}

fn is_header_name(name: &str) -> bool {
    !name.is_empty()
        && name.chars().all(|character| {
            character.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~".contains(character)
        })
}

pub fn slug(text: &str) -> String {
    let parts: Vec<&str> = text
        .split(|character: char| !character.is_ascii_alphanumeric() && !"-_".contains(character))
        .filter(|part| !part.is_empty())
        .collect();
    let name = parts.join("-");
    match name.trim_matches('-') {
        "" => FALLBACK_NAME.to_owned(),
        name => name.to_owned(),
    }
}

pub fn free_name(name: &str, is_taken: impl Fn(&str) -> bool) -> String {
    if !is_taken(name) {
        return name.to_owned();
    }
    let mut number = 2_usize;
    loop {
        let free = format!("{name}-{number}");
        if !is_taken(&free) {
            return free;
        }
        number += 1;
    }
}

fn name_of(connection: &McpConnection) -> String {
    let (program, arguments) = match connection {
        McpConnection::Command { program, arguments } => (program, arguments),
        McpConnection::Url { url, .. } => {
            let host = web_address(url)
                .and_then(|url| url.host_str().map(str::to_owned))
                .unwrap_or_default();
            if is_loopback(&host) {
                return slug(&host);
            }
            let labels: Vec<&str> = host
                .split('.')
                .filter(|label| !COMMON_LABELS.contains(label))
                .collect();
            let label = labels.iter().rev().nth(1).or(labels.first());
            return slug(label.copied().unwrap_or(&host));
        }
    };
    let program = program.rsplit('/').next().unwrap_or(program);
    let target = arguments
        .iter()
        .find(|word| !word.starts_with('-') && !RUNNER_WORDS.contains(&word.as_str()))
        .filter(|_| RUNNERS.contains(&program));
    let Some(target) = target else {
        return slug(program);
    };
    let (scope, base) = match target.strip_prefix('@') {
        Some(scoped) => match scoped.split_once('/') {
            Some((scope, base)) => (Some(scope), base),
            None => (Some(scoped), ""),
        },
        None => (None, target.rsplit('/').next().unwrap_or(target)),
    };
    let base = base.split('@').next().unwrap_or(base);
    let base = ["mcp-server-", "server-", "mcp-"]
        .iter()
        .find_map(|prefix| base.strip_prefix(prefix))
        .unwrap_or(base);
    let base = ["-mcp-server", "-mcp", "-server"]
        .iter()
        .find_map(|suffix| base.strip_suffix(suffix))
        .unwrap_or(base);
    match scope {
        Some(scope) if base == "mcp" => slug(scope),
        _ => slug(base),
    }
}
