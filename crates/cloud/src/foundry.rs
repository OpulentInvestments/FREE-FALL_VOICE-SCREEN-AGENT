//! Microsoft Foundry, signed in with the .env file of an existing project. The file is read when a request is made. Nothing from it is copied,
//! shown or logged except the endpoint and the name of the deployment.

use crate::{Trouble, error::NO_ACCESS, exchange::agent, http, line::Line};
use serde_json::Value;
use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError, RwLock},
    time::{Duration, Instant},
};
use xenode_py::{re, url::urlencode};

const NAMES: [&str; 5] = [
    "AZURE_TENANT_ID",
    "AZURE_CLIENT_ID",
    "AZURE_CLIENT_SECRET",
    "AZURE_OPENAI_ENDPOINT",
    "AZURE_OPENAI_DEPLOYMENT_LUNA",
];

/// The file that the user has chosen. The settings tell it.
static CHOSEN: RwLock<Option<PathBuf>> = RwLock::new(None);

pub fn choose(file: Option<PathBuf>) {
    if let Ok(mut now) = CHOSEN.write() {
        *now = file;
    }
}

#[derive(Clone)]
pub struct Config {
    pub tenant: String,
    pub client: String,
    pub secret: String,
    pub model: String,
    pub base: String,
}

/// What the user hears. `why` is for whoever sets it up again: it names what is missing, never a value.
fn gone(why: &str) -> Trouble {
    Trouble::new(NO_ACCESS, "no_key").detail(why)
}

/// The settings in the chosen file, or in this one.
pub fn config(file: Option<&Path>) -> Result<Config, Trouble> {
    let chosen = CHOSEN.read().ok().and_then(|one| one.clone());
    let file = file
        .map(Path::to_owned)
        .or(chosen)
        .ok_or_else(|| gone("Choose the .env file that holds the Foundry settings."))?;
    let text =
        xenode_home::text(&file).map_err(|_| gone("The Foundry .env file could not be read."))?;
    let mut found: HashMap<String, String> = HashMap::new();
    for line in re!(r"(?m)^[ \t]*(?:export[ \t]+)?(\w+)[ \t]*=[ \t]*(.*?)[ \t]*$").iter(&text) {
        found.insert(
            line[1].to_owned(),
            line[2].trim_matches(['"', '\'']).to_owned(),
        );
    }
    let missing: Vec<&str> = NAMES
        .into_iter()
        .filter(|name| found.get(*name).is_none_or(String::is_empty))
        .collect();
    if !missing.is_empty() {
        return Err(gone(&format!(
            "The Foundry .env file is missing {}.",
            missing.join(", ")
        )));
    }
    let [tenant, client, secret, place, model] =
        NAMES.map(|name| found.remove(name).unwrap_or_default());
    if !re!(r"[0-9a-fA-F-]{36}").is(&tenant) {
        return Err(gone("AZURE_TENANT_ID is not a tenant ID."));
    }
    Ok(Config {
        tenant,
        client,
        secret,
        model,
        base: format!("{}/openai/v1", place.trim_end_matches('/')),
    })
}

// ---- signing in

const SCOPE: &str = "https://cognitiveservices.azure.com/.default";

/// A short-lived token, kept in the memory of this process only.
struct Token {
    value: String,
    until: Instant,
    file: Option<PathBuf>,
}

static TOKEN: Mutex<Option<Token>> = Mutex::new(None);

/// The token was refused: the next question signs in again.
pub fn forget() {
    *TOKEN.lock().unwrap_or_else(PoisonError::into_inner) = None;
}

/// Sign in anew some minutes before it has to be, so that nobody waits for that while they want something. The old token counts until then.
pub fn renew() {
    let soon = |one: &Token| {
        one.until
            .saturating_duration_since(Instant::now())
            .as_secs()
            < 900
    };
    if TOKEN
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .is_some_and(soon)
    {
        _ = token(true);
    }
}

pub fn token(anew: bool) -> Result<String, Trouble> {
    let file = CHOSEN.read().ok().and_then(|one| one.clone());
    let mut kept = TOKEN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(one) = kept
        .as_ref()
        .filter(|one| one.file == file && Instant::now() < one.until && !anew)
    {
        return Ok(one.value.clone());
    }
    let values = config(None)?;
    let form = urlencode(&[
        ("client_id", values.client.as_str()),
        ("client_secret", values.secret.as_str()),
        ("scope", SCOPE),
        ("grant_type", "client_credentials"),
    ]);
    let ask = || -> io::Result<(u16, Vec<u8>)> {
        let host = "login.microsoftonline.com";
        let mut line = Line::connect(host, true, Duration::from_secs(15))?;
        let headers = [
            ("Content-Type", "application/x-www-form-urlencoded"),
            ("User-Agent", &agent()),
        ];
        let path = format!("/{}/oauth2/v2.0/token", values.tenant);
        http::ask(
            &mut line,
            "POST",
            host,
            &path,
            &headers,
            Some(form.as_bytes()),
        )?;
        let mut reply = http::answer(&mut line, false)?;
        let raw = reply.read(&mut line, 65536)?;
        Ok((reply.status, raw))
    };
    let odd = || {
        Trouble::new(
            "The Microsoft sign-in did not answer as expected.",
            "bad_json",
        )
    };
    let (status, raw) = ask().map_err(|_| Trouble {
        lost: true,
        ..Trouble::new("There is no internet at the moment.", "network")
    })?;
    match status {
        200..=299 => {}
        429 | 500.. => {
            return Err(Trouble {
                http: Some(status),
                ..Trouble::new(
                    "The Microsoft sign-in is too busy at the moment.",
                    "overloaded",
                )
            });
        }
        0..400 => {
            return Err(Trouble::new(
                "The Microsoft sign-in was sent somewhere else.",
                "bad_json",
            ));
        }
        _ => {
            return Err(gone(
                "Microsoft sign-in failed. Check the Foundry .env file.",
            ));
        }
    }
    // A hotel's Wi-Fi answers with a page of its own
    let result: Value = serde_json::from_slice(&raw).map_err(|_| odd())?;
    let value = result["access_token"].as_str().ok_or_else(odd)?.to_owned();
    let life = result["expires_in"].as_u64().or(result["expires_in"]
        .as_str()
        .and_then(|one| one.parse().ok()));
    *kept = Some(Token {
        value: value.clone(),
        until: Instant::now()
            + Duration::from_secs(life.unwrap_or(600).saturating_sub(300).max(60)),
        file,
    });
    Ok(value)
}
