//! What this app reads from the windows of a desktop: look DESKTOP OUT.json [TITLE]. The same comes out of migration/screens.py.

use serde_json::{Map, Value, json};
use std::time::{Duration, Instant};
use windows::{
    Win32::{
        Foundation::GENERIC_ALL,
        System::StationsAndDesktops::{DESKTOP_CONTROL_FLAGS, OpenDesktopW, SetThreadDesktop},
    },
    core::HSTRING,
};
use xenode_lines::listed;
use xenode_mind::{rows::Row, window::Window};
use xenode_screen::{
    Seen, access,
    tree::{self, Entry, Walk},
    windows as wins,
};

fn slim(row: Row) -> Value {
    let mut all = Map::new();
    let mut put = |name: &str, value: Value| {
        if !value.is_null() && value != json!("") && value != json!(false) {
            all.insert(name.into(), value);
        }
    };
    put("title", row.title.into());
    put("kind", row.kind.into());
    put("rect", json!(row.rect));
    put("enabled", row.enabled.into());
    put("selected", row.selected.into());
    put("value", row.value.into());
    put("togglable", row.togglable.into());
    put("toggle", row.toggle.into());
    put("focused", row.focused.into());
    put("expanded", row.expanded.into());
    put("readonly", row.readonly.into());
    put("help", row.help.into());
    put("id", row.id.into());
    put("sealed", row.sealed.into());
    put("filled", row.filled.into());
    Value::Object(all)
}

fn entry(one: Entry) -> Value {
    let mut all = Map::new();
    let mut put = |name: &str, value: Value| {
        if !value.is_null() && value != json!("") && value != json!(false) {
            all.insert(name.into(), value);
        }
    };
    put("role", one.role.into());
    put("title", one.title.into());
    put("rect", json!(one.rect));
    put("enabled", one.enabled.into());
    put("id", one.id.into());
    put("help", one.help.into());
    put("ancestor", one.ancestor.into());
    put("layer", one.layer.into());
    put(
        "parent_row",
        one.row.map_or(Value::Null, |row| json!([row.0, row.1])),
    );
    Value::Object(all)
}

fn told(result: Seen<Value>) -> Value {
    result.unwrap_or(json!("it did not answer"))
}

fn rows(all: Vec<Row>) -> Value {
    all.into_iter().map(slim).collect()
}

fn walked(win: &Window, documents: bool, frame_only: bool) -> Value {
    let how = Walk {
        seconds: 8.0,
        documents,
        frame_only,
    };
    told(
        tree::inspect(win, how, &mut |_, _| Ok(false))
            .map(|(all, _)| all.into_iter().map(entry).collect()),
    )
}

fn keyboard(win: &Window) -> Value {
    let Some(one) = access::focused(win.hwnd) else {
        return json!({});
    };
    let mut all = json!({"role": one.role, "text": one.text, "password": one.password, "value": one.value, "name": one.name});
    let map = all.as_object_mut().expect("a map");
    map.retain(|_, value| !value.is_null() && *value != json!(false) && *value != json!(""));
    all
}

fn listed_as(win: &Window, whole: bool) -> Value {
    told(tree::on_screen(win, true).map(|rows| {
        let browser = listed::BROWSERS.contains(&&*win.exe);
        let rows = listed::shortlist(&rows, win.rect, browser, whole);
        listed::written(&listed::public(&listed::together(rows, &[]))).into()
    }))
}

fn main() {
    wins::count_in_pixels();
    let args: Vec<String> = std::env::args().collect();
    // SAFETY: this thread has no window. The desktop stays open until the program is over.
    unsafe {
        let desktop = OpenDesktopW(
            &HSTRING::from(&args[1]),
            DESKTOP_CONTROL_FLAGS(0),
            false,
            GENERIC_ALL.0,
        );
        SetThreadDesktop(desktop.expect("that desktop")).expect("we are there");
    }
    let only = args.get(3).cloned().unwrap_or_default();
    let mut out = Vec::new();
    for win in wins::top_windows() {
        if !win.title.contains(&only) {
            continue;
        }
        _ = tree::on_screen(&win, true); // a browser lists its parts only from the first question on
        std::thread::sleep(Duration::from_millis(400));
        let mut times = Vec::new();
        let mut states = Ok(Vec::new());
        for _ in 0..7 {
            let began = Instant::now();
            states = tree::on_screen(&win, true);
            times.push(began.elapsed().as_secs_f64() * 1000.0);
        }
        times.sort_by(f64::total_cmp);
        let took = times[3];
        let many = states.as_ref().map_or(0, Vec::len);
        out.push(json!({
            "title": win.title,
            "cls": win.cls,
            "exe": win.exe,
            "rect": win.rect,
            "app": wins::product(win.pid),
            "float": wins::is_float(Some(&win)),
            "tool": wins::is_tool(win.hwnd),
            "guarded": wins::protected_reason(Some(&win)).unwrap_or_default(),
            "states": told(states.map(rows)),
            "plain": told(tree::on_screen(&win, false).map(rows)),
            "links": told(tree::links(&win).map(|all| json!(all))),
            "tabs": told(tree::names(&win, 50019).map(Value::from)),
            "text": told(tree::page_text(&win, 20000).map(Value::from)),
            "console": told(tree::console(&win).map(|one| json!(one))),
            "masks": told(tree::masks(&win).map(|all| json!(all))),
            "sealed": told(tree::sealed(&win).map(rows)),
            "walk": walked(&win, false, false),
            "documents": walked(&win, true, false),
            "frame": walked(&win, true, true),
            "fields": wins::window_text_deep(win.hwnd, 20000),
            "keyboard": keyboard(&win),
            "list": listed_as(&win, false),
            "whole": listed_as(&win, true),
        }));
        let title: String = win.title.chars().take(50).collect();
        eprintln!("{title}: {many} rows in {took:.0} ms, the median of seven");
    }
    let text = serde_json::to_string_pretty(&out).expect("JSON");
    std::fs::write(&args[2], text).expect("written");
}
