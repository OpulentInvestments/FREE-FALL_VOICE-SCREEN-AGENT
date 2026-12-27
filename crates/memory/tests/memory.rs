//! What is remembered, refused, found again and forgotten, held against the Python app. See migration/groups/memory.py.

use serde_json::{Value, json};
use xenode_fixtures::Fixtures;
use xenode_memory::{self as memory, Data, Kind, habits};

fn texts(value: &Value) -> Vec<String> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

/// Put into the files what lies there at the beginning.
fn begin(data: &Value, words: &Value) {
    let folder = xenode_home::folder();
    std::fs::create_dir_all(&folder).expect("a folder");
    for name in ["memory.json", "memory.bak"] {
        std::fs::write(folder.join(name), data.to_string()).expect("written");
    }
    for name in ["words.txt", "words.bak"] {
        std::fs::write(folder.join(name), texts(words).join("\n")).expect("written");
    }
}

fn now() -> Value {
    let Data {
        facts,
        commands,
        learned,
    } = memory::load();
    let commands: serde_json::Map<String, Value> =
        commands.into_iter().map(|(a, b)| (a, b.into())).collect();
    json!([{"facts": facts, "commands": commands, "learned": learned}, memory::words()])
}

fn kind(name: &str) -> Kind {
    match name {
        "fact" => Kind::Fact,
        "learned" => Kind::Learned,
        "command" => Kind::Command,
        _ => Kind::Word,
    }
}

#[test]
fn memory_is_the_same() {
    let own = std::env::temp_dir().join(format!("xenode-memory-{}", std::process::id()));
    xenode_home::live_in(&own);
    let all = Fixtures::read("memory");
    all.check("memory.secret", |c| json!(memory::secret(c.text(0))));
    all.check("memory.meaning", |c| json!(memory::meaning(c.text(0))));
    all.check(
        "memory.content",
        |c| json!({"$set": memory::content(c.text(0))}),
    );
    all.check("habits.private", |c| json!(habits::private(c.text(0))));
    let with = |c: &xenode_fixtures::Call, then: &dyn Fn(&[Value]) -> Value| {
        begin(&c.args()[0], &c.args()[1]);
        let result = then(&c.args()[2..]);
        json!([result, now()])
    };
    all.check("memory.add", |c| {
        with(c, &|args| {
            let values = texts(&json!(args[1..]));
            let values: Vec<&str> = values.iter().map(String::as_str).collect();
            json!(memory::add(kind(args[0].as_str().unwrap_or("")), &values))
        })
    });
    all.check("memory.matches", |c| {
        with(c, &|args| {
            let found = memory::matches(args[0].as_str().unwrap_or(""));
            found
                .into_iter()
                .map(|(kind, text)| json!([kind.name(), text]))
                .collect()
        })
    });
    all.check("memory.drop", |c| {
        with(c, &|args| {
            json!(memory::drop(args[0].as_str().unwrap_or("")))
        })
    });
    all.check("memory.lines", |c| {
        with(c, &|args| {
            json!(memory::lines(args[0].as_str().unwrap_or("")))
        })
    });
    all.check("memory.known", |c| {
        with(c, &|args| {
            let number = |n: usize| args[n].as_u64().unwrap_or(0) as usize;
            json!(memory::known(
                args[0].as_str().unwrap_or(""),
                number(1),
                number(2)
            ))
        })
    });
    all.check("memory.tidy", |c| with(c, &|_| json!(memory::tidy())));
    all.over();
    std::fs::remove_dir_all(&own).expect("removed");
}
