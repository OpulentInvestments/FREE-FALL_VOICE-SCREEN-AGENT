//! A window with text fields of every kind that Windows has, and what somebody does with the cursor in them. What comes of it was written down by
//! the Python app: see migration/carets.py.
#![allow(dead_code)]

use serde_json::{Value, json};
use std::ffi::c_void;
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::{COLOR_BTNFACE, GetSysColorBrush},
        System::LibraryLoader::{GetModuleHandleW, LoadLibraryW},
        UI::{
            Accessibility::TreeScope_Descendants, Controls::EM_SETSEL,
            Input::KeyboardAndMouse::EnableWindow, WindowsAndMessaging::*,
        },
    },
    core::{HSTRING, PCWSTR, w},
};
use xenode_mind::window::Window;
use xenode_screen::{
    caret::{self, Caret, Spot},
    tree::{self, Element},
    windows as wins,
};

unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    wide: WPARAM,
    long: LPARAM,
) -> LRESULT {
    // SAFETY: Windows gives what it has been given.
    unsafe { DefWindowProcW(window, message, wide, long) }
}

/// One of each: 2 a line, 4 a password, 5 several lines, 6 only to be read, 7 off, 8 the field of WordPad, 9 a button, 10 a list to type in.
pub fn window() -> HWND {
    // SAFETY: plain calls. Every text lives until the call that uses it is over.
    unsafe {
        LoadLibraryW(w!("msftedit.dll")).expect("the field of WordPad");
        let own: HINSTANCE = GetModuleHandleW(None).expect("ourselves").into();
        let class = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: own,
            lpszClassName: w!("XenodeFields"),
            hbrBackground: GetSysColorBrush(COLOR_BTNFACE),
            ..Default::default()
        };
        RegisterClassW(&class);
        let window = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("XenodeFields"),
            w!("Fields - Notes of Asha"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            60,
            40,
            700,
            600,
            None,
            None,
            Some(own),
            None,
        )
        .expect("a window");
        let put = |class: PCWSTR, text: &str, style: i32, top: i32, high: i32, id: usize| {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                class,
                &HSTRING::from(text),
                WINDOW_STYLE(style as u32) | WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP,
                10,
                top,
                600,
                high,
                Some(window),
                Some(HMENU(id as *mut c_void)),
                Some(own),
                None,
            )
            .expect("a control")
        };
        let several = ES_MULTILINE | ES_AUTOVSCROLL;
        put(w!("EDIT"), "Asha Rao", ES_AUTOHSCROLL, 10, 24, 2);
        put(w!("EDIT"), "invented", ES_PASSWORD, 40, 24, 4);
        put(w!("EDIT"), "one\r\ntwo", several, 70, 90, 5);
        put(w!("EDIT"), "only to be read", ES_READONLY, 170, 24, 6);
        let off = put(w!("EDIT"), "it is off", 0, 200, 24, 7);
        _ = EnableWindow(off, false);
        put(w!("RICHEDIT50W"), "one\r\ntwo", several, 230, 90, 8);
        put(w!("BUTTON"), "Save", 0, 330, 28, 9);
        put(w!("COMBOBOX"), "Chennai", CBS_DROPDOWN, 370, 200, 10);
        window
    }
}

/// The control with this name in the code of its app.
fn find(win: &Window, id: &str) -> Element {
    let session = tree::session(win.hwnd).expect("the window answers");
    let fits = session.condition(30011, id).expect("a question");
    // SAFETY: a plain question.
    unsafe { session.root.FindFirst(TreeScope_Descendants, &fits) }.expect("the field")
}

fn told(spot: Spot) -> Value {
    json!({
        "text": spot.text, "before": spot.before, "chosen": spot.chosen, "after": spot.after,
        "lines": spot.lines, "name": spot.name,
    })
}

fn look(el: &Element, win: &Window, size: Option<usize>) -> Value {
    match caret::takes(el, win).expect("the field answers") {
        Err(Caret::Secret) => json!("secret"),
        Err(_) => Value::Null,
        Ok(()) => told(caret::spot(el, size).expect("the field answers")),
    }
}

/// Do the same steps as the Python app, and hold what comes of it against what came of it there. Gives what is different.
pub fn differences(hwnd: isize, steps: &[Value]) -> Vec<String> {
    let win = wins::info(hwnd).expect("the window");
    let mut wrong = vec![];
    for step in steps {
        let el = find(&win, step["id"].as_str().expect("a field"));
        let field = tree::number(&el, 30020, false).expect("an answer");
        let field = HWND(field.unwrap_or(0) as isize as *mut c_void);
        if let Some(text) = step["put"].as_str() {
            let text = HSTRING::from(text.replace('\n', "\r\n"));
            // SAFETY: the text lives until the call is over.
            unsafe {
                SendMessageW(
                    field,
                    WM_SETTEXT,
                    None,
                    Some(LPARAM(text.as_ptr() as isize)),
                )
            };
        }
        if let (Some(a), Some(b)) = (step["select"][0].as_u64(), step["select"][1].as_u64()) {
            // SAFETY: a plain call.
            unsafe {
                SendMessageW(
                    field,
                    EM_SETSEL,
                    Some(WPARAM(a as usize)),
                    Some(LPARAM(b as isize)),
                )
            };
        }
        let mut ours = json!({});
        if step["choose"].is_array() {
            let at = |n: usize| {
                let one = &step["choose"][n];
                let words = one[0].as_str().expect("words");
                (words, one[1].as_u64().expect("a number") as usize)
            };
            ours["good"] = json!(caret::choose_in(&el, at(0), at(1)).unwrap_or(false));
        }
        for (name, size) in [("near", Some(3)), ("whole", None)] {
            ours[name] = look(&el, &win, size);
        }
        for (name, one) in ours.as_object().expect("results") {
            if step[name] != *one {
                let what = json!([step["id"], step["put"], step["select"], step["choose"]]);
                wrong.push(format!(
                    "{what} {name}\n  Python {}\n  Rust   {one}",
                    step[name]
                ));
            }
        }
    }
    wrong
}
