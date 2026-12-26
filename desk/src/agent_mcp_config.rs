use std::fs;
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use flow_local::error::{Error, ErrorCode, Result, require};
use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::value::RawValue;
use serde_json::{Map, Value};
use toml_edit::{Document, Item, Table, TableLike};

use crate::agent_launch::{Family, McpConfig};
use crate::mcp_paste::{Entry, EntryProblem, read_entry};
use crate::private_file::write_private;

const JSON_BLOCK: &str = "mcpServers";
const TOML_BLOCK: &str = "mcp_servers";

pub struct OwnServer {
    pub name: String,
    pub family: Family,
    pub entry: Entry,
}

pub struct UnreadOwnServer {
    pub family: Family,
    pub name: Option<String>,
    pub problem: EntryProblem,
    pub detail: Option<String>,
}

#[derive(Default)]
pub struct OwnServers {
    pub servers: Vec<OwnServer>,
    pub unread: Vec<UnreadOwnServer>,
    pub in_projects: usize,
}

pub fn shown_path(family: Family) -> &'static str {
    family
        .adapter()
        .config
        .map_or("No MCP configuration file", McpConfig::path)
}

fn file_of(home: &Path, config: McpConfig) -> PathBuf {
    home.join(config.path().trim_start_matches("~/"))
}

pub fn read_own_servers(home: &Path) -> OwnServers {
    let mut own = OwnServers::default();
    for &family in Family::ALL {
        read_family(home, family, &mut own);
    }
    own
}

pub fn read_family(home: &Path, family: Family, own: &mut OwnServers) {
    let Some(config) = family.adapter().config else {
        return;
    };
    let mut refuse = |problem, detail: Option<String>| {
        own.unread.push(UnreadOwnServer {
            family,
            name: None,
            problem,
            detail,
        });
    };
    let text = match fs::read_to_string(file_of(home, config)) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return,
        Err(error) => return refuse(EntryProblem::Unreadable, Some(error.to_string())),
    };
    let block = match config {
        McpConfig::Json(_) => match serde_json::from_str::<Value>(&text) {
            Ok(mut root) => {
                own.in_projects += servers_in_projects(&root);
                root.get_mut(JSON_BLOCK).map(Value::take)
            }
            Err(error) => {
                let place = format!("line {}, column {}", error.line(), error.column());
                return refuse(EntryProblem::Unreadable, Some(place));
            }
        },
        McpConfig::Toml(_) => match Document::parse(text.as_str()) {
            Ok(document) => document.get(TOML_BLOCK).map(plain),
            Err(error) => {
                let line = error
                    .span()
                    .map(|span| text[..span.start].matches('\n').count() + 1);
                let place = line.map(|line| format!("line {line}"));
                return refuse(EntryProblem::Unreadable, place);
            }
        },
    };
    let block = match block {
        None | Some(Value::Null) => return,
        Some(Value::Object(block)) => block,
        Some(_) => return refuse(EntryProblem::NotABlock, None),
    };
    for (name, value) in block {
        match read_entry(&value) {
            Ok(mut entry) => {
                if value.get("enabled") == Some(&Value::Bool(true)) {
                    entry.ignored.retain(|field| field != "enabled");
                }
                own.servers.push(OwnServer {
                    name,
                    family,
                    entry,
                });
            }
            Err(problem) => own.unread.push(UnreadOwnServer {
                family,
                name: Some(name),
                problem,
                detail: None,
            }),
        }
    }
}

fn servers_in_projects(root: &Value) -> usize {
    root.get("projects")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|projects| projects.values())
        .filter_map(|project| project.get(JSON_BLOCK)?.as_object())
        .map(Map::len)
        .sum()
}

fn plain(item: &Item) -> Value {
    if let Some(table) = item.as_table_like() {
        return plain_table(table);
    }
    if let Some(tables) = item.as_array_of_tables() {
        return tables.iter().map(|table| plain_table(table)).collect();
    }
    match item.as_value() {
        Some(toml_edit::Value::String(text)) => text.value().as_str().into(),
        Some(toml_edit::Value::Integer(number)) => (*number.value()).into(),
        Some(toml_edit::Value::Float(number)) => (*number.value()).into(),
        Some(toml_edit::Value::Boolean(value)) => (*value.value()).into(),
        Some(toml_edit::Value::Datetime(time)) => {
            serde_json::json!({ "datetime": time.value().to_string() })
        }
        Some(toml_edit::Value::Array(values)) => values
            .iter()
            .map(|value| plain(&Item::Value(value.clone())))
            .collect(),
        _ => Value::Null,
    }
}

fn plain_table(table: &dyn TableLike) -> Value {
    Value::Object(
        table
            .iter()
            .map(|(name, item)| (name.to_owned(), plain(item)))
            .collect(),
    )
}

pub struct Removal {
    file: PathBuf,
    shown: &'static str,
    before: String,
    after: String,
}

pub fn plan_removal(home: &Path, family: Family, name: &str) -> Result<Removal> {
    let config = family.adapter().config.ok_or_else(|| {
        Error::new(
            ErrorCode::InvalidArgument,
            "the agent has no supported MCP configuration file",
        )
    })?;
    let shown = config.path();
    let unreadable = |error: io::Error| {
        Error::new(
            ErrorCode::WorkspaceUnreadable,
            format!("cannot read {shown}"),
        )
        .caused_by(error)
    };
    let file = file_of(home, config).canonicalize().map_err(unreadable)?;
    let before = fs::read_to_string(&file).map_err(unreadable)?;
    let after = match config {
        McpConfig::Json(_) => without_json_server(&before, name),
        McpConfig::Toml(_) => without_toml_server(&before, name),
    }
    .ok_or_else(|| {
        Error::new(
            ErrorCode::InvalidArgument,
            format!(
                "{shown} holds {name} in a form FLOW cannot remove safely; it was left unchanged"
            ),
        )
    })?;
    Ok(Removal {
        file,
        shown,
        before,
        after,
    })
}

impl Removal {
    pub fn apply(&self) -> Result<PathBuf> {
        replace(&self.file, self.shown, &self.before, &self.after)
    }
}

fn replace(file: &Path, shown: &str, before: &str, after: &str) -> Result<PathBuf> {
    let failed = |what: &str, error: io::Error| {
        Error::new(ErrorCode::Internal, format!("cannot {what} {shown}")).caused_by(error)
    };
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_millis());
    let beside = |ending: &str| {
        let mut name = file.file_name().unwrap_or_default().to_owned();
        name.push(format!(".flow-{stamp}.{ending}"));
        file.with_file_name(name)
    };
    let backup = beside("bak");
    write_private(&backup, before.as_bytes()).map_err(|error| failed("back up", error))?;
    let temporary = beside("tmp");
    let written = fs::metadata(file)
        .and_then(|metadata| {
            write_private(&temporary, after.as_bytes())?;
            fs::set_permissions(&temporary, metadata.permissions())?;
            fs::read_to_string(file)
        })
        .map_err(|error| failed("write", error))
        .and_then(|current| {
            require(current == before, ErrorCode::InvalidArgument, || {
                format!("{shown} changed while FLOW was editing it; it was left unchanged")
            })?;
            fs::rename(&temporary, file).map_err(|error| failed("replace", error))
        });
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
        let _ = fs::remove_file(&backup);
    }
    written.map(|()| backup)
}

struct Members<'a>(Vec<(String, &'a RawValue)>);

impl<'de> Deserialize<'de> for Members<'de> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        struct MemberVisitor;
        impl<'de> Visitor<'de> for MemberVisitor {
            type Value = Members<'de>;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("an object")
            }

            fn visit_map<A: MapAccess<'de>>(
                self,
                mut map: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                let mut members = Vec::new();
                while let Some(member) = map.next_entry()? {
                    members.push(member);
                }
                Ok(Members(members))
            }
        }
        deserializer.deserialize_map(MemberVisitor)
    }
}

fn members(text: &str) -> Option<Vec<(String, Range<usize>)>> {
    let Members(members) = serde_json::from_str(text).ok()?;
    let spans = members.into_iter().map(|(name, value)| {
        let start = value.get().as_ptr() as usize - text.as_ptr() as usize;
        (name, start..start + value.get().len())
    });
    Some(spans.collect())
}

fn without_json_server(text: &str, name: &str) -> Option<String> {
    let mut expected: Value = serde_json::from_str(text).ok()?;
    expected
        .get_mut(JSON_BLOCK)?
        .as_object_mut()?
        .remove(name)?;
    let (_, block) = members(text)?
        .into_iter()
        .rfind(|(member, _)| member == JSON_BLOCK)?;
    let servers = members(&text[block.clone()])?;
    let index = servers.iter().position(|(server, _)| server == name)?;
    let end = block.start + servers[index].1.end;
    let cut = if index > 0 {
        block.start + servers[index - 1].1.end..end
    } else if servers.len() > 1 {
        block.start + 1..end + text[end..].find(',')? + 1
    } else {
        block.start + 1..end
    };
    let after = format!("{}{}", &text[..cut.start], &text[cut.end..]);
    (serde_json::from_str::<Value>(&after).ok()? == expected).then_some(after)
}

fn without_toml_server(text: &str, name: &str) -> Option<String> {
    let document = Document::parse(text).ok()?;
    let mut expected = plain_table(document.as_table());
    let servers = document.get(TOML_BLOCK)?.as_table()?;
    let mut cuts = Vec::new();
    lines_of(text, servers, name, &mut cuts)?;
    cuts.sort_by_key(|cut| cut.start);
    let mut after = String::new();
    let mut from = 0;
    for cut in cuts {
        if cut.start >= from {
            after.push_str(&text[from..cut.start]);
        }
        from = from.max(cut.end);
    }
    after.push_str(&text[from..]);

    let kept = expected.get_mut(TOML_BLOCK)?.as_object_mut()?;
    kept.remove(name)?;
    let is_empty = kept.is_empty();
    let actual = plain_table(Document::parse(after.as_str()).ok()?.as_table());
    if is_empty && actual.get(TOML_BLOCK).is_none() {
        expected.as_object_mut()?.remove(TOML_BLOCK);
    }
    (actual == expected).then_some(after)
}

fn lines_of(text: &str, table: &Table, name: &str, cuts: &mut Vec<Range<usize>>) -> Option<()> {
    let (key, item) = table.get_key_value(name)?;
    match item {
        Item::Table(inner) => table_lines(text, inner, cuts)?,
        Item::ArrayOfTables(tables) => {
            for inner in tables {
                table_lines(text, inner, cuts)?;
            }
        }
        _ => cuts.push(whole_lines(text, key.span()?.start..item.span()?.end)),
    }
    Some(())
}

fn table_lines(text: &str, table: &Table, cuts: &mut Vec<Range<usize>>) -> Option<()> {
    if !table.is_dotted() && !table.is_implicit() {
        cuts.push(whole_lines(text, table.span()?));
    }
    for (name, _) in table {
        lines_of(text, table, name, cuts)?;
    }
    Some(())
}

fn whole_lines(text: &str, span: Range<usize>) -> Range<usize> {
    let start = text[..span.start].rfind('\n').map_or(0, |end| end + 1);
    let end = text[span.end..]
        .find('\n')
        .map_or(text.len(), |length| span.end + length + 1);
    start..end
}
