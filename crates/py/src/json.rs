//! `json.dumps`, to the letter. The providers keep what was sent before for a fiftieth of the price, and the log is
//! read by scripts, so a space more or less matters.

use std::fmt::Write;

use serde_json::Value;

use crate::number;

#[derive(Clone, Copy)]
pub struct Style<'a> {
    /// `ensure_ascii`
    pub ascii: bool,
    /// `separators`
    pub between: &'a str,
    pub colon: &'a str,
    pub indent: Option<usize>,
    /// `sort_keys`
    pub sorted: bool,
}

/// What `json.dumps(value)` does when nothing else is said.
pub const PLAIN: Style = Style {
    ascii: true,
    between: ", ",
    colon: ": ",
    indent: None,
    sorted: false,
};

/// `json.dumps(value, ensure_ascii=False)`
pub const LETTERS: Style = Style {
    ascii: false,
    ..PLAIN
};

/// `json.dumps(value, separators=(",", ":"))`
pub const TIGHT: Style = Style {
    between: ",",
    colon: ":",
    ..PLAIN
};

pub fn dumps(value: &Value, style: Style) -> String {
    let mut out = String::new();
    write(value, style, 0, &mut out);
    out
}

/// `json.dumps(value)`
pub fn plain(value: &Value) -> String {
    dumps(value, PLAIN)
}

/// One text in its signs, as `json.dumps` writes it.
pub fn quoted(text: &str, ascii: bool, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => *out += "\\\"",
            '\\' => *out += "\\\\",
            '\n' => *out += "\\n",
            '\r' => *out += "\\r",
            '\t' => *out += "\\t",
            '\x08' => *out += "\\b",
            '\x0c' => *out += "\\f",
            c if (c as u32) < 0x20 || ascii && !(' '..='~').contains(&c) => {
                let mut units = [0; 2];
                for unit in c.encode_utf16(&mut units) {
                    let _ = write!(out, "\\u{unit:04x}");
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn line(style: Style, deep: usize, out: &mut String) {
    if let Some(indent) = style.indent {
        out.push('\n');
        out.extend(std::iter::repeat_n(' ', indent * deep));
    }
}

fn write(value: &Value, style: Style, deep: usize, out: &mut String) {
    let between = if style.indent.is_some() {
        style.between.trim_end()
    } else {
        style.between
    };
    match value {
        Value::Null => *out += "null",
        Value::Bool(yes) => *out += if *yes { "true" } else { "false" },
        Value::Number(n) => match n.as_f64().filter(|_| n.is_f64()) {
            Some(x) => *out += &number::repr(x),
            None => {
                let _ = write!(out, "{n}");
            }
        },
        Value::String(text) => quoted(text, style.ascii, out),
        Value::Array(all) if all.is_empty() => *out += "[]",
        Value::Array(all) => {
            out.push('[');
            for (n, one) in all.iter().enumerate() {
                if n > 0 {
                    *out += between;
                }
                line(style, deep + 1, out);
                write(one, style, deep + 1, out);
            }
            line(style, deep, out);
            out.push(']');
        }
        Value::Object(all) if all.is_empty() => *out += "{}",
        Value::Object(all) => {
            let mut keys: Vec<_> = all.iter().collect();
            if style.sorted {
                keys.sort_by_key(|(k, _)| *k);
            }
            out.push('{');
            for (n, (key, one)) in keys.into_iter().enumerate() {
                if n > 0 {
                    *out += between;
                }
                line(style, deep + 1, out);
                quoted(key, style.ascii, out);
                *out += style.colon;
                write(one, style, deep + 1, out);
            }
            line(style, deep, out);
            out.push('}');
        }
    }
}
