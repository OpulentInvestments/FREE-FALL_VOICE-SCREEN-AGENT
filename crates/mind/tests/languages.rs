//! The languages, the name of the app, numbers, spelling and what is read out: the same as in Python.

use serde_json::json;
use xenode_fixtures::Fixtures;
use xenode_mind::{
    called::{self, Called},
    numerals, spelling, tamil, tongues,
};

#[test]
fn same_as_python() {
    let ours = ["tongues.", "tamil.", "called.", "numerals.", "spelling."];
    for all in Fixtures::every("languages", &ours) {
        same_as_python_of(all);
    }
}

fn same_as_python_of(all: Fixtures) {
    all.check("tongues.code", |c| json!(tongues::code(c.text(0))));
    all.check("tongues.called", |c| json!(tongues::called(c.text(0))));
    all.check("tongues.tidy", |c| json!(tongues::tidy(c.text(0))));
    all.check("tongues.plain", |c| json!(tongues::plain(c.text(0))));
    all.check("tongues.secret", |c| json!(tongues::secret(c.text(0))));
    all.check("tongues.WANTS", |c| json!(tongues::WANTS.has(c.text(0))));
    all.check("tongues.GOES_ON", |c| {
        json!(tongues::GOES_ON.has(c.text(0)))
    });
    all.check("tamil.tidy", |c| json!(tamil::tidy(c.text(0))));
    all.check("tamil.plain", |c| json!(tamil::plain(c.text(0))));
    all.check("tamil.secret", |c| json!(tamil::secret(c.text(0))));
    all.check("tamil.signs", |c| json!(tamil::signs(c.text(0))));
    all.check("called.letters", |c| json!(called::letters(c.text(0))));
    all.check("called._key", |c| json!(called::key(c.text(0))));
    all.check("called.alike", |c| {
        json!(called::alike(c.text(0), c.text(1)))
    });
    all.check("called.wish", |c| json!(called::wish(c.text(0))));
    all.check("called.problem", |c| json!(called::problem(c.text(0))));
    all.check("called.call", |c| {
        json!(Called::new(c.text(0)).call(c.text(1)))
    });
    all.check("called.plain", |c| {
        json!(Called::new(c.text(0)).plain(c.text(1)))
    });
    all.check("called.by_name", |c| {
        json!(Called::new(c.text(0)).by_name(c.text(1)))
    });
    all.check("called.there", |c| {
        json!(Called::new(c.text(0)).there(c.text(1)))
    });
    all.check("called.told", |c| json!(Called::new(c.text(0)).told()));
    all.check("called.now", |c| json!(Called::new(c.text(0)).now()));
    all.check("numerals.numerals", |c| {
        json!(numerals::numerals(c.text(0)))
    });
    all.check("numerals.addresses", |c| {
        json!(numerals::addresses(c.text(0)))
    });
    all.check("spelling.characters", |c| {
        json!(spelling::characters(c.text(0)))
    });
    all.check("spelling.digits", |c| {
        json!(spelling::digits(
            c.text(0),
            c.arg(1, "length").as_u64().unwrap_or(6) as usize
        ))
    });
    all.over();
}
