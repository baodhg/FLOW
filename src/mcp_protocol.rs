use std::io::{self, BufRead, Read, Write};

use serde_json::{Value, json};

use super::mcp_access::Repository;
use super::mcp_tools::Tools;

const MAX_FRAME: u64 = 65536;
const VERSION: &str = "2025-11-25";

#[derive(PartialEq)]
enum Phase {
    New,
    Negotiated,
    Ready,
}

pub fn serve_desk(root: &std::path::Path, session: &std::path::Path) -> anyhow::Result<()> {
    let home = std::env::var_os("HOME").ok_or_else(|| anyhow::anyhow!("missing HOME"))?;
    let Ok(repo) = Repository::desk(root, session, std::path::Path::new(&home)) else {
        return Ok(serve_denied(
            "FLOW MCP unavailable. Cannot verify the repository and Git worktree links.",
        )?);
    };
    Ok(serve(repo, io::stdin().lock(), io::stdout().lock())?)
}

pub fn serve_denied(reason: &'static str) -> io::Result<()> {
    run(
        Tools::denied(reason),
        io::stdin().lock(),
        io::stdout().lock(),
    )
}

pub fn serve(repo: Repository, input: impl BufRead, output: impl Write) -> io::Result<()> {
    run(Tools::new(repo), input, output)
}

fn run(tools: Tools, mut input: impl BufRead, mut output: impl Write) -> io::Result<()> {
    let mut phase = Phase::New;
    let mut frame = Vec::new();
    loop {
        frame.clear();
        if input
            .by_ref()
            .take(MAX_FRAME + 1)
            .read_until(b'\n', &mut frame)?
            == 0
        {
            return Ok(());
        }
        let response = if frame.len() as u64 > MAX_FRAME {
            if !frame.ends_with(b"\n") {
                input.skip_until(b'\n')?;
            }
            error(Value::Null, -32600, "Request exceeds 64 KiB")
        } else {
            match serde_json::from_slice(&frame) {
                Ok(message) => match dispatch(&mut phase, &tools, message) {
                    Some(reply) => reply,
                    None => continue,
                },
                Err(_) => error(Value::Null, -32700, "Parse error"),
            }
        };
        serde_json::to_writer(&mut output, &response)?;
        output.write_all(b"\n")?;
        output.flush()?;
    }
}

fn error(id: Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}

fn dispatch(phase: &mut Phase, tools: &Tools, request: Value) -> Option<Value> {
    let invalid = || Some(error(Value::Null, -32600, "Invalid request"));
    if request["jsonrpc"] != "2.0" {
        return invalid();
    }
    let Some(method) = request["method"].as_str() else {
        return invalid();
    };
    let Some(id) = request.get("id") else {
        if method == "notifications/initialized" && *phase == Phase::Negotiated {
            *phase = Phase::Ready;
        }
        return None;
    };
    if !(id.is_string() || id.is_i64() || id.is_u64()) {
        return invalid();
    }
    let params = &request["params"];
    let bad_params = || Some(error(id.clone(), -32602, "Invalid parameters"));
    if request
        .get("params")
        .is_some_and(|value| !value.is_object())
    {
        return bad_params();
    }
    let result = match method {
        "initialize" if *phase == Phase::New => {
            if !params["protocolVersion"].is_string()
                || !params["capabilities"].is_object()
                || !params["clientInfo"]["name"].is_string()
                || !params["clientInfo"]["version"].is_string()
            {
                return bad_params();
            }
            *phase = Phase::Negotiated;
            json!({"protocolVersion":VERSION,"capabilities":{"tools":{}},"serverInfo":{"name":"flow-local","version":env!("CARGO_PKG_VERSION")}})
        }
        "ping" => json!({}),
        _ if *phase != Phase::Ready => {
            return Some(error(id.clone(), -32600, "Initialization required"));
        }
        "tools/list" => {
            if params.get("cursor").is_some() {
                return bad_params();
            }
            tools.list()
        }
        "tools/call" => {
            let Some(name) = params["name"].as_str() else {
                return bad_params();
            };
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            let Some(reply) = tools.call(name, args) else {
                return bad_params();
            };
            reply
        }
        _ => return Some(error(id.clone(), -32601, "Method not found")),
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}
