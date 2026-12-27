//! Holds Rust against what the Python app did with the same input. The files are written by migration/record.py.
//! A case that is different stays visible: as a failure, or in the list of known differences with its reason.

pub mod pictures;

use std::{cell::RefCell, collections::BTreeMap, fs, path::PathBuf};

use serde_json::Value;

/// One call of a Python function: what it got, and what came of it.
pub struct Call<'a>(&'a Value);

impl<'a> Call<'a> {
    /// The argument at this place, or with this name.
    pub fn arg(&self, at: usize, name: &str) -> &'a Value {
        self.0["args"]
            .get(at)
            .or_else(|| self.0["more"].get(name))
            .unwrap_or(&Value::Null)
    }
    pub fn text(&self, at: usize) -> &'a str {
        self.0["args"][at].as_str().unwrap_or_default()
    }
    pub fn named(&self, name: &str) -> &'a Value {
        &self.0["more"][name]
    }
    pub fn state(&self) -> &'a Value {
        &self.0["state"]
    }
    pub fn args(&self) -> &'a [Value] {
        self.0["args"].as_array().map_or(&[], |all| all)
    }
    pub fn result(&self) -> &'a Value {
        &self.0["result"]
    }
}

struct Line {
    name: String,
    cases: usize,
    different: Vec<String>,
    known: usize,
}

pub struct Fixtures {
    group: String,
    /// It holds only some of the functions.
    part: bool,
    cases: BTreeMap<String, Vec<Value>>,
    lines: RefCell<Vec<Line>>,
    known: Vec<(&'static str, &'static str, &'static str)>,
}

/// The folder of the repository, and the one that somebody has named.
fn folders() -> (PathBuf, PathBuf) {
    let own = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../migration/fixtures");
    let named = std::env::var("XENODE_FIXTURES").map_or(own.clone(), PathBuf::from);
    (own, named)
}

fn file(group: &str) -> PathBuf {
    let (own, folder) = folders();
    let wanted = folder.join(format!("{group}.json"));
    if wanted.exists() {
        wanted
    } else {
        own.join(format!("{group}.json"))
    }
}

impl Fixtures {
    pub fn read(group: &str) -> Fixtures {
        let path = file(group);
        let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        Fixtures {
            group: group.into(),
            part: false,
            cases: serde_json::from_str(&text)
                .unwrap_or_else(|e| panic!("{}: {e}", path.display())),
            lines: RefCell::default(),
            known: vec![],
        }
    }

    /// This group, and every file `more-….json` in which some of the same functions were asked something else: by the tests of the Python app, or
    /// with texts that were made at random. Only the functions whose names begin like this.
    pub fn every(group: &str, starts: &[&str]) -> Vec<Fixtures> {
        let mut all = vec![Fixtures::read(group).only(starts)];
        let there = fs::read_dir(folders().1).into_iter().flatten().flatten();
        let mut names: Vec<String> = there
            .filter_map(|one| one.file_name().into_string().ok())
            .filter_map(|name| Some(name.strip_suffix(".json")?.to_owned()))
            .filter(|name| name.starts_with("more-"))
            .collect();
        names.sort();
        for name in names {
            let mut one = Fixtures::read(&name).only(starts);
            one.part = true;
            if !one.cases.is_empty() {
                all.push(one);
            }
        }
        all
    }

    /// `(function, a part of its input, why)`: a difference that is meant. It is counted and shown, but does not fail.
    pub fn known(mut self, known: &[(&'static str, &'static str, &'static str)]) -> Fixtures {
        self.known = known.to_vec();
        self
    }

    /// Only the functions whose names begin like this, when a file is shared by several tests.
    pub fn only(mut self, starts: &[&str]) -> Fixtures {
        self.cases
            .retain(|name, _| starts.iter().any(|start| name.starts_with(start)));
        self
    }

    /// Whether there are cases for this function.
    pub fn has(&self, name: &str) -> bool {
        self.cases.contains_key(name)
    }

    /// Calls Rust for every case of this function. `rust` gives the result as Python wrote it down.
    pub fn check(&self, name: &str, rust: impl Fn(&Call) -> Value) {
        let Some(cases) = self.cases.get(name) else {
            assert!(self.part, "no cases for {name} in {}", self.group);
            return;
        };
        let mut line = Line {
            name: name.into(),
            cases: 0,
            different: vec![],
            known: 0,
        };
        for case in cases.iter().filter(|case| case.get("error").is_none()) {
            line.cases += 1;
            let got = rust(&Call(case));
            if got == case["result"] || in_order(&got) == in_order(&case["result"]) {
                continue;
            }
            let input = format!(
                "{}{}",
                case["args"],
                case.get("more").map_or(String::new(), |m| format!(" {m}"))
            );
            if self
                .known
                .iter()
                .any(|(function, part, _)| *function == name && input.contains(part))
            {
                line.known += 1;
                continue;
            }
            let short = |text: String| text.chars().take(700).collect::<String>();
            line.different.push(format!(
                "{name}{}\n     Rust   {}\n     Python {}",
                short(input),
                short(got.to_string()),
                short(case["result"].to_string())
            ));
        }
        self.lines.borrow_mut().push(line);
    }

    /// Prints the table and fails when something is different.
    pub fn over(self) {
        let lines = self.lines.into_inner();
        let checked: Vec<_> = lines.iter().map(|l| l.name.as_str()).collect();
        let most = std::env::var("XENODE_SHOW")
            .ok()
            .and_then(|n| n.parse().ok())
            .unwrap_or(6);
        for line in &lines {
            line.different
                .iter()
                .take(most)
                .for_each(|text| println!("{text}"));
        }
        println!(
            "{:<34} {:>7} {:>7} {:>10} {:>6}",
            self.group, "cases", "same", "different", "known"
        );
        for line in &lines {
            let bad = line.different.len();
            println!(
                "{:<34} {:>7} {:>7} {:>10} {:>6}",
                line.name,
                line.cases,
                line.cases - bad - line.known,
                bad,
                line.known
            );
        }
        let left: Vec<_> = self
            .cases
            .keys()
            .filter(|k| !checked.contains(&k.as_str()))
            .collect();
        if !left.is_empty() {
            println!("not checked: {left:?}");
        }
        let bad: usize = lines.iter().map(|l| l.different.len()).sum();
        let all: usize = lines.iter().map(|l| l.cases).sum();
        assert!(all > 0, "no cases");
        assert!(
            bad == 0 && left.is_empty(),
            "{bad} of {all} are different, {} functions not checked",
            left.len()
        );
    }
}

/// The same value with everything that is a set in one order: Python sorts the letters of other languages by their escaped form.
fn in_order(value: &Value) -> Value {
    match value {
        Value::Array(all) => all.iter().map(in_order).collect(),
        Value::Object(all) => {
            let mut all: serde_json::Map<String, Value> = all
                .iter()
                .map(|(name, one)| (name.clone(), in_order(one)))
                .collect();
            if let Some(Value::Array(set)) = all.get_mut("$set") {
                set.sort_by_key(Value::to_string);
            }
            Value::Object(all)
        }
        one => one.clone(),
    }
}

/// What Python wrote as a set, for comparing.
pub fn set<T: Into<Value> + Ord>(all: impl IntoIterator<Item = T>) -> Value {
    let mut all: Vec<T> = all.into_iter().collect();
    all.sort();
    serde_json::json!({ "$set": all.into_iter().map(Into::into).collect::<Vec<Value>>() })
}

/// The SHA-256 of some bytes, in small letters.
pub fn sha256(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(data))
}
