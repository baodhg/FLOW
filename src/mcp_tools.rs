use flow_local::error::{Error, ErrorCode, Result, require};
use flow_local::output::{Failure, Request, Success, Warning, WarningCode, WorkspaceSummary};
use flow_local::search::search_page;
use flow_local::workspace::{SkipReason, Workspace, safe_source_label};
use schemars::{JsonSchema, schema_for};
use serde::Deserialize;
use serde_json::{Value, json};

use super::mcp_access::{Grant, Repository};

pub struct Tools {
    repo: Repository,
    initial: Option<Grant>,
}

struct Tool {
    name: &'static str,
    description: &'static str,
    schema: fn() -> Value,
    run: fn(&Grant, &Request, Value) -> Result<Success<Value>>,
}

fn schema<T: JsonSchema>() -> Value {
    json!(schema_for!(T))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Status {}

const TOOLS: &[Tool] = &[
    Tool {
        name: "flow_search",
        description: "Search approved source files. Pass next_cursor as cursor to continue.",
        schema: schema::<Search>,
        run: search,
    },
    Tool {
        name: "flow_status",
        description: "Check read-only tool availability for the selected repository.",
        schema: schema::<Status>,
        run: status,
    },
];

fn arguments<T: serde::de::DeserializeOwned>(args: Value) -> Result<T> {
    if args.is_object()
        && let Ok(input) = serde_json::from_value(args)
    {
        return Ok(input);
    }
    Err(Error::new(
        ErrorCode::InvalidArgument,
        "invalid tool arguments",
    ))
}

fn status(_grant: &Grant, request: &Request, args: Value) -> Result<Success<Value>> {
    let _: Status = arguments(args)?;
    let mut data = json!({});
    for tool in TOOLS {
        data[tool.name] = json!({"ready":true});
    }
    Ok(Success {
        data,
        meta: request.meta(None, None),
        warnings: vec![],
    })
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Search {
    query: String,
    #[schemars(range(min = 1, max = 20))]
    limit: Option<usize>,
    cursor: Option<String>,
}

fn scan(grant: &Grant) -> Result<Workspace> {
    let mut workspace = Workspace::scan_repository(&grant.root).map_err(|_| {
        Error::new(
            ErrorCode::WorkspaceUnreadable,
            "cannot scan the approved repository",
        )
    })?;
    let before = workspace.files.len();
    workspace.files.retain(|file| safe_source_label(&file.path));
    let omitted = before - workspace.files.len();
    if omitted > 0 {
        *workspace.skipped.entry(SkipReason::SecretPath).or_default() += omitted;
    }
    Ok(workspace)
}

fn limit(value: Option<usize>) -> Result<usize> {
    let limit = value.unwrap_or(8);
    require(
        (1..=20).contains(&limit),
        ErrorCode::InvalidArgument,
        || "limit must be between 1 and 20".to_owned(),
    )?;
    Ok(limit)
}

fn search(grant: &Grant, request: &Request, args: Value) -> Result<Success<Value>> {
    let input: Search = arguments(args)?;
    let limit = limit(input.limit)?;
    require(
        input.query.len() <= 4096 && !input.query.trim().is_empty(),
        ErrorCode::InvalidArgument,
        || "expected a nonempty query up to 4096 bytes".to_owned(),
    )?;
    let workspace = scan(grant)?;
    let found = search_page(
        &workspace.files,
        &input.query,
        limit,
        input.cursor.as_deref(),
    )?;
    let mut warnings = Warning::from_scan(&workspace);
    if found.capped > 0 {
        warnings.push(Warning::results_capped(found.capped));
    }
    if found.hits.is_empty() {
        warnings.push(Warning::new(
            WarningCode::NoCodeFound,
            "no matching excerpts",
        ));
    }
    Ok(Success {
        data: json!(found.hits),
        meta: request.meta(Some(WorkspaceSummary::from(&workspace)), Some(found.page)),
        warnings,
    })
}

impl Tools {
    pub fn new(repo: Repository) -> Self {
        let initial = repo.authorized().ok();
        Self { repo, initial }
    }

    pub fn list(&self) -> Value {
        let tools: Vec<_> = TOOLS
            .iter()
            .map(|tool| {
                json!({
                    "name":tool.name,"description":tool.description,"inputSchema":(tool.schema)(),
                    "annotations":{"readOnlyHint":true,"openWorldHint":false}
                })
            })
            .collect();
        json!({"tools":tools})
    }

    fn current(&self) -> Result<&Grant> {
        if let Some(grant) = &self.initial
            && self.repo.authorized().is_ok_and(|active| active == *grant)
        {
            return Ok(grant);
        }
        Err(Error::new(
            ErrorCode::WorkspaceUnreadable,
            "MCP access missing, invalid or changed. Check mcp-access and restart the client.",
        ))
    }

    pub fn call(&self, name: &str, args: Value) -> Option<Value> {
        let tool = TOOLS.iter().find(|tool| tool.name == name)?;
        let request = Request::start(name);
        let outcome = self
            .current()
            .and_then(|grant| (tool.run)(grant, &request, args));
        let reply = render(&request, outcome);
        Some(match self.current() {
            Ok(_) => reply,
            Err(error) => render(&request, Err(error)),
        })
    }
}

fn render(request: &Request, outcome: Result<Success<Value>>) -> Value {
    let is_error = outcome.is_err();
    let filtered = match outcome {
        Ok(success) => json!(success),
        Err(error) => json!(Failure {
            error: (&error).into(),
            meta: request.meta(None, None)
        }),
    };
    json!({
        "content":[{"type":"text","text":filtered.to_string()}],
        "structuredContent":filtered,
        "isError":is_error
    })
}
