//! Where the app keeps its things, and how files are written so that nothing gets lost.

use serde_json::Value;
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::RwLock,
};
use xenode_mind::product::PRODUCT;
use xenode_py::Re;

/// Another folder, for tests. Nothing of the user is touched then.
static OTHER: RwLock<Option<PathBuf>> = RwLock::new(None);

/// The name of the product as the name of a folder.
pub fn name() -> String {
    PRODUCT
        .chars()
        .filter(|one| one.is_alphanumeric())
        .collect()
}

/// The folder with everything that belongs to the user: settings, memory, words, logs.
pub fn folder() -> PathBuf {
    if let Some(other) = OTHER.read().ok().and_then(|one| one.clone()) {
        return other;
    }
    if let Some(other) = std::env::var_os("XENODE_HOME") {
        return other.into();
    }
    let base = std::env::var_os("LOCALAPPDATA").map_or_else(std::env::temp_dir, PathBuf::from);
    base.join(name())
}

/// From now on everything lies here. For tests, and for a process that was told where.
pub fn live_in(folder: &Path) {
    if let Ok(mut other) = OTHER.write() {
        *other = Some(folder.to_owned());
    }
}

pub fn file(name: &str) -> PathBuf {
    folder().join(name)
}

/// The folder of the program itself.
pub fn beside() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_owned))
        .unwrap_or_default()
}

/// In this file stand other folders in which large parts lie, one on each line: that of the app from before, so that nothing has to be fetched
/// twice.
const ELSEWHERE: &str = "parts.txt";

/// The folders with large parts that are neither beside the program nor among the things of the user.
pub fn elsewhere() -> Vec<PathBuf> {
    let lines = text(&file(ELSEWHERE)).unwrap_or_default();
    lines
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(PathBuf::from)
        .collect()
}

/// From now on parts are looked for in this folder as well.
pub fn look_in(folder: &Path) -> io::Result<()> {
    let mut all = elsewhere();
    if all.iter().any(|one| one == folder) {
        return Ok(());
    }
    all.push(folder.to_owned());
    let lines: Vec<_> = all.iter().map(|one| one.to_string_lossy()).collect();
    write(&file(ELSEWHERE), lines.join("\n").as_bytes())
}

/// Where large parts can be that do not come with the app: beside the program, with the things of the user, or in the folder of the app from
/// before.
pub fn places() -> Vec<PathBuf> {
    [beside(), folder()]
        .into_iter()
        .chain(elsewhere())
        .collect()
}

/// Where such a part is, like “models/reading”. None: it is not on this PC.
pub fn part(name: &str) -> Option<PathBuf> {
    places()
        .into_iter()
        .map(|folder| folder.join(name))
        .find(|place| place.exists())
}

/// Files in which somebody who builds or tests the app keeps keys and addresses. They are never part of the source.
fn notes() -> [PathBuf; 4] {
    let (own, exe) = (folder(), beside());
    [
        exe.join("freefall.env"),
        exe.join(".env.local"),
        own.join("freefall.env"),
        own.join(".env.local"),
    ]
}

/// The text of a file, without the mark that some editors put at its beginning.
pub fn text(file: &Path) -> io::Result<String> {
    let text = fs::read_to_string(file)?;
    Ok(text
        .strip_prefix('\u{feff}')
        .map(str::to_owned)
        .unwrap_or(text))
}

/// A line NAME=value or NAME: value of those files. The environment goes before them.
pub fn setting(name: &str) -> String {
    if let Ok(value) = std::env::var(name) {
        return value.trim().to_owned();
    }
    let line = Re::of(
        &format!(
            r#"(?m)^[ \t]*(?:export[ \t]+)?{}[ \t]*[=:][ \t]*["']?([^\s"'#][^\s"']*)["']?[ \t]*(?:#.*)?$"#,
            xenode_py::re::escape(name)
        ),
        "",
    );
    notes()
        .iter()
        .filter_map(|file| text(file).ok())
        .find_map(|text| line.search(&text).map(|found| found[1].to_owned()))
        .unwrap_or_default()
}

/// The key of a provider from .env.local, such as FIREWORKS_API_KEY=…, for whoever keeps keys there. None: there is none.
pub fn key_in_file(provider: &str) -> Option<String> {
    let line = Re::of(
        &format!(
            r#"(?im)^[ \t]*(?:export[ \t]+)?{}_API(?:_KEY)?[ \t]*[=:][ \t]*["']?([!-~]+?)["']?[ \t]*$"#,
            xenode_py::re::escape(provider)
        ),
        "",
    );
    notes()
        .iter()
        .filter(|file| file.ends_with(".env.local"))
        .filter_map(|file| text(file).ok())
        .find_map(|text| line.search(&text).map(|found| found[1].to_owned()))
}

/// Write a file as a whole: it has either its old content or the new one, also when the PC goes off meanwhile.
pub fn write(file: &Path, content: &[u8]) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut beside = file.as_os_str().to_owned();
    beside.push(format!(".{}.tmp", std::process::id()));
    let beside = PathBuf::from(beside);
    fs::write(&beside, content)?;
    fs::rename(&beside, file).inspect_err(|_| _ = fs::remove_file(&beside))
}

/// The JSON in a file, or in the copy of it from before when it is broken.
pub fn read_json(file: &Path) -> Option<Value> {
    [file.to_owned(), file.with_extension("bak")]
        .iter()
        .find_map(|one| serde_json::from_str(&text(one).ok()?).ok())
}

/// Write JSON. What was there before is kept as a copy, as long as it was in order.
pub fn write_json(file: &Path, value: &Value) -> io::Result<()> {
    let now = serde_json::to_vec_pretty(value)?;
    let good = text(file).is_ok_and(|text| serde_json::from_str::<Value>(&text).is_ok());
    if good {
        _ = fs::copy(file, file.with_extension("bak"));
    }
    write(file, &now)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn files_survive_and_notes_are_read() {
        let own = std::env::temp_dir().join(format!("xenode-home-{}", std::process::id()));
        live_in(&own);
        let place = file("some.json");
        write_json(&place, &json!({"a": 1})).expect("written");
        write_json(&place, &json!({"a": 2})).expect("written");
        assert_eq!(read_json(&place), Some(json!({"a": 2})));
        fs::write(&place, "{ broken").expect("written");
        assert_eq!(
            read_json(&place),
            Some(json!({"a": 1})),
            "the last good one"
        );
        // A broken file never replaces the good copy
        write_json(&place, &json!({"a": 3})).expect("written");
        fs::write(&place, "").expect("written");
        assert_eq!(read_json(&place), Some(json!({"a": 1})));

        let old = own.join("old");
        fs::create_dir_all(old.join("models")).expect("a folder");
        assert_eq!(part("models"), None);
        look_in(&old).expect("written");
        look_in(&old).expect("written");
        assert_eq!(elsewhere(), std::slice::from_ref(&old), "each one once");
        assert_eq!(part("models"), Some(old.join("models")));
        fs::create_dir_all(own.join("models")).expect("a folder");
        assert_eq!(
            part("models"),
            Some(own.join("models")),
            "our own one goes before"
        );

        let notes = "\u{feff}# keys\nexport EXAMPLE_ONE = 'https://a.example'  # note\n\tEXAMPLE_TWO: two\nACME_API_KEY=\"abc-123\"\n";
        fs::write(file(".env.local"), notes).expect("written");
        assert_eq!(setting("EXAMPLE_ONE"), "https://a.example");
        assert_eq!(setting("EXAMPLE_TWO"), "two");
        assert_eq!(setting("EXAMPLE_THREE"), "");
        assert_eq!(key_in_file("acme").as_deref(), Some("abc-123"));
        assert_eq!(key_in_file("other"), None);
        fs::remove_dir_all(&own).expect("removed");
    }
}
