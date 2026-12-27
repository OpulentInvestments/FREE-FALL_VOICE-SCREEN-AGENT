//! Running a program of the AI, from its first line to whatever ends it.

use crate::{
    Stop,
    fingers::Fingers,
    given::{given, names},
    senses::Reflex,
};
use std::{cell::RefCell, rc::Rc, sync::Arc};
use xenode_hands::{Body, Halt};
use xenode_program::{End, Program};
use xenode_py::number::round;
use xenode_screen::{lens::Lens, picture::Box4, reader::Reader};

/// So long may a program run when nothing is said, and at most.
pub const SECONDS: f64 = 180.0;
const LONGEST: f64 = 900.0;

/// What a program looks at, and with what.
pub struct Stage {
    pub lens: Box<dyn Lens>,
    pub hands: Fingers,
    /// None: this PC cannot read.
    pub reader: Option<Arc<dyn Reader>>,
    /// How large the window is, and the part of it that counts when nothing else is said.
    pub size: (i32, i32),
    pub page: Option<Box4>,
    /// Turns dots of the window into those of the picture that the AI has seen.
    pub scale: (f64, f64),
}

/// What became of it.
#[derive(Clone, Debug, Default)]
pub struct Played {
    /// What is wrong in it.
    pub fault: String,
    /// What ended it, when not it itself.
    pub why: String,
    /// What it has printed.
    pub said: Vec<String>,
    pub seconds: f64,
    pub clicks: usize,
    pub keys: usize,
    /// How often it has looked.
    pub looks: usize,
    /// Where the pointer was last.
    pub at: Option<(i32, i32)>,
    /// The user wants something else.
    pub broken: Option<Halt>,
}

/// Looks whether the program may go on.
struct Guard {
    body: Body,
    stopped: Box<dyn FnMut() -> Result<bool, Halt>>,
    end: f64,
    most: f64,
    broken: Option<Halt>,
}

impl Guard {
    fn asks(&mut self) -> Result<(), String> {
        let over = (self.stopped)().unwrap_or_else(|halt| {
            self.broken.get_or_insert(halt); // no `except` of the program may hold that back
            true
        });
        if over {
            return Err("the user stopped it".into());
        }
        if self.body.now() > self.end {
            return Err(format!("its time of {} seconds was over", round(self.most)));
        }
        Ok(())
    }
}

/// Runs a program. `stopped`: whether the user wants something else. Whatever happens, nothing stays pressed.
pub fn play(
    code: &str,
    stage: Stage,
    seconds: f64,
    stopped: impl FnMut() -> Result<bool, Halt> + 'static,
) -> Played {
    let body = stage.hands.body.clone();
    let most = seconds.min(LONGEST);
    let guard = Rc::new(RefCell::new(Guard {
        body: body.clone(),
        stopped: Box::new(stopped),
        end: body.now() + most,
        most,
        broken: None,
    }));
    let asks = guard.clone();
    let alive = Box::new(move || asks.borrow_mut().asks().map_err(Stop::Over));
    let reflex = Reflex::new(
        stage.lens,
        stage.hands,
        stage.reader,
        stage.size,
        stage.page,
        stage.scale,
        alive,
    );
    let all = Rc::new(RefCell::new(reflex));
    let mut out = Played::default();
    let mut began = body.now();
    match Program::new(code, &names()) {
        Err(fault) => out.fault = fault,
        Ok(program) => {
            began = body.now();
            all.borrow_mut().began = began;
            let mut alive = || guard.borrow_mut().asks();
            match program.run(given(&all), &mut alive) {
                Ok(()) => {}
                Err(End::Wrong(fault)) => out.fault = fault,
                Err(End::Halt(why)) => out.why = why,
            }
        }
    }
    let mut all = all.borrow_mut();
    all.hands.release();
    out.said = std::mem::take(&mut all.words);
    out.seconds = body.now() - began;
    (out.clicks, out.keys, out.looks) = (all.hands.clicks, all.hands.keys, all.looks);
    out.at = all.hands.at;
    out.broken = guard.borrow_mut().broken.take();
    out
}
