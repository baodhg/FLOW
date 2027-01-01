use crate::context::assemble;
use crate::context_source::ContextSource;
use crate::error::{Error, ErrorCode, Result, require};
use crate::harness::{Harness, has_project_profile};
use crate::output::{
    Failure, Request, Success, Warning, WarningCode, WorkspaceSummary, no_search_terms,
};
use crate::search::{context_hits, search_page};
use crate::workspace::{SkipReason, Workspace, safe_source_label};
use schemars::{JsonSchema, schema_for};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::mcp_access::{Grant, Level, Repository};

pub struct Tools {
    repo: std::result::Result<Repository, &'static str>,
    initial: Option<Grant>,
}

#[derive(Serialize)]
struct Reply {
    #[serde(flatten)]
    success: Success<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<ContextSource>,
}

struct Tool {
    name: &'static str,
    description: &'static str,
    schema: fn() -> Value,
    run: fn(&Grant, &Request, Value) -> Result<Reply>,
}

fn schema<T: JsonSchema>() -> Value {
    json!(schema_for!(T))
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Status {}

const TOOLS: &[Tool] = &[
    Tool {
        name: "flow_context",
        description: "Assemble approved project rules and source excerpts for a short task.",
        schema: schema::<Context>,
        run: context,
    },
    Tool {
        name: "flow_search",
        description: "Search approved source files by keyword, not by meaning. Query with a few English terms likely to appear in the code, such as function, type or field names, rather than a full sentence. If no result answers the question, search again with names seen in the results. Pass next_cursor as cursor to continue.",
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

fn status(grant: &Grant, request: &Request, args: Value) -> Result<Reply> {
    let _: Status = arguments(args)?;
    let mut data = json!({});
    for tool in TOOLS {
        data[tool.name] = json!({"ready":true});
    }
    if let Err(error) = scoped_harness(grant, "check project rules", &mut Workspace::default()) {
        data["flow_context"] = json!({"ready":false,"reason":error.to_string()});
    }
    Ok(Reply {
        success: Success {
            data,
            meta: request.meta(None, None),
            warnings: vec![],
        },
        source: None,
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

fn search(grant: &Grant, request: &Request, args: Value) -> Result<Reply> {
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
    let warnings = search_warnings(&workspace, found.capped, found.hits.is_empty());
    let source = ContextSource::of_hits(&grant.root, &found.hits);
    Ok(Reply {
        success: Success {
            data: json!(found.hits),
            meta: request.meta(Some(WorkspaceSummary::from(&workspace)), Some(found.page)),
            warnings,
        },
        source: Some(source),
    })
}

fn search_warnings(workspace: &Workspace, capped: usize, empty: bool) -> Vec<Warning> {
    let mut warnings = Warning::from_scan(workspace);
    if capped > 0 {
        warnings.push(Warning::results_capped(capped));
    }
    if empty {
        warnings.push(Warning::new(
            WarningCode::NoCodeFound,
            "no matching excerpts",
        ));
    }
    warnings
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Context {
    task: String,
    #[schemars(range(min = 1, max = 20))]
    limit: Option<usize>,
    #[schemars(range(min = 1, max = 32000))]
    budget: Option<usize>,
}

fn scoped_harness(
    grant: &Grant,
    task: &str,
    workspace: &mut Workspace,
) -> Result<(Harness, usize)> {
    let required = has_project_profile(&grant.root).map_err(|_| {
        Error::new(
            ErrorCode::WorkspaceUnreadable,
            "cannot validate the project rules source",
        )
    })?;
    if !required {
        return Ok((Harness::Missing, 0));
    }
    let Some(program) = grant.harness.as_ref() else {
        return Err(Error::new(
            ErrorCode::WorkspaceUnreadable,
            "missing trusted Harness executable",
        ));
    };
    let mut source = Harness::read(program, &grant.root, task, &[]);
    let Harness::Ready { brief, .. } = &mut source else {
        return Err(Error::new(
            ErrorCode::WorkspaceUnreadable,
            "cannot obtain required project rules from Harness",
        ));
    };
    let mut restricted = 0;
    if grant.level == Level::Standard {
        restricted = brief.plans.len() + brief.memory.len();
        brief.plans.clear();
        brief.memory.clear();
    }
    workspace.redacted_lines += source.redact();
    Ok((source, restricted))
}

fn context(grant: &Grant, request: &Request, args: Value) -> Result<Reply> {
    let input: Context = arguments(args)?;
    let limit = limit(input.limit)?;
    let budget = input.budget.unwrap_or(8000);
    let task = input.task.trim();
    require(
        !task.is_empty() && task.len() <= 4096 && !task.starts_with('-') && safe_source_label(task),
        ErrorCode::InvalidArgument,
        || "expected a single safe task up to 4096 bytes without leading options".to_owned(),
    )?;
    require(
        (1..=32000).contains(&budget),
        ErrorCode::InvalidArgument,
        || "budget must be between 1 and 32000".to_owned(),
    )?;
    let mut workspace = scan(grant)?;
    let (source, restricted) = scoped_harness(grant, task, &mut workspace)?;
    let found = context_hits(&workspace.files, task, &[], limit);
    let pack = assemble(task, &source, &found.hits, budget).map_err(|error| {
        Error::new(
            error.code,
            "the task or required rules exceed the context budget",
        )
    })?;
    let mut warnings = search_warnings(
        &workspace,
        found.capped,
        found.has_terms && found.hits.is_empty(),
    );
    if !found.has_terms {
        warnings.push(no_search_terms());
    }
    warnings.extend(Warning::context_limit(found.ranked_over_limit));
    if restricted > 0 {
        warnings.push(Warning::new(
            WarningCode::ContextOmitted,
            format!("{restricted} restricted entries omitted"),
        ));
    }
    if !pack.omitted.is_empty() {
        warnings.push(Warning::new(
            WarningCode::ContextOmitted,
            format!("{} sections omitted due to budget", pack.omitted.len()),
        ));
    }
    let source = ContextSource::of(&grant.root, &pack.included, &found.hits);
    Ok(Reply {
        success: Success {
            data: json!(pack),
            meta: request.meta(Some(WorkspaceSummary::from(&workspace)), None),
            warnings,
        },
        source: Some(source),
    })
}

impl Tools {
    pub fn new(repo: Repository) -> Self {
        let initial = repo.authorized().ok();
        Self {
            repo: Ok(repo),
            initial,
        }
    }

    pub fn denied(reason: &'static str) -> Self {
        Self {
            repo: Err(reason),
            initial: None,
        }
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

    fn current(&self) -> Result<Grant> {
        let repo = self
            .repo
            .as_ref()
            .map_err(|reason| Error::new(ErrorCode::WorkspaceUnreadable, *reason))?;
        let denied = || {
            Error::new(
                ErrorCode::WorkspaceUnreadable,
                if repo.is_desk() {
                    "Desk worktree or access changed. Check both Git links and confirm standard or extended access with --desk-worktrees."
                } else {
                    "MCP access missing, invalid or changed. Check mcp-access and restart the client."
                },
            )
        };
        let initial = self.initial.as_ref().ok_or_else(denied)?;
        let mut grant = repo.authorized().map_err(|_| denied())?;
        if repo.is_desk() && initial.root == grant.root && initial.harness == grant.harness {
            if initial.level == Level::Standard {
                grant.level = Level::Standard;
            }
        } else if &grant != initial {
            return Err(denied());
        }
        Ok(grant)
    }

    pub fn call(&self, name: &str, args: Value) -> Option<Value> {
        let tool = TOOLS.iter().find(|tool| tool.name == name)?;
        let request = Request::start(name);
        let grant = match self.current() {
            Ok(grant) => grant,
            Err(error) => return Some(render(&request, Err(error))),
        };
        let reply = render(&request, (tool.run)(&grant, &request, args));
        Some(match self.current() {
            Ok(active) if active == grant => reply,
            Ok(_) => render(
                &request,
                Err(Error::new(
                    ErrorCode::WorkspaceUnreadable,
                    "MCP access changed during the request. Retry the tool.",
                )),
            ),
            Err(error) => render(&request, Err(error)),
        })
    }
}

fn render(request: &Request, outcome: Result<Reply>) -> Value {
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
