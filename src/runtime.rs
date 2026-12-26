use std::fmt;
use std::net::SocketAddr;
use std::str::FromStr;
use std::time::Duration;

use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::json;
use ureq::http::Response;
use ureq::{Agent, Body};

use crate::error::{Error, ErrorCode, Result, require};
use crate::workspace::redact;

const REASONING_LIMIT: usize = 256;
const HEALTH_LIMIT: Duration = Duration::from_secs(2);
const MAX_ERROR_BYTES: u64 = 64 * 1024;
const MAX_REASON_CHARS: usize = 200;
const EMBEDDINGS: &str = "v1/embeddings";
const GENERATION_LIMIT: Duration = Duration::from_secs(600);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopbackEndpoint(SocketAddr);

impl FromStr for LoopbackEndpoint {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self> {
        let address: SocketAddr = value.parse().map_err(|error| {
            let message = format!("{value} is not an ip:port address");
            Error::new(ErrorCode::InvalidArgument, message).caused_by(error)
        })?;
        require(
            address.ip().is_loopback(),
            ErrorCode::InvalidArgument,
            || format!("{address} is not a loopback address; models only run on this machine"),
        )?;
        Ok(Self(address))
    }
}

impl fmt::Display for LoopbackEndpoint {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize, JsonSchema)]
pub struct Timings {
    pub cache_n: usize,
    pub prompt_n: usize,
    pub prompt_ms: f64,
    pub prompt_per_second: f64,
    pub predicted_n: usize,
    pub predicted_ms: f64,
    pub predicted_per_second: f64,
}

#[derive(Debug, Deserialize)]
pub struct Completion {
    pub content: String,
    #[serde(default)]
    pub tokens: Vec<u32>,
    #[serde(default)]
    pub truncated: bool,
    pub timings: Timings,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum ServerState {
    Ready,
    Loading,
    Unreachable { reason: String },
    Failed { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Model {
    pub name: String,
    pub runtime: String,
}

#[derive(Debug)]
pub struct Reply {
    pub missing_reasoning: bool,
    pub calls: Vec<serde_json::Value>,
    pub content: String,
    pub timings: Timings,
}

pub struct LlamaServer {
    endpoint: LoopbackEndpoint,
    agent: Agent,
}

#[derive(Clone)]
pub struct StopHandle(Agent);

impl StopHandle {
    pub fn stop(&self) {
        self.0.clone().shutdown();
    }
}

impl LlamaServer {
    pub fn new(endpoint: LoopbackEndpoint) -> Self {
        Self {
            endpoint,
            agent: agent(),
        }
    }

    pub fn stop_handle(&self) -> StopHandle {
        StopHandle(self.agent.clone())
    }

    fn get(&self, path: &str) -> std::result::Result<Response<Body>, ureq::Error> {
        self.agent
            .get(self.url(path))
            .config()
            .timeout_global(Some(HEALTH_LIMIT))
            .build()
            .call()
    }

    pub fn state(&self) -> ServerState {
        let failure = match self.get("health") {
            Ok(response) if response.status() == 200 => return ServerState::Ready,
            Ok(response) => failure("health", response),
            Err(error) => self.unreachable(error),
        };
        match failure.code {
            ErrorCode::ModelLoading => ServerState::Loading,
            ErrorCode::ModelUnreachable => ServerState::Unreachable {
                reason: failure.causes().join(": "),
            },
            _ => ServerState::Failed {
                reason: failure.to_string(),
            },
        }
    }

    pub fn model(&self) -> Result<Model> {
        self.properties().map(|(model, _)| model)
    }

    pub fn models(&self) -> Result<Vec<String>> {
        #[derive(Deserialize)]
        struct Listing {
            data: Vec<Entry>,
        }
        #[derive(Deserialize)]
        struct Entry {
            id: String,
        }
        let reply = self
            .get("v1/models")
            .map_err(|error| self.unreachable(error))?;
        let listing: Listing = decode("v1/models", reply)?;
        require(!listing.data.is_empty(), ErrorCode::ModelFailed, || {
            "the model server lists no models".to_owned()
        })?;
        Ok(listing.data.into_iter().map(|entry| entry.id).collect())
    }

    pub fn properties(&self) -> Result<(Model, usize)> {
        #[derive(Deserialize)]
        struct Props {
            #[serde(default)]
            default_generation_settings: serde_json::Value,
            model_path: String,
            build_info: String,
        }
        let reply = self.get("props").map_err(|error| self.unreachable(error))?;
        let props: Props = decode("props", reply)?;
        let name = props
            .model_path
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or_default();
        Ok((
            Model {
                name: name.to_owned(),
                runtime: props.build_info,
            },
            props.default_generation_settings["n_ctx"]
                .as_u64()
                .unwrap_or(0) as usize,
        ))
    }

    pub fn tokenize(&self, content: &str) -> Result<Vec<u32>> {
        self.token_ids(&json!({ "content": content }))
    }

    fn token_ids(&self, request: &serde_json::Value) -> Result<Vec<u32>> {
        #[derive(Deserialize)]
        struct Tokens {
            tokens: Vec<u32>,
        }
        let reply: Tokens = self.post("tokenize", request)?;
        Ok(reply.tokens)
    }

    pub(crate) fn embedding_model(&self) -> Result<String> {
        #[derive(Deserialize)]
        struct Models {
            data: Vec<Listed>,
        }
        #[derive(Deserialize)]
        struct Listed {
            meta: Option<Weights>,
        }
        #[derive(Deserialize)]
        struct Weights {
            size: u64,
            n_params: u64,
        }
        let (model, _) = self.properties()?;
        let path = "v1/models";
        let reply = self.get(path).map_err(|error| self.unreachable(error))?;
        let models: Models = decode(path, reply)?;
        let weights = models
            .data
            .into_iter()
            .next()
            .and_then(|listed| listed.meta)
            .ok_or_else(|| {
                Error::new(
                    ErrorCode::ModelFailed,
                    "the embedding server did not describe its model",
                )
            })?;
        Ok(format!(
            "{}:{}:{}",
            model.name, weights.size, weights.n_params
        ))
    }

    pub(crate) fn embed(&self, inputs: &[String]) -> Result<Vec<Vec<f32>>> {
        #[derive(Deserialize)]
        struct Reply {
            data: Vec<Item>,
        }
        #[derive(Deserialize)]
        struct Item {
            index: usize,
            embedding: Vec<f32>,
        }
        let request = json!({"input": inputs, "encoding_format": "float"});
        let mut reply: Reply = self.post(EMBEDDINGS, &request)?;
        reply.data.sort_by_key(|item| item.index);
        let indexes = reply.data.iter().map(|item| item.index);
        require(indexes.eq(0..inputs.len()), ErrorCode::ModelFailed, || {
            format!(
                "expected {} embedding vectors, one for each input",
                inputs.len()
            )
        })?;
        Ok(reply.data.into_iter().map(|item| item.embedding).collect())
    }

    pub fn complete(
        &self,
        prompt: &[u32],
        output_tokens: usize,
        reuse_cache: bool,
    ) -> Result<Completion> {
        self.post(
            "completion",
            &json!({
                "prompt": prompt,
                "n_predict": output_tokens,
                "temperature": 0,
                "ignore_eos": true,
                "cache_prompt": reuse_cache,
                "return_tokens": true,
            }),
        )
    }

    pub fn generate(
        &self,
        mut request: serde_json::Value,
        budget: usize,
        thinking: bool,
    ) -> Result<Option<Reply>> {
        #[derive(Deserialize)]
        struct Template {
            prompt: String,
        }
        let limit = 1536 + if thinking { REASONING_LIMIT } else { 0 };
        request["temperature"] = json!(0);
        request["max_tokens"] = json!(limit);
        request["chat_template_kwargs"] = json!({"enable_thinking":thinking});
        if thinking {
            request["reasoning_budget_tokens"] = json!(REASONING_LIMIT);
        }
        let template:Template=self.post("apply-template",&json!({"messages":request["messages"],"tools":request.get("tools").cloned().unwrap_or(json!([])),"chat_template_kwargs":request["chat_template_kwargs"]}))?;
        let count = self
            .token_ids(&json!({"content":template.prompt,"add_special":true,"parse_special":true}))?
            .len();
        if count + limit + 64 > budget {
            return Ok(None);
        }
        #[derive(Deserialize)]
        struct Chat {
            choices: Vec<Choice>,
            timings: Timings,
        }
        #[derive(Deserialize)]
        struct Choice {
            finish_reason: String,
            message: Message,
        }
        #[derive(Deserialize)]
        struct Message {
            content: Option<String>,
            #[serde(default)]
            tool_calls: Vec<serde_json::Value>,
            reasoning_content: Option<String>,
        }
        let chat: Chat = self.post("v1/chat/completions", &request)?;
        let choice =
            chat.choices.into_iter().next().ok_or_else(|| {
                Error::new(ErrorCode::ModelFailed, "the model returned no answer")
            })?;
        require(
            choice.finish_reason != "length" && chat.timings.predicted_n <= limit,
            ErrorCode::ModelFailed,
            || format!("the answer exceeded the {limit} token limit"),
        )?;
        let content = choice.message.content.unwrap_or_default();
        require(
            !content.contains("<think>")
                && !content.contains("</think>")
                && choice.message.tool_calls.iter().all(|c| {
                    let raw = c.to_string();
                    !raw.contains("<think>") && !raw.contains("</think>")
                }),
            ErrorCode::ModelFailed,
            || "model mixed reasoning into the answer; use --reasoning-format deepseek".to_owned(),
        )?;
        let thought = choice
            .message
            .reasoning_content
            .filter(|text| !text.trim().is_empty());
        let missing_reasoning = thinking && thought.is_none();
        if thinking && let Some(thought) = thought {
            let count = self
                .token_ids(&json!({"content": thought, "add_special": false}))?
                .len();
            tracing::debug!(reasoning_tokens = count, "checked step reasoning");
            require(
                (1..=REASONING_LIMIT).contains(&count),
                ErrorCode::ModelFailed,
                || {
                    format!(
                        "invalid step reasoning token count {count}; use --reasoning-budget {REASONING_LIMIT}"
                    )
                },
            )?;
        }
        Ok(Some(Reply {
            missing_reasoning,
            calls: choice.message.tool_calls,
            content,
            timings: chat.timings,
        }))
    }

    fn url(&self, path: &str) -> String {
        format!("http://{}/{path}", self.endpoint.0)
    }

    fn post<T: DeserializeOwned>(&self, path: &str, body: &serde_json::Value) -> Result<T> {
        tracing::debug!(path, "calling the model server");
        let response = self
            .agent
            .post(self.url(path))
            .send_json(body)
            .map_err(|error| self.unreachable(error))?;
        decode(path, response)
    }

    fn unreachable(&self, error: ureq::Error) -> Error {
        let message = format!("cannot reach the model server at {}", self.endpoint.0);
        Error::new(ErrorCode::ModelUnreachable, message).caused_by(error)
    }
}

pub(crate) fn model_object<T: DeserializeOwned>(text: &str, message: &str) -> Result<T> {
    require(
        text.trim_start().starts_with('{'),
        ErrorCode::ModelFailed,
        || message.to_owned(),
    )?;
    serde_json::from_str(text).map_err(|error| {
        let location = format!(
            "{:?} error at line {}, column {}",
            error.classify(),
            error.line(),
            error.column()
        );
        Error::new(ErrorCode::ModelFailed, message).caused_by(location)
    })
}

fn decode<T: DeserializeOwned>(path: &str, mut response: Response<Body>) -> Result<T> {
    tracing::info!(
        path,
        status = response.status().as_u16(),
        "model server replied"
    );
    if response.status() != 200 {
        return Err(failure(path, response));
    }
    response.body_mut().read_json().map_err(|_| {
        Error::new(
            ErrorCode::ModelFailed,
            format!("cannot decode the JSON response from {path}"),
        )
    })
}

fn failure(path: &str, mut response: Response<Body>) -> Error {
    #[derive(Deserialize)]
    struct Reply {
        error: Detail,
    }
    #[derive(Deserialize)]
    struct Detail {
        #[serde(default)]
        r#type: String,
        message: String,
    }
    let status = response.status();
    let reply = response
        .body_mut()
        .with_config()
        .limit(MAX_ERROR_BYTES)
        .read_json::<Reply>();
    let (code, reason) = match reply {
        Ok(Reply { error }) => {
            let code = if error.r#type == "exceed_context_size_error" {
                ErrorCode::ModelContextTooSmall
            } else {
                ErrorCode::ModelFailed
            };
            let detail = if path == EMBEDDINGS && status == 501 {
                "the server does not create embeddings; start llama-server with --embedding"
                    .to_owned()
            } else if matches!(
                path,
                "tokenize" | "apply-template" | "v1/chat/completions" | EMBEDDINGS
            ) {
                "model request rejected; response details withheld".to_owned()
            } else {
                excerpt(&error.message)
            };
            (code, detail)
        }
        Err(_) => (
            ErrorCode::ModelFailed,
            "the server gave no readable reason".to_owned(),
        ),
    };
    let code = if status == 503 {
        ErrorCode::ModelLoading
    } else {
        code
    };
    Error::new(code, format!("model server answered {status} for {path}")).caused_by(reason)
}

fn excerpt(message: &str) -> String {
    let (lines, _) = redact(message, true);
    lines.join(" ").chars().take(MAX_REASON_CHARS).collect()
}

fn agent() -> Agent {
    Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .http_status_as_error(false)
        .max_idle_connections(0)
        .timeout_global(Some(GENERATION_LIMIT))
        .build()
        .into()
}
