//! Who there is, and at which address. An address is checked before anything goes there.

pub use crate::tables::{FIRST, HOMES, PRICES, PROVIDERS, RECOMMENDED, ROUTERS};
use crate::{Trouble, office};
use serde_json::{Value, json};
use std::{io, path::PathBuf};
use xenode_py::{re, url::Url};

#[derive(Clone, Copy, Debug)]
pub struct Provider {
    pub code: &'static str,
    pub name: &'static str,
    pub base: &'static str,
    pub protocol: &'static str,
    /// It can say which models it has.
    pub discovery: bool,
    /// Its answer is taken word by word, so that the first lines are carried out while the rest is still being written.
    pub streams: bool,
}

/// A provider by its code. Those that the user has added are called “custom-1”: each of these talks like OpenAI, at an address of its own.
pub fn provider(code: &str) -> Option<&'static Provider> {
    let code = if re!(r"custom-\d{1,3}").is(code) {
        "custom"
    } else {
        code
    };
    PROVIDERS.iter().find(|one| one.code == code)
}

pub fn recommended(code: &str) -> &'static str {
    RECOMMENDED
        .iter()
        .find(|one| one.0 == code)
        .map_or("", |one| one.1)
}

/// How this model writes places on the screen. Measured on Groq on 2026-12-22: asked for a 0-1000 scale, Qwen 3.8 still answered in pixels of
/// the image it was sent.
pub fn coordinate_space(provider: &str, model: &str) -> &'static str {
    // GPT-6 Luna did the same on Foundry. The other GPT-6 models are assumed to match
    let pixels = provider == "openai" && model.starts_with("gpt-6")
        || provider == "foundry"
        || provider == "groq" && model.starts_with("qwen/");
    if pixels { "pixels" } else { "norm1000" }
}

/// This PC, or one in the same house. Only there an address without encryption will do.
pub fn at_home(host: &str) -> bool {
    let host = host.to_lowercase();
    let host = host.trim_matches(['[', ']']);
    matches!(host, "localhost" | "::1")
        || re!(r"127\.\d+\.\d+\.\d+|10\.\d+\.\d+\.\d+|192\.168\.\d+\.\d+|172\.(?:1[6-9]|2\d|3[01])\.\d+\.\d+").is(host)
}

/// Whether this one may work without a key: a model at home, or an own provider that wants none.
pub fn keyless(provider: &str, base: &str) -> bool {
    provider == "local" || provider.starts_with("custom") && !base.is_empty()
}

pub fn valid_model(model: &str) -> bool {
    re!(r"[A-Za-z0-9][A-Za-z0-9_./:@-]{0,199}").is(model)
}

/// The address of a provider. `custom`: the one that the user has typed, where everybody has an own one.
pub fn endpoint(code: &str, custom: &str) -> Result<String, Trouble> {
    let spec = provider(code).ok_or_else(|| Trouble::refused("Unknown provider."))?;
    if !spec.base.is_empty() {
        return Ok(spec.base.to_owned());
    }
    if code == office::NAME {
        let base = office::gate();
        return if base.is_empty() {
            Err(Trouble::new(office::CLOSED, "no_plan"))
        } else {
            Ok(base)
        };
    }
    let wrong = || Trouble::refused("Enter a valid HTTPS API base URL.");
    let url = Url::split(custom.trim()).ok_or_else(wrong)?;
    let port = url.port().map_err(|_| wrong())?;
    let host = url.hostname();
    let path_fits = re!(r"(?:/[a-zA-Z0-9._~-]+)*/?").is(&url.path);
    let own = code == "local" || code.starts_with("custom");
    if own
        && url.scheme == "http"
        && at_home(&host)
        && port != Some(0)
        && !url.has_user()
        && url.query.is_empty()
        && url.fragment.is_empty()
        && path_fits
        && !url.path.contains("..")
    {
        // Windows looks for “localhost” at another address first, and that costs two seconds each time
        let place = re!(r"^localhost(?=:|$)").sub("127.0.0.1", &url.netloc.to_lowercase());
        return Ok(format!("http://{place}{}", url.path.trim_end_matches('/')));
    }
    if code == "local" {
        return Err(Trouble::refused(
            "Enter the address of the model server, such as http://localhost:11434/v1.",
        ));
    }
    if url.scheme != "https"
        || host.is_empty()
        || url.has_user()
        || port == Some(0)
        || !url.query.is_empty()
        || !url.fragment.is_empty()
        || custom.contains('\\')
        || !re!(r"[a-zA-Z0-9.-]+").is(&host)
        || !path_fits
        || url.path.split('/').any(|part| matches!(part, "." | ".."))
    {
        return Err(Trouble::refused(
            "Use an HTTPS API base URL without credentials, query or fragment.",
        ));
    }
    let port = port
        .filter(|one| *one != 443)
        .map_or(String::new(), |one| format!(":{one}"));
    let authority = format!("{}{port}", host.to_lowercase());
    let path = url.path.trim_end_matches('/');
    if matches!(code, "azure" | "foundry")
        && (!re!(r"[a-z0-9-]+\.(?:openai\.azure\.com|services\.ai\.azure\.com)").is(&authority)
            || path != "/openai/v1")
    {
        return Err(Trouble::refused(
            "Use the Azure resource HTTPS base URL ending in /openai/v1.",
        ));
    }
    if code == "alibaba"
        && (!re!(r"(?:[a-z0-9.-]+\.maas|dashscope(?:-[a-z]+)?)\.aliyuncs\.com").is(&authority)
            || path != "/compatible-mode/v1")
    {
        return Err(Trouble::refused(
            "Use the Model Studio HTTPS endpoint ending in /compatible-mode/v1.",
        ));
    }
    if code == "bedrock"
        && (!re!(r"bedrock-runtime\.[a-z0-9-]+\.amazonaws\.com").is(&authority)
            || path != "/openai/v1")
    {
        return Err(Trouble::refused(
            "Use the regional Bedrock Runtime HTTPS endpoint ending in /openai/v1.",
        ));
    }
    Ok(format!("https://{authority}{path}"))
}

// ---- the lists of models, as they were asked for the last time

fn catalog(code: &str) -> PathBuf {
    xenode_home::folder()
        .join("logs")
        .join(format!("cloud-catalog-{code}.json"))
}

pub fn read_catalog(code: &str, base: &str) -> Vec<String> {
    let kept = xenode_home::text(&catalog(code))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .unwrap_or_default();
    if kept["base"] != base {
        return Vec::new();
    }
    let models = kept["models"].as_array().into_iter().flatten();
    models
        .filter_map(|one| one["id"].as_str())
        .filter(|one| valid_model(one))
        .map(str::to_owned)
        .collect()
}

pub fn write_catalog(code: &str, base: &str, models: &[Value]) -> io::Result<()> {
    let text = json!({"base": base, "models": models}).to_string();
    xenode_home::write(&catalog(code), text.as_bytes())
}
