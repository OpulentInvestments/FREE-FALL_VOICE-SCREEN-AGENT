//! The name of the product stands in one place, `productName` in src-tauri/tauri.conf.json. The installer reads it there as well.

fn main() {
    let file = "../../src-tauri/tauri.conf.json";
    println!("cargo:rerun-if-changed={file}");
    let text = std::fs::read_to_string(file).expect("tauri.conf.json is there");
    let config: serde_json::Value = serde_json::from_str(&text).expect("tauri.conf.json is JSON");
    let name = config["productName"]
        .as_str()
        .expect("the product has a name");
    println!("cargo:rustc-env=PRODUCT={name}");
}
