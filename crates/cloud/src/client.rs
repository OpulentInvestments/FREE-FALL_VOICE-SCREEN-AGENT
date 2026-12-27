//! What a provider is asked, in its own words, and what it answers. Pictures only come from places that the user has agreed to.

use crate::{
    error::{NOT_CONNECTED, Trouble, USED_UP},
    exchange::{Headers, Hear, Transport},
    foundry, keys, office,
    providers::{Provider, ROUTERS, endpoint, provider, recommended, valid_model},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    sync::{LazyLock, Mutex, PoisonError},
};
use xenode_py::{json as python, re, url::quote, url::urlencode};

/// Models that do not know the options for what is stored.
static UNSPARING: LazyLock<Mutex<HashSet<(String, String)>>> = LazyLock::new(Mutex::default);

/// For tests: nothing is known of any model.
#[doc(hidden)]
pub fn anew() {
    UNSPARING
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
}

/// What was used of a provider: tokens that were read, read again, stored, thought and written.
pub type Meters = Map<String, Value>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
}

impl Role {
    fn name(self) -> &'static str {
        match self {
            Role::User => "user",
            Role::Assistant => "assistant",
        }
    }
}

/// One question.
#[derive(Clone, Debug, Default)]
pub struct Question<'a> {
    pub model: &'a str,
    pub instruction: &'a str,
    pub text: &'a str,
    pub jpeg: Option<&'a [u8]>,
    /// How long a reasoning model may think: "none", "low", "medium", "high"; "brief" is "medium" with an end to it. "": what this provider
    /// usually does.
    pub effort: &'a str,
    /// Offer the model its own computer tool as well.
    pub computer: bool,
    /// The same way without that tool, for the open line.
    pub respond: bool,
    /// What was said before, one after the other in turn.
    pub history: &'a [(Role, String)],
}

pub struct Client<'a> {
    pub code: String,
    spec: &'static Provider,
    pub base: String,
    transport: &'a dyn Transport,
    /// Another key than the one that is kept, for tests.
    key: Option<String>,
}

fn list(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn text(value: &Value) -> &str {
    value.as_str().unwrap_or("")
}

/// The provider's own stop reason, as a short word that is safe to log.
pub fn finish(result: &Value) -> Option<String> {
    let first = [&result["candidates"], &result["choices"]]
        .into_iter()
        .find_map(|all| all.as_array().filter(|all| !all.is_empty()))
        .and_then(|all| all.first())
        .cloned()
        .unwrap_or_default();
    [
        &first["finishReason"],
        &first["finish_reason"],
        &result["stop_reason"],
        &result["finish_reason"],
        &result["promptFeedback"]["blockReason"],
        &result["status"],
    ]
    .into_iter()
    .find(|one| !one.is_null() && *one != "")
    .and_then(Value::as_str)
    .filter(|one| re!(r"\w{1,40}").is(one))
    .map(str::to_owned)
}

pub fn usage(result: &Value, protocol: &str, provider: &str) -> Meters {
    let mut raw = &result[if protocol == "gemini" {
        "usageMetadata"
    } else {
        "usage"
    }];
    if protocol == "cohere" {
        raw = &raw["tokens"];
    }
    let first = |names: &[&str]| {
        names
            .iter()
            .map(|name| &raw[*name])
            .find(|one| one.is_object() && one.as_object().is_some_and(|one| !one.is_empty()))
    };
    let null = Value::Null;
    let details = first(&["prompt_tokens_details", "input_tokens_details"]).unwrap_or(&null);
    let reasoning = first(&["completion_tokens_details", "output_tokens_details"]).unwrap_or(&null);
    // The first one that is there at all counts, also when it holds nothing
    let there = |names: &[&str], other: &Value| -> Value {
        names
            .iter()
            .find_map(|name| raw.get(*name))
            .unwrap_or(other)
            .clone()
    };
    let fields = [
        (
            "input",
            there(
                &["input_tokens", "prompt_tokens", "promptTokenCount"],
                &null,
            ),
        ),
        (
            "output",
            there(
                &["output_tokens", "completion_tokens", "candidatesTokenCount"],
                &null,
            ),
        ),
        (
            "cached",
            match raw.get("cache_read_input_tokens") {
                Some(one) => one.clone(),
                None => details
                    .get("cached_tokens")
                    .or(raw.get("cachedContentTokenCount"))
                    .cloned()
                    .unwrap_or_default(),
            },
        ),
        ("stored", details["cache_write_tokens"].clone()),
        (
            "reasoning",
            reasoning
                .get("reasoning_tokens")
                .or(raw.get("thoughtsTokenCount"))
                .cloned()
                .unwrap_or_default(),
        ),
    ];
    let mut meters: Meters = fields
        .into_iter()
        .filter(|(_, value)| value.as_u64().is_some())
        .map(|(name, value)| (name.to_owned(), value))
        .collect();
    let cost = &raw["cost"];
    if provider == "openrouter"
        && cost
            .as_f64()
            .is_some_and(|cost| (0.0..10000.0).contains(&cost))
    {
        meters.insert("reported_usd".into(), cost.clone());
    }
    meters
}

/// What the computer tool of a model wants done, in the lines that everything else is written in. So each of them goes through the same checks:
/// which window is in front, which button lies there, whether the user asked for that.
pub fn computer_lines(actions: &[Value]) -> Vec<String> {
    let key = |name: &Value| -> String {
        let name = name
            .as_str()
            .map_or(name.to_string(), str::to_owned)
            .trim()
            .to_lowercase();
        match name.as_str() {
            "arrowleft" => "left",
            "arrowright" => "right",
            "arrowup" => "up",
            "arrowdown" => "down",
            "control" | "cmd" | "command" => "ctrl",
            "meta" | "super" => "win",
            "option" => "alt",
            "esc" => "escape",
            "ret" => "enter",
            "pgup" | "page_up" => "pageup",
            "pgdn" | "page_down" => "pagedown",
            "spacebar" => "space",
            other => other,
        }
        .to_owned()
    };
    let round = |value: &Value| value.as_f64().map(|one| one.round_ties_even() as i64);
    let spot = |a: &Value| Some(format!("{},{}", round(&a["x"])?, round(&a["y"])?));
    let held = |a: &Value| {
        let mut keys: Vec<String> = list(&a["keys"])
            .map(key)
            .filter(|one| matches!(one.as_str(), "ctrl" | "shift" | "alt"))
            .collect();
        let mut seen = HashSet::new();
        keys.retain(|one| seen.insert(one.clone()));
        if keys.is_empty() {
            String::new()
        } else {
            format!(" holding {}", keys.join("+"))
        }
    };
    let one = |a: &Value| -> Option<String> {
        Some(match text(&a["type"]) {
            "click" => {
                let button = match text(&a["button"]) {
                    "" => "left",
                    button => button,
                };
                if matches!(button, "back" | "forward") {
                    let way = if button == "back" { "left" } else { "right" };
                    return Some(format!("press alt+{way}"));
                }
                let mut keys = held(a);
                if keys.is_empty() && matches!(button, "wheel" | "middle") {
                    keys = " holding ctrl".into();
                }
                format!(
                    "{} at {}{keys}",
                    if button == "right" { "right" } else { "click" },
                    spot(a)?
                )
            }
            "double_click" => format!("double at {}{}", spot(a)?, held(a)),
            "move" => format!("hover at {}", spot(a)?),
            "drag" => {
                let points: Option<Vec<String>> = a["path"]
                    .as_array()?
                    .iter()
                    .map(|q| {
                        let (x, y) = if q.is_object() {
                            (&q["x"], &q["y"])
                        } else {
                            (&q[0], &q[1])
                        };
                        Some(format!("{},{}", round(x)?, round(y)?))
                    })
                    .collect();
                format!("drag at {}", points?.join(" to "))
            }
            "scroll" => {
                let of = |name: &str| a[name].as_f64().unwrap_or(0.0);
                let (across, down) = (of("scroll_x"), of("scroll_y"));
                let way = if across.abs() > down.abs() {
                    if across > 0.0 { "right" } else { "left" }
                } else if down >= 0.0 {
                    "down"
                } else {
                    "up"
                };
                let many = (across.abs().max(down.abs()) / 100.0)
                    .round_ties_even()
                    .clamp(1.0, 20.0);
                format!("scroll at {} {way} {many}", spot(a)?)
            }
            "keypress" => format!(
                "press {}",
                a["keys"]
                    .as_array()?
                    .iter()
                    .map(key)
                    .collect::<Vec<_>>()
                    .join("+")
            ),
            "type" => {
                let text = a.get("text")?;
                let text = text.as_str().map_or(text.to_string(), str::to_owned);
                format!("type: {}", text.replace('\r', "").replace('\n', "\\n"))
            }
            "wait" => "wait".into(),
            "screenshot" if actions.len() == 1 => "wait".into(),
            _ => return None,
        })
    };
    actions.iter().filter_map(one).collect()
}

/// A picture as it goes on its way.
fn picture(jpeg: Option<&[u8]>) -> Result<Option<String>, Trouble> {
    let Some(jpeg) = jpeg else { return Ok(None) };
    if !jpeg.starts_with(b"\xff\xd8") || jpeg.len() > 3_000_000 {
        return Err(Trouble::new("Invalid desktop image.", "bad_image"));
    }
    Ok(Some(STANDARD.encode(jpeg)))
}

impl<'a> Client<'a> {
    pub fn new(
        code: &str,
        custom: &str,
        transport: &'a dyn Transport,
    ) -> Result<Client<'a>, Trouble> {
        Ok(Client {
            code: code.to_owned(),
            spec: provider(code).ok_or_else(|| Trouble::refused("Unknown provider."))?,
            base: endpoint(code, custom)?,
            transport,
            key: None,
        })
    }

    /// With this key instead of the one that is kept.
    pub fn with_key(mut self, key: &str) -> Client<'a> {
        self.key = Some(key.to_owned());
        self
    }

    fn is(&self, codes: &[&str]) -> bool {
        codes.contains(&self.code.as_str())
    }

    fn the_key(&self) -> Result<String, Trouble> {
        if let Some(key) = &self.key {
            return Ok(key.clone());
        }
        let key = keys::key(&self.code, &self.base)?;
        let key = key.ok_or_else(|| {
            Trouble::new("Save an API key for this provider in Models.", "no_key")
        })?;
        if self.code == "foundry" {
            foundry::token(false)
        } else {
            Ok(key)
        }
    }

    /// With the key. Also for a line that is opened ahead of time.
    pub fn headers(&self) -> Result<Headers, Trouble> {
        Ok(self.headers_with(&self.the_key()?))
    }

    fn headers_with(&self, key: &str) -> Headers {
        let one = |name: &str, value: String| vec![(name.to_owned(), value)];
        match self.spec.protocol {
            "messages" => vec![
                ("x-api-key".into(), key.to_owned()),
                ("anthropic-version".into(), "2023-06-01".into()),
            ],
            "gemini" => one("x-goog-api-key", key.to_owned()),
            _ if self.code == "azure" => one("api-key", key.to_owned()),
            _ => one("Authorization", format!("Bearer {key}")),
        }
    }

    pub fn request(&self, path: &str, body: Option<&Value>, hear: Hear) -> Result<Value, Trouble> {
        let key = self.the_key()?;
        let result =
            self.transport
                .exchange(&self.base, path, &self.headers_with(&key), body, hear);
        let result = result.map_err(|mut trouble| {
            if self.code == office::NAME
                && matches!(trouble.http, Some(401 | 402))
                && body.is_some()
            {
                trouble.text = if trouble.http == Some(402) {
                    USED_UP
                } else {
                    NOT_CONNECTED
                }
                .to_owned();
            }
            trouble
        })?;
        if key.len() >= 8 && python::dumps(&result, python::LETTERS).contains(&key) {
            return Err(Trouble::new(
                "Provider response contained credential material.",
                "credential_echo",
            ));
        }
        Ok(result)
    }

    // ---- which models there are

    pub fn models(&self) -> Result<Vec<Value>, Trouble> {
        if !self.spec.discovery {
            return Err(Trouble::refused(
                "This API does not offer model discovery here. Enter a model ID from the provider console.",
            ));
        }
        let discover = |path: &str| {
            let first = self.request(path, None, &mut |_| {});
            match first {
                Err(trouble) if trouble.lost => self.request(path, None, &mut |_| {}),
                other => other,
            }
        };
        if self.code == "openrouter" {
            discover("/key")?;
        }
        let protocol = self.spec.protocol;
        let fireworks = self.code == "fireworks";
        let place = match protocol {
            "cohere" => "/v1/models",
            _ if fireworks => "/v1/accounts/fireworks/models",
            _ => "/models",
        };
        let mut query = if protocol == "cohere" {
            "?endpoint=chat".to_owned()
        } else {
            String::new()
        };
        let mut found: BTreeMap<String, Value> = BTreeMap::new();
        let entry = |item: &Value, model: &str| {
            let sees = [
                &item["architecture"]["input_modalities"],
                &item["input_modalities"],
            ];
            let sees = sees
                .into_iter()
                .filter_map(Value::as_array)
                .find(|all| !all.is_empty());
            let first = |names: [&str; 3]| {
                let one = names
                    .into_iter()
                    .map(|name| &item[name])
                    .find(|one| !one.is_null() && **one != 0);
                one.cloned().unwrap_or_default()
            };
            json!({
                "id": model,
                "context": first(["context_length", "inputTokenLimit", "contextLength"]),
                "vision": sees.map(|all| all.iter().any(|one| one == "image")),
                "pricing": if self.code == "openrouter" { item["pricing"].clone() } else { Value::Null },
            })
        };
        for _ in 0..10 {
            let result = discover(&format!("{place}{query}"))?;
            let field = if matches!(protocol, "cohere" | "gemini") || fireworks {
                "models"
            } else {
                "data"
            };
            let items = match &result {
                Value::Array(all) if self.code == "together" => Some(all),
                other => other[field].as_array(),
            };
            let items = items
                .ok_or_else(|| Trouble::refused("Provider returned an invalid model list."))?;
            for item in items.iter().filter(|one| one.is_object()) {
                let model = if fireworks || protocol == "cohere" {
                    text(&item["name"])
                } else if protocol == "gemini" {
                    let name = text(&item["name"]);
                    name.strip_prefix("models/").unwrap_or(name)
                } else {
                    text(&item["id"])
                };
                let left_out = fireworks && item["supportsServerless"] != true
                    || protocol == "cohere" && item["is_deprecated"] == true
                    || protocol == "gemini"
                        && (!list(&item["supportedGenerationMethods"]).any(|one| one == "generateContent")
                            || re!(r"(?:nano-banana|(?:^|[-.])(?:tts|image|live|embedding|transcribe)(?:[-.]|$))").has(model))
                    || self.code == "together" && !item["type"].is_null() && item["type"] != "chat";
                if !left_out && valid_model(model) {
                    found.insert(model.to_owned(), entry(item, model));
                }
            }
            let next = |name: &str| {
                result[name]
                    .as_str()
                    .filter(|one| !one.is_empty())
                    .map(str::to_owned)
            };
            query = if let Some(page) = next("next_page_token").filter(|_| protocol == "cohere") {
                format!(
                    "?{}",
                    urlencode(&[("endpoint", "chat"), ("page_token", &page)])
                )
            } else if let Some(page) =
                next("nextPageToken").filter(|_| protocol == "gemini" || fireworks)
            {
                format!("?{}", urlencode(&[("pageToken", &page)]))
            } else if let Some(last) =
                next("last_id").filter(|_| protocol == "messages" && result["has_more"] == true)
            {
                format!("?{}", urlencode(&[("after_id", &last)]))
            } else {
                break;
            };
        }
        for model in ROUTERS
            .iter()
            .filter(|one| one.0 == self.code)
            .flat_map(|one| one.1)
        {
            found.entry(model.to_string()).or_insert_with(
                || json!({"id": model, "context": null, "vision": null, "pricing": null}),
            );
        }
        Ok(found.into_values().collect())
    }

    // ---- questions

    /// The same question with the computer tool of the model at hand. It may answer with lines, with the tool, or with both. Without the tool
    /// it is the same question by the same way, only with the lines.
    fn respond(
        &self,
        q: &Question,
        effort: &str,
        hear: Hear,
    ) -> Result<(Vec<String>, Value, usize), Trouble> {
        let before: Vec<Value> = q
            .history
            .iter()
            .map(|(role, said)| {
                let kind = if *role == Role::Assistant {
                    "output_text"
                } else {
                    "input_text"
                };
                json!({"role": role.name(), "content": [{"type": kind, "text": said}]})
            })
            .collect();
        let mut items =
            vec![json!({"role": "user", "content": [{"type": "input_text", "text": q.text}]})];
        if let Some(data) = picture(q.jpeg)? {
            let url = format!("data:image/jpeg;base64,{data}");
            if q.computer {
                // The picture comes as what the tool has just seen. Then the model acts at once, instead of asking for a picture first
                items.push(json!({
                    "type": "computer_call", "call_id": "call_0", "status": "completed",
                    "actions": [{"type": "screenshot"}], "pending_safety_checks": [],
                }));
                items.push(json!({
                    "type": "computer_call_output", "call_id": "call_0",
                    "output": {"type": "computer_screenshot", "detail": "original", "image_url": url},
                }));
            } else if let Some(all) = items[0]["content"].as_array_mut() {
                all.push(json!({"type": "input_image", "detail": "original", "image_url": url}));
            }
        }
        // `sparing`: only the guide is stored for the next questions. To store costs a quarter more than to read, and no screen comes twice
        let body = |sparing: bool| {
            let mut asked = json!({
                "model": q.model,
                "store": false,
                "reasoning": {"effort": if effort.is_empty() { "low" } else { effort }},
                "max_output_tokens": match effort { "medium" => 5000, "high" => 9000, _ => 2000 },
            });
            if q.computer {
                asked["tools"] = json!([{"type": "computer"}]);
            }
            if !sparing {
                asked["instructions"] = json!(q.instruction);
                asked["input"] = before.iter().chain(&items).cloned().collect();
                return asked;
            }
            let mark = json!({"mode": "explicit"});
            let mut guide = json!({"type": "input_text", "text": q.instruction});
            if q.instruction.chars().count() > 4000 {
                guide["prompt_cache_breakpoint"] = mark.clone();
            }
            let mut talk = before.clone();
            if q.history
                .iter()
                .map(|one| one.1.chars().count())
                .sum::<usize>()
                > 3000
            {
                // What was said before comes again with every question. Two marks: up to the older one it was stored with the last question, and
                // is read again for a twentieth of the price. The newer one is for the next question. With one alone all of it was stored anew
                // each time and never read: 1.4 cent for a question instead of 0.3 (2026-12-25)
                for one in talk
                    .iter_mut()
                    .filter(|one| one["role"] == "user")
                    .rev()
                    .take(2)
                {
                    one["content"][0]["prompt_cache_breakpoint"] = mark.clone();
                }
            }
            asked["prompt_cache_options"] = mark;
            let first = json!({"role": "developer", "content": [guide]});
            asked["input"] = std::iter::once(first)
                .chain(talk)
                .chain(items.iter().cloned())
                .collect();
            asked
        };
        let here = (self.base.clone(), q.model.to_owned());
        let known = || UNSPARING.lock().unwrap_or_else(PoisonError::into_inner);
        let sparing = !known().contains(&here);
        let result = match self.request("/responses", Some(&body(sparing)), hear) {
            Err(trouble) if trouble.code == "cache_option" && sparing => {
                known().insert(here);
                self.request("/responses", Some(&body(false)), hear)?
            }
            other => other?,
        };
        let (mut lines, mut acts, mut warned): (Vec<String>, Vec<Value>, String) =
            Default::default();
        let output = if result["status"] == "completed" {
            &result["output"]
        } else {
            &Value::Null
        };
        for item in list(output) {
            match text(&item["type"]) {
                "message" => {
                    let said: String = list(&item["content"])
                        .filter(|part| part["type"] == "output_text")
                        .map(|part| text(&part["text"]))
                        .collect();
                    lines.extend(
                        xenode_py::text::Str::splitlines(said.as_str())
                            .into_iter()
                            .map(str::to_owned),
                    );
                }
                "computer_call" => {
                    if let Some(check) = item["pending_safety_checks"].get(0) {
                        warned = match text(&check["message"]) {
                            "" => "This page may try to mislead me.".into(),
                            message => message.to_owned(),
                        };
                    }
                    match item["actions"].as_array().filter(|all| !all.is_empty()) {
                        Some(all) => acts.extend(all.iter().cloned()),
                        None => acts.push(item["action"].clone()),
                    }
                }
                _ => {}
            }
        }
        if !warned.is_empty() {
            let warned: String = warned
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(200)
                .collect();
            return Ok((
                vec![format!("ask: {warned} Shall I go on?")],
                result,
                acts.len(),
            ));
        }
        let ends = lines
            .iter()
            .position(|line| re!(r"\s*(?:done|ask|stuck|watch)\b", "i").starts(line));
        let after = lines.split_off(ends.unwrap_or(lines.len()));
        lines.extend(computer_lines(&acts));
        lines.extend(after);
        Ok((lines, result, acts.len()))
    }

    /// Ask, and give the answer with what was used for it. `hear` is told the answer so far, when it comes word by word.
    pub fn generate(&self, q: &Question, hear: Hear) -> Result<(String, Meters), Trouble> {
        let brief = q.effort == "brief";
        let effort = if brief { "medium" } else { q.effort };
        if (q.computer || q.respond) && self.is(&["foundry", "openai"]) && valid_model(q.model) {
            let (lines, result, acts) = self.respond(q, effort, hear)?;
            let answer = lines.join("\n").trim().to_owned();
            if answer.is_empty() || answer.chars().count() > 12000 {
                return Err(empty());
            }
            let mut meters = usage(&result, "responses", &self.code);
            if acts > 0 {
                meters.insert("tool_calls".into(), acts.into());
            }
            return Ok((answer, meters));
        }
        if !valid_model(q.model) || self.code == "openrouter" && q.model.starts_with("openrouter/")
        {
            return Err(Trouble::refused("Select a valid model in Models."));
        }
        let protocol = self.spec.protocol;
        let said = |(role, said): &(Role, String)| json!({"role": role.name(), "content": said});
        let before: Vec<Value> = q.history.iter().map(said).collect();
        let mut message = json!({"role": "user", "content": q.text});
        let data = picture(q.jpeg)?;
        if data.is_some() && matches!(protocol, "cohere" | "perplexity") {
            return Err(Trouble::refused(
                "This provider adapter does not yet support Drive images.",
            ));
        }
        let url = data
            .as_ref()
            .map(|data| format!("data:image/jpeg;base64,{data}"));
        if let (Some(data), Some(url)) = (&data, &url) {
            match protocol {
                "messages" => {
                    message["content"] = json!([
                        {"type": "text", "text": q.text},
                        {"type": "image", "source": {"type": "base64", "media_type": "image/jpeg", "data": data}},
                    ]);
                }
                "chat" | "azure" => {
                    message["content"] = json!([
                        {"type": "text", "text": q.text},
                        {"type": "image_url", "image_url": {"url": url}},
                    ]);
                }
                _ => {}
            }
        }
        let with = |first: Option<Value>| -> Value {
            first
                .into_iter()
                .chain(before.clone())
                .chain([message.clone()])
                .collect()
        };
        let system = || Some(json!({"role": "system", "content": q.instruction}));
        let mut output: Vec<String> = Vec::new();
        let result = match protocol {
            "responses" | "perplexity" => {
                let mut body = json!({
                    "model": q.model, "instructions": q.instruction, "input": q.text, "max_output_tokens": 800,
                });
                if protocol == "responses" {
                    body["store"] = json!(false);
                    if self.code == "openai" && q.model.starts_with("gpt-6") {
                        // Hidden reasoning counts toward this limit. At the default effort 800 can run out before any answer
                        body["max_output_tokens"] = json!(match effort {
                            "medium" => 5000,
                            "high" => 9000,
                            _ => 2000,
                        });
                        body["reasoning"] =
                            json!({"effort": if effort.is_empty() { "low" } else { effort }});
                    }
                    if let Some(url) = &url {
                        body["input"] = json!([{"role": "user", "content": [
                            {"type": "input_text", "text": q.text},
                            {"type": "input_image", "image_url": url},
                        ]}]);
                    }
                }
                if !before.is_empty() {
                    let last = body["input"]
                        .as_array()
                        .cloned()
                        .unwrap_or(vec![message.clone()]);
                    body["input"] = before.iter().cloned().chain(last).collect();
                }
                let path = if protocol == "responses" {
                    "/responses"
                } else {
                    "/agent"
                };
                let result = self.request(path, Some(&body), hear)?;
                if result["status"] == "completed" {
                    output = list(&result["output"])
                        .filter(|item| item["type"] == "message")
                        .flat_map(|item| list(&item["content"]))
                        .filter(|part| part["type"] == "output_text")
                        .map(|part| text(&part["text"]).to_owned())
                        .collect();
                }
                result
            }
            "messages" => {
                let mut guide = json!({"type": "text", "text": q.instruction});
                if q.instruction.chars().count() > 4000 {
                    guide["cache_control"] = json!({"type": "ephemeral"}); // it is the same each time
                }
                let body = json!({"model": q.model, "system": [guide], "messages": with(None), "max_tokens": 2000});
                let result = self.request("/messages", Some(&body), hear)?;
                if result["stop_reason"] == "end_turn" {
                    let parts = list(&result["content"]).filter(|part| part["type"] == "text");
                    output = parts.map(|part| text(&part["text"]).to_owned()).collect();
                }
                result
            }
            "gemini" => {
                let prefix = if self.code == "vertex" {
                    "/publishers/google/models/"
                } else {
                    "/models/"
                };
                let config = if self.code == "gemini" && q.model == recommended("gemini") {
                    json!({"maxOutputTokens": 2048, "thinkingConfig": {"thinkingLevel": "LOW"}})
                } else {
                    json!({"maxOutputTokens": 2000})
                };
                let mut parts = vec![json!({"text": q.text})];
                if let Some(data) = &data {
                    parts.push(json!({"inlineData": {"mimeType": "image/jpeg", "data": data}}));
                }
                let mut contents: Vec<Value> = q
                    .history
                    .iter()
                    .map(|(role, said)| {
                        let role = if *role == Role::Assistant {
                            "model"
                        } else {
                            "user"
                        };
                        json!({"role": role, "parts": [{"text": said}]})
                    })
                    .collect();
                contents.push(json!({"role": "user", "parts": parts}));
                let body = json!({
                    "systemInstruction": {"parts": [{"text": q.instruction}]},
                    "contents": contents,
                    "generationConfig": config,
                });
                let path = format!("{prefix}{}:generateContent", quote(q.model, ""));
                let result = self.request(&path, Some(&body), hear)?;
                let first = &result["candidates"][0];
                if first["finishReason"] == "STOP" {
                    let parts =
                        list(&first["content"]["parts"]).filter(|part| part["thought"] != true);
                    output = parts.map(|part| text(&part["text"]).to_owned()).collect();
                }
                result
            }
            "cohere" => {
                let body =
                    json!({"model": q.model, "max_tokens": 2000, "messages": with(system())});
                let result = self.request("/v2/chat", Some(&body), hear)?;
                if result["finish_reason"] == "COMPLETE" {
                    let parts =
                        list(&result["message"]["content"]).filter(|part| part["type"] == "text");
                    output = parts.map(|part| text(&part["text"]).to_owned()).collect();
                }
                result
            }
            _ => {
                let ours = self.is(&["fireworks", office::NAME]);
                let mut body = Map::new();
                body.insert("model".into(), q.model.into());
                body.insert("max_tokens".into(), 2000.into());
                body.insert("messages".into(), with(system()));
                match self.code.as_str() {
                    "openrouter" => {
                        let how = json!({"allow_fallbacks": false, "data_collection": "deny"});
                        body.insert("provider".into(), how);
                    }
                    "groq" => {
                        // The allowance counts toward the per-minute limit even when it is not used
                        body.shift_remove("max_tokens");
                        body.insert("max_completion_tokens".into(), 600.into());
                        if q.model.starts_with("qwen/") {
                            body.insert("reasoning_effort".into(), "none".into()); // one short command: saves time and quota
                            body.insert("temperature".into(), 0.into()); // places must not be drawn by chance
                        }
                    }
                    "azure" => {
                        // Newer models there know only this name
                        body.shift_remove("max_tokens");
                        body.insert("max_completion_tokens".into(), 2000.into());
                    }
                    "foundry" => {
                        // A reasoning model: this name is required, and thinking counts too
                        body.shift_remove("max_tokens");
                        let most = match effort {
                            "medium" => 5000,
                            "high" => 9000,
                            _ => 2000,
                        };
                        body.insert("max_completion_tokens".into(), most.into());
                        body.insert(
                            "reasoning_effort".into(),
                            if effort.is_empty() { "low" } else { effort }.into(),
                        );
                    }
                    _ if ours => {
                        // It thinks far more than others at the same level: with "low" a simple command cost three times as much and was no
                        // better, and "low" was enough for 8 of 8 hard tasks (2026-12-26). So each level is one lower here. Thinking counts
                        // toward the limit, and only what is used costs something
                        let level = match effort {
                            "medium" => "low",
                            "high" => "high",
                            _ => "none",
                        };
                        let most = match effort {
                            _ if brief => 5000,
                            "medium" => 16000,
                            "high" => 32768,
                            _ => 4000,
                        };
                        body.insert("max_tokens".into(), most.into());
                        body.insert("reasoning_effort".into(), level.into());
                        body.insert("temperature".into(), 0.into());
                        // The same guide goes to the same machine, which knows it already
                        let guide = format!("{:x}", Sha256::digest(q.instruction));
                        body.insert("prompt_cache_key".into(), guide[..32].into());
                    }
                    _ => {}
                }
                if self.spec.streams && self.transport.streams() {
                    body.insert("stream".into(), true.into());
                }
                let path = if ours {
                    "/inference/v1/chat/completions"
                } else {
                    "/chat/completions"
                };
                let result = self.request(path, Some(&Value::Object(body)), hear)?;
                let first = &result["choices"][0];
                if first["finish_reason"] == "stop" {
                    output.extend(first["message"]["content"].as_str().map(str::to_owned));
                }
                result
            }
        };
        let answer = output.join("\n").trim().to_owned();
        // Some models at home think aloud
        let answer = re!(r"(?s)\A\s*<think>.*?</think>\s*").sub("", &answer);
        if answer.is_empty() || answer.chars().count() > 12000 {
            let blocked = finish(&result).is_some_and(|one| {
                matches!(
                    one.as_str(),
                    "SAFETY"
                        | "PROHIBITED_CONTENT"
                        | "BLOCKLIST"
                        | "RECITATION"
                        | "refusal"
                        | "content_filter"
                )
            });
            return Err(if blocked {
                Trouble::new("The provider blocked this request.", "provider_blocked")
            } else {
                empty()
            });
        }
        Ok((answer, usage(&result, protocol, &self.code)))
    }
}

fn empty() -> Trouble {
    Trouble::new(
        "The model gave no usable answer. Please try again.",
        "empty_answer",
    )
}
