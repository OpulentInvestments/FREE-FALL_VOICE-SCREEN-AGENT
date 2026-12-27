//! Preview the original Windows command language without capturing or posting input.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;
use xenode_ease_lines::{Parsed, parse_line};

use crate::{AppError, ErrorCode};

const MAX_INPUT_BYTES: usize = 64 * 1024;

#[derive(Debug, Deserialize, TS)]
pub struct PreviewRequest {
    pub source: String,
}

#[derive(Debug, PartialEq, Serialize, TS)]
pub struct ParsedLine {
    pub verb: String,
    #[ts(type = "Record<string, unknown>")]
    pub args: Map<String, Value>,
    pub raw: String,
    #[ts(type = "number")]
    pub index: i64,
    pub source: Option<String>,
}

#[derive(Debug, PartialEq, Serialize, TS)]
pub struct InvalidLine {
    pub rejected: bool,
    pub raw: String,
    pub reason: String,
    #[ts(type = "number")]
    pub index: i64,
}

#[derive(Debug, PartialEq, Serialize, TS)]
#[serde(untagged)]
pub enum LineOutcome {
    Parsed(ParsedLine),
    Invalid(InvalidLine),
}

#[derive(Debug, PartialEq, Serialize, TS)]
pub struct PreviewRow {
    pub line: usize,
    pub input: String,
    pub result: Option<LineOutcome>,
}

pub fn preview_line(input: &str, index: i64) -> Option<LineOutcome> {
    match parse_line(input, None, None, index, None, true)? {
        Parsed::Command(command) => Some(LineOutcome::Parsed(ParsedLine {
            verb: command.verb,
            args: command.args,
            raw: command.raw,
            index: command.index,
            source: command.source,
        })),
        Parsed::Rejected(rejected) => Some(LineOutcome::Invalid(InvalidLine {
            rejected: true,
            raw: rejected.raw,
            reason: rejected.reason,
            index: rejected.index,
        })),
    }
}

pub fn preview(source: &str) -> Result<Vec<PreviewRow>, AppError> {
    if source.len() > MAX_INPUT_BYTES {
        return Err(AppError::new(
            ErrorCode::InvalidInput,
            "Command text must be at most 64 KiB.",
        ));
    }
    Ok(source
        .lines()
        .zip(1_i64..)
        .enumerate()
        .map(|(position, (input, index))| PreviewRow {
            line: position + 1,
            input: input.to_owned(),
            result: preview_line(input, index),
        })
        .collect())
}
