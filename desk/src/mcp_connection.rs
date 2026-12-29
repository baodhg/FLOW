use std::collections::BTreeSet;
use std::net::IpAddr;
use std::ops::Range;

use flow_local::workspace::redact;
use serde::{Deserialize, Serialize};
use tauri::Url;

use crate::command_words::readable;

const MASK: &str = "•••";
const MASK_SLOT: &str = "%%%";
const LONG_SEGMENT: usize = 24;
const SECRET_WORDS: [&str; 5] = ["token", "key", "secret", "password", "auth"];
const VALUE_FLAGS: [&str; 4] = ["-e", "--env", "-H", "--header"];

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Transport {
    #[default]
    Http,
    Sse,
}

#[derive(Clone, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum McpConnection {
    Command {
        program: String,
        #[serde(default)]
        arguments: Vec<String>,
    },
    Url {
        url: String,
        #[serde(default)]
        transport: Transport,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionKind {
    Command,
    Url,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Destination {
    Local,
    Outside { hosts: BTreeSet<String> },
    Unknown,
}

#[derive(Clone, Debug, Serialize)]
pub struct ShownConnection {
    pub kind: ConnectionKind,
    pub text: String,
    pub destination: Destination,
}

impl McpConnection {
    pub fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Url { url, .. }, Self::Url { url: theirs, .. }) => url == theirs,
            _ => self == other,
        }
    }

    pub fn shown(&self) -> ShownConnection {
        ShownConnection {
            kind: match self {
                Self::Command { .. } => ConnectionKind::Command,
                Self::Url { .. } => ConnectionKind::Url,
            },
            text: self.masked().text,
            destination: self.destination(),
        }
    }

    pub fn hidden_values(&self) -> Vec<String> {
        self.masked().hidden
    }

    pub fn destination(&self) -> Destination {
        let texts = match self {
            Self::Command { arguments, .. } => arguments.as_slice(),
            Self::Url { url, .. } => std::slice::from_ref(url),
        };
        let mut hosts: BTreeSet<String> = texts
            .iter()
            .flat_map(|text| addresses(text).into_iter().map(|at| &text[at]))
            .filter_map(|address| Some(Url::parse(address).ok()?.host_str()?.to_owned()))
            .filter(|host| !host.is_empty())
            .collect();
        let has_host = !hosts.is_empty();
        hosts.retain(|host| !is_loopback(host));
        if !hosts.is_empty() {
            return Destination::Outside { hosts };
        }
        match self {
            Self::Url { .. } if has_host => Destination::Local,
            _ => Destination::Unknown,
        }
    }

    fn masked(&self) -> Masked {
        let mut masked = Masked::default();
        match self {
            Self::Url { url, .. } => {
                masked.text = masked.address(url).replace(MASK_SLOT, MASK);
            }
            Self::Command { program, arguments } => {
                let mut words = vec![program.clone()];
                let mut previous = None;
                for word in arguments {
                    words.push(masked.word(previous, word));
                    previous = Some(word.as_str());
                }
                masked.text = readable(&words).replace(MASK_SLOT, MASK);
            }
        }
        masked
    }
}

#[derive(Default)]
struct Masked {
    text: String,
    hidden: Vec<String>,
}

impl Masked {
    fn hide(&mut self, value: &str) -> &'static str {
        if value.is_empty() {
            return "";
        }
        self.hidden.push(value.to_owned());
        MASK_SLOT
    }

    fn word(&mut self, previous: Option<&str>, word: &str) -> String {
        if previous.is_some_and(is_secret_flag) && !word.starts_with('-') {
            return self.hide(word).to_owned();
        }
        let holds_value = previous.is_some_and(|flag| VALUE_FLAGS.contains(&flag));
        if let Some(at) = word.find([':', '=']) {
            let (name, rest) = word.split_at(at);
            if !rest.starts_with("://") && (holds_value || is_secret_name(name)) {
                let value = rest[1..].trim_start();
                let kept = &word[..word.len() - value.len()];
                return format!("{kept}{}", self.hide(value));
            }
        }
        if redact(word, true).1 > 0 {
            return self.hide(word).to_owned();
        }
        let mut shown = String::new();
        let mut from = 0;
        for at in addresses(word) {
            shown.push_str(&word[from..at.start]);
            from = at.end;
            shown.push_str(&self.address(&word[at]));
        }
        shown + &word[from..]
    }

    fn address(&mut self, address: &str) -> String {
        let Some((scheme, rest)) = address.split_once("://") else {
            return address.to_owned();
        };
        let (rest, fragment) = split_before(rest, '#');
        let (rest, query) = split_before(rest, '?');
        let (authority, path) = split_before(rest, '/');
        let mut shown = format!("{scheme}://");
        match authority.rsplit_once('@') {
            Some((user, host)) => {
                shown.push_str(self.hide(user));
                shown.push('@');
                shown.push_str(host);
            }
            None => shown.push_str(authority),
        }
        for (index, segment) in path.split('/').enumerate() {
            if index > 0 {
                shown.push('/');
            }
            let is_long = segment.len() >= LONG_SEGMENT
                && segment
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || "-_".contains(character));
            shown.push_str(if is_long { self.hide(segment) } else { segment });
        }
        for (index, pair) in query.split(['?', '&']).enumerate() {
            if index == 0 {
                continue;
            }
            shown.push(if index == 1 { '?' } else { '&' });
            match pair.split_once('=') {
                Some((name, value)) => {
                    shown.push_str(name);
                    shown.push('=');
                    shown.push_str(self.hide(value));
                }
                None => shown.push_str(self.hide(pair)),
            }
        }
        if let Some(fragment) = fragment.strip_prefix('#') {
            shown.push('#');
            shown.push_str(self.hide(fragment));
        }
        shown
    }
}

fn split_before(text: &str, mark: char) -> (&str, &str) {
    text.split_at(text.find(mark).unwrap_or(text.len()))
}

fn is_secret_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower
        .chars()
        .all(|character| character.is_ascii_alphanumeric() || "-_.".contains(character))
        && SECRET_WORDS.iter().any(|word| lower.contains(word))
}

fn is_secret_flag(word: &str) -> bool {
    word.starts_with('-') && is_secret_name(word)
}

fn addresses(text: &str) -> Vec<Range<usize>> {
    let mut found: Vec<Range<usize>> = Vec::new();
    for (at, _) in text.match_indices("://") {
        if found.last().is_some_and(|last| at < last.end) {
            continue;
        }
        let scheme = text[..at]
            .rfind(|character: char| {
                !character.is_ascii_alphanumeric() && !"+.-".contains(character)
            })
            .map_or(&text[..at], |before| {
                text[before..at]
                    .trim_start_matches(|character: char| !character.is_ascii_alphanumeric())
            })
            .trim_start_matches(|character: char| !character.is_ascii_alphabetic());
        if scheme.is_empty() {
            continue;
        }
        let end = text[at..]
            .find(|character: char| character.is_whitespace() || "'\"".contains(character))
            .map_or(text.len(), |length| at + length);
        found.push(at - scheme.len()..end);
    }
    found
}

pub fn is_loopback(host: &str) -> bool {
    host == "localhost"
        || host
            .trim_matches(['[', ']'])
            .parse::<IpAddr>()
            .is_ok_and(|address| address.is_loopback())
}

pub fn web_address(text: &str) -> Option<Url> {
    if !text.chars().all(|character| character.is_ascii_graphic()) {
        return None;
    }
    Url::parse(text)
        .ok()
        .filter(|url| ["http", "https"].contains(&url.scheme()) && url.host_str().is_some())
}
