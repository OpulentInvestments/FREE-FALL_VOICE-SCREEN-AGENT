//! The sign beside the clock, and its menu.

use crate::Desk;
use xenode_float::{Input, Key, stage::Piece, stage::screen_at};
use xenode_glass::{Area, area};
use xenode_kit::paint::menu;

/// What a line of the menu does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Line {
    Type,
    Listen,
    Hide,
    Settings,
    Stop,
    Quit,
}

pub struct Menu {
    lines: Vec<menu::Line>,
    what: Vec<Option<Line>>,
    over: Option<usize>,
    dirty: bool,
}

impl Desk {
    /// The sign beside the clock looks and is called as it has to be now.
    pub(crate) fn tray(&mut self) {
        let tip = self.named(&self.tip.clone());
        self.world.tray(&tip, &self.theme.set);
    }

    /// Open the menu at the pointer.
    pub fn open_menu(&mut self) {
        let on = self.listener.wanted || self.listener.active;
        let mut all: Vec<Option<(&str, &str, Line)>> = vec![
            Some(("Type something", "Ctrl+Alt+F", Line::Type)),
            Some((
                if on { "Stop listening" } else { "Listen" },
                "",
                Line::Listen,
            )),
            None,
            Some((
                if self.float.pill.away {
                    "Show Freefall"
                } else {
                    "Hide Freefall"
                },
                "",
                Line::Hide,
            )),
            Some(("Settings", "", Line::Settings)),
            None,
        ];
        if self.works() {
            all.push(Some(("Stop the task", "", Line::Stop)));
        }
        all.push(Some(("Quit Freefall", "", Line::Quit)));
        let lines: Vec<menu::Line> = all
            .iter()
            .map(|one| one.map(|(name, keys, _)| (self.named(name), keys.to_owned())))
            .collect();
        let place = self.menu_place(menu::size(&lines));
        self.menu = Some(Menu {
            what: all.iter().map(|one| one.map(|one| one.2)).collect(),
            lines,
            over: None,
            dirty: true,
        });
        let stage = &mut self.float.stage;
        stage.place(Piece::Menu, place);
        if stage.show(Piece::Menu) {
            stage.raise(Piece::Menu);
            stage.focus(Piece::Menu);
        }
    }

    /// Beside the pointer, and as a whole on the screen: above it when there is no room below.
    fn menu_place(&self, (w, h): (i32, i32)) -> Area {
        let p = self.float.stage.pointer();
        let screen = screen_at(&self.float.stage.monitors(), p).area;
        let (x, y) = p.rounded();
        let x = if x + w > screen.x + screen.w {
            x - w
        } else {
            x
        }
        .clamp(screen.x, screen.x + (screen.w - w).max(0));
        let y = if y + h > screen.y + screen.h {
            y - h
        } else {
            y
        }
        .clamp(screen.y, screen.y + (screen.h - h).max(0));
        area(x, y, w, h)
    }

    pub(crate) fn close_menu(&mut self) {
        if self.menu.take().is_some() {
            self.float.stage.hide(Piece::Menu);
        }
    }

    pub(crate) fn menu_input(&mut self, what: Input) {
        let Some(one) = &mut self.menu else { return };
        let before = one.over;
        let mut chosen = None;
        match what {
            Input::Move(p) => one.over = menu::at(&one.lines, p.y),
            Input::Leave => one.over = None,
            Input::Release(p) => chosen = menu::at(&one.lines, p.y),
            Input::Focus(false) => return self.close_menu(),
            Input::Key { key, .. } => {
                let there = |n: &usize| one.lines[*n].is_some();
                let many = one.lines.len();
                match key {
                    Key::Escape => return self.close_menu(),
                    Key::Enter => chosen = one.over,
                    // Around the end it begins anew
                    Key::Down | Key::Tab => {
                        let from = one.over.map_or(0, |n| n + 1);
                        one.over = (from..many).chain(0..many).find(there);
                    }
                    Key::Up => {
                        let from = one.over.unwrap_or(0);
                        one.over = (0..from).rev().chain((0..many).rev()).find(there);
                    }
                    Key::Home => one.over = (0..many).find(there),
                    Key::End => one.over = (0..many).rev().find(there),
                    _ => {}
                }
            }
            Input::Text(text) if text == " " => chosen = one.over,
            _ => {}
        }
        one.dirty |= one.over != before;
        if let Some(line) = chosen.and_then(|n| one.what[n]) {
            self.close_menu();
            self.menu_does(line);
        }
    }

    fn menu_does(&mut self, line: Line) {
        match line {
            Line::Type => self.type_something(),
            Line::Listen => self.toggle_microphone(),
            Line::Hide => {
                let (away, now) = (!self.float.pill.away, self.now);
                self.float.put_away(away, now);
            }
            Line::Settings => self.open_settings(""),
            Line::Stop => self.stop_task(),
            Line::Quit => self.quit(),
        }
    }

    pub(crate) fn paint_menu(&mut self) {
        let wear = self.wear_of();
        let Some(one) = self.menu.as_mut().filter(|one| one.dirty) else {
            return;
        };
        one.dirty = false;
        let (w, h) = menu::size(&one.lines);
        self.float
            .stage
            .paint(Piece::Menu, area(0, 0, w, h), &mut |p| {
                menu::draw(p, &one.lines, one.over, &wear)
            });
    }
}
