//! Microsoft Foundry, signed in with the .env file of an existing project. The file is read when a request is made. Nothing from it is copied,
//! shown or logged except the endpoint and the name of the deployment.

use crate::{Trouble, error::NO_ACCESS};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::RwLock,
};
use xenode_py::re;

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
