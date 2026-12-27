//! Who thinks for the app: the paid plan, a key of the user's own, or a model on this PC. Only what is behind it: brain.rs shows it.
//!
//! The paid plan is an account with credits, see account.rs. It shows only with the switch FREEFALL_PAID_PLAN=1, so a build without it has just
//! the other two.

use crate::{Desk, store::Settings, world::Home};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpStream},
    time::Duration,
};
use xenode_cloud::{
    Trouble, at_home, endpoint, keys, office, provider,
    providers::{FIRST, HOMES, PROVIDERS},
    recommended, valid_model,
};
use xenode_py::{re, text::Str};

/// Who can think.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    Paid,
    Key,
    Local,
}

const PLANS: [Plan; 3] = [Plan::Paid, Plan::Key, Plan::Local];
/// The provider of the paid plan: our own gateway.
pub const BEHIND: &str = office::NAME;
/// Signs in with a settings file instead of a key.
pub const FOUNDRY: &str = "foundry";

impl Plan {
    pub fn name(self) -> &'static str {
        match self {
            Plan::Paid => "paid",
            Plan::Key => "key",
            Plan::Local => "local",
        }
    }

    /// The provider that is meant with it. `code`: the one with a key of one's own.
    pub fn target(self, code: &str) -> &str {
        match self {
            Plan::Paid => BEHIND,
            Plan::Local => "local",
            Plan::Key => code,
        }
    }
}

/// Whether somebody can really have the paid plan: it is offered, and it is known where the accounts are.
pub fn there() -> bool {
    office::offered() && office::there()
}

pub fn offered() -> Vec<Plan> {
    let paid = office::offered();
    PLANS
        .into_iter()
        .filter(|one| *one != Plan::Paid || paid)
        .collect()
}

/// The plan of these settings, also of those from before there were plans.
pub fn chosen(s: &Settings) -> Plan {
    let plan = match (s.text("plan"), s.text("cloud_provider")) {
        ("paid", _) => Plan::Paid,
        ("local", _) => Plan::Local,
        ("", "local") => Plan::Local,
        ("", BEHIND) => Plan::Paid,
        _ => Plan::Key,
    };
    if offered().contains(&plan) {
        plan
    } else {
        Plan::Key
    }
}

// ---- the ones to choose from

/// What people call it.
pub fn named<'a>(s: &'a Settings, code: &str) -> &'a str {
    let own = &s.get("custom_providers")[code];
    if own.is_object() {
        return own["name"].as_str().unwrap_or("");
    }
    provider(code).map_or("your AI", |one| one.name)
}

/// For a key of one's own, each with its code and its name: the usual ones first, then the rest by name, then those that the user has added.
pub fn providers(s: &Settings) -> Vec<(String, String)> {
    let hidden = ["custom", "local", BEHIND, FOUNDRY];
    let name = |code: &str| provider(code).map_or("", |one| one.name);
    let mut rest: Vec<&str> = PROVIDERS
        .iter()
        .map(|one| one.code)
        .filter(|code| !FIRST.contains(code) && !hidden.contains(code))
        .collect();
    rest.sort_by_key(|code| name(code).to_lowercase());
    let mut all: Vec<(String, String)> = FIRST
        .into_iter()
        .chain(rest)
        .map(|code| (code.to_owned(), name(code).to_owned()))
        .collect();
    if s.on("foundry_env") || s.text("cloud_provider") == FOUNDRY {
        all.push((FOUNDRY.into(), "Microsoft Foundry (settings file)".into()));
    }
    let own = s.many("custom_providers");
    all.extend(
        own.map(|(code, one)| (code.clone(), one["name"].as_str().unwrap_or("").to_owned())),
    );
    all
}

/// A provider of the user's own: gives its code. The address is checked first.
pub fn add(s: &mut Settings, name: &str, base: &str) -> Result<String, Trouble> {
    let code = (1..1000)
        .map(|n| format!("custom-{n}"))
        .find(|code| s.get("custom_providers")[code].is_null())
        .unwrap_or_default();
    let base = endpoint(&code, base)?;
    let name: String = name.squash().chars().take(40).collect();
    let name = if name.is_empty() {
        "My provider".to_owned()
    } else {
        name
    };
    s.put_of("custom_providers", &code, json!({ "name": name }));
    s.put_of("cloud_endpoints", &code, base);
    Ok(code)
}

/// Forget one that the user has added, with its key.
pub fn drop(s: &mut Settings, code: &str) {
    if let Ok(base) = address(s, code) {
        _ = keys::remove(code, &base);
    }
    for name in ["custom_providers", "cloud_endpoints", "cloud_models"] {
        s.drop_of(name, code);
    }
}

pub fn address(s: &Settings, code: &str) -> Result<String, Trouble> {
    endpoint(code, s.of("cloud_endpoints", code))
}

pub fn model(s: &Settings, code: &str) -> String {
    match s.of("cloud_models", code) {
        "" => recommended(code).to_owned(),
        one => one.to_owned(),
    }
}

/// Whether there is a key for it on this PC, or it needs none.
pub fn keyed(s: &Settings, code: &str) -> bool {
    address(s, code).is_ok_and(|base| matches!(keys::key(code, &base), Ok(Some(_))))
}

/// Whether tasks could go there right now.
pub fn ready(s: &Settings, code: &str) -> bool {
    provider(code).is_some() && valid_model(&model(s, code)) && keyed(s, code)
}

/// What is still missing, in a sentence. "" when nothing is.
pub fn why_not(s: &Settings, plan: Plan, code: &str) -> String {
    if ready(s, plan.target(code)) {
        return String::new();
    }
    match plan {
        Plan::Paid if there() => "Connect your account first.".into(),
        Plan::Paid => format!("{} Please choose another way for now.", office::CLOSED),
        Plan::Local if !s.of("cloud_endpoints", "local").is_empty() => {
            "Choose a model first.".into()
        }
        Plan::Local => "No model server was found on this PC.".into(),
        Plan::Key if keyed(s, code) => "Choose a model first.".into(),
        Plan::Key => format!("{} still needs your key.", named(s, code)),
    }
}

// ---- a model on this PC

/// The model servers that run on this PC. Only this PC is asked.
pub fn servers() -> Vec<Home> {
    let look = |(name, port): (&str, u16)| {
        let models = models_at(port)?;
        Some(Home {
            name: name.to_owned(),
            base: format!("http://127.0.0.1:{port}/v1"),
            models,
        })
    };
    let asked: Vec<_> = HOMES
        .into_iter()
        .map(|one| std::thread::spawn(move || look(one)))
        .collect();
    asked
        .into_iter()
        .filter_map(|one| one.join().ok().flatten())
        .collect()
}

/// The models of a server on this PC. None: nobody answers there, or something else does.
fn models_at(port: u16) -> Option<Vec<String>> {
    let place = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut line = TcpStream::connect_timeout(&place, Duration::from_millis(300)).ok()?;
    let wait = Some(Duration::from_secs(3));
    line.set_read_timeout(wait).ok()?;
    line.set_write_timeout(wait).ok()?;
    let ask = format!(
        "GET /v1/models HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\nAccept: application/json\r\n\r\n"
    );
    line.write_all(ask.as_bytes()).ok()?;
    let mut answer = Vec::new();
    line.take(500_000).read_to_end(&mut answer).ok()?;
    models_in(&answer)
}

fn models_in(answer: &[u8]) -> Option<Vec<String>> {
    let text = String::from_utf8_lossy(answer);
    let (head, body) = text.split_once("\r\n\r\n")?;
    if !re!(r"HTTP/1\.\d 200\b").starts(head) {
        return None;
    }
    // In pieces, each with its length before it, or as a whole
    let body = body.get(body.find('{')?..=body.rfind('}')?)?;
    let body = re!(r"\r\n[0-9a-fA-F]+\r\n").sub("", body);
    let all: Value = serde_json::from_str(&body).ok()?;
    let rows = all["data"].as_array().cloned().unwrap_or_default();
    Some(
        rows.iter()
            .filter_map(|one| one["id"].as_str())
            .filter(|id| valid_model(id) && !re!("embed|rerank|whisper|tts", "i").has(id))
            .map(str::to_owned)
            .collect(),
    )
}

/// The one of these that most likely sees pictures. The eye test tells for sure.
pub fn likely(models: &[String]) -> &str {
    let sees = re!(
        r"vl|vision|llava|gemma-?[34]|pixtral|minicpm-?v|mistral-small3|llama4|omni|ui-",
        "i"
    );
    let mut best: Option<(&str, (bool, std::cmp::Reverse<usize>))> = None;
    for one in models {
        let worth = (sees.has(one), std::cmp::Reverse(one.size()));
        if best.is_none_or(|before| worth > before.1) {
            best = Some((one, worth));
        }
    }
    best.map_or("", |one| one.0)
}

// ---- to use one

/// What leaves this PC with it, in plain words.
pub fn what_goes(s: &Settings, code: &str) -> String {
    let host = re!(r"^\w+://|[:/].*$").sub("", s.of("cloud_endpoints", code));
    if code == "local" || at_home(&host) {
        return "Everything stays at home: your words and pictures of the window in front go only to the model on your own PC or network.".into();
    }
    if code == BEHIND {
        return "For each task your words, the names of what is on the screen and, when needed, a picture of the window in front go through our server to the AI of Fireworks. \
                Your voice goes to Sarvam AI in India the same way, when this PC has no speech model. We keep only how much it was. Passwords are left out."
            .into();
    }
    format!(
        "For each task your words, the names of what is on the screen and, when needed, a picture of the window in front go to {}. Passwords are left out. They may charge you for it.",
        named(s, code)
    )
}

impl Desk {
    /// From now on this one gets the tasks. Called only after the user has seen `what_goes` and agreed.
    pub fn use_plan(&mut self, plan: Plan, code: &str) {
        let code = plan.target(code).to_owned();
        let s = &mut self.s;
        let model = model(s, &code);
        s.put("plan", plan.name());
        s.put("cloud_mode", "Cloud");
        s.put("cloud_provider", code.as_str());
        s.put_of("cloud_models", &code, model);
        for (name, on) in [
            ("private", false),
            ("redact_typing", false),
            ("allow_drive", true),
            ("benchmark_planner", false),
            ("gemini_auto_drive", true),
            ("gemini_auto_voice", true),
            ("gemini_continuous", true),
        ] {
            s.put(name, on);
        }
        s.put(&format!("{code}_direct_tasks"), true);
        let was = s.text("ear_server").to_owned();
        if plan == Plan::Paid && was != office::NAME {
            // Its credits also pay for the ear, on a PC that has none of its own
            s.put("ear_server", office::NAME);
            s.put("ear_before", was.as_str());
        } else if plan != Plan::Paid && was == office::NAME {
            let before = s.take("ear_before").unwrap_or_else(|| "".into());
            s.put("ear_server", before);
        }
        self.listener.provider = code; // the ear on this PC stays the same
        self.save();
        self.mode_changed();
        if self.s.text("ear_server") != was {
            self.listen_again();
        }
    }
}

// ---- what the eye test found

/// How this model sees: "pixels", "norm1000" or "none". "" when nobody has tested it yet.
pub fn sight(s: &Settings, code: &str) -> String {
    let model = model(s, code);
    match s.of("sight", &format!("{code}|{model}")) {
        // Tested here (2026-12-26), so that no customer has to
        "" if model == recommended(BEHIND) => "pixels".into(),
        way => way.to_owned(),
    }
}

pub fn seen(s: &mut Settings, code: &str, way: &str) {
    let name = format!("{code}|{}", model(s, code));
    s.put_of("sight", &name, way);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_of_servers_are_read() {
        let whole = b"HTTP/1.1 200 OK\r\nA: b\r\n\r\n{\"data\": [{\"id\": \"qwen3-vl:8b\"}, {\"id\": \"nomic-embed\"}, {\"id\": \"a b\"}, {}]}";
        assert_eq!(models_in(whole), Some(vec!["qwen3-vl:8b".to_owned()]));
        let pieces =
            b"HTTP/1.1 200 OK\r\n\r\n15\r\n{\"data\": [{\"id\": \"one\r\n5\r\n\"}]}\r\n0\r\n\r\n";
        assert_eq!(models_in(pieces), Some(vec!["one".to_owned()]));
        assert_eq!(models_in(b"HTTP/1.1 404 No\r\n\r\n{}"), None);
        assert_eq!(models_in(b"SSH-2.0"), None);
    }
}
