use flow_local::error::{Error, ErrorCode, Result};
use flow_local::output::{Failure, Request, Success};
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

const TOOLS: &[Tool] = &[Tool {
    name: "flow_status",
    description: "Check read-only tool availability for the selected repository.",
    schema: schema::<Status>,
    run: status,
}];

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

impl Tools {
    pub fn new(repo: Repository) -> Self {
        let initial = repo.grant().ok();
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
            && self.repo.grant().is_ok_and(|active| active == *grant)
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
        let result=outcome.and_then(|success|{
            let filtered=json!(success);
            let text=filtered.to_string();
            self.current()?;
            Ok(json!({"content":[{"type":"text","text":text}],"structuredContent":filtered,"isError":false}))
        });
        Some(result.unwrap_or_else(|e|{
            let filtered=json!(Failure{error:(&e).into(),meta:request.meta(None,None)});
            json!({"content":[{"type":"text","text":filtered.to_string()}],"structuredContent":filtered,"isError":true})
        }))
    }
}
