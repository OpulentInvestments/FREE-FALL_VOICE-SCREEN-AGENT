//! What fields and buttons of a page are called, which host an address bar shows, and the code in a message: every answer is that of the Python
//! app. See migration/groups/forms.py.
#![cfg(windows)]

use serde_json::json;
use xenode_fixtures::Fixtures;
use xenode_hands::forms::{called, code_in, host, names};

#[test]
fn fields_buttons_and_codes_are_known_as_in_python() {
    let all = Fixtures::read("forms");
    all.check("names", |c| {
        let named = ["card", "cvv", "expiry", "phone"].map(|what| names::of(what).expect("a name"));
        let own = [
            &*names::USER,
            &names::OLD,
            &names::CODE,
            &names::OTHER,
            &names::SEARCH,
        ];
        let says = |one: &&xenode_py::Re| if one.has(c.text(0)) { '1' } else { '0' };
        json!(own.iter().chain(&named).map(says).collect::<String>())
    });
    all.check("called", |c| {
        let words = [names::SEND, &names::CHECK, &names::CREATE];
        let which = c.arg(1, "").as_u64().expect("a number") as usize;
        json!(called(c.text(0), words[which]))
    });
    all.check("vault.called", |c| json!(called(c.text(0), c.text(1))));
    all.check("vault.host", |c| json!(host(c.text(0))));
    all.check("vault.code_in", |c| {
        json!(code_in(c.text(0), c.arg(1, "last") == true))
    });
    all.over();
}
