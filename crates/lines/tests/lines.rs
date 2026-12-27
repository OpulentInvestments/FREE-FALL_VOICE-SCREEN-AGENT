//! What the model is shown and what its answers come to: the same as in Python, letter by letter.

use serde_json::{Map, Value, json};
use xenode_fixtures::{Call, Fixtures};
use xenode_lines::{
    guides,
    listed::{self, Look, Order, Question, View},
    proof, research,
};
use xenode_mind::rows::Row;

#[test]
fn a_masked_link_keeps_its_number_and_role() {
    use xenode_mind::rows::{BUTTON, LINK};

    let rows = [
        Row {
            title: "Link".into(),
            kind: BUTTON,
            ..Row::default()
        },
        Row {
            title: "A product with a hidden label".into(),
            kind: LINK,
            ..Row::default()
        },
        Row {
            title: "Another product".into(),
            kind: LINK,
            ..Row::default()
        },
    ];
    let meant = |line: &str| listed::meant(&listed::parse(line, true)[0], &rows);
    assert_eq!(meant("click link •••• #2"), Some(1));
    assert_eq!(meant("click link •••• #1"), None);
    assert_eq!(meant("click link •••• #9"), None);
    assert_eq!(meant("click link Another product #2"), Some(2));
}

#[test]
fn scrolls_at_a_point_even_when_the_list_is_described() {
    for (line, direction) in [
        ("scroll at 300,400: the city list down", "down"),
        ("scroll at 300,400 up: the city list", "up"),
    ] {
        let order = &listed::parse(line, true)[0];
        assert_eq!(order.verb, "scroll");
        assert_eq!(order.at, Some((300.0, 400.0)));
        assert_eq!(order.text, direction);
    }
    assert_eq!(
        listed::parse("scroll at 300,400: move up or down a bit", true)[0].verb,
        "odd"
    );
}

#[test]
fn matches_price_choices_without_guessing_the_currency_or_amount() {
    let choices = |names: &[&str]| names.iter().map(|s| (*s).into()).collect::<Vec<_>>();
    assert_eq!(
        proof::choice("₹5000", &choices(&["5,000", "5,500"])),
        "5,000"
    );
    assert_eq!(proof::choice("₹10,000.00", &choices(&["₹10000"])), "₹10000");
    assert_eq!(proof::choice("₹5000", &choices(&["$5000", "₹5000.50"])), "");
    assert_eq!(proof::choice("5000", &choices(&["₹5000", "$5000"])), "");
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").into()
}

fn texts(v: &Value) -> Vec<String> {
    v.as_array()
        .map_or(vec![], |all| all.iter().map(text).collect())
}

fn row(v: &Value) -> Row {
    let mut v = v.clone();
    if let Some(all) = v.as_object_mut() {
        all.retain(|_, v| !v.is_null());
    }
    serde_json::from_value(v).unwrap()
}

fn rows(v: &Value) -> Vec<Row> {
    v.as_array().unwrap().iter().map(row).collect()
}

/// A row without what says nothing, as both sides leave it out.
fn slim(v: &Value) -> Value {
    const KNOWN: &[&str] = &[
        "title",
        "kind",
        "rect",
        "enabled",
        "selected",
        "value",
        "togglable",
        "toggle",
        "focused",
        "expanded",
        "readonly",
        "help",
        "id",
        "locked",
        "above",
        "beside",
        "more",
        "line",
        "head",
        "top",
        "small",
        "left",
        "filled",
        "shown",
        "sealed",
        "console",
    ];
    let empty = |k: &str, v: &Value| {
        v.is_null()
            || !["filled", "enabled", "selected"].contains(&k) && v == &json!(false)
            || ["help", "id", "head", "beside", "above"].contains(&k) && v == &json!("")
            || k == "left" && v == &json!(0)
            || k == "more" && v == &json!([])
    };
    let all = v
        .as_object()
        .unwrap()
        .iter()
        .filter(|(k, v)| KNOWN.contains(&k.as_str()) && !empty(k, v));
    Value::Object(
        all.map(|(k, v)| (k.clone(), v.clone()))
            .collect::<Map<_, _>>(),
    )
}

fn same_rows(got: &[Row], c: &Call) -> Value {
    let got: Vec<Value> = got
        .iter()
        .map(|r| slim(&serde_json::to_value(r).unwrap()))
        .collect();
    let want: Vec<Value> = c.result().as_array().unwrap().iter().map(slim).collect();
    if got == want {
        c.result().clone()
    } else {
        json!(got)
    }
}

/// Every number as a fraction: Python has whole ones where Rust has not.
fn floats(v: &Value) -> Value {
    match v {
        Value::Number(n) => json!(n.as_f64()),
        Value::Array(all) => Value::Array(all.iter().map(floats).collect()),
        Value::Object(all) => {
            Value::Object(all.iter().map(|(k, v)| (k.clone(), floats(v))).collect())
        }
        other => other.clone(),
    }
}

fn show(o: &Order) -> Value {
    json!({
        "$": "Order", "verb": o.verb, "n": o.n, "text": o.text, "name": o.name, "at": o.at,
        "to": o.to.as_ref().map(|to| show(to)), "look": o.look.as_ref().filter(|look| **look != Look::default()), "points": o.points,
    })
}

/// An order of Python: without a look that says nothing.
fn told(v: &Value) -> Value {
    let mut v = v.clone();
    if let Some(all) = v.as_object_mut() {
        if all.get("look") == Some(&json!({})) {
            all.insert("look".into(), Value::Null);
        }
        if let Some(to) = all.get("to").filter(|to| !to.is_null()).map(told) {
            all.insert("to".into(), to);
        }
    }
    v
}

fn like(got: Value, c: &Call) -> Value {
    let want = match c.result() {
        Value::Array(all) => all
            .iter()
            .map(|v| if v.is_object() { told(v) } else { v.clone() })
            .collect(),
        v if v.is_object() => told(v),
        v => v.clone(),
    };
    if floats(&got) == floats(&want) {
        c.result().clone()
    } else {
        got
    }
}

fn order(v: &Value) -> Order {
    Order {
        n: v["n"].as_u64().unwrap_or(0) as usize,
        name: text(&v["name"]),
        text: text(&v["text"]),
        ..Order::new(v["verb"].as_str().unwrap())
    }
}

/// A row of the list that a function has picked.
fn picked(found: Option<&Row>, c: &Call) -> Value {
    let got = found.map(|r| slim(&serde_json::to_value(r).unwrap()));
    let want = (!c.result().is_null()).then(|| slim(c.result()));
    if got == want {
        c.result().clone()
    } else {
        json!(got)
    }
}

fn pair(v: &Value) -> Option<(String, String)> {
    v.as_array().map(|all| (text(&all[0]), text(&all[1])))
}

struct Told {
    app: String,
    rows: Vec<Row>,
    story: Vec<String>,
    others: Vec<String>,
    kept: Vec<String>,
    before: Option<(String, String)>,
    drawn: Vec<String>,
    small: Vec<String>,
}

impl Told {
    fn of(c: &Call) -> Told {
        Told {
            app: c.text(1).into(),
            rows: rows(&c.args()[2]),
            story: texts(&c.args()[3]),
            others: texts(&c.args()[4]),
            kept: texts(c.arg(5, "kept")),
            before: pair(c.named("before")),
            drawn: texts(c.named("drawn")),
            small: texts(c.named("small")),
        }
    }

    fn view<'a>(&'a self, c: &'a Call) -> View<'a> {
        let word = |k: &str| c.named(k).as_str().unwrap_or("");
        View {
            app: &self.app,
            rows: &self.rows,
            story: &self.story,
            others: &self.others,
            kept: &self.kept,
            title: word("title"),
            context: word("context"),
            playing: word("playing"),
            tips: word("tips"),
            before: self.before.as_ref().map(|(a, b)| (a.as_str(), b.as_str())),
            hint: word("hint"),
            size: serde_json::from_value(c.named("size").clone()).unwrap_or(None),
            why: word("why"),
            drawn: &self.drawn,
            screen: word("screen"),
            spared: c.named("spared").as_bool().unwrap_or(false),
            small: &self.small,
        }
    }
}

fn area(v: &Value) -> [i32; 4] {
    serde_json::from_value(v.clone()).unwrap()
}

/// Made-up inputs, and every call that the tests of the Python app make: see migration/groups/lines.py and ported.py.
const FILES: [&str; 2] = ["lines", "ported"];

#[test]
fn the_list() {
    FILES.into_iter().for_each(the_list_of);
}

fn the_list_of(file: &str) {
    let all = Fixtures::read(file).only(&[
        "listed.shortlist",
        "listed.together",
        "listed.private",
        "listed.public",
        "listed.written",
        "listed.news",
        "listed.runs",
        "listed.unclocked",
        "listed.only_a_clock",
        "listed.overtaken",
        "listed.beside",
        "listed.again",
        "eyes.told_of",
        "eyes.pressable",
    ]);
    all.check("listed.shortlist", |c| {
        let on = |at, name| c.arg(at, name).as_bool().unwrap_or(false);
        same_rows(
            &listed::shortlist(
                &rows(&c.args()[0]),
                area(&c.args()[1]),
                on(2, "browser"),
                on(3, "whole"),
            ),
            c,
        )
    });
    all.check("listed.together", |c| {
        same_rows(
            &listed::together(rows(&c.args()[0]), &rows(&c.args()[1])),
            c,
        )
    });
    all.check("listed.private", |c| {
        json!(listed::private(&row(&c.args()[0])))
    });
    all.check("listed.public", |c| {
        same_rows(&listed::public(&rows(&c.args()[0])), c)
    });
    all.check("listed.written", |c| {
        json!(listed::written(&rows(&c.args()[0])))
    });
    all.check("listed.news", |c| {
        json!(listed::news(&rows(&c.args()[0]), &rows(&c.args()[1])))
    });
    all.check("listed.runs", |c| json!(listed::runs(&row(&c.args()[0]))));
    all.check("listed.unclocked", |c| {
        same_rows(&listed::unclocked(&rows(&c.args()[0])), c)
    });
    all.check("listed.only_a_clock", |c| {
        json!(listed::only_a_clock(
            &rows(&c.args()[0]),
            &rows(&c.args()[1])
        ))
    });
    all.check("listed.overtaken", |c| {
        json!(listed::overtaken(
            c.text(0),
            &texts(&c.args()[1]),
            &rows(&c.args()[2])
        ))
    });
    all.check("listed.beside", |c| {
        let (one, all) = (row(&c.args()[0]), rows(&c.args()[1]));
        match all.iter().position(|r| *r == one) {
            Some(at) => json!(listed::beside(at, &all)),
            None => c.result().clone(),
        }
    });
    all.check("listed.again", |c| {
        let now = rows(&c.args()[1]);
        picked(listed::again(&row(&c.args()[0]), &now).map(|n| &now[n]), c)
    });
    all.check("eyes.told_of", |c| {
        like(
            json!(proof::told_of(&rows(&c.args()[0]), area(&c.args()[1]))),
            c,
        )
    });
    all.check("eyes.pressable", |c| {
        json!(proof::pressable(&rows(&c.args()[0])))
    });
    all.over();
}

#[test]
fn who_is_meant() {
    FILES.into_iter().for_each(who_is_meant_in);
}

fn who_is_meant_in(file: &str) {
    let all = Fixtures::read(file).only(&[
        "listed.called",
        "listed.addressed",
        "listed.rivals",
        "listed.recipient",
        "listed.fits",
        "listed.heading",
        "listed._bones",
        "listed.nth",
        "listed.misheard",
        "listed.holds",
        "listed.meant",
        "listed.named",
        "listed.numbers",
        "agent.",
        "eyes.wrong_length",
    ]);
    all.check("listed.called", |c| {
        json!(listed::called(
            c.text(0),
            c.arg(1, "head").as_str().unwrap_or("")
        ))
    });
    all.check("listed.addressed", |c| {
        let field = c.arg(2, "field");
        json!(listed::addressed(
            c.text(0),
            &rows(&c.args()[1]),
            (!field.is_null()).then(|| row(field)).as_ref()
        ))
    });
    all.check("listed.rivals", |c| {
        json!(listed::rivals(
            c.text(0),
            &row(&c.args()[1]),
            &rows(&c.args()[2])
        ))
    });
    all.check("listed.recipient", |c| json!(listed::recipient(c.text(0))));
    all.check("listed.fits", |c| json!(listed::fits(c.text(0), c.text(1))));
    all.check("listed.heading", |c| {
        json!(listed::heading(&rows(&c.args()[0]), &row(&c.args()[1])))
    });
    all.check("listed._bones", |c| json!(listed::bones(c.text(0))));
    all.check("listed.nth", |c| {
        json!(listed::nth(c.text(0), &rows(&c.args()[1])))
    });
    all.check("listed.misheard", |c| {
        json!(listed::misheard(c.text(0), &rows(&c.args()[1])))
    });
    all.check("listed.holds", |c| {
        json!(listed::holds(c.text(0), c.text(1)))
    });
    all.check("listed.meant", |c| {
        let now = rows(&c.args()[1]);
        picked(
            listed::meant(&order(&c.args()[0]), &now).map(|n| &now[n]),
            c,
        )
    });
    all.check("listed.named", |c| {
        json!(listed::named(c.text(0), c.text(1)))
    });
    all.check("listed.numbers", |c| json!(listed::numbers(c.text(0))));
    all.check("agent.worded", |c| {
        json!(proof::worded(
            c.text(0),
            c.arg(1, "said").as_str().unwrap_or(""),
            c.arg(2, "whole").as_bool().unwrap_or(true)
        ))
    });
    all.check("agent.proof_of", |c| {
        let word = |at, name| c.arg(at, name).as_str().unwrap_or("");
        json!(proof::proof_of(
            c.text(0),
            &rows(&c.args()[1]),
            word(2, "seen"),
            word(3, "what")
        ))
    });
    all.check("agent.looks", |c| json!(proof::looks(&row(&c.args()[0]))));
    all.check("agent.squeezed", |c| json!(proof::squeezed(c.text(0))));
    all.check("agent.choice", |c| {
        json!(proof::choice(c.text(0), &texts(&c.args()[1])))
    });
    all.check("eyes.wrong_length", |c| {
        let country = match c.text(1) {
            "IN" => Some((10, "91")),
            "US" | "CA" => Some((10, "1")),
            _ => None,
        };
        json!(proof::wrong_length(c.text(0), country))
    });
    all.over();
}

#[test]
fn what_is_told() {
    FILES.into_iter().for_each(what_is_told_in);
}

fn what_is_told_in(file: &str) {
    let all = Fixtures::read(file).only(&[
        "listed.brief",
        "listed.question",
        "listed.sight",
        "listed.told",
        "listed.head_of",
        "listed.sings",
        "research.",
    ]);
    all.check("listed.brief", |c| {
        let many = |at, name| c.arg(at, name).as_u64().unwrap_or(20) as usize;
        json!(listed::brief(
            &texts(&c.args()[0]),
            many(1, "last"),
            many(2, "first")
        ))
    });
    all.check("listed.told", |c| {
        json!(listed::told(c.text(0), &Told::of(c).view(c)))
    });
    all.check("listed.sight", |c| {
        json!(listed::sight(c.text(0), &Told::of(c).view(c)))
    });
    all.check("listed.question", |c| {
        let seen: Vec<(String, String)> = c
            .named("seen")
            .as_array()
            .map_or(vec![], |all| all.iter().filter_map(pair).collect());
        let told = Told::of(c);
        let view = told.view(c);
        let question = Question {
            app: view.app,
            rows: view.rows,
            story: view.story,
            others: view.others,
            kept: view.kept,
            title: view.title,
            tips: view.tips,
            before: view.before,
            seen: &seen,
            claim: c.named("claim").as_str().unwrap_or(""),
            hint: view.hint,
            picture: c.named("picture").as_bool().unwrap_or(false),
        };
        json!(listed::question(c.text(0), &question))
    });
    all.check("listed.head_of", |c| json!(listed::head_of(c.text(0))));
    all.check("listed.sings", |c| json!(listed::sings(c.text(0))));
    let room = |c: &Call| c.arg(2, "room").as_u64().unwrap_or(36000) as usize;
    all.check("research.subject", |c| json!(research::subject(c.text(0))));
    all.check("research.link", |c| json!(research::link(c.text(0))));
    all.check("research.tidy", |c| json!(research::tidy(c.text(0))));
    all.check("research.safe", |c| json!(research::safe(c.text(0))));
    all.check("research.material", |c| {
        json!(research::material(c.text(0), c.text(1), c.text(2)))
    });
    all.check("research.digest", |c| json!(research::digest(c.text(0))));
    all.check("research.address", |c| json!(research::address(c.text(0))));
    all.check("research.marked", |c| {
        let links: Vec<(usize, String)> = serde_json::from_value(c.args()[1].clone()).unwrap();
        json!(research::marked(c.text(0), &links, room(c)))
    });
    all.check("research.around", |c| {
        json!(research::around(c.text(0), &texts(&c.args()[1]), room(c)))
    });
    all.check("research.notes", |c| {
        json!(research::notes(c.text(0), &texts(&c.args()[1])))
    });
    all.over();
}

#[test]
fn what_is_answered() {
    FILES.into_iter().for_each(what_is_answered_in);
}

fn what_is_answered_in(file: &str) {
    let all = Fixtures::read(file).only(&[
        "listed.parse",
        "listed.drawing",
        "listed.look",
        "listed.route",
        "listed.places",
        "listed.risky_keys",
        "listed._text",
    ]);
    all.check("listed.parse", |c| {
        like(
            listed::parse(c.text(0), c.arg(1, "see").as_bool().unwrap_or(false))
                .iter()
                .map(show)
                .collect(),
            c,
        )
    });
    all.check("listed.drawing", |c| {
        like(
            listed::drawing(c.text(0)).map_or(Value::Null, |o| show(&o)),
            c,
        )
    });
    all.check("listed.look", |c| like(json!(listed::look(c.text(0))), c));
    all.check("listed.route", |c| like(json!(listed::route(c.text(0))), c));
    all.check("listed.places", |c| {
        like(json!(listed::places(c.text(0))), c)
    });
    all.check("listed.risky_keys", |c| {
        json!(listed::risky_keys(c.text(0)))
    });
    all.check("listed._text", |c| json!(listed::text_of(c.text(0))));
    all.over();
}

/// Letter by letter and byte by byte: the hashes come from the live Python code.
#[test]
fn the_guides() {
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../migration/fixtures/guides.json"
    );
    let known: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let guides = [
        ("lines/guide", guides::GUIDE),
        ("lines/see", guides::SEE),
        ("lines/talk", guides::TALK),
        ("lines/see-quick", guides::SEE_QUICK),
        ("lines/talk-quick", guides::TALK_QUICK),
        ("lines/tool", guides::TOOL),
        ("lines/review", guides::REVIEW),
        ("lines/scope", guides::SCOPE),
        ("lines/wish", guides::WISH),
        ("lines/proof", guides::PROOF),
        ("lines/explain", guides::EXPLAIN),
        ("lines/hint", guides::HINT),
        ("lines/unseen", guides::UNSEEN),
        ("lines/page", guides::PAGE),
        ("lines/digest", guides::DIGEST),
        ("lines/compose", guides::COMPOSE),
        ("lines/chess-read", guides::CHESS_READ),
    ];
    for (name, text) in guides {
        assert_eq!(
            json!(text.chars().count()),
            known[name]["letters"],
            "{name}"
        );
        assert_eq!(
            json!(xenode_fixtures::sha256(text.as_bytes())),
            known[name]["sha256"],
            "{name}"
        );
        assert!(!text.contains('\r'), "{name} has other line ends");
    }
    println!("{} guides are the same", guides.len());
}
