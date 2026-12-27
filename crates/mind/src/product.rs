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
/// The same word when the user has said it. It gets its shape back when it is shown.
const KEPT: &str = "Free\u{2060}fall";

/// A text with the name of the product. What is said to wake it up stays: “Hey Freefall”, and the name alone in quotation marks.
pub fn own(text: &str) -> Cow<'_, str> {
    if !text.contains(MARK) {
        return plain(text);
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
    Cow::Owned(plain(&out).into_owned())
}

/// The same text, with the mark instead of the name.
pub fn plain(text: &str) -> Cow<'_, str> {
    if text.contains(KEPT) {
        Cow::Owned(text.replace(KEPT, MARK))
    } else {
        Cow::Borrowed(text)
    }
}

/// Words of the user, inside of a text that is shown: a “Freefall” in them is their own, such as a film, and stays.
pub fn theirs(text: &str) -> String {
    text.replace(MARK, KEPT)
}

/// Its name as a pattern.
pub fn pattern() -> String {
    let name: Vec<String> = PRODUCT.split_whitespace().map(re::escape).collect();
    name.join(r"\s+")
}

/// What was said, with the product called by the name that the fixed commands know: “close Xenode Ease” is “close Freefall”. None when its whole
/// name was not said: a part of it may be the name of something else, such as a company or a website.
///
/// Only commands for the app itself may use this. The log, tasks, messages, notes and the AI get the words that were said.
pub fn heard(text: &str) -> Option<String> {
    let name = re::Re::of(&format!(r"(?<!\w){}(?!\w)", pattern()), "i");
    (PRODUCT != MARK && name.has(text)).then(|| name.sub(MARK, text))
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
    fn a_word_of_the_user_stays() {
        let told = format!(
            "Okay: {}. Quit Freefall?",
            theirs("I like the film Freefall")
        );
        assert_eq!(
            own(&told),
            format!("Okay: I like the film Freefall. Quit {PRODUCT}?")
        );
        assert_eq!(
            plain(&told),
            "Okay: I like the film Freefall. Quit Freefall?"
        );
        assert_eq!(own(&theirs("Freefall")), "Freefall");
    }

    #[test]
    fn only_its_whole_name_is_the_product() {
        let named = |text: &str| heard(&text.replace("PRODUCT", PRODUCT));
        assert_eq!(named("close PRODUCT").as_deref(), Some("close Freefall"));
        assert_eq!(
            named("Please restart PRODUCT.").as_deref(),
            Some("Please restart Freefall.")
        );
        assert_eq!(
            heard(&format!("quit {}", PRODUCT.to_lowercase())).as_deref(),
            Some("quit Freefall")
        );
        // Its first word alone is a company, and a website that is worked on every day
        let first = PRODUCT.split_whitespace().next().unwrap_or(PRODUCT);
        for text in [
            "close FIRST",
            "restart FIRST",
            "open FIRST admin panel",
            "what does FIRST Labs do",
            "open my mail",
        ] {
            assert_eq!(heard(&text.replace("FIRST", first)), None, "{text}");
        }
        assert_eq!(heard(&format!("open {PRODUCT}book")), None);
    }
}
