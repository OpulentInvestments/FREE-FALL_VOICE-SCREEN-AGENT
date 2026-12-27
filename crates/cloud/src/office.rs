//! The plan, as this PC sees it: an account with credits instead of keys of one's own.
//!
//! The office keeps the accounts and takes the payments. The gateway passes on what is asked and said, and takes that from the credits. Their
//! two addresses stand in freefall.env or .env.local, and are no part of the source.

use crate::{at_home, exchange::agent, http, keys, line::Line, providers::PRICES};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, io, time::Duration};
use xenode_py::{json::plain, number::sum, re, url::Url};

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
        let sum = sum(tokens
            .iter()
            .zip(prices)
            .map(|(count, price)| count * price));
        worth += sum / 1e6 * DOLLAR / CREDIT;
    }
    worth
}

// ---- what it can be asked

/// Seconds for an answer.
const WAIT: u64 = 12;

/// What the office did not do, in words for the user. `code` is its own word for that: "away" when it did not answer, "not_connected" when it
/// does not know the key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub text: String,
    pub code: String,
}

impl Refused {
    pub fn new(text: &str, code: &str) -> Refused {
        Refused {
            text: text.to_owned(),
            code: code.to_owned(),
        }
    }
}

fn away() -> Refused {
    Refused::new(AWAY, "away")
}

/// `mine`: the key to use. "": without one.
fn ask(what: &str, body: Option<&Value>, mine: &str, how: &str) -> Result<Value, Refused> {
    let base = office();
    if base.is_empty() {
        return Err(Refused::new(CLOSED, "closed"));
    }
    let url = Url::split(&base).ok_or_else(away)?;
    let (agent, bearer) = (agent(), format!("Bearer {mine}"));
    let mut headers = vec![
        ("Accept", "application/json"),
        ("Content-Type", "application/json"),
        ("User-Agent", agent.as_str()),
    ];
    if !mine.is_empty() {
        headers.push(("Authorization", &bearer));
    }
    let data = body.map(|one| plain(one).into_bytes());
    let talk = || -> io::Result<(u16, Vec<u8>)> {
        let mut line = Line::connect(&url.netloc, url.scheme != "http", Duration::from_secs(WAIT))?;
        let path = format!("{}/api/freefall/{what}", url.path);
        http::ask(
            &mut line,
            how,
            &url.netloc,
            &path,
            &headers,
            data.as_deref(),
        )?;
        let mut reply = http::answer(&mut line, false)?;
        let raw = reply.read(&mut line, 1 << 20)?;
        Ok((reply.status, raw))
    };
    let (status, raw) = talk().map_err(|_| away())?;
    let told: Value = serde_json::from_slice(&raw).map_err(|_| away())?;
    if !(200..300).contains(&status) {
        let text = told["error"].as_str().ok_or_else(away)?;
        let code = told["code"]
            .as_str()
            .filter(|one| !one.is_empty())
            .unwrap_or("refused");
        return Err(Refused::new(
            &text.chars().take(300).collect::<String>(),
            code,
        ));
    }
    if told.is_object() {
        Ok(told)
    } else {
        Err(away())
    }
}

fn post(what: &str, body: Value) -> Result<Value, Refused> {
    ask(what, Some(&body), &key(), "POST")
}

/// The address of a page that is to be opened in the browser. Only safe ones are.
pub fn page(told: &Value) -> Result<String, Refused> {
    let url = told["url"].as_str().unwrap_or("");
    let place = Url::split(url).ok_or_else(away)?;
    if place.scheme == "https" || place.scheme == "http" && at_home(&place.hostname()) {
        Ok(url.to_owned())
    } else {
        Err(away())
    }
}

/// A mark of this PC, and its name. The free credits are given once for each PC. Nobody can find out from the mark which PC it is.
fn this_pc() -> (String, String) {
    let name = std::env::var("COMPUTERNAME").unwrap_or_default();
    let mark = machine().unwrap_or_else(|| name.clone());
    let name: String = name.trim().chars().take(60).collect();
    (
        format!("{:x}", Sha256::digest(format!("freefall {mark}"))),
        if name.is_empty() {
            "My PC".into()
        } else {
            name
        },
    )
}

/// What Windows calls this installation of itself.
#[cfg(windows)]
fn machine() -> Option<String> {
    use windows::{
        Win32::System::Registry::{
            HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RRF_SUBKEY_WOW6464KEY, RegGetValueW,
        },
        core::w,
    };
    let mut letters = [0u16; 128];
    let mut many = size_of_val(&letters) as u32;
    // SAFETY: Windows writes at most as many bytes as it is told that there are.
    let done = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!(r"SOFTWARE\Microsoft\Cryptography"),
            w!("MachineGuid"),
            RRF_RT_REG_SZ | RRF_SUBKEY_WOW6464KEY,
            None,
            Some(letters.as_mut_ptr().cast()),
            Some(&mut many),
        )
    };
    let end = letters.iter().position(|one| *one == 0)?;
    done.is_ok()
        .then(|| String::from_utf16_lossy(&letters[..end]))
}

#[cfg(not(windows))]
fn machine() -> Option<String> {
    None
}

/// Asks for a code with which the user connects this PC in the browser: gives its new key, the code, and the page. The key counts only after
/// they have agreed there.
pub fn link() -> Result<[String; 3], Refused> {
    let mut some = [0u8; 32];
    getrandom::fill(&mut some).map_err(|_| away())?;
    let new = format!("ffk_{}", URL_SAFE_NO_PAD.encode(some));
    let (mark, name) = this_pc();
    let body =
        json!({"keyHash": format!("{:x}", Sha256::digest(&new)), "pcHash": mark, "name": name});
    let told = ask("link", Some(&body), "", "POST")?;
    let code = told["code"].as_str().ok_or_else(away)?.to_owned();
    Ok([new, code, page(&told)?])
}

/// Credits, plan, use and offers of the account. `using`: another key than the one that is kept.
pub fn account(using: Option<&str>) -> Result<Value, Refused> {
    ask(
        "account",
        None,
        &using.map_or_else(key, str::to_owned),
        "GET",
    )
}

pub fn redeem(code: &str) -> Result<Value, Refused> {
    post("redeem", json!({ "code": code }))
}

/// The page on which a plan is paid.
pub fn subscribe(plan: &str) -> Result<String, Refused> {
    page(&post("subscribe", json!({ "plan": plan }))?)
}

pub fn top_up(pack: &str) -> Result<String, Refused> {
    page(&post("topup", json!({ "pack": pack }))?)
}

pub fn cancel() -> Result<Value, Refused> {
    post("cancel", json!({}))
}

/// This PC does not belong to the account any more. Its key is forgotten here in any case.
pub fn leave() -> Result<(), Refused> {
    _ = ask("account", None, &key(), "DELETE");
    keys::remove(NAME, &gate()).map_err(|trouble| Refused::new(&trouble.text, trouble.code))
}
