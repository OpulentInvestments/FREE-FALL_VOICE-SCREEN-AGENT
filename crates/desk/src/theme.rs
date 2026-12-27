//! What Windows wants for its windows: light or dark, with or without movement. And the colours that the user has picked.

use crate::{Desk, world::Wishes};
use xenode_float::stage::Piece;
use xenode_glass::colours;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Theme {
    pub dark: bool,
    /// Windows itself is dark.
    pub system: bool,
    /// Windows wants less movement.
    pub reduce: bool,
    /// The name of the colour set.
    pub set: String,
}

impl Default for Theme {
    fn default() -> Theme {
        Theme {
            dark: true,
            system: true,
            reduce: false,
            set: colours::DEFAULT.into(),
        }
    }
}

impl Desk {
    /// Take what the user and Windows want now, at once and everywhere.
    pub(crate) fn wear(&mut self) {
        let Wishes { dark, reduce } = self.world.wishes();
        let set = self.s.text("colors");
        let new = Theme {
            dark: match self.s.text("look") {
                "light" => false,
                "dark" => true,
                _ => dark,
            },
            system: dark,
            reduce,
            set: if colours::known(set) {
                set
            } else {
                colours::DEFAULT
            }
            .to_owned(),
        };
        if new == self.theme {
            return;
        }
        self.theme = new;
        let wear = xenode_float::Wear {
            set: self.theme.set.clone(),
            reduce,
        };
        let now = self.now;
        self.float.dress(wear, now);
        self.tray();
        if self.window.is_some() {
            self.float.stage.badge(Piece::Sheet, &self.theme.set);
        }
        self.redo();
    }
}
