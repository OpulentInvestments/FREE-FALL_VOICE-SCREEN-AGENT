//! A fault in the code itself. It must leave nothing behind: no key that is down, and no private word in a log.

use std::{
    cell::RefCell,
    panic::{self, AssertUnwindSafe, Location},
};

thread_local! {
    static PLACE: RefCell<String> = const { RefCell::new(String::new()) };
}

/// From now on, a fault tells only its place in the code: its words can hold a text of the user. `tell` hears of each one.
pub fn quiet(tell: impl Fn(&str) + Send + Sync + 'static) {
    panic::set_hook(Box::new(move |fault| {
        let place = fault.location().map_or_else(String::new, place);
        tell(&place);
        PLACE.set(place);
    }));
}

/// “body.rs:12”. The folders before it can hold the name of somebody.
fn place(at: &Location) -> String {
    let file = at.file().rsplit(['/', '\\']).next().unwrap_or_default();
    format!("{file}:{}", at.line())
}

/// Do something, and outlive a fault in it. Then the place of the fault comes back.
pub fn caught<T>(act: impl FnOnce() -> T) -> Result<T, String> {
    panic::catch_unwind(AssertUnwindSafe(act)).map_err(|_| match PLACE.take() {
        place if place.is_empty() => "somewhere in the code".into(),
        place => place,
    })
}
