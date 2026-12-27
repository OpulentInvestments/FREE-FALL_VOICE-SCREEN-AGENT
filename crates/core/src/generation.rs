//! Text generation with the same Fireworks and paid gateway request shape.
use std::{
    pin::pin,
    time::{Duration, Instant},
};

use futures_util::StreamExt;
use reqwest::{Client, Url};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ts_rs::TS;

use crate::{
    AppError, ErrorCode,
    account::{endpoint, fingerprint, http_client, loopback_url, read_json, service_error},
};

pub const FIREWORKS: &str = "https://api.fireworks.ai";
pub const DEEPSEEK: &str = "https://api.deepseek.com";
const INSTRUCTION: &str = "You are Xenode Ease. Answer the user's question or provide clear computer guidance. You receive text only. Do not claim to see their screen or to have acted on their computer. Use concise plain text in the language of the request.";
const ANSWER_LIMIT: usize = 48_000;
const STREAM_LIMIT: usize = 2_000_000;

#[derive(Clone, Copy, Deserialize, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ModelProvider {
    Plan,
    Fireworks,
    Deepseek,
    Local,
}

impl ModelProvider {
    pub fn model(self) -> &'static str {
        match self {
            Self::Plan | Self::Fireworks => "accounts/fireworks/models/deepseek-v4p1-flash-1214",
            Self::Deepseek => "deepseek-flash",
            Self::Local => "local",
        }
    }
}

#[derive(Serialize, TS)]
pub struct ModelStatus {
    pub plan: bool,
    pub fireworks: bool,
    pub deepseek: bool,
    pub local: bool,
}

#[derive(Debug, Default, Deserialize, Serialize, TS)]
pub struct Tokens {
    #[serde(default)]
    pub prompt_tokens: u32,
    #[serde(default)]
    pub completion_tokens: u32,
    #[serde(default)]
    pub prompt_cache_hit_tokens: u32,
    #[serde(default, skip_serializing)]
    #[ts(skip)]
    prompt_tokens_details: Option<TokenDetails>,
}

#[derive(Debug, Deserialize)]
struct TokenDetails {
    #[serde(default)]
    cached_tokens: u32,
}

impl Tokens {
    pub fn estimated_credits(&self, provider: ModelProvider) -> f64 {
        if matches!(provider, ModelProvider::Deepseek | ModelProvider::Local) {
            return 0.0;
        }
        let cache = self
            .prompt_tokens_details
            .as_ref()
            .map_or(self.prompt_cache_hit_tokens, |parts| parts.cached_tokens);
        let cache = cache.min(self.prompt_tokens);
        (f64::from(self.prompt_tokens - cache) * 0.15
            + f64::from(cache) * 0.003
            + f64::from(self.completion_tokens) * 0.60)
            * 90.0
            / 0.10
            / 1_000_000.0
    }
}

#[derive(Serialize, TS)]
pub struct ModelAnswer {
    pub text: String,
    pub model: String,
    pub tokens: Tokens,
}

pub fn validate_prompt(prompt: &str) -> Result<&str, AppError> {
    let prompt = prompt.trim();
    if prompt.is_empty() || prompt.chars().count() > 4000 {
        return Err(AppError::new(
            ErrorCode::InvalidInput,
            "Enter a request up to 4,000 characters.",
        ));
    }
    Ok(prompt)
}

fn stream_error() -> AppError {
    AppError::new(
        ErrorCode::Unavailable,
        "The model did not return a complete answer. Try again.",
    )
}

pub async fn ask(
    client: &Client,
    base: &Url,
    provider: ModelProvider,
    secret: &str,
    prompt: &str,
) -> Result<ModelAnswer, AppError> {
    ask_with_progress(client, base, provider, secret, prompt, |_| {}).await
}

pub async fn ask_with_progress(
    client: &Client,
    base: &Url,
    provider: ModelProvider,
    secret: &str,
    prompt: &str,
    progress: impl FnMut(&str),
) -> Result<ModelAnswer, AppError> {
    if matches!(provider, ModelProvider::Local) {
        return Err(AppError::new(
            ErrorCode::InvalidInput,
            "Choose the local model endpoint.",
        ));
    }
    request(
        client,
        Target {
            base,
            provider,
            model: provider.model(),
            secret: Some(secret),
        },
        prompt,
        progress,
    )
    .await
}

pub async fn ask_local(
    base: &Url,
    model: &str,
    prompt: &str,
    progress: impl FnMut(&str),
) -> Result<ModelAnswer, AppError> {
    let base = loopback_url(base.as_str())?;
    if model.trim().is_empty() || model.chars().count() > 256 || model.chars().any(char::is_control)
    {
        return Err(AppError::new(
            ErrorCode::InvalidInput,
            "Choose a valid local model name.",
        ));
    }
    request(
        &http_client()?,
        Target {
            base: &base,
            provider: ModelProvider::Local,
            model,
            secret: None,
        },
        prompt,
        progress,
    )
    .await
}

struct Target<'a> {
    base: &'a Url,
    provider: ModelProvider,
    model: &'a str,
    secret: Option<&'a str>,
}

async fn request(
    client: &Client,
    target: Target<'_>,
    prompt: &str,
    mut progress: impl FnMut(&str),
) -> Result<ModelAnswer, AppError> {
    let Target {
        base,
        provider,
        model,
        secret,
    } = target;
    let prompt = validate_prompt(prompt)?;
    let fireworks = matches!(provider, ModelProvider::Plan | ModelProvider::Fireworks);
    let route = if fireworks {
        "/inference/v1/chat/completions"
    } else {
        "/chat/completions"
    };
    let mut body = json!({
        "model": model,
        "messages": [
            { "role": "system", "content": INSTRUCTION },
            { "role": "user", "content": prompt },
        ],
        "max_tokens": if fireworks { 4000 } else { 2000 },
        "stream": true,
    });
    if fireworks {
        body["reasoning_effort"] = json!("none");
        body["temperature"] = json!(0);
        body["prompt_cache_key"] = json!(&fingerprint(INSTRUCTION)[..32]);
    } else if matches!(provider, ModelProvider::Deepseek) {
        body["stream_options"] = json!({"include_usage": true});
    }
    let mut request = client.post(endpoint(base, route));
    if let Some(secret) = secret {
        request = request.bearer_auth(secret);
    }
    let response = request
        .timeout(Duration::from_secs(100))
        .json(&body)
        .send()
        .await
        .map_err(|_| stream_error())?;
    if !response.status().is_success() {
        let status = response.status().as_u16();
        if matches!(provider, ModelProvider::Plan) && status < 500 {
            return Err(service_error(response).await);
        }
        let message = match status {
            401 | 403 => "The AI provider did not accept this API key.",
            402 => "The AI provider requires more credits.",
            429 => "The AI provider is rate limiting requests. Try again shortly.",
            _ => "The AI provider could not answer this request. Try again shortly.",
        };
        return Err(AppError::new(ErrorCode::Unavailable, message));
    }

    let is_stream = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|header| header.to_str().ok())
        .is_some_and(|header| {
            header
                .split(';')
                .next()
                .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("text/event-stream"))
        });
    let parsed = if is_stream {
        let mut response = pin!(response.bytes_stream());
        let mut answer = Completion::default();
        let mut pending = Vec::new();
        let mut received = 0;
        let mut emitted = 0;
        let mut last_update: Option<Instant> = None;
        while let Some(chunk) = response.next().await {
            let chunk = chunk.map_err(|_| stream_error())?;
            received += chunk.len();
            if received > STREAM_LIMIT {
                return Err(stream_error());
            }
            let mut lines = chunk.split_inclusive(|byte| *byte == b'\n');
            for line in &mut lines {
                pending.extend_from_slice(line);
                if line.ends_with(b"\n") {
                    answer.line(&pending)?;
                    pending.clear();
                }
            }
            let visible = visible_answer(&answer.text);
            if emitted < visible.len()
                && last_update.is_none_or(|time| time.elapsed() >= Duration::from_millis(35))
            {
                progress(&visible[emitted..]);
                emitted = visible.len();
                last_update = Some(Instant::now());
            }
            if answer.done {
                break;
            }
        }
        if !pending.is_empty() && !answer.done {
            answer.line(&pending)?;
        }
        answer
    } else {
        let value = read_json(response).await?;
        let mut completion = Completion::default();
        completion.event(value)?;
        completion
    };
    let text = visible_answer(&parsed.text).trim();
    if !parsed.finished || text.is_empty() {
        return Err(stream_error());
    }
    Ok(ModelAnswer {
        text: text.to_owned(),
        model: model.to_owned(),
        tokens: parsed.tokens,
    })
}

fn visible_answer(text: &str) -> &str {
    let text = text.trim_start();
    if let Some(thinking) = text.strip_prefix("<think>") {
        thinking
            .split_once("</think>")
            .map_or("", |(_, answer)| answer.trim_start())
    } else if "<think>".starts_with(text) {
        ""
    } else {
        text
    }
}

#[derive(Default)]
struct Completion {
    text: String,
    tokens: Tokens,
    finished: bool,
    done: bool,
}

impl Completion {
    fn line(&mut self, line: &[u8]) -> Result<(), AppError> {
        let Some(data) = line.strip_prefix(b"data:") else {
            return Ok(());
        };
        let data = std::str::from_utf8(data)
            .map_err(|_| stream_error())?
            .trim();
        if data == "[DONE]" {
            self.done = true;
        } else if !data.is_empty() {
            self.event(serde_json::from_str(data).map_err(|_| stream_error())?)?;
        }
        Ok(())
    }

    fn event(&mut self, event: Value) -> Result<(), AppError> {
        if !event["error"].is_null() {
            return Err(stream_error());
        }
        if let Some(choice) = event["choices"].get(0) {
            if let Some(text) = choice["delta"]["content"]
                .as_str()
                .or_else(|| choice["message"]["content"].as_str())
            {
                self.text.push_str(text);
                if self.text.len() > ANSWER_LIMIT {
                    return Err(stream_error());
                }
            }
            if let Some(reason) = choice["finish_reason"].as_str() {
                self.finished = reason == "stop";
            }
        }
        if !event["usage"].is_null() {
            self.tokens =
                serde_json::from_value(event["usage"].clone()).map_err(|_| stream_error())?;
        }
        Ok(())
    }
}
