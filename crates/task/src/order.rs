//! What a task process gets to do.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use xenode_mind::veil::Veil;

/// A task, with all that has to be known for it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Order {
    pub text: String,
    /// The process of the desk. Nothing is ever done in its windows.
    pub own: u32,
    /// The window that the user worked in before they typed something.
    pub focus: isize,
    /// The user's own words, for the AI that sees the screen. Else it is a plain command, and the AI only gets what that cannot do.
    pub sees: bool,
    /// How far an interrupted try of this task got, and what is known about the user.
    pub memo: Value,
    /// A question before everything that sends, pays or deletes.
    pub asks_first: bool,
    /// The picture of the window goes along with every question.
    pub picture_always: bool,
    /// What the eye test of this model found: "pixels", "norm1000" or "none".
    pub sight: String,
    /// A click waits until the drawn pointer has arrived.
    pub flight: bool,
    /// What the user has read out for a field, by its mark. It may be told nowhere.
    pub veil: Veil,
    /// Who thinks, for the log.
    pub model: String,
    /// Places, times and kinds are noted in logs/runs. No words.
    pub log: bool,
    /// Something that Windows does alone. No AI, no picture, nothing leaves this PC.
    pub step: Option<Step>,
}

/// One step that needs no AI.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Step {
    /// "press", "note", "add", "point", "drag", "roll", …
    pub kind: String,
    pub arg: String,
    /// What this kind needs beside that. It may be a secret.
    #[serde(flatten)]
    pub more: Map<String, Value>,
}

impl std::fmt::Debug for Step {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Step({})", self.kind)
    }
}
