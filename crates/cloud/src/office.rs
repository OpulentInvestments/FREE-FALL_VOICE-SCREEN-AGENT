//! The plan, as this PC sees it: an account with credits instead of keys of one's own.
//!
//! The office keeps the accounts and takes the payments. The gateway passes on what is asked and said, and takes that from the credits. Their
//! two addresses stand in freefall.env or .env.local, and are no part of the source.

use crate::{at_home, keys, providers::PRICES};
use std::collections::BTreeMap;
use xenode_py::{re, url::Url};

/// What the plan is called among the providers and among the ears.
pub const NAME: &str = "freefall";
/// Rupees: what one credit stands for, and what a dollar costs.
pub const CREDIT: f64 = 0.10;
pub const DOLLAR: f64 = 90.0;
/// Credits for a second of speech. These three and the prices are the same in the gateway.
pub const SECOND: f64 = 0.49 / 60.0 / CREDIT;
pub const CLOSED: &str = "The Freefall plan is not open yet.";
pub const AWAY: &str =
    "I can't reach the server with your account right now. Please try again in a moment.";

/// An address from there, or "". Without encryption it may only be on this PC or in the same house.
fn address(name: &str) -> String {
    let text = xenode_home::setting(name).trim_end_matches('/').to_owned();
    let fine = Url::split(&text).is_some_and(|url| {
        let host = url.hostname();
        !host.is_empty()
            && !url.has_user()
            && url.query.is_empty()
            && url.fragment.is_empty()
            && url.port().is_ok_and(|port| port != Some(0))
            && (url.scheme == "https" || url.scheme == "http" && at_home(&host))
    });
    if fine {
        re!(r"(?<=//)localhost(?=[:/]|$)").sub("127.0.0.1", &text)
    } else {
        String::new()
    }
}

pub fn office() -> String {
    address("FREEFALL_OFFICE")
}

pub fn gate() -> String {
    address("FREEFALL_GATE")
}

/// Whether this build offers the plan.
pub fn offered() -> bool {
    matches!(
        xenode_home::setting("FREEFALL_PAID_PLAN")
            .to_lowercase()
            .as_str(),
        "1" | "true" | "yes" | "on"
    )
}

/// Whether the plan can be had with this app.
pub fn there() -> bool {
    !office().is_empty() && !gate().is_empty()
}

/// The key that this PC got when it was connected to an account, or "".
pub fn key() -> String {
    let gate = gate();
    if gate.is_empty() {
        return String::new();
    }
    keys::saved(NAME, &gate).ok().flatten().unwrap_or_default()
}

/// What so much use is worth, in credits. Seconds of speech, and tokens: read, read again from its store, written. A model whose price is not
/// known counts nothing.
pub fn credits(meters: &BTreeMap<String, f64>, model: &str) -> f64 {
    let of = |name: &str| meters.get(name).copied().unwrap_or(0.0);
    let mut worth = of("speech") * SECOND;
    if let Some((_, prices)) = PRICES.iter().find(|one| one.0 == model) {
        let again = of("cached");
        let tokens = [of("input") - again, again, of("output")];
        let sum: f64 = tokens
            .iter()
            .zip(prices)
            .map(|(count, price)| count * price)
            .sum();
        worth += sum / 1e6 * DOLLAR / CREDIT;
    }
    worth
}
