//! A desktop that nobody sees, and a window with the usual controls of Windows and invented words. The user's screen, mouse and keyboard are
//! left alone.
#![allow(dead_code)]

use std::{ffi::c_void, thread};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::{COLOR_BTNFACE, GetSysColorBrush, UpdateWindow},
        System::{LibraryLoader::GetModuleHandleW, StationsAndDesktops::*},
        UI::{Controls::*, Input::KeyboardAndMouse::SetFocus, WindowsAndMessaging::*},
    },
    core::{HSTRING, PCWSTR, PWSTR, w},
};

/// Do something on a desktop of this name that only exists for it.
pub fn unseen<T: Send + 'static>(name: &str, then: impl FnOnce() -> T + Send + 'static) -> T {
    let name = HSTRING::from(name);
    let done = thread::spawn(move || {
        // SAFETY: this thread has no window yet, so it can move to the new desktop. That is closed when it has ended.
        let desktop = unsafe {
            let made = CreateDesktopW(
                &name,
                None,
                None,
                DESKTOP_CONTROL_FLAGS(0),
                GENERIC_ALL.0,
                None,
            )
            .expect("a desktop of its own");
            SetThreadDesktop(made).expect("this thread lives there now");
            made.0 as usize
        };
        (then(), desktop)
    })
    .join();
    let (result, desktop) = done.expect("it went well");
    // SAFETY: nobody uses it any more.
    unsafe { _ = CloseDesktop(HDESK(desktop as *mut c_void)) };
    result
}

unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    wide: WPARAM,
    long: LPARAM,
) -> LRESULT {
    // SAFETY: Windows gives what it has been given.
    unsafe {
        if message == WM_DESTROY {
            PostQuitMessage(0);
        }
        DefWindowProcW(window, message, wide, long)
    }
}

fn letters(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// A window with one of each. Gives its handle, and that of its first field.
pub fn window() -> (HWND, HWND) {
    // SAFETY: plain calls. Every text lives until the call that uses it is over.
    unsafe {
        let all = INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_WIN95_CLASSES | ICC_STANDARD_CLASSES,
        };
        _ = InitCommonControlsEx(&all);
        let own: HINSTANCE = GetModuleHandleW(None).expect("ourselves").into();
        let class = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: own,
            lpszClassName: w!("XenodeSample"),
            hbrBackground: GetSysColorBrush(COLOR_BTNFACE),
            ..Default::default()
        };
        RegisterClassW(&class);
        let menu = CreateMenu().expect("a menu");
        let file = CreatePopupMenu().expect("a menu");
        for (n, name) in ["&Open…\tCtrl+O", "&Save\tCtrl+S", "E&xit"]
            .iter()
            .enumerate()
        {
            _ = AppendMenuW(file, MF_STRING, 100 + n, &HSTRING::from(*name));
        }
        _ = AppendMenuW(menu, MF_POPUP, file.0 as usize, w!("&File"));
        _ = AppendMenuW(menu, MF_STRING, 120, w!("&Help"));
        let window = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("XenodeSample"),
            w!("Sample - Notes of Asha"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            60,
            40,
            900,
            700,
            None,
            Some(menu),
            Some(own),
            None,
        )
        .expect("a window");
        let put = |class: PCWSTR, text: &str, style: u32, at: [i32; 4], id: usize| -> HWND {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                class,
                &HSTRING::from(text),
                WINDOW_STYLE(style) | WS_CHILD | WS_VISIBLE,
                at[0],
                at[1],
                at[2],
                at[3],
                Some(window),
                Some(HMENU(id as *mut c_void)),
                Some(own),
                None,
            )
            .expect("a control")
        };
        let tab = WS_TABSTOP.0;
        put(w!("STATIC"), "&Name:", 0, [10, 12, 70, 20], 1);
        let field = put(
            w!("EDIT"),
            "Asha Rao",
            tab | WS_BORDER.0 | ES_AUTOHSCROLL as u32,
            [90, 10, 200, 24],
            2,
        );
        put(w!("STATIC"), "&Password:", 0, [10, 42, 70, 20], 3);
        put(
            w!("EDIT"),
            "invented",
            tab | WS_BORDER.0 | ES_PASSWORD as u32,
            [90, 40, 200, 24],
            4,
        );
        put(
            w!("EDIT"),
            "First line\r\nSecond line, with 3 numbers: 12.50",
            tab | WS_BORDER.0 | ES_MULTILINE as u32 | ES_AUTOVSCROLL as u32 | WS_VSCROLL.0,
            [10, 75, 280, 90],
            5,
        );
        put(w!("BUTTON"), "&Save", tab, [310, 10, 90, 28], 6);
        let off = put(
            w!("BUTTON"),
            "Send",
            tab | WS_DISABLED.0,
            [410, 10, 90, 28],
            7,
        );
        assert!(!off.is_invalid());
        let check = put(
            w!("BUTTON"),
            "Remember me",
            tab | BS_AUTOCHECKBOX as u32,
            [310, 45, 180, 22],
            8,
        );
        SendMessageW(check, BM_SETCHECK, Some(WPARAM(1)), None);
        let third = put(
            w!("BUTTON"),
            "Some of them",
            tab | BS_AUTO3STATE as u32,
            [310, 70, 180, 22],
            9,
        );
        SendMessageW(third, BM_SETCHECK, Some(WPARAM(2)), None);
        put(
            w!("BUTTON"),
            "How to pay",
            BS_GROUPBOX as u32,
            [310, 100, 200, 80],
            10,
        );
        let radio = put(
            w!("BUTTON"),
            "By card",
            tab | BS_AUTORADIOBUTTON as u32 | WS_GROUP.0,
            [325, 120, 160, 22],
            11,
        );
        SendMessageW(radio, BM_SETCHECK, Some(WPARAM(1)), None);
        put(
            w!("BUTTON"),
            "By bank",
            BS_AUTORADIOBUTTON as u32,
            [325, 145, 160, 22],
            12,
        );
        let combo = put(
            w!("COMBOBOX"),
            "",
            tab | CBS_DROPDOWNLIST as u32 | WS_VSCROLL.0,
            [10, 180, 200, 200],
            13,
        );
        for city in ["Coimbatore", "Chennai", "Madurai"] {
            SendMessageW(
                combo,
                CB_ADDSTRING,
                None,
                Some(LPARAM(letters(city).as_ptr() as isize)),
            );
        }
        SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(1)), None);
        let list = put(
            w!("LISTBOX"),
            "",
            tab | WS_BORDER.0 | WS_VSCROLL.0 | LBS_NOTIFY as u32,
            [10, 215, 200, 90],
            14,
        );
        for n in 1..=30 {
            SendMessageW(
                list,
                LB_ADDSTRING,
                None,
                Some(LPARAM(letters(&format!("Line {n}")).as_ptr() as isize)),
            );
        }
        SendMessageW(list, LB_SETCURSEL, Some(WPARAM(2)), None);
        let slider = put(
            w!("msctls_trackbar32"),
            "Volume",
            tab,
            [310, 190, 200, 30],
            15,
        );
        SendMessageW(slider, TBM_SETPOS, Some(WPARAM(1)), Some(LPARAM(40)));
        let bar = put(w!("msctls_progress32"), "", 0, [310, 225, 200, 20], 16);
        SendMessageW(bar, PBM_SETPOS, Some(WPARAM(30)), None);
        let tabs = put(w!("SysTabControl32"), "", tab, [530, 10, 330, 180], 18);
        for (n, name) in ["Letters", "Calendar", "Bills"].iter().enumerate() {
            let mut name = letters(name);
            let one = TCITEMW {
                mask: TCIF_TEXT,
                pszText: PWSTR(name.as_mut_ptr()),
                ..Default::default()
            };
            SendMessageW(
                tabs,
                TCM_INSERTITEMW,
                Some(WPARAM(n)),
                Some(LPARAM(&raw const one as isize)),
            );
        }
        SendMessageW(tabs, TCM_SETCURSEL, Some(WPARAM(1)), None);
        let tree = put(
            w!("SysTreeView32"),
            "",
            tab | WS_BORDER.0 | TVS_HASBUTTONS | TVS_HASLINES | TVS_LINESATROOT,
            [530, 200, 330, 150],
            19,
        );
        let mut above = 0isize;
        for (name, below) in [
            ("Mail", false),
            ("Inbox", true),
            ("Sent", true),
            ("Notes", false),
        ] {
            let mut name = letters(name);
            let one = TVINSERTSTRUCTW {
                hParent: HTREEITEM(if below { above } else { TVI_ROOT.0 }),
                hInsertAfter: TVI_LAST,
                Anonymous: TVINSERTSTRUCTW_0 {
                    item: TVITEMW {
                        mask: TVIF_TEXT,
                        pszText: PWSTR(name.as_mut_ptr()),
                        ..Default::default()
                    },
                },
            };
            let made = SendMessageW(
                tree,
                TVM_INSERTITEMW,
                None,
                Some(LPARAM(&raw const one as isize)),
            );
            if !below {
                if above != 0 {
                    SendMessageW(
                        tree,
                        TVM_EXPAND,
                        Some(WPARAM(TVE_EXPAND.0 as usize)),
                        Some(LPARAM(above)),
                    );
                }
                above = made.0;
            }
        }
        let table = put(
            w!("SysListView32"),
            "",
            tab | WS_BORDER.0 | LVS_REPORT,
            [10, 320, 500, 200],
            20,
        );
        for (n, (name, wide)) in [("From", 150), ("About", 220), ("Day", 90)]
            .iter()
            .enumerate()
        {
            let mut name = letters(name);
            let one = LVCOLUMNW {
                mask: LVCF_TEXT | LVCF_WIDTH,
                cx: *wide,
                pszText: PWSTR(name.as_mut_ptr()),
                ..Default::default()
            };
            SendMessageW(
                table,
                LVM_INSERTCOLUMNW,
                Some(WPARAM(n)),
                Some(LPARAM(&raw const one as isize)),
            );
        }
        for (n, line) in [
            ["Meera Shah", "Lunch on Friday", "Mon"],
            ["Tom Reed", "The bill, 40.00", "Tue"],
            ["அம்மா", "வீட்டுக்கு வா", "Wed"],
        ]
        .iter()
        .enumerate()
        {
            for (k, text) in line.iter().enumerate() {
                let mut text = letters(text);
                let one = LVITEMW {
                    mask: LVIF_TEXT,
                    iItem: n as i32,
                    iSubItem: k as i32,
                    pszText: PWSTR(text.as_mut_ptr()),
                    ..Default::default()
                };
                let what = if k == 0 {
                    LVM_INSERTITEMW
                } else {
                    LVM_SETITEMW
                };
                SendMessageW(table, what, None, Some(LPARAM(&raw const one as isize)));
            }
        }
        _ = SetActiveWindow(window);
        _ = SetFocus(Some(field));
        _ = UpdateWindow(window);
        (window, field)
    }
}

use windows::Win32::UI::Input::KeyboardAndMouse::SetActiveWindow;

/// Let the windows of this thread live for so long.
pub fn live(seconds: f64) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs_f64(seconds);
    let mut message = MSG::default();
    while std::time::Instant::now() < end {
        // SAFETY: plain calls for the windows of this thread.
        unsafe {
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        // SAFETY: it waits until something comes in, for 20 ms at most.
        unsafe {
            MsgWaitForMultipleObjectsEx(None, 20, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        }
    }
}
