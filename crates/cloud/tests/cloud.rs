//! What every provider is asked, and what comes of its answers, held against the Python app. See migration/groups/cloud.py. Nothing is sent.

use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Mutex};
use xenode_cloud::{
    Trouble, at_home,
    client::{self, Client, Question, Role},
    endpoint,
    exchange::{Headers, Hear, Transport, quota, refusal},
    office,
    providers::coordinate_space,
    valid_model,
};
use xenode_fixtures::Fixtures;

/// Answers what it was given, and keeps what it was asked.
struct Invented {
    replies: Vec<Value>,
    asked: Mutex<Vec<Value>>,
    kept: bool,
}

impl Transport for Invented {
    fn exchange(
        &self,
        base: &str,
        path: &str,
        headers: &Headers,
        body: Option<&Value>,
        _: Hear,
    ) -> Result<Value, Trouble> {
        let mut asked = self.asked.lock().expect("one thread");
        let headers: serde_json::Map<String, Value> =
            headers.iter().map(|(a, b)| (a.clone(), json!(b))).collect();
        asked.push(json!([base, path, headers, body]));
        let reply = &self.replies[asked.len().min(self.replies.len()) - 1];
        match reply.as_u64() {
            Some(status) => Err(refusal(
                status as u16,
                if status == 400 { b"prompt_cache" } else { b"" },
                None,
            )),
            None => Ok(reply.clone()),
        }
    }

    fn streams(&self) -> bool {
        self.kept
    }
}

impl Invented {
    fn new(replies: &Value, kept: bool) -> Invented {
        Invented {
            replies: replies.as_array().cloned().unwrap_or_default(),
            asked: Mutex::default(),
            kept,
        }
    }
}

fn generate(case: &Value) -> Value {
    let text = |name: &str| case[name].as_str().unwrap_or("");
    let line = Invented::new(&case["replies"], case["kept"] == true);
    client::anew();
    let history: Vec<(Role, String)> = case["history"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|one| {
            let role = if one[0] == "assistant" {
                Role::Assistant
            } else {
                Role::User
            };
            (role, one[1].as_str().unwrap_or("").to_owned())
        })
        .collect();
    let jpeg = case["jpeg"]
        .as_str()
        .map(|one| STANDARD.decode(one).expect("a picture"));
    let question = Question {
        model: text("model"),
        instruction: text("instruction"),
        text: text("text"),
        jpeg: jpeg.as_deref(),
        effort: text("effort"),
        computer: case["computer"] == true,
        respond: case["respond"] == true,
        history: &history,
    };
    let result = Client::new(text("provider"), text("custom"), &line).and_then(|one| {
        one.with_key("test-key-123")
            .generate(&question, &mut |_| {})
    });
    let asked = line.asked.into_inner().expect("one thread");
    match result {
        Ok((answer, meters)) => json!({"asked": asked, "answer": answer, "meters": meters}),
        Err(trouble) => json!({"asked": asked, "error": trouble.text, "code": trouble.code}),
    }
}

fn models(provider: &str, custom: &str, replies: &Value) -> Value {
    let line = Invented::new(replies, false);
    let result =
        Client::new(provider, custom, &line).and_then(|one| one.with_key("test-key-123").models());
    let asked: Vec<Value> = line
        .asked
        .into_inner()
        .expect("one thread")
        .iter()
        .map(|one| one[1].clone())
        .collect();
    match result {
        Ok(found) => json!({"asked": asked, "found": found}),
        Err(trouble) => json!({"asked": asked, "found": {"error": trouble.text}}),
    }
}

#[test]
fn every_provider_is_asked_the_same() {
    let nowhere = std::env::temp_dir().join("xenode-cloud-nowhere");
    xenode_home::live_in(&nowhere);
    let all = Fixtures::read("cloud");
    all.check("cloud.endpoint", |c| match endpoint(c.text(0), c.text(1)) {
        Ok(base) => json!(base),
        Err(trouble) => json!({"error": trouble.text, "code": trouble.code}),
    });
    all.check("cloud.coordinate_space", |c| {
        json!(coordinate_space(c.text(0), c.text(1)))
    });
    all.check("cloud.at_home", |c| json!(at_home(c.text(0))));
    all.check("cloud.valid_model", |c| json!(valid_model(c.text(0))));
    all.check("cloud.refusal", |c| {
        let t = refusal(
            c.arg(0, "").as_u64().unwrap_or(0) as u16,
            c.text(1).as_bytes(),
            c.arg(2, "").as_str(),
        );
        json!([t.text, t.code, t.http, t.retry, t.detail])
    });
    all.check("cloud.quota_message", |c| {
        let raw = c.arg(0, "raw")["$bytes"].as_str().unwrap_or("");
        let raw: Vec<u8> = (0..raw.len() / 2)
            .filter_map(|n| u8::from_str_radix(&raw[2 * n..2 * n + 2], 16).ok())
            .collect();
        json!(quota(&raw, c.arg(1, "retry_after").as_str()))
    });
    all.check("cloud.computer_lines", |c| {
        json!(client::computer_lines(
            c.arg(0, "").as_array().expect("a list")
        ))
    });
    all.check("cloud.finish_reason", |c| {
        json!(client::finish(c.arg(0, "")))
    });
    all.check("cloud.usage", |c| {
        json!(client::usage(c.arg(0, ""), c.text(1), c.text(2)))
    });
    all.check("office.credits", |c| {
        let meters: BTreeMap<String, f64> = c
            .arg(0, "meters")
            .as_object()
            .into_iter()
            .flatten()
            .map(|(name, value)| (name.clone(), value.as_f64().unwrap_or(0.0)))
            .collect();
        json!(office::credits(
            &meters,
            c.arg(1, "model").as_str().unwrap_or("")
        ))
    });
    all.check("cloud.generate", |c| generate(c.arg(0, "")));
    all.check("cloud.models", |c| {
        models(c.text(0), c.text(1), c.arg(2, ""))
    });
    all.only(&["cloud.", "office."]).over();
}
