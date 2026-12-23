use std::net::SocketAddr;
use std::str::FromStr;
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::json;
use ureq::http::Response;
use ureq::{Agent, Body};

const HEALTH_LIMIT: Duration = Duration::from_secs(2);
const GENERATION_LIMIT: Duration = Duration::from_secs(600);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopbackEndpoint(SocketAddr);

impl FromStr for LoopbackEndpoint {
    type Err = anyhow::Error;

    fn from_str(value: &str) -> Result<Self> {
        let address: SocketAddr = value
            .parse()
            .with_context(|| format!("{value} is not an ip:port address"))?;
        ensure!(
            address.ip().is_loopback(),
            "{address} is not a loopback address; models only run on this machine"
        );
        Ok(Self(address))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Model {
    pub name: String,
    pub runtime: String,
}

pub struct LlamaServer {
    endpoint: LoopbackEndpoint,
}

impl LlamaServer {
    pub fn new(endpoint: LoopbackEndpoint) -> Self {
        Self { endpoint }
    }

    pub fn is_healthy(&self) -> bool {
        agent(HEALTH_LIMIT)
            .get(self.url("health"))
            .call()
            .is_ok_and(|response| response.status() == 200)
    }

    pub fn model(&self) -> Result<Model> {
        #[derive(Deserialize)]
        struct Props {
            model_path: String,
            build_info: String,
        }
        let reply = agent(HEALTH_LIMIT)
            .get(self.url("props"))
            .call()
            .with_context(|| self.unreachable())?;
        let props: Props = decode("props", reply)?;
        let name = props
            .model_path
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or_default();
        Ok(Model {
            name: name.to_owned(),
            runtime: props.build_info,
        })
    }

    pub fn tokenize(&self, content: &str) -> Result<Vec<u32>> {
        #[derive(Deserialize)]
        struct Tokens {
            tokens: Vec<u32>,
        }
        let reply: Tokens = self.post("tokenize", &json!({ "content": content }))?;
        Ok(reply.tokens)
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

    fn url(&self, path: &str) -> String {
        format!("http://{}/{path}", self.endpoint.0)
    }

    fn post<T: DeserializeOwned>(&self, path: &str, body: &serde_json::Value) -> Result<T> {
        let response = agent(GENERATION_LIMIT)
            .post(self.url(path))
            .send_json(body)
            .with_context(|| self.unreachable())?;
        decode(path, response)
    }

    fn unreachable(&self) -> String {
        format!("cannot reach the model server at {}", self.endpoint.0)
    }
}

fn decode<T: DeserializeOwned>(path: &str, mut response: Response<Body>) -> Result<T> {
    if response.status() != 200 {
        let status = response.status();
        let detail = response.body_mut().read_to_string().unwrap_or_default();
        bail!("model server answered {status} for {path}: {detail}");
    }
    response
        .body_mut()
        .read_json()
        .with_context(|| format!("unexpected reply from {path}"))
}

fn agent(limit: Duration) -> Agent {
    Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_global(Some(limit))
        .build()
        .into()
}
