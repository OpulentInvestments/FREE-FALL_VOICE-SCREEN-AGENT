//! Signing in on the invented screen: what a page asks for, which field gets what, which button is pressed, and what is refused, as the Python
//! app does it there. See migration/play.py and migration/plays/forms.py.
#![cfg(windows)]

use serde_json::{Value, json};
use std::{fs, path::PathBuf, sync::Mutex};
use xenode_hands::{
    Body,
    forms::{self, Care, Look, Page, Sign, Told, What},
    steps::Hands,
};
use xenode_secrets::Login;
use xenode_theatre::{
    Theatre,
    play::{self, Play, told, written},
};

/// The folder for the file with the logins belongs to all tests here.
static ONE: Mutex<()> = Mutex::new(());

fn own_folder() -> PathBuf {
    let folder = std::env::temp_dir().join(format!("xenode-forms-{}", std::process::id()));
    // SAFETY: only one test at a time comes here, and all set the same.
    unsafe { std::env::set_var("XENODE_HOME", &folder) };
    _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).expect("a folder");
    folder
}

fn text<'a>(of: &'a Value, name: &str) -> &'a str {
    of[name].as_str().unwrap_or("")
}

fn bytes(hex: &str) -> Vec<u8> {
    let pairs = (0..hex.len()).step_by(2);
    pairs
        .map(|n| u8::from_str_radix(&hex[n..n + 2], 16).expect("a key"))
        .collect()
}

fn looked(look: Look) -> Value {
    json!({
        "place": look.place, "why": look.why, "passwords": look.passwords, "user": look.user, "code": look.code, "digits": look.digits,
        "filled": look.filled, "buttons": look.buttons,
    })
}

fn wait(body: &Body, args: &Value) {
    if let Some(seconds) = args["wait"].as_f64() {
        body.world.sleep(seconds);
    }
}

fn act(stage: &Theatre, body: &Body, play: &Play) -> Result<Value, String> {
    let args = &play.args;
    let focus = args["focus"].as_i64().unwrap_or(0) as isize;
    let win = || {
        let hwnd = args["hwnd"].as_i64().unwrap_or(11) as isize;
        body.world.info(hwnd).expect("the window")
    };
    let orders = || args["orders"].as_array().expect("orders").iter();
    match &*play.act {
        "look" => forms::look(&*body.world, &win())
            .map(looked)
            .map_err(|why| why.0),
        "typed" => forms::typed(&*body.world, &win())
            .map(Value::from)
            .map_err(|why| why.0),
        "sign" => {
            let logins: Vec<Login> =
                serde_json::from_value(args["logins"].clone()).expect("logins");
            let salt = bytes(args["salt"].as_str().unwrap_or(&"00".repeat(16)));
            let salt: [u8; 16] = salt.try_into().expect("sixteen");
            xenode_secrets::save(
                &xenode_secrets::file(),
                &logins,
                &bytes(text(args, "key")),
                &salt,
            )
            .expect("it is saved");
            wait(body, args);
            let mut out = vec![];
            for order in orders() {
                let order: Sign = serde_json::from_value(order.clone()).expect("an order");
                let mut hands = Hands::new(body.clone(), focus);
                out.push(told(body.run(|| hands.sign(&order, &|_| {}))));
                stage.write(json!(["then"]));
            }
            Ok(Value::Array(out))
        }
        "fill" => {
            let login: Login = serde_json::from_value(args["logins"][0].clone()).expect("a login");
            let win = body.world.foreground().expect("a window");
            let page = Page::open(&*body.world, &win).map_err(|why| why.0)?;
            let what = What::named(text(&args["order"], "what")).expect("a field");
            let care = Care {
                same: &|| body.world.foreground().as_ref() == Some(&win),
                stopped: &|| body.line.stopped(),
                seal: &|_| {},
            };
            forms::fill(&page, &login, what, text(&args["order"], "text"), &care)
                .map(told)
                .map_err(|why| format!("{why:?}"))
        }
        _ => {
            wait(body, args);
            let all = orders().map(|order| {
                let one = Told {
                    what: text(order, "what"),
                    place: text(order, "place"),
                    text: text(order, "text"),
                    sure: order["sure"] == true,
                };
                let mut hands = Hands::new(body.clone(), focus);
                told(body.run(|| hands.secret(&one, order["blind"] == true, &|| {})))
            });
            Ok(all.collect())
        }
    }
}

#[test]
fn a_page_is_filled_in_as_in_python() {
    same("forms");
}

/// Pages that were made at random. See migration/plays/formchance.py.
#[test]
fn any_page_is_filled_in_as_in_python() {
    same("formchance");
}

fn same(name: &str) {
    let _one = ONE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let folder = own_folder();
    play::all(name, |play| {
        let (stage, body) = play::open(&play.piece, vec![]);
        let result = act(&stage, &body, play);
        assert_eq!(result.is_err(), play.problem.is_some(), "{}", play.title);
        (stage.log(), result.map_or(Value::Null, written))
    });
    _ = fs::remove_dir_all(folder);
}
