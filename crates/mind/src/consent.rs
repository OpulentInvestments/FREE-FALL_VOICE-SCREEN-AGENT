//! The question about cookies that many pages lay over everything else. The answer is the one that gives away least.
//!
//! It is known by its buttons and their places alone, as Windows tells them. Where there is no button that refuses, and where it is not sure that
//! the question is about cookies, nothing is pressed.

use crate::rows::{BUTTON, LINK, Rect, Row, TEXT};
use std::sync::LazyLock;
use xenode_py::{Re, Str, re};

const MORE: &str = "(?:optional|additional|non-?essential|non-?necessary|unnecessary|other|tracking|analytics|marketing)";
const LEAST: &str = "(?:strictly )?(?:necessary|essential|required|mandatory)";
/// These say themselves what they are.
#[rustfmt::skip]
static CLEAR: LazyLock<Re> = LazyLock::new(|| Re::new(&format!("(?:(?:accept|allow|use|keep|only|save) )*(?:the )?{LEAST}(?: cookies)? only|(?:(?:accept|allow|use|keep) )?only (?:(?:accept|allow|use) )?(?:the )?{LEAST}(?: cookies)?|(?:accept|allow|use|keep) (?:the )?{LEAST}(?: cookies)?|(?:reject|decline|refuse|deny)(?: all)?(?: (?:the )?{MORE})? cookies|(?:reject|decline|refuse|deny)(?: all)? {MORE}|continue without (?:accepting|agreeing|consent)|i do not (?:accept|agree|consent)"), "i"));
/// These could be about anything, so it depends on what is around them.
#[rustfmt::skip]
static NO: LazyLock<Re> = LazyLock::new(|| Re::new("(?:no,? )?(?:i )?(?:reject|decline|refuse|deny|disagree)(?: all)?(?: (?:and|&) (?:close|continue))?|no,? (?:thanks|thank you)", "i"));
#[rustfmt::skip]
static YES: LazyLock<Re> = LazyLock::new(|| Re::new("(?:yes,? )?(?:i(?:'m| am)? )?(?:accept|agree|allow|consent)(?: to)?(?: all)?(?: cookies)?(?: (?:and|&) (?:close|continue|proceed))?|ok(?:ay)?|got it|that's ok(?:ay)?", "i"));
#[rustfmt::skip]
static SETTINGS: LazyLock<Re> = LazyLock::new(|| Re::new(r"\bcookies?\b|\bpreference center\b|\bmanage (?:my |your )?(?:preferences|choices|consent)\b", "i"));
#[rustfmt::skip]
static ABOUT: LazyLock<Re> = LazyLock::new(|| Re::new(r"\b(?:cookies?|your privacy|tracking technolog\w+|personal data)\b", "i"));

fn name(row: &Row) -> String {
    let text = re!(",? opens .*$", "i").sub("", &row.title);
    text.replace('’', "'").squash().strip(" .!").to_owned()
}

/// Whether there is no more than that between two places.
fn near([x, y, w, h]: Rect, [l, t, r, d]: Rect, wide: i32, high: i32) -> bool {
    (l - x - w).max(x - l - r) <= wide && (t - y - h).max(y - t - d) <= high
}

/// The button that refuses the cookies, if the page asks about them.
pub fn refusal(rows: &[Row]) -> Option<&Row> {
    let buttons: Vec<&Row> = rows
        .iter()
        .filter(|e| e.is(&[BUTTON, LINK]) && e.enabled && !e.title.bare().is_empty())
        .collect();
    let refuses = |one: &Row| {
        let called = name(one);
        if CLEAR.is(&called) {
            return true;
        }
        if !NO.is(&called) {
            return false;
        }
        let beside: Vec<&&Row> = buttons
            .iter()
            .filter(|e| !std::ptr::eq(**e, one) && near(e.rect, one.rect, 330, 60))
            .collect();
        beside.iter().any(|e| YES.is(&name(e)))
            && (beside.iter().any(|e| SETTINGS.has(&e.title))
                || rows.iter().any(|e| {
                    e.kind == TEXT && ABOUT.has(&e.title) && near(e.rect, one.rect, 60, 260)
                }))
    };
    buttons.iter().find(|one| refuses(one)).copied()
}
