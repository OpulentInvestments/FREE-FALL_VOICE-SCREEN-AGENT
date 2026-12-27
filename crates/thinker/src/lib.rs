//! Who thinks for the app. A question of the task process goes to Codex, which keeps the conversation and asks the model through a small server on
//! this PC. When Codex is not there, or does not answer, the model is asked directly.
//!
//! Everything in here may take a while, so it runs in threads of its own. Nothing here knows the desk.
#![cfg(windows)]

pub mod bridge;
pub mod codex;
pub mod group;
pub mod model;
pub mod server;

pub use codex::{Agent, Lost};
pub use model::{Answer, Ask, Model, Part, Set, Use};

use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::Value;
use std::sync::Arc;
use xenode_lines::guides;
use xenode_py::Str;

/// Whoever thinks: Codex with the conversation, and the model behind it.
#[derive(Clone)]
pub struct Thinker {
    pub model: Arc<Model>,
    pub agent: Arc<Agent>,
}

/// What the model is told for each kind of question.
fn guide(kind: &str, quick: bool) -> &'static str {
    match kind {
        "see" if quick => guides::SEE_QUICK,
        "see" => guides::SEE,
        "check" => guides::REVIEW,
        "scope" => guides::SCOPE,
        "wish" => guides::WISH,
        "proof" => guides::PROOF,
        "explain" => guides::EXPLAIN,
        "read" => guides::DIGEST,
        "page" => guides::PAGE,
        "board" => guides::CHESS_READ,
        _ => guides::GUIDE,
    }
}

impl Thinker {
    /// Answer a question of the task process. It takes a while. `part` is told the answer so far.
    pub fn answer(&self, e: &Value, part: Option<Part>) -> Answer {
        let text = |name: &str| e[name].as_str().unwrap_or("");
        let (kind, effort, said) = (text("use"), text("effort"), text("text").head(codex::MOST));
        let guide = guide(kind, self.model.set().quick);
        if ["read", "page"].contains(&kind) {
            return self.model.read(guide, said, effort);
        }
        let jpeg = STANDARD.decode(text("image")).ok();
        let jpeg = jpeg.filter(|jpeg| !jpeg.is_empty()).map(Arc::new);
        let part = part.filter(|_| kind == "see");
        // Codex is the agent. When it does not work here, the own loop goes on from the same point: each question has all that it needs
        if kind == "see"
            && self.agent.able()
            && let Ok(answer) = self.agent.ask(e, jpeg.clone(), part.clone())
        {
            return answer;
        }
        let ask = Ask {
            guide: guide.into(),
            text: said.into(),
            purpose: Use::Act,
            jpeg,
            effort: effort.into(),
            hands: kind == "see",
            history: vec![],
        };
        self.model.ask(&ask, part)
    }
}
