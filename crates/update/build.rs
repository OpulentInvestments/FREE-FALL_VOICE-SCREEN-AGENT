//! Whose signature counts stands in src-tauri/update.pub, and what the product is called among all others in src-tauri/tauri.conf.json.

use base64::{Engine, engine::general_purpose::STANDARD};

const KEY: &str = "../../src-tauri/update.pub";
const ABOUT: &str = "../../src-tauri/tauri.conf.json";

fn main() {
    println!("cargo:rerun-if-changed={KEY}");
    println!("cargo:rerun-if-changed={ABOUT}");
    let text = std::fs::read_to_string(KEY).unwrap_or_default();
    let mut lines = text.lines().map(str::trim);
    let key = lines
        .find(|line| !line.is_empty() && !line.starts_with('#'))
        .unwrap_or_default();
    let good = key.is_empty() || STANDARD.decode(key).is_ok_and(|key| key.len() == 32);
    assert!(
        good,
        "update.pub holds no public key: see src-tauri/README.md"
    );
    println!("cargo:rustc-env=UPDATE_KEY={key}");
    let text = std::fs::read_to_string(ABOUT).expect("tauri.conf.json is there");
    let about: serde_json::Value = serde_json::from_str(&text).expect("tauri.conf.json is JSON");
    let product = about["identifier"]
        .as_str()
        .expect("the product has a mark");
    println!("cargo:rustc-env=UPDATE_PRODUCT={product}");
}
