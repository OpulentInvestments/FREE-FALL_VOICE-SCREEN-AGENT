//! Lists that lie in lists, a million deep: nothing of that may end the process. So whoever goes deeper asks first whether there is room on the
//! stack, and what lies so deep is thrown away one after the other.

use crate::{
    streams::State,
    value::{Deque, List, Raised, Row, Value},
};
use std::cell::{Cell, RefCell};

/// So much stays free for the functions of the outside, which look at pictures.
const FREE: usize = 192 << 10;

thread_local! {
    /// The last address that the stack of this thread can have. 0: nobody has asked yet.
    static LAST: Cell<usize> = const { Cell::new(0) };
    static DEEP: Cell<u32> = const { Cell::new(0) };
    static LATER: RefCell<Vec<Gone>> = const { RefCell::new(vec![]) };
}

#[cfg(windows)]
fn last(_here: usize) -> usize {
    let (mut low, mut high) = (0, 0);
    // SAFETY: Windows writes two numbers.
    unsafe { windows::Win32::System::Threading::GetCurrentThreadStackLimits(&mut low, &mut high) };
    low
}

#[cfg(not(windows))]
fn last(here: usize) -> usize {
    here.saturating_sub(1 << 20)
}

/// Whether there is room on the stack to go deeper.
pub fn room() -> bool {
    let mark = 0u8;
    let here = &raw const mark as usize;
    if LAST.get() == 0 {
        LAST.set(last(here));
    }
    here > LAST.get() + FREE
}

/// Something that nobody needs any more.
pub enum Gone {
    Values(#[expect(dead_code, reason = "it is only dropped")] Vec<Value>),
    State(#[expect(dead_code, reason = "it is only dropped")] Box<State>),
}

impl Value {
    /// Whether something else can lie in it.
    fn holds(&self) -> bool {
        !matches!(
            self,
            Value::Unset
                | Value::None
                | Value::Bool(_)
                | Value::Int(_)
                | Value::Float(_)
                | Value::Str(_)
                | Value::Big(_)
                | Value::Kind(_)
        )
    }
}

/// Throws something away. What lies very deep in it comes later: each step into it needs room on the stack.
pub fn bury(all: Vec<Value>) {
    if all.iter().any(Value::holds) {
        bury_all(Gone::Values(all));
    }
}

pub fn bury_all(gone: Gone) {
    const DEEPEST: u32 = 50;
    let deep = DEEP.get();
    if deep >= DEEPEST {
        LATER.with_borrow_mut(|later| later.push(gone));
        return;
    }
    DEEP.set(deep + 1);
    drop(gone);
    while deep == 0
        && let Some(one) = LATER.with_borrow_mut(Vec::pop)
    {
        drop(one);
    }
    DEEP.set(deep);
}

impl Drop for Row {
    fn drop(&mut self) {
        bury(std::mem::take(&mut self.0));
    }
}

impl Drop for List {
    fn drop(&mut self) {
        bury(self.0.take());
    }
}

impl Drop for Deque {
    fn drop(&mut self) {
        bury(self.all.take().into());
    }
}

impl Drop for Raised {
    fn drop(&mut self) {
        bury(std::mem::take(&mut self.args));
        bury(self.parts.take().into_iter().map(|one| one.1).collect());
    }
}
