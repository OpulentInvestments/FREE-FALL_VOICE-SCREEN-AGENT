//! The account of the plan: connecting a PC, credits, payments, promo codes, the daily limit. Nothing is sent, no page is opened, and no key is
//! kept in Windows. By the meaning of tests/benchmark/test_account.py of the Python app.
#![cfg(windows)]

mod common;

use common::Life;
use serde_json::{Value, json};
use xenode_cloud::{keys, office};
use xenode_desk::{
    account::code_of,
    plans::{self, Plan},
    world::{Office, Refused},
};
use xenode_kit::voice;

const GATE: &str = "https://gate.example.com";

fn overview(left: f64) -> Value {
    json!({
        "name": "Asha", "email": "as…@example.test", "unlimited": false, "left": left,
        "grants": [{"source": "plan", "credits": 1700, "left": left, "expiresAt": "2027-01-27T10:00:00.000Z"}],
        "plan": {"slug": "starter", "name": "Starter", "credits": 1700, "status": "active", "until": "2027-01-25T10:00:00.000Z", "ends": false},
        "usage": {},
        "plans": [
            {"slug": "starter", "name": "Starter", "pricePaise": 29900, "credits": 1700},
            {"slug": "plus", "name": "Plus", "pricePaise": 59900, "credits": 4000},
        ],
        "packs": [
            {"slug": "small", "name": "600 extra credits", "pricePaise": 9900, "credits": 600},
            {"slug": "large", "name": "1,700 extra credits", "pricePaise": 24900, "credits": 1700},
        ],
    })
}

fn life(plan: bool) -> Life {
    let s = json!({
        "onboarded": true, "plan": "key", "cloud_provider": "gemini", "gemini_direct_tasks": true, "cloud_usage": {},
    });
    let mut life = Life::new(s);
    life.write(
        "freefall.env",
        &format!("FREEFALL_PAID_PLAN=1\nFREEFALL_OFFICE=https://office.example.com\nFREEFALL_GATE={GATE}\n"),
    );
    keys::invent(&[("gemini", "x")]);
    if plan {
        keys::invent(&[("gemini", "x"), ("freefall", "ffk_known")]);
        for (name, value) in [
            ("plan", json!("paid")),
            ("cloud_provider", json!("freefall")),
            ("freefall_direct_tasks", json!(true)),
        ] {
            life.desk.s.put(name, value);
        }
        life.desk.s.put("account", overview(1240.0));
    }
    life.wait(1.0);
    life
}

/// The office answers with this, one after the other.
fn told(life: &Life, all: impl IntoIterator<Item = Value>) {
    life.world
        .0
        .borrow_mut()
        .told
        .extend(all.into_iter().map(Ok));
}

fn hear(life: &mut Life, text: &str) -> String {
    life.desk.voice.last.clear();
    assert!(life.desk.account_hear(text), "{text}");
    life.answer();
    life.desk.voice.last.clone()
}

fn asked(life: &Life) -> Vec<Office> {
    life.world.0.borrow().offices.clone()
}

#[test]
fn connected_by_voice_and_with_a_yes_in_the_browser() {
    let mut life = life(false);
    told(
        &life,
        [json!([
            "ffk_new",
            "ABCD2345",
            "https://accounts.example.test/freefall?code=ABCD2345"
        ])],
    );
    let said = hear(&mut life, "Connect my account.");
    assert_eq!(
        life.world.0.borrow().opened,
        ["https://accounts.example.test/freefall?code=ABCD2345"]
    );
    assert!(said.contains("ABCD-2345"), "{said}");
    // Every three seconds it is asked. Nobody has agreed yet
    let no = Refused::new("This PC is not connected to an account.", "not_connected");
    life.world.0.borrow_mut().told.push_back(Err(no));
    life.wait(3.1);
    assert_eq!(
        asked(&life).last(),
        Some(&Office::Account(Some("ffk_new".into())))
    );
    assert_eq!(office::key(), "");
    told(&life, [overview(1240.0)]);
    life.wait(3.0);
    assert_eq!(office::key(), "ffk_new");
    let question = life
        .desk
        .own
        .question
        .as_ref()
        .expect("a question")
        .text
        .clone();
    assert!(question.contains("instead of your own key"), "{question}");
    assert_eq!(
        life.desk.s.text("plan"),
        "key",
        "their own key goes on to be used until they say yes"
    );
    life.desk.mine("Yes.");
    assert_eq!(plans::chosen(&life.desk.s), Plan::Paid);
    assert_eq!(
        (
            life.desk.s.text("cloud_provider"),
            life.desk.s.text("ear_server")
        ),
        ("freefall", "freefall")
    );
    assert!(life.desk.pays() && !life.desk.waits("account.asking"));
}

#[test]
fn without_a_key_of_ones_own_it_asks_for_everything() {
    let mut life = life(false);
    keys::invent(&[]);
    life.desk.s.put("ear_server", "https://ear.example.com");
    told(
        &life,
        [
            json!(["ffk_new", "ABCD2345", "https://x.example"]),
            overview(1240.0),
        ],
    );
    hear(&mut life, "connect this PC to my account");
    life.wait(3.1);
    assert!(
        !life.desk.pays(),
        "nothing goes anywhere before they have agreed"
    );
    let question = life
        .desk
        .own
        .question
        .as_ref()
        .expect("a question")
        .text
        .clone();
    assert!(
        question.contains("1,240 credits") && question.contains("Sarvam AI in India"),
        "{question}"
    );
    life.desk.mine("Yes.");
    assert!(life.desk.pays());
    told(&life, [Value::Null]);
    hear(&mut life, "disconnect this PC");
    life.desk.mine("Yes.");
    life.answer();
    assert_eq!(asked(&life).last(), Some(&Office::Leave));
    life.desk.use_plan(Plan::Key, "gemini");
    assert_eq!(life.desk.s.text("ear_server"), "https://ear.example.com");
}

#[test]
fn during_the_welcome_it_only_connects() {
    let mut life = life(false);
    keys::invent(&[]);
    life.desk.begin_setup();
    told(
        &life,
        [
            json!(["ffk_new", "ABCD2345", "https://x.example"]),
            overview(1240.0),
        ],
    );
    life.desk.connect_pc();
    life.answer();
    life.wait(3.1);
    assert!(life.desk.connected() && life.desk.own.question.is_none());
    assert!(
        life.desk.voice.last.contains("Say “next”"),
        "{}",
        life.desk.voice.last
    );
    assert_eq!(
        (
            life.desk.s.text("plan"),
            plans::why_not(&life.desk.s, Plan::Paid, "")
        ),
        ("key", String::new())
    );
}

#[test]
fn the_code_gets_too_old() {
    let mut life = life(false);
    told(&life, [json!(["ffk_new", "ABCD2345", "https://x.example"])]);
    life.desk.connect_pc();
    life.answer();
    life.wait(15.0 * 60.0 + 5.0);
    assert!(
        life.desk.voice.last.contains("too old"),
        "{}",
        life.desk.voice.last
    );
    assert!(!life.desk.waits("account.asking"));
}

#[test]
fn disconnected_from_elsewhere() {
    let mut life = life(true);
    let no = Refused::new("This PC is not connected to an account.", "not_connected");
    life.world.0.borrow_mut().told.push_back(Err(no));
    life.desk.account_refresh();
    life.answer();
    assert!(life.desk.known().is_null());
    assert!(
        life.desk.voice.last.contains("not connected"),
        "{}",
        life.desk.voice.last
    );
}

#[test]
fn what_was_known_stays_when_the_office_does_not_answer() {
    let mut life = life(true);
    life.world
        .0
        .borrow_mut()
        .told
        .push_back(Err(Refused::new(office::AWAY, "away")));
    let said = hear(&mut life, "redeem code DIWALI50");
    assert!(said.contains("can't reach"), "{said}");
    life.desk.account_refresh();
    life.answer();
    assert_eq!(life.desk.left(), 1240.0);
}

#[test]
fn how_much_is_left() {
    let mut life = life(true);
    told(&life, [overview(1200.0)]);
    let said = hear(&mut life, "How many credits do I have left?");
    assert!(said.contains("1,200 credits left"), "{said}");
    assert!(
        said.contains("The Starter plan brings new ones on 25 January"),
        "{said}"
    );
}

#[test]
fn with_ones_own_keys_there_is_no_limit() {
    let mut life = life(false);
    life.desk.s.put("cloud_provider", "fireworks");
    life.desk.record_use(
        &json!({"input": 1_000_000, "cached": 900_000, "output": 10_000, "requests": 30}),
    );
    life.desk.record_use(&json!({"speech": 600}));
    let said = hear(&mut life, "how much have I used");
    assert_eq!(
        said,
        "You use keys of your own, so there is no limit. This month: 10 minutes of speech and 30 questions to the AI, about 7 rupees."
    );
}

#[test]
fn a_promo_code_is_said_spelled_or_asked_for() {
    for (said, code) in [
        ("Diwali fifty.", "DIWALI50"),
        ("D I W A L I five zero", "DIWALI50"),
        ("The code is XMAS", "XMAS"),
        ("it's summer 2026", "SUMMER2026"),
    ] {
        assert_eq!(code_of(said), code, "{said}");
    }
    let mut life = life(true);
    told(
        &life,
        [json!({"credits": 500, "left": 1740}), overview(1740.0)],
    );
    let said = hear(&mut life, "Redeem code Diwali fifty.");
    assert!(
        said.contains("gave you 500 credits") && said.contains("1,740"),
        "{said}"
    );
    hear(&mut life, "I have a promo code");
    assert!(life.desk.account_on());
    hear(&mut life, "D I W A L I five zero");
    let codes = asked(&life)
        .into_iter()
        .filter(|one| *one == Office::Redeem("DIWALI50".into()))
        .count();
    assert_eq!(codes, 2);
    hear(&mut life, "I have a promo code");
    hear(&mut life, "no, never mind");
    assert!(!life.desk.account_on());
}

#[test]
fn a_wrong_code() {
    let mut life = life(true);
    life.world.0.borrow_mut().told.push_back(Err(Refused::new(
        "This code is not valid.",
        "promo_invalid",
    )));
    let said = hear(&mut life, "redeem my promo code XMAS");
    assert_eq!(
        said,
        "XMAS: This code is not valid. Say “redeem code” to try it again."
    );
}

#[test]
fn what_is_meant_for_something_else() {
    let mut life = life(true);
    for text in [
        "apply the coupon SAVE50",
        "enter the code 482913",
        "redeem code SAVE20 at the checkout",
        "switch to Notepad",
        "get the train plan",
        "cancel my Netflix subscription",
        "sign in to my account",
        "what's my balance",
        "recharge my mobile",
        "buy milk",
    ] {
        assert!(!life.desk.account_hear(text), "{text}");
    }
    life.write("freefall.env", "");
    for text in ["buy credits", "redeem code DIWALI50", "connect my account"] {
        assert!(
            !life.desk.account_hear(text),
            "without the plan this is for a website"
        );
    }
}

#[test]
fn few_credits_are_told_once() {
    let mut life = life(true);
    for (left, words) in [
        (900.0, ""),
        (200.0, "only 200 credits left"),
        (150.0, ""),
        (0.0, "used up"),
        (-20.0, ""),
    ] {
        told(&life, [overview(left)]);
        life.desk.voice.last.clear();
        life.desk.account_refresh();
        life.answer();
        assert_eq!(life.desk.left(), left);
        let last = life.desk.voice.last.clone();
        assert!(
            if words.is_empty() {
                last.is_empty()
            } else {
                last.contains(words)
            },
            "{left}: {last}"
        );
    }
}

#[test]
fn enough_for_today() {
    let mut life = life(false);
    life.desk.s.put("day_limit", 100);
    life.desk.record_use(&json!({"speech": 600}));
    assert!(!life.desk.over_the_day());
    life.desk.record_use(&json!({"speech": 700}));
    assert!(life.desk.over_the_day());
    let mut use_ = life.desk.s.get("cloud_usage").clone();
    use_["daily"]["date"] = json!("2026-01-01");
    life.desk.s.put("cloud_usage", use_);
    assert!(!life.desk.over_the_day(), "a new day");
}

#[test]
fn a_plan_a_pack_and_the_thanks() {
    let mut life = life(true);
    told(&life, [json!("https://rzp.io/i/plus")]);
    let said = hear(&mut life, "Upgrade to the Plus plan.");
    assert!(said.contains("Plus, 599 rupees each month"), "{said}");
    assert_eq!(asked(&life).last(), Some(&Office::Subscribe("plus".into())));
    told(&life, [json!("https://rzp.io/i/small")]);
    hear(&mut life, "buy 600 credits");
    assert_eq!(asked(&life).last(), Some(&Office::TopUp("small".into())));
    assert_eq!(
        life.world.0.borrow().opened,
        ["https://rzp.io/i/plus", "https://rzp.io/i/small"]
    );
    told(&life, [overview(1240.0), overview(1840.0)]);
    life.wait(10.1);
    assert!(!life.desk.voice.last.contains("the payment is there"));
    life.wait(10.0);
    assert!(
        life.desk.voice.last.contains("the payment is there"),
        "{}",
        life.desk.voice.last
    );
    assert!(!life.desk.waits("account.asking"));
}

#[test]
fn what_there_is_to_buy() {
    let mut life = life(true);
    let said = hear(&mut life, "buy credits");
    assert!(
        said.contains("600 extra credits, 600 credits for 99 rupees"),
        "{said}"
    );
    let window = life.desk.window.as_ref().expect("the settings");
    assert!(voice::texts(&window.sheet).contains(&"Add credits".to_owned()));
}

#[test]
fn a_plan_ends_only_after_a_yes() {
    let mut life = life(true);
    hear(&mut life, "cancel my plan");
    life.desk.mine("No.");
    assert!(!asked(&life).contains(&Office::Cancel));
    hear(&mut life, "cancel my Freefall subscription");
    let mut ends = overview(1240.0);
    ends["plan"]["ends"] = json!(true);
    told(&life, [json!({"until": "2027-01-25T10:00:00.000Z"}), ends]);
    life.desk.mine("Yes.");
    life.answer();
    assert!(asked(&life).contains(&Office::Cancel));
    assert!(
        life.desk.voice.last.contains("is cancelled"),
        "{}",
        life.desk.voice.last
    );
    let said = hear(&mut life, "cancel my plan");
    assert!(said.contains("already"), "{said}");
}

#[test]
fn everything_on_the_page_can_be_done_by_voice() {
    let mut life = life(true);
    life.desk.open_settings("Plan");
    life.wait(1.0);
    let texts = |life: &Life| {
        voice::texts(&life.desk.window.as_ref().expect("a window").sheet)
            .join(" ")
            .to_lowercase()
    };
    assert!(texts(&life).contains("1,240 credits left"));
    told(&life, [json!("https://rzp.io/i/plus")]);
    assert!(life.desk.mine("Plus"));
    life.wait(0.1);
    assert_eq!(asked(&life).last(), Some(&Office::Subscribe("plus".into())));
    let sheet = &mut life.desk.window.as_mut().expect("a window").sheet;
    sheet.focus("promo", 0.0);
    life.desk.input(
        xenode_float::stage::Piece::Sheet,
        xenode_float::Input::Text("diwali50".into()),
    );
    told(
        &life,
        [json!({"credits": 500, "left": 1740}), overview(1740.0)],
    );
    assert!(life.desk.mine("redeem"));
    life.wait(0.1);
    life.answer();
    life.wait(0.1);
    assert!(
        texts(&life).contains("1,740 credits left"),
        "the page shows the new number"
    );
    assert!(life.desk.mine("250 credits"));
    assert_eq!(life.desk.s.number("day_limit"), 250.0);
}

#[test]
fn where_the_addresses_come_from() {
    let life = life(false);
    assert_eq!(
        (office::office().as_str(), office::gate().as_str()),
        ("https://office.example.com", GATE)
    );
    life.write("freefall.env", "# FREEFALL_OFFICE=https://no.example\nFREEFALL_OFFICE=\nFREEFALL_GATE = 'http://localhost:8091/'\n");
    life.write(
        ".env.local",
        "OTHER: x\nFREEFALL_OFFICE: https://drive.example.com/   # the office\n",
    );
    assert_eq!(
        (
            office::office().as_str(),
            office::gate().as_str(),
            office::there()
        ),
        ("https://drive.example.com", "http://127.0.0.1:8091", true)
    );
    for bad in [
        "http://example.com",
        "ftp://x.example",
        "https://user:x@example.com",
        "https://x.example?a=b",
        "nonsense",
    ] {
        life.write("freefall.env", &format!("FREEFALL_GATE={bad}"));
        assert_eq!(office::gate(), "", "{bad}");
    }
}

#[test]
fn its_model_need_not_be_tested() {
    let life = life(true);
    assert_eq!(
        (
            plans::sight(&life.desk.s, "freefall").as_str(),
            plans::sight(&life.desk.s, "gemini").as_str()
        ),
        ("pixels", "")
    );
}
