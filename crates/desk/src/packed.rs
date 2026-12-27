//! What an installer can take along, and this PC may lack. The table stands in src-tauri/parts.json: whoever packs the installer reads the same.

use crate::{Desk, parts::part};
use serde_json::Value;

/// The parts that are not on this PC: the name of each one, and what is different without it.
pub fn lacks() -> Vec<(String, String)> {
    let all: Value =
        serde_json::from_str(include_str!("../../../src-tauri/parts.json")).unwrap_or_default();
    let mut found = Vec::new();
    for one in all.as_array().into_iter().flatten() {
        let there = one["files"].as_array().into_iter().flatten().all(|line| {
            let name = line.as_str().or(line["to"].as_str()).unwrap_or("");
            match name.split_once('*') {
                // Of several files of one kind it is enough that their folder is there
                Some((folder, _)) => {
                    let folder = folder.rsplit_once('/').map_or("", |(folder, _)| folder);
                    part(folder).is_some()
                }
                None => part(name).is_some(),
            }
        });
        let (name, without) = (
            one["part"].as_str().unwrap_or(""),
            one["without"].as_str().unwrap_or(""),
        );
        if !there && !without.is_empty() {
            found.push((name.to_owned(), without.to_owned()));
        }
    }
    found
}

impl Desk {
    /// Say in the messages and in the log what this PC lacks, for whoever wonders why something does not work.
    pub fn tell_lacks(&mut self) {
        let lacks = lacks();
        for (name, without) in &lacks {
            self.keep_message(&format!("Not on this PC: {name}. {without}"));
        }
        if !lacks.is_empty() {
            let names: Vec<&str> = lacks.iter().map(|one| one.0.as_str()).collect();
            self.write_log("LACKS", &names.join(", "), "");
        }
    }
}
