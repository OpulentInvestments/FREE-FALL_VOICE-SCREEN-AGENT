//! What has the keyboard, asked in the older way (MSAA): what kind of control it is, and the text that it holds already. It only reads.
//!
//! It is asked before something is typed into a field that was just clicked: one line that holds other text already, such as the last search, is
//! selected first, so that typing replaces it and does not add to it.

use crate::windows as wins;
use windows::{
    Win32::{
        System::{
            Com::{COINIT_APARTMENTTHREADED, CoInitializeEx},
            Variant::{VARIANT, VT_DISPATCH, VT_EMPTY, VT_I4},
        },
        UI::{
            Accessibility::{AccessibleObjectFromWindow, IAccessible},
            WindowsAndMessaging::OBJID_CLIENT,
        },
    },
    core::Interface,
};

const TEXT: i32 = 0x2a;
const COMBO: i32 = 0x2e;
const PROTECTED: i32 = 0x2000_0000;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Focused {
    pub role: Option<i32>,
    /// Somebody can type into it.
    pub text: bool,
    pub password: bool,
    /// None for a password.
    pub value: Option<String>,
    pub name: Option<String>,
}

fn number(value: &VARIANT) -> Option<i32> {
    // SAFETY: the kind says which part of the union is there.
    unsafe {
        let one = &value.Anonymous.Anonymous;
        (one.vt == VT_I4).then_some(one.Anonymous.lVal)
    }
}

fn describe(of: &IAccessible, child: &VARIANT) -> Focused {
    // SAFETY: plain questions.
    unsafe {
        let role = of.get_accRole(child).ok().and_then(|one| number(&one));
        let state = of.get_accState(child).ok().and_then(|one| number(&one));
        let password = state.unwrap_or(0) & PROTECTED != 0;
        let value = (!password).then(|| of.get_accValue(child).ok()).flatten();
        Focused {
            role,
            text: matches!(role, Some(TEXT | COMBO)),
            password,
            value: value.map(|one| one.to_string()),
            name: of.get_accName(child).ok().map(|one| one.to_string()),
        }
    }
}

/// What has the keyboard inside of a window: that is where typing goes. None when nobody says so.
pub fn focused(hwnd: isize) -> Option<Focused> {
    // SAFETY: plain calls for this thread. Everything that they give counts its own uses.
    unsafe {
        _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let mut raw = std::ptr::null_mut();
        AccessibleObjectFromWindow(
            wins::handle(hwnd),
            OBJID_CLIENT.0 as u32,
            &IAccessible::IID,
            &mut raw,
        )
        .ok()?;
        if raw.is_null() {
            return None;
        }
        let mut now = IAccessible::from_raw(raw);
        // A part that holds others says which one of them has the focus, and that may hold others again
        for _ in 0..12 {
            let next = now.accFocus().ok()?;
            let kind = next.Anonymous.Anonymous.vt;
            if kind == VT_EMPTY {
                return None;
            }
            if kind == VT_I4 {
                return Some(describe(&now, &next));
            }
            if kind != VT_DISPATCH {
                return None;
            }
            let inner = next.Anonymous.Anonymous.Anonymous.pdispVal.as_ref()?;
            let inner = inner.cast::<IAccessible>().ok()?;
            if inner == now {
                return Some(describe(&now, &VARIANT::from(0i32)));
            }
            now = inner;
        }
        None
    }
}
