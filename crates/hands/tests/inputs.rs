//! What is handed to Windows for each key, letter, button and move: byte for byte what the Python app hands over. See migration/inputs.py. Nothing
//! is sent here.
#![cfg(windows)]

use serde_json::{Value, json};
use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_KEYBOARD};
use xenode_hands::{
    input::{self, Event, Which},
    real::packed,
};

fn raw(one: &INPUT) -> Value {
    // SAFETY: the kind says which part of the union is there.
    unsafe {
        if one.r#type == INPUT_KEYBOARD {
            let key = one.Anonymous.ki;
            json!([
                1,
                key.wVk.0,
                key.wScan,
                key.dwFlags.0,
                key.time,
                key.dwExtraInfo
            ])
        } else {
            let mouse = one.Anonymous.mi;
            json!([
                0,
                mouse.dx,
                mouse.dy,
                mouse.mouseData,
                mouse.dwFlags.0,
                mouse.time,
                mouse.dwExtraInfo
            ])
        }
    }
}

fn codes(value: &[Value]) -> Vec<u16> {
    value
        .iter()
        .map(|n| n.as_u64().expect("a key") as u16)
        .collect()
}

#[test]
fn windows_gets_the_same_bytes() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../migration/fixtures/inputs.json"
    );
    let text = std::fs::read_to_string(path).expect("the records");
    let records: Vec<Value> = serde_json::from_str(&text).expect("JSON");
    assert_eq!(size_of::<INPUT>(), 40);
    let press = |which, times| {
        let one = [false, true].map(|up| input::button(which, up));
        one.repeat(times)
    };
    for record in &records {
        let args = record["args"].as_array().expect("arguments");
        let (what, number) = (record["what"].as_str().unwrap_or(""), |n: usize| {
            args[n].as_f64().expect("a number")
        });
        let events: Vec<Event> = match what {
            "keys" => input::chord(&codes(args)),
            "shortcut" => input::shortcut(&codes(args)),
            "letters" => {
                let newline = codes(args[1].as_array().expect("keys"));
                let text = args[0].as_str().expect("a text");
                text.chars()
                    .flat_map(|c| input::letter(c, &newline))
                    .collect()
            }
            "left" | "pointer click" => press(Which::Left, 1),
            "pointer double" => press(Which::Left, 2),
            "right" | "pointer right" => press(Which::Right, 1),
            "pointer move" => vec![],
            "wheel" => vec![Event::Wheel {
                notches: number(0) as i32,
                sideways: args[1] == true,
            }],
            "move" => {
                let room = serde_json::from_value(args[2].clone()).expect("a room");
                vec![input::to(number(0), number(1), room)]
            }
            other => panic!("nobody knows {other}"),
        };
        let got: Vec<Value> = packed(&events, |code| (code * 7) & 0xFF)
            .iter()
            .map(raw)
            .collect();
        assert_eq!(Value::Array(got), record["raw"], "{record}");
    }
}
