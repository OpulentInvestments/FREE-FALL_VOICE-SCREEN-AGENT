//! The name of the product. It is set in src-tauri/tauri.conf.json and nowhere else.
//!
//! The texts of this app keep the name of the Python app, “Freefall”, as a mark, so that they can be compared with it word by word. Whoever
//! shows one puts the real name in with `own`. The name that the ear reacts to is another thing: that is `called::FREEFALL`, because the
//! patterns for it have been measured with it.

use std::borrow::Cow;
use xenode_py::re;

pub const PRODUCT: &str = env!("PRODUCT");

/// The mark in the texts.
const MARK: &str = "Freefall";

/// A text with the name of the product. What is said to wake it up stays: “Hey Freefall”, and the name alone in quotation marks.
pub fn own(text: &str) -> Cow<'_, str> {
    if !text.contains(MARK) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len() + 8);
    let mut rest = text;
    while let Some(at) = rest.find(MARK) {
        let (before, after) = (&rest[..at], &rest[at + MARK.len()..]);
        out.push_str(before);
        let spoken = before.ends_with("Hey ") || before.ends_with('“') && after.starts_with('”');
        out.push_str(if spoken { MARK } else { PRODUCT });
        rest = after;
    }
    out.push_str(rest);
    Cow::Owned(out)
}

/// What was said, with the product called by the name that the fixed commands know: “close Xenode Ease” is “close Freefall”.
pub fn heard(text: &str) -> Cow<'_, str> {
    let mut words = PRODUCT.split_whitespace();
    let first = words.next().unwrap_or("").to_lowercase();
    let rest: Vec<String> = words.map(str::to_lowercase).collect();
    if first.is_empty() || first == MARK.to_lowercase() || !text.to_lowercase().contains(&first) {
        return Cow::Borrowed(text);
    }
    let tail = if rest.is_empty() {
        String::new()
    } else {
        format!(r"(?:\s+{})?", rest.join(r"\s+"))
    };
    let pattern = re::Re::of(&format!(r"\b{first}{tail}\b"), "i");
    Cow::Owned(pattern.sub(MARK, text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_is_put_in() {
        assert_eq!(own("Meet Freefall"), format!("Meet {PRODUCT}"));
        assert_eq!(
            own("Say “Hey Freefall”. “Freefall” always works."),
            "Say “Hey Freefall”. “Freefall” always works."
        );
        assert_eq!(
            own("Quit Freefall, please"),
            format!("Quit {PRODUCT}, please")
        );
        assert_eq!(own("nothing"), "nothing");
    }

    #[test]
    fn the_product_can_be_named() {
        assert_eq!(heard(&format!("close {PRODUCT}")), "close Freefall");
        assert_eq!(heard("open my mail"), "open my mail");
    }
}
