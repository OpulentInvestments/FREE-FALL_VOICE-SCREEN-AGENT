//! The door for Python: the same stage as a library. A question goes in as JSON, and the answer comes out as JSON.

use crate::{Piece, Theatre};
use serde_json::{Value, json};
use std::{
    ffi::{CStr, CString, c_char, c_int},
    sync::Mutex,
};
use xenode_hands::{
    input::{Event, Which},
    world::{Caret, Show, Tab, World},
};
use xenode_mind::window::Window;
use xenode_screen::{
    dots::{Dot, View},
    form::{Is, Text},
};

static STAGE: Mutex<Option<Theatre>> = Mutex::new(None);

fn with<T>(act: impl FnOnce(&Theatre) -> T) -> Option<T> {
    let stage = STAGE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    stage.as_ref().map(act)
}

fn window(value: &Value) -> Window {
    serde_json::from_value(value.clone()).unwrap_or_default()
}

fn told<T>(result: xenode_screen::Seen<T>, tell: impl FnOnce(T) -> Value) -> Value {
    match result {
        Ok(one) => tell(one),
        Err(why) => json!({"unseen": why.0}),
    }
}

/// One thing that a program sends: ["key", code, up, far], ["letter", unit, up], ["move", x, y], ["button", name, up], ["wheel", n, sideways]
fn event(value: &Value) -> Option<Event> {
    let number = |n: usize| value[n].as_i64().unwrap_or(0);
    let yes = |n: usize| value[n].as_bool().unwrap_or(false);
    Some(match value[0].as_str()? {
        "key" => Event::Key {
            code: number(1) as u16,
            up: yes(2),
            far: yes(3),
        },
        "letter" => Event::Letter {
            unit: number(1) as u16,
            up: yes(2),
        },
        "move" => Event::Move {
            x: number(1) as i32,
            y: number(2) as i32,
        },
        "button" => Event::Button {
            which: match value[1].as_str()? {
                "Right" => Which::Right,
                "Middle" => Which::Middle,
                _ => Which::Left,
            },
            up: yes(2),
        },
        "wheel" => Event::Wheel {
            notches: number(1) as i32,
            sideways: yes(2),
        },
        _ => return None,
    })
}

/// The controls of a window themselves: [window, what, control, …]
fn form(stage: &Theatre, a: &Value) -> Value {
    let form = match stage.form(&window(&a[0])) {
        Ok(form) => form,
        Err(why) => return json!({"unseen": why.0}),
    };
    let el = a[2].as_u64().unwrap_or(0) as usize;
    match a[1].as_str().unwrap_or("") {
        "search" => {
            let kinds: Vec<i32> = serde_json::from_value(a[2].clone()).unwrap_or_default();
            told(form.search(&kinds), |all| json!(all))
        }
        "above" => told(form.above(el), |one| json!(one)),
        "id" => told(form.id(el), |one| json!(one)),
        "focus" => told(form.focus(el), |()| Value::Null),
        "put" => told(form.put(el, a[3].as_str().unwrap_or("")), |()| Value::Null),
        "press" => told(form.press(el), |()| Value::Null),
        "prop" => match a[3].as_i64().unwrap_or(0) {
            30001 => told(form.place(el), |one| json!(one)),
            30002 => told(form.process(el), |one| json!(one)),
            30003 => told(form.kind(el), |one| json!(one)),
            30005 => told(form.text(el, Text::Name), |one| json!(one)),
            30008 => told(form.is(el, Is::Focused), |one| json!(one)),
            30010 => told(form.is(el, Is::Enabled), |one| json!(one)),
            30019 => told(form.is(el, Is::Secret), |one| json!(one)),
            30022 => told(form.is(el, Is::Hidden), |one| json!(one)),
            30045 => told(form.text(el, Text::Value), |one| json!(one)),
            30046 => told(form.is(el, Is::Readonly), |one| json!(one)),
            _ => json!({"unseen": "nobody knows that"}),
        },
        _ => Value::Null, // it is open
    }
}

fn asked(name: &str, a: &Value) -> Value {
    let hwnd = || a[0].as_i64().unwrap_or(0) as isize;
    let text = |n: usize| a[n].as_str().unwrap_or("").to_owned();
    let number = |n: usize| a[n].as_i64().unwrap_or(0) as i32;
    let rect = |n: usize| -> [i32; 4] { serde_json::from_value(a[n].clone()).unwrap_or_default() };
    if name == "begin" {
        let piece: Piece = match serde_json::from_value(a[0].clone()) {
            Ok(piece) => piece,
            Err(why) => return json!({"unseen": why.to_string()}),
        };
        *STAGE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Theatre::new(piece));
        return Value::Null;
    }
    with(|stage| match name {
        "now" => json!(stage.now()),
        "sleep" => {
            // Python fetches itself what the user says
            stage.stage().wait(a[0].as_f64().unwrap_or(0.0));
            Value::Null
        }
        "takes" => {
            // The user is heard only when Python waits the next time
            stage.stage().wait(a[0].as_f64().unwrap_or(0.0));
            Value::Null
        }
        "log" => json!(stage.log()),
        "write" => {
            stage.write(a[0].clone());
            Value::Null
        }
        "effect" => {
            if let Ok(what) = serde_json::from_value(a[0].clone()) {
                stage.stage().happens(what);
            }
            Value::Null
        }
        "voice" => {
            let mut now = stage.stage();
            json!(std::mem::take(&mut now.voice))
        }
        "told" => {
            let mut now = stage.stage();
            json!(now.told(&text(0), 0))
        }
        "front" => json!(stage.front()),
        "root_owner" => json!(stage.root_owner(hwnd())),
        "info" => json!(stage.info(hwnd())),
        "state" => {
            let now = stage.state(hwnd());
            json!({
                "exists": now.exists, "visible": now.visible, "minimised": now.minimised,
                "maximised": now.maximised, "cloaked": now.cloaked,
            })
        }
        "top_windows" => json!(stage.top_windows()),
        "popups" => json!(stage.popups(&window(&a[0]))),
        "asks_in" => json!(stage.asks_in(hwnd())),
        "inner" => json!(stage.inner(hwnd())),
        "shell" => json!(stage.shell(&text(0))),
        "window_at" => json!(stage.window_at(number(0), number(1))),
        "part_of" => json!(stage.part_of(Some(&window(&a[0])), &window(&a[1]))),
        "hangs" => json!(stage.hangs(hwnd())),
        "answers" => json!(stage.answers(hwnd())),
        "is_tool" => json!(stage.is_tool(hwnd())),
        "is_float" => json!(stage.is_float(&window(&a[0]))),
        "floats" => json!(stage.floats(&window(&a[0]), number(1) as u32)),
        "bare_frame" => json!(stage.bare_frame(hwnd())),
        "elevated" => json!(stage.elevated(number(0) as u32)),
        "product" => json!(stage.product(number(0) as u32)),
        "shut_out" => json!(stage.shut_out()),
        "shell_over" => json!(stage.shell_over()),
        "folder" => json!(stage.folder(&window(&a[0]))),
        "dialog_folder" => json!(stage.dialog_folder(&window(&a[0]))),
        "scale" => json!(stage.scale(hwnd())),
        "screen" => json!(stage.screen_of(0)),
        "taskbar" => json!(stage.taskbar()),
        "raise" => {
            stage.raise(hwnd(), 0);
            Value::Null
        }
        "show" => {
            let how = match a[1].as_i64() {
                Some(6) => Show::Minimized,
                Some(3) => Show::Maximized,
                Some(9) => Show::Restored,
                _ => return Value::Null,
            };
            stage.show(hwnd(), how);
            Value::Null
        }
        "close" => {
            stage.close(hwnd());
            Value::Null
        }
        "place" => {
            let size: Option<(i32, i32)> = serde_json::from_value(a[3].clone()).unwrap_or(None);
            json!(stage.place(hwnd(), number(1), number(2), size))
        }
        "open" => json!(stage.open(&text(0), &text(1))),
        "lock" => {
            stage.lock();
            Value::Null
        }
        "rows" => told(stage.rows(&window(&a[0]), a[1].as_bool().unwrap_or(false)), |rows| {
            let states = a[1].as_bool().unwrap_or(false);
            let one = |row: &xenode_mind::rows::Row| {
                let mut out = json!({
                    "title": row.title, "kind": row.kind, "rect": row.rect, "enabled": row.enabled,
                    "selected": row.selected,
                });
                if states {
                    let more = json!({
                        "value": row.value, "togglable": row.togglable, "toggle": row.toggle,
                        "focused": row.focused, "expanded": row.expanded, "readonly": row.readonly,
                        "help": row.help, "id": row.id,
                    });
                    if let (Some(out), Some(more)) = (out.as_object_mut(), more.as_object()) {
                        out.extend(more.clone());
                    }
                }
                out
            };
            json!(rows.iter().map(one).collect::<Vec<_>>())
        }),
        "links" => told(stage.links(&window(&a[0])), |one| json!(one)),
        "names" => told(stage.names(&window(&a[0]), number(1)), |one| json!(one)),
        "press" => told(
            stage.press(&window(&a[0]), number(1), &text(2), rect(3)),
            |one| json!(one),
        ),
        "into_view" => told(
            stage.bring(&window(&a[0]), number(1), &text(2), rect(3)),
            |one| json!(one),
        ),
        "at" => told(stage.at(&window(&a[0]), number(1), number(2)), |one| {
            one.map_or(Value::Null, |row| {
                json!({"title": row.title, "kind": row.kind, "rect": row.rect})
            })
        }),
        "page_text" => told(
            stage.page_text(&window(&a[0]), number(1) as usize),
            |one| json!(one),
        ),
        "console" => told(stage.console(&window(&a[0])), |one| json!(one)),
        "focused_text" => told(stage.focused_text(&window(&a[0])), |one| json!(one)),
        "focus_name" => told(stage.focus_name(&window(&a[0])), |one| json!(one)),
        "mark" => told(stage.mark(&window(&a[0]), &text(1)), |one| json!(one)),
        "caret" => told(
            stage.caret(&window(&a[0]), a[1].as_u64().map(|size| size as usize)),
            |one| match one {
                Caret::Nowhere => Value::Null,
                Caret::Secret => "secret".into(),
                Caret::In(spot) => json!({
                    "text": spot.text, "before": spot.before, "chosen": spot.chosen,
                    "after": spot.after, "lines": spot.lines, "name": spot.name,
                }),
            },
        ),
        "choose_words" => {
            let at = |one: &Value| {
                let words = one[0].as_str().unwrap_or("").to_owned();
                (words, one[1].as_u64().unwrap_or(0) as usize)
            };
            let (first, last) = (at(&a[1]), at(&a[2]));
            let chosen =
                stage.choose_words(&window(&a[0]), (&first.0, first.1), (&last.0, last.1));
            told(chosen, |one| json!(one))
        }
        "reveal" => told(stage.reveal(&window(&a[0]), &text(1)), |one| json!(one)),
        "masks" => told(stage.masks(&window(&a[0])), |one| json!(one)),
        "sealed" => told(stage.sealed(&window(&a[0])), |rows| {
            let one = |row: &xenode_mind::rows::Row| {
                json!({
                    "title": row.title, "kind": row.kind, "rect": row.rect, "enabled": row.enabled,
                    "focused": row.focused, "filled": row.filled, "sealed": true, "selected": false,
                    "value": "",
                })
            };
            json!(rows.iter().map(one).collect::<Vec<_>>())
        }),
        "scroll" => json!(stage.scroll(&window(&a[0]), &text(1), &text(2), &mut || true)),
        "tabs" => told(stage.tabs(&window(&a[0])), |tabs| {
            let one = |tab: &Tab| json!([tab.title, tab.rect, tab.active, tab.host]);
            json!(tabs.iter().map(one).collect::<Vec<_>>())
        }),
        "choose_tab" => {
            let tab = Tab {
                title: text(1),
                rect: rect(2),
                active: false,
                host: text(3),
            };
            let by_host = a[4].as_bool().unwrap_or(false);
            let chosen = stage.choose_tab(&window(&a[0]), &tab, by_host, &mut || true);
            told(chosen, |one| json!(one))
        }
        "close_tabs" => {
            let names: Vec<String> = serde_json::from_value(a[1].clone()).unwrap_or_default();
            let mut left = names;
            let mut gone = |title: &str| {
                let at = left.iter().position(|one| one == title);
                at.map(|at| left.remove(at)).is_some()
            };
            told(
                stage.close_tabs(&window(&a[0]), &mut gone, &mut || true),
                |one| json!(one),
            )
        }
        "address" => json!(stage.address(&window(&a[0]), a[1].as_bool().unwrap_or(false))),
        "covered" => told(
            stage.pictured(rect(0), number(1) as u32, a[2].as_bool().unwrap_or(false)),
            |one| json!(one.covered),
        ),
        "form" => form(stage, a),
        "into_sealed" => told(stage.enter_sealed(&window(&a[0])), |one| json!(one)),
        "program" => json!(stage.program(number(0) as u32)),
        "replaceable" => json!(stage.replaceable(&text(0))),
        "room" => json!(stage.room()),
        "cursor" => json!(stage.cursor()),
        "send" => {
            let all = a[0].as_array().map_or(&[][..], |all| all);
            let events: Vec<Event> = all.iter().filter_map(event).collect();
            json!(events.len() == all.len() && stage.send(&events))
        }
        "held" => json!(stage.held(number(0) as u16)),
        "key_of" => json!(stage.key_of(text(0).chars().next().unwrap_or(' '), 0)),
        "insert" => json!(stage.insert(&window(&a[0]), &text(1))),
        "loud" => json!(stage.loud()),
        "volume" => match stage.volume(&text(0)) {
            Ok(said) => json!(said),
            Err(why) => json!({"unseen": why}),
        },
        "playing" => told(stage.playing(), |all| {
            let one = |p: &xenode_hands::world::Playing| {
                json!({"source": p.source, "state": p.state, "title": p.title, "artist": p.artist})
            };
            json!(all.iter().map(one).collect::<Vec<_>>())
        }),
        "player" => match stage.player(&text(0)) {
            Ok(said) => json!(said),
            Err(why) => json!({"unseen": why}),
        },
        _ => json!({"unseen": format!("nobody knows {name}")}),
    })
    .unwrap_or(Value::Null)
}

/// Ask something: `["name", [arguments]]`. The answer is released with `theatre_free`.
///
/// # Safety
/// `question` is a text that ends with a zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn theatre_ask(question: *const c_char) -> *mut c_char {
    // SAFETY: the caller gives such a text.
    let text = unsafe { CStr::from_ptr(question) }.to_string_lossy();
    let value: Value = serde_json::from_str(&text).unwrap_or_default();
    let answer = asked(value[0].as_str().unwrap_or(""), &value[1]).to_string();
    CString::new(answer.replace('\0', ""))
        .unwrap_or_default()
        .into_raw()
}

/// # Safety
/// `answer` comes from `theatre_ask`, and is released only once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn theatre_free(answer: *mut c_char) {
    if !answer.is_null() {
        // SAFETY: it was made there.
        drop(unsafe { CString::from_raw(answer) });
    }
}

/// What the stage has written in a picture: `[[text, [left, top, right, bottom]], …]`. Released with `theatre_free`.
///
/// # Safety
/// `dots` holds `wide * high * 3` bytes: blue, green and red of each dot.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn theatre_read(dots: *const u8, wide: c_int, high: c_int) -> *mut c_char {
    let (wide, high) = (wide.max(0) as usize, high.max(0) as usize);
    // SAFETY: the caller gives so many.
    let bytes = unsafe { std::slice::from_raw_parts(dots, wide * high * 3) };
    let dots: Vec<Dot> = bytes
        .as_chunks::<3>()
        .0
        .iter()
        .map(|[b, g, r]| [*b, *g, *r, 0])
        .collect();
    let told = json!(crate::shapes::read(View::new(&dots, wide, high))).to_string();
    CString::new(told).unwrap_or_default().into_raw()
}

/// The dots of a part of the screen, four bytes for each: blue, green, red, nothing. `kind` 0: as it is, made smaller by leaving dots out.
/// 1: as a picture is taken, with passwords in black. 2: the same for a page to sign in.
///
/// # Safety
/// There is room for `wide * high * 4` bytes in `out`.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn theatre_dots(
    left: c_int,
    top: c_int,
    right: c_int,
    bottom: c_int,
    wide: c_int,
    high: c_int,
    own: c_int,
    kind: c_int,
    out: *mut u8,
) -> bool {
    let part = [left, top, right, bottom];
    let picture = with(|stage| {
        if kind == 0 {
            return Some(stage.shrunk(part, wide as usize, high as usize));
        }
        stage
            .pictured(part, own as u32, kind == 2)
            .ok()
            .map(|one| one.picture)
    });
    let Some(Some(picture)) = picture else {
        return false;
    };
    if (picture.wide, picture.high) != (wide as usize, high as usize) {
        return false;
    }
    // SAFETY: the caller has made that room.
    let out = unsafe { std::slice::from_raw_parts_mut(out, picture.dots.len() * 4) };
    for (four, [r, g, b]) in out.as_chunks_mut::<4>().0.iter_mut().zip(&picture.dots) {
        *four = [*b, *g, *r, 0];
    }
    true
}
