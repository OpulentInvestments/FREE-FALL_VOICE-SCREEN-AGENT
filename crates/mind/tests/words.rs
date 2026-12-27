//! What a sentence means: the same as in Python, over fixed commands, steps, names on the screen, what is to be played,
//! styles and what is read out.

use serde_json::{Map, Value, json};
use xenode_fixtures::{Call, Fixtures};
use xenode_mind::{
    browser_actions, intent,
    launcher::Apps,
    likeness,
    mind::{self, Around, Reply, State, Step},
    names::{self, Hit},
    onpage::{self, Piece, Wish},
    router::{self, Plan},
    rows::Row,
    spoken::{self, Told},
    styles,
    window_actions::{self as wa, Item, Op},
};

/// Without what stays at its first value, as both sides leave it out.
fn slim(name: &str, fields: Vec<(&str, Value)>) -> Value {
    let empty = |v: &Value| {
        v == &json!("")
            || v == &json!([])
            || v == &json!(false)
            || v == &json!(0)
            || v == &json!(0.0)
            || v.is_null()
    };
    let mut out = Map::new();
    out.insert("$".into(), json!(name));
    out.extend(
        fields
            .into_iter()
            .filter(|(_, v)| !empty(v))
            .map(|(k, v)| (k.to_owned(), v)),
    );
    Value::Object(out)
}

/// What Python wrote down, in the same slim form.
fn thin(value: &Value) -> Value {
    match value {
        Value::Array(all) => Value::Array(all.iter().map(thin).collect()),
        Value::Object(all) if all.contains_key("$") => {
            let fields = all
                .iter()
                .filter(|(k, v)| *k != "$" && !(*k == "state" && **v == json!("todo")))
                .map(|(k, v)| (k.as_str(), thin(v)));
            slim(all["$"].as_str().unwrap(), fields.collect())
        }
        Value::Object(all) => {
            Value::Object(all.iter().map(|(k, v)| (k.clone(), thin(v))).collect())
        }
        other => other.clone(),
    }
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").into()
}

fn texts(v: &Value) -> Vec<String> {
    v.as_array()
        .map_or(vec![], |all| all.iter().map(text).collect())
}

fn state(name: &str) -> State {
    serde_json::from_value(json!(name)).unwrap()
}

fn step(v: &Value) -> Step {
    Step {
        kind: text(&v["kind"]),
        arg: text(&v["arg"]),
        state: state(v["state"].as_str().unwrap_or("todo")),
        said: text(&v["said"]),
        whole: v["whole"].as_bool().unwrap_or(false),
        note: text(&v["note"]),
    }
}

fn steps(v: &Value) -> Vec<Step> {
    v.as_array()
        .map_or(vec![], |all| all.iter().map(step).collect())
}

fn reply(v: &Value) -> Reply {
    let on = |k: &str| v[k].as_bool().unwrap_or(false);
    Reply {
        steps: steps(&v["steps"]),
        drop: on("drop"),
        first: on("first"),
        wait: on("wait"),
        ignore: on("ignore"),
    }
}

fn show_step(s: &Step) -> Value {
    let state = if s.state == State::Todo {
        Value::Null
    } else {
        json!(s.state)
    };
    slim(
        "Step",
        vec![
            ("kind", json!(s.kind)),
            ("arg", json!(s.arg)),
            ("state", state),
            ("said", json!(s.said)),
            ("whole", json!(s.whole)),
            ("note", json!(s.note)),
        ],
    )
}

fn show_steps(all: &[Step]) -> Value {
    all.iter().map(show_step).collect()
}

fn show_reply(r: &Reply) -> Value {
    slim(
        "Reply",
        vec![
            ("steps", show_steps(&r.steps)),
            ("drop", json!(r.drop)),
            ("first", json!(r.first)),
            ("wait", json!(r.wait)),
            ("ignore", json!(r.ignore)),
        ],
    )
}

fn show_plan(p: &Plan) -> Value {
    slim(
        "Plan",
        vec![
            ("kind", json!(p.kind)),
            ("app", json!(p.app)),
            ("url", json!(p.url)),
            ("keywords", json!(p.keywords)),
            ("text", json!(p.text)),
            ("label", json!(p.label)),
            ("steps", json!(p.steps)),
            ("then", json!(p.then)),
            ("play", json!(p.play)),
        ],
    )
}

fn show_op(o: &Op) -> Value {
    slim(
        "Op",
        vec![
            ("kind", json!(o.kind)),
            ("target", json!(o.target)),
            ("arg", json!(o.arg)),
            ("amount", json!(o.amount)),
            ("text", json!(o.text)),
        ],
    )
}

fn show_items(all: Option<Vec<Item>>) -> Value {
    all.map_or(Value::Null, |all| {
        all.iter()
            .map(|i| match i {
                Item::Op(o) => show_op(o),
                Item::Plan(p) => show_plan(p),
            })
            .collect()
    })
}

fn wish(v: &Value) -> Wish {
    Wish {
        title: text(&v["title"]),
        nth: v["nth"].as_i64().unwrap_or(0),
        kind: text(&v["kind"]),
        here: v["here"].as_bool().unwrap_or(false),
        site: text(&v["site"]),
        some: v["some"].as_bool().unwrap_or(false),
    }
}

fn show_wish(w: &Wish) -> Value {
    slim(
        "Wish",
        vec![
            ("title", json!(w.title)),
            ("nth", json!(w.nth)),
            ("kind", json!(w.kind)),
            ("here", json!(w.here)),
            ("site", json!(w.site)),
            ("some", json!(w.some)),
        ],
    )
}

fn show_told(t: &Told) -> Value {
    json!([t.what, t.place, t.text, t.plain, t.then])
}

fn piece(v: &Value) -> Piece {
    Piece {
        title: text(&v["title"]),
        by: text(&v["by"]),
        kind: text(&v["kind"]),
        rect: serde_json::from_value(v["rect"].clone()).unwrap(),
        button: v["button"].as_bool().unwrap_or(false),
        address: text(&v["address"]),
        name: text(&v["name"]),
    }
}

fn pieces(v: &Value) -> Vec<Piece> {
    v.as_array().unwrap().iter().map(piece).collect()
}

fn show_piece(p: &Piece) -> Value {
    json!({"title": p.title, "by": p.by, "kind": p.kind, "rect": p.rect, "button": p.button, "address": p.address, "name": p.name})
}

/// Without what Python leaves out when it is empty.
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

fn area(v: &Value) -> [i32; 4] {
    serde_json::from_value(v.clone()).unwrap()
}

fn show_hit(h: &Hit, all: &[Row]) -> Value {
    let rank = h
        .rank
        .map_or(Value::Null, |(a, fit, b, c)| json!([a, fit, b, c]));
    json!([
        h.row.title,
        h.row.kind,
        h.row.rect,
        h.fit,
        h.holder.map(|n| all[n].rect),
        rank
    ])
}

/// The same few facts of what Python found.
fn hit(v: &Value) -> Value {
    let rank = v
        .get("rank")
        .map(|r| json!([r[0], r[1].as_f64(), r[2], r[3]]));
    json!([
        v["title"],
        v["kind"],
        v["rect"],
        v["fit"].as_f64(),
        v["row"].get("rect").cloned(),
        rank
    ])
}

/// The Start menu as it was at that time.
fn apps(v: &Value) -> Apps {
    let pairs = |v: &Value| -> Vec<(String, String)> { serde_json::from_value(v.clone()).unwrap() };
    Apps {
        start: pairs(&v[0]),
        closed: pairs(&v[1]),
        allowed: texts(&v[2]).into_iter().collect(),
    }
}

fn heard(v: &Value) -> Vec<(String, f64)> {
    serde_json::from_value(v.clone()).unwrap()
}

/// Compares in the slim form.
fn check(all: &Fixtures, name: &str, rust: impl Fn(&Call) -> Value) {
    all.check(name, |c| {
        if rust(c) == thin(c.result()) {
            c.result().clone()
        } else {
            rust(c)
        }
    });
}

#[test]
fn steps_and_commands() {
    for all in Fixtures::every("words", &["mind.", "intent."]) {
        steps_and_commands_of(all);
    }
}

fn steps_and_commands_of(all: Fixtures) {
    all.check("mind.keys", |c| {
        json!(mind::keys(
            c.text(0),
            c.arg(1, "own").as_bool().unwrap_or(false)
        ))
    });
    check(&all, "mind.parse", |c| {
        show_reply(&mind::parse(
            c.text(0),
            c.arg(1, "said").as_str().unwrap_or(""),
        ))
    });
    check(&all, "mind.unasked", |c| {
        show_steps(&mind::unasked(steps(&c.args()[0]), c.text(1)))
    });
    check(&all, "mind.sending", |c| {
        show_steps(&mind::sending(steps(&c.args()[0]), c.text(1)))
    });
    check(&all, "mind.rest", |c| {
        show_reply(&mind::rest(reply(&c.args()[0]), c.text(1)))
    });
    check(&all, "mind.look", |c| {
        show_reply(&mind::look(reply(&c.args()[0]), c.text(1)))
    });
    all.check("mind.own", |c| json!(mind::own(c.text(0), c.text(1))));
    check(&all, "mind.guard", |c| {
        show_steps(&mind::guard(steps(&c.args()[0]), c.text(1)))
    });
    all.check("mind.command", |c| {
        json!(mind::command(&step(&c.args()[0])))
    });
    all.check("mind.describe", |c| {
        json!(mind::describe(&step(&c.args()[0])))
    });
    all.check("mind.agreed", |c| json!(mind::agreed(c.text(0))));
    all.check("mind.refused", |c| json!(mind::refused(c.text(0))));
    all.check("mind.answers", |c| {
        json!(mind::answers(c.text(0), c.text(1)))
    });
    all.check("mind.nod", |c| json!(mind::nod(c.text(0))));
    all.check("mind.bare", |c| json!(mind::bare(c.text(0))));
    all.check("mind.tidy", |c| json!(mind::tidy(c.text(0))));
    check(&all, "mind.quick", |c| {
        mind::quick(c.text(0)).map_or(Value::Null, |s| show_steps(&s))
    });
    check(&all, "mind.obvious", |c| {
        mind::obvious(c.text(0), &apps(c.state())).map_or(Value::Null, |s| show_steps(&s))
    });
    all.check("mind.opening", |c| {
        let on = |at, name| c.arg(at, name).as_bool().unwrap_or(false);
        json!(mind::opening(
            c.text(0),
            on(1, "over"),
            on(2, "paused"),
            &apps(c.state())
        ))
    });
    all.check("mind.after_opening", |c| {
        json!(mind::after_opening(c.text(0)))
    });
    all.check("mind.only_opens", |c| {
        json!(mind::only_opens(c.text(0), &apps(c.state())))
    });
    all.check("mind.context", |c| {
        let word = |k: &str| text(c.named(k));
        let (plan, others, facts) = (
            steps(c.named("plan")),
            texts(c.named("others")),
            texts(c.named("facts")),
        );
        let before: Vec<(String, String)> =
            serde_json::from_value(c.named("before").clone()).unwrap_or_default();
        json!(mind::context(
            c.text(0),
            &Around {
                plan: &plan,
                before: &before,
                front: &word("front"),
                others: &others,
                notes: &word("notes"),
                asked: &word("asked"),
                problem: &word("problem"),
                unseen: &word("unseen"),
                now: &word("now"),
                facts: &facts,
            }
        ))
    });
    all.check("intent.destination", |c| {
        json!(intent::destination(c.text(0)))
    });
    all.check("intent.sensitive", |c| json!(intent::sensitive(c.text(0))));
    all.check("intent.strong", |c| json!(intent::strong(c.text(0))));
    all.check("intent.act", |c| json!(intent::act(c.text(0))));
    all.check("intent.named", |c| {
        json!(intent::named(c.text(0), c.text(1)))
    });
    all.check("intent.only_names", |c| {
        json!(intent::only_names(c.text(0), c.text(1), c.text(2)))
    });
    all.check("intent.differs", |c| {
        json!(intent::differs(c.text(0), c.text(1), c.text(2)))
    });
    all.check("intent.word", |c| json!(intent::word(c.text(0), c.text(1))));
    all.check("intent.read_only", |c| json!(intent::read_only(c.text(0))));
    all.check("intent.fill_answer", |c| {
        json!(intent::fill_answer(c.text(0), c.text(1), c.text(2)))
    });
    all.check("intent.correct", |c| {
        json!(intent::correct(c.text(0), c.text(1)))
    });
    all.over();
}

#[test]
fn windows_and_routes() {
    for all in Fixtures::every("words", &["window_actions.", "router.", "browser_actions."]) {
        windows_and_routes_of(all);
    }
}

fn windows_and_routes_of(all: Fixtures) {
    all.check("window_actions.clean", |c| json!(wa::clean(c.text(0))));
    all.check("window_actions.deaf", |c| json!(wa::deaf(c.text(0))));
    check(&all, "window_actions.parse_clause", |c| {
        wa::parse_clause(c.text(0)).map_or(Value::Null, |o| show_op(&o))
    });
    check(&all, "window_actions.others", |c| {
        wa::others(c.text(0)).map_or(Value::Null, |o| show_op(&o))
    });
    check(&all, "window_actions.plan", |c| {
        let router = c.args().get(1).filter(|one| !one.is_null());
        let start = router.map(|_| apps(c.state()));
        show_items(wa::plan(c.text(0), start.as_ref()))
    });
    check(&all, "window_actions.plan with router", |c| {
        show_items(wa::plan(c.text(0), Some(&apps(&c.args()[1]))))
    });
    check(&all, "window_actions.continuation", |c| {
        let (items, name) = wa::continuation(c.text(0), Some(&apps(&c.args()[1])));
        json!([show_items(items), name])
    });
    all.check("window_actions.local", |c| {
        json!(wa::local(c.text(0), &apps(c.state())))
    });
    all.check("window_actions.leaves", |c| {
        json!(wa::leaves(c.text(0), &apps(c.state())))
    });
    all.check("window_actions._plain", |c| json!(wa::plain(c.text(0))));
    all.check("window_actions._question", |c| {
        json!(wa::question(c.text(0), c.text(1), &texts(&c.args()[2])))
    });
    all.check("window_actions.answered", |c| {
        json!(wa::answered(c.text(0), c.text(1)))
    });
    all.check("window_actions.starts_request", |c| {
        json!(wa::starts_request(c.text(0)))
    });
    all.check("window_actions.unclear", |c| {
        json!(wa::unclear(c.text(0), &apps(c.state())))
    });
    all.check("window_actions.similarity", |c| {
        json!(wa::similarity(c.text(0), c.text(1)))
    });
    all.check("window_actions._title_parts", |c| {
        json!(wa::title_parts(c.text(0)))
    });
    all.check("window_actions._named", |c| json!(wa::is_name(c.text(0))));
    check(&all, "router.parse", |c| {
        router::parse(c.text(0), &apps(c.state())).map_or(Value::Null, |p| show_plan(&p))
    });
    all.check("router.polite_tail", |c| {
        json!(router::polite_tail(c.text(0)))
    });
    all.check("router.shows", |c| {
        json!(router::shows(c.text(0), c.text(1)))
    });
    all.check("router.reason_code", |c| {
        json!(router::reason_code(c.text(0)))
    });
    all.check("browser_actions.intent", |c| {
        json!(browser_actions::intent(c.text(0)))
    });
    all.check("browser_actions.host_in", |c| {
        json!(browser_actions::host_in(c.text(0)))
    });
    all.over();
}

#[test]
fn names_and_pages() {
    for all in Fixtures::every("words", &["names.", "onpage.", "likeness."]) {
        names_and_pages_of(all);
    }
}

fn names_and_pages_of(all: Fixtures) {
    all.check("names.request", |c| json!(names::request(c.text(0))));
    all.check("names._norm", |c| json!(names::norm(c.text(0))));
    all.check("names._sound", |c| json!(names::sound(c.text(0))));
    all.check("names.sounds_like", |c| {
        json!(names::sounds_like(c.text(0), c.text(1)))
    });
    let guess = |c: &Call| c.arg(2, "guess").as_bool().unwrap_or(false);
    // Python gives 0 where Rust gives 0.0.
    let number = |x: f64, c: &Call| {
        if Some(x) == c.result().as_f64() {
            c.result().clone()
        } else {
            json!(x)
        }
    };
    all.check("names.joined", |c| {
        number(names::joined(c.text(0), c.text(1), guess(c)), c)
    });
    all.check("names.alike", |c| {
        number(names::alike(c.text(0), c.text(1), guess(c)), c)
    });
    all.check("names._fit", |c| {
        number(
            names::fit(c.text(0), c.text(1), c.args()[2].as_i64().unwrap() as i32),
            c,
        )
    });
    for (name, find) in [
        (
            "names._answers",
            names::answers as fn(&[Row], &str, [i32; 4], &str) -> Vec<Hit>,
        ),
        ("names.equals", names::equals),
    ] {
        all.check(name, |c| {
            let entries = rows(&c.args()[0]);
            let found = find(
                &entries,
                c.text(1),
                area(&c.args()[2]),
                c.arg(3, "what").as_str().unwrap_or(""),
            );
            let got: Vec<Value> = found.iter().map(|h| show_hit(h, &entries)).collect();
            let want: Vec<Value> = c.result().as_array().unwrap().iter().map(hit).collect();
            if got == want {
                c.result().clone()
            } else {
                json!(got)
            }
        });
    }
    if all.has("names.choose") {
        all.check("names.choose", |c| {
            let entries = rows(&c.args()[0]);
            let what = c.arg(3, "what").as_str().unwrap_or("");
            let found = names::choose(&entries, c.text(1), area(&c.args()[2]), what);
            let got = found.map_or(Value::Null, |one| show_hit(&one, &entries));
            let want = c.result();
            if !want.is_null() && got == hit(want) {
                want.clone()
            } else {
                got
            }
        });
    }
    all.check("names.question", |c| {
        json!(names::question(&rows(&c.args()[0]), &rows(&c.args()[1])))
    });
    all.check("names.writing_place", |c| {
        let found = names::writing_place(&rows(&c.args()[0]), area(&c.args()[1]))
            .map(|h| json!([h.row.title, h.row.rect]));
        let want = c.result();
        let same = found == (!want.is_null()).then(|| json!([want["title"], want["rect"]]));
        if same { want.clone() } else { json!(found) }
    });
    check(&all, "onpage.wish", |c| {
        onpage::wish(c.text(0)).map_or(Value::Null, |w| show_wish(&w))
    });
    all.check("onpage.sort", |c| json!(onpage::sort(c.text(0))));
    all.check("onpage._told", |c| json!(onpage::told(c.text(0))));
    all.check("onpage.items", |c| {
        onpage::items(&rows(&c.args()[0]), area(&c.args()[1]))
            .iter()
            .map(show_piece)
            .collect()
    });
    all.check("onpage.find", |c| {
        onpage::find(
            &pieces(&c.args()[0]),
            &wish(&c.args()[1]),
            c.arg(2, "page").as_str().unwrap_or(""),
        )
        .iter()
        .map(show_piece)
        .collect()
    });
    all.check("onpage._several", |c| {
        let (question, chosen) =
            onpage::several(&pieces(&c.args()[1]), &pieces(&c.args()[2]), c.text(3));
        let rows: Vec<Value> = chosen
            .iter()
            .map(
                |r| json!({"title": r.title, "kind": r.kind, "rect": r.rect, "request": r.request}),
            )
            .collect();
        let want = c.result();
        if want["summary"] == json!(question) && want["rows"] == json!(rows) {
            want.clone()
        } else {
            json!([question, rows])
        }
    });
    all.check("onpage._shows", |c| {
        json!(onpage::shows(c.text(0), c.text(1)))
    });
    check(&all, "onpage.answered", |c| {
        onpage::answered(c.text(0)).map_or(Value::Null, |(w, answer, yes)| {
            json!([show_wish(&w), answer, yes])
        })
    });
    all.check("onpage.clear", |c| {
        json!(onpage::clear(c.text(0), &apps(c.state())))
    });
    check(&all, "onpage.looking", |c| {
        onpage::looking(
            &wish(&c.args()[0]),
            c.arg(1, "address").as_str().unwrap_or(""),
            &apps(c.state()),
        )
        .map_or(Value::Null, |p| show_plan(&p))
    });
    all.check("onpage._plain", |c| json!(onpage::plain(c.text(0))));
    all.check("likeness.aloud", |c| json!(likeness::aloud(c.text(0))));
    all.check("likeness.bones", |c| json!(likeness::bones(c.text(0))));
    all.check("likeness.alike", |c| {
        json!(likeness::alike(&texts(&c.args()[0]), &heard(&c.args()[1])))
    });
    all.check("likeness._same", |c| {
        json!(likeness::same(c.text(0), c.text(1)))
    });
    all.check("likeness._nearly", |c| {
        json!(likeness::nearly(c.text(0), c.text(1)))
    });
    all.check("likeness._sounds", |c| json!(likeness::sounds(c.text(0))));
    all.check("likeness._with", |c| {
        let fits = if c.text(2) == "_same" {
            likeness::same
        } else {
            likeness::nearly
        };
        let words = heard(&c.args()[0]);
        json!(
            texts(&c.args()[1])
                .iter()
                .map(|name| likeness::with(&words, name, |heard, name, _| fits(heard, name)))
                .collect::<Vec<_>>()
        )
    });
    all.over();
}

#[test]
fn styles_and_secrets() {
    for all in Fixtures::every("words", &["styles.", "spoken."]) {
        styles_and_secrets_of(all);
    }
}

fn styles_and_secrets_of(all: Fixtures) {
    all.check("styles.name", |c| json!(styles::name(c.text(0))));
    all.check("styles.label", |c| json!(styles::label(c.text(0))));
    all.check("styles.choices", |c| json!(styles::choices(c.text(0))));
    all.check("styles.known", |c| json!(styles::known(c.text(0))));
    all.check("styles.called", |c| json!(styles::called(c.text(0))));
    all.check("styles.chosen", |c| json!(styles::chosen(c.text(0))));
    all.check("styles.again", |c| {
        json!(styles::again(c.text(0), &texts(&c.args()[1]), c.text(2)))
    });
    all.check("styles.tone", |c| json!(styles::tone(c.text(0))));
    all.check("styles.told", |c| {
        json!(styles::told(
            c.text(0),
            c.text(1),
            c.arg(2, "way").as_str().unwrap_or("")
        ))
    });
    all.check("styles.wish", |c| json!(styles::wish(c.text(0))));
    all.check("spoken.characters", |c| {
        json!(spoken::characters(
            c.text(0),
            c.arg(1, "kind").as_str().unwrap_or("")
        ))
    });
    all.check("spoken.read_out", |c| json!(spoken::read_out(c.text(0))));
    all.check("spoken.told", |c| show_told(&spoken::told(c.text(0))));
    all.check("spoken.parts", |c| {
        spoken::parts(c.text(0)).iter().map(show_told).collect()
    });
    all.check("spoken.begins", |c| json!(spoken::begins(c.text(0))));
    all.check("spoken.secret", |c| json!(spoken::secret(c.text(0))));
    all.check("spoken._spelled", |c| json!(spoken::spelled(c.text(0))));
    all.check("spoken.answer", |c| {
        let word = |at, name| c.arg(at, name).as_str().unwrap_or("");
        spoken::answer(
            c.text(0),
            c.text(1),
            word(2, "question"),
            word(3, "letters"),
        )
        .map_or(Value::Null, |all| all.iter().map(show_told).collect())
    });
    all.check("spoken.wants", |c| json!(spoken::wants(c.text(0))));
    all.over();
}
