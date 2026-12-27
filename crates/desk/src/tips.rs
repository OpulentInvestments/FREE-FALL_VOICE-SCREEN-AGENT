//! A few words about what the mouse is on: it comes when the mouse rests there for a moment, as everywhere in Windows.

use crate::Desk;
use xenode_float::{
    Input,
    stage::{Piece, screen_at},
};
use xenode_glass::area;
use xenode_kit::paint::tip;

/// Seconds that the mouse rests before it comes. Soon after another one it comes at once.
const WAKE: f64 = 0.7;
const SOON: f64 = 0.02;
const ASLEEP: f64 = 2.0;
/// Seconds that it stays, and that it stays when the mouse has gone.
const STAYS: f64 = 10.0;
const GOES: f64 = 0.3;

#[derive(Default)]
pub(crate) struct Tips {
    /// What the mouse is on, and in which window that is.
    over: Option<(Piece, String)>,
    /// The one that is shown.
    shown: Option<String>,
    /// Another one was there a moment ago: until then.
    awake: f64,
}

impl Desk {
    /// The words for what the mouse is on.
    fn tip_here(&self, piece: Piece) -> Option<String> {
        match piece {
            Piece::Stop => Some("Stop".into()),
            Piece::Sheet => self.window.as_ref()?.sheet.hint(),
            _ => None,
        }
    }

    /// The user did something with one of the windows.
    pub(crate) fn tip_input(&mut self, piece: Piece, what: &Input) {
        match what {
            Input::Move(_) => {
                let here = self.tip_here(piece).map(|words| (piece, words));
                if here.is_none() && self.tips.over.as_ref().is_some_and(|one| one.0 != piece) {
                    return; // another window has gone on hearing of the mouse
                }
                if here != self.tips.over {
                    self.tip_goes();
                    self.tips.over = here;
                }
                if self.tips.over.is_some() && self.tips.shown.is_none() {
                    let wait = if self.now < self.tips.awake {
                        SOON
                    } else {
                        WAKE
                    };
                    self.alarm("tip", wait, Desk::tip_comes);
                }
            }
            Input::Leave => {
                if self.tips.over.as_ref().is_some_and(|one| one.0 == piece) {
                    self.tips.over = None;
                    self.tip_goes();
                }
            }
            Input::Press { .. } | Input::Wheel(..) | Input::Key { .. } => self.tip_away(),
            _ => {}
        }
    }

    fn tip_goes(&mut self) {
        self.calm("tip");
        if self.tips.shown.is_some() {
            self.alarm("tip", GOES, Desk::tip_away);
        }
    }

    pub(crate) fn tip_away(&mut self) {
        self.calm("tip");
        if self.tips.shown.take().is_some() {
            self.float.stage.hide(Piece::Tip);
        }
    }

    fn tip_comes(&mut self) {
        let Some((piece, words)) = self.tips.over.clone() else {
            return;
        };
        if !self.float.stage.shown(piece) {
            return;
        }
        let ours = piece == Piece::Sheet;
        let (w, h) = tip::size(&words, ours);
        // Below the pointer, and as a whole on the screen
        let p = self.float.stage.pointer();
        let screen = screen_at(&self.float.stage.monitors(), p).area;
        let (mut x, mut y) = p.rounded();
        (x, y) = (x + 2, y + 16);
        if x + w > screen.x + screen.w {
            x -= 4 + w;
        }
        if y + h > screen.y + screen.h {
            y -= 24 + h;
        }
        x = x.clamp(screen.x, screen.x + (screen.w - w).max(0));
        y = y.clamp(screen.y, screen.y + (screen.h - h).max(0));
        let wear = self.wear_of();
        let stage = &mut self.float.stage;
        stage.place(Piece::Tip, area(x, y, w, h));
        if stage.show(Piece::Tip) {
            stage.raise(Piece::Tip);
            stage.paint(Piece::Tip, area(0, 0, w, h), &mut |p| {
                tip::draw(p, &words, ours.then_some(&wear), wear.system);
            });
            self.tips.shown = Some(words);
            self.tips.awake = self.now + ASLEEP;
            self.alarm("tip", STAYS, Desk::tip_away);
        }
    }
}
