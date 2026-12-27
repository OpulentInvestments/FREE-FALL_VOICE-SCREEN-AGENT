//! How the stage looks. Every control has a grey of its own that depends on what stands in it, so a picture is another one as soon as something is.

use crate::{
    chess::Board,
    stage::{Stage, Win},
};
use std::hash::{DefaultHasher, Hash, Hasher};
use xenode_mind::rows::{Rect, Row};
use xenode_screen::picture::{Box4, Picture};

fn grey(of: impl Hash) -> u8 {
    let mut hasher = DefaultHasher::new();
    of.hash(&mut hasher);
    60 + (hasher.finish() % 180) as u8
}

struct Sheet {
    part: Box4,
    dots: Picture,
}

impl Sheet {
    fn fill(&mut self, [x, y, w, h]: Rect, colour: [u8; 3]) {
        let [l, t, ..] = self.part;
        if w > 0 && h > 0 {
            self.dots
                .fill([x - l, y - t, x - l + w - 1, y - t + h - 1], colour);
        }
    }

    fn row(&mut self, row: &Row) {
        let state = (
            &row.title,
            &row.value,
            row.toggle,
            row.selected,
            row.enabled,
        );
        let shade = grey(state);
        let [x, y, w, h] = row.rect;
        self.fill(row.rect, [shade, shade, 255 - shade]);
        // Something like letters: bars whose length says how much is written there
        let long = (row.title.len() + row.value().len()) as i32 * 6;
        let dark = [grey((&row.title, 1)) / 3; 3];
        self.fill([x + 4, y + h / 3, long.min(w - 8), (h / 4).max(2)], dark);
        if row.focused {
            self.fill([x, y, 2, h], [0, 0, 0]);
        }
    }

    fn board(&mut self, board: &Board, clock: f64) {
        let [l, t, r, b] = self.part;
        let dots = &mut self.dots;
        board.painted(clock, |x, y, colour| {
            if (l..r).contains(&x) && (t..b).contains(&y) {
                dots.dots[(y - t) as usize * dots.wide + (x - l) as usize] = colour;
            }
        });
    }

    fn window(&mut self, win: &Win, stage: &Stage) {
        let [l, t, r, b] = win.told.rect;
        self.fill([l, t, r - l, b - t], [236, 236, 240]);
        let bar = grey((&win.told.title, win.told.hwnd));
        self.fill([l, t, r - l, 30], [bar; 3]);
        let mut rows: Vec<&Row> = win.page.rows.iter().collect();
        // The large ones hold the small ones, and what is on top comes last
        rows.sort_by_key(|row| (row.top, -(row.rect[2] as i64 * row.rect[3] as i64)));
        let boards = |sheet: &mut Sheet| {
            for board in &win.page.boards {
                sheet.board(board, stage.clock);
            }
        };
        let mut left = true;
        for row in rows {
            if row.top && std::mem::take(&mut left) {
                boards(self);
            }
            self.row(row);
        }
        if left {
            boards(self);
        }
        for film in &win.page.films {
            let [x, y, w, h] = *film;
            // 114.04 seconds are 114.03999 when they were added up another way, and that is the same picture
            let step = (stage.clock * 100.0 + 0.001) as i32;
            self.fill(*film, [grey(step); 3]);
            self.fill([x + step.rem_euclid(w.max(1)), y, 9, h], [0; 3]);
        }
        for shape in &win.page.shapes {
            shape.paint(stage, &mut self.dots, self.part);
        }
        if let Some(far) = win.page.far {
            let at = t + 40 + ((b - t - 80) as f64 * far / 100.0) as i32;
            self.fill([r - 14, at, 12, 30], [90; 3]);
            self.fill([l + 40, t + 60 + far as i32, 60, 8], [70; 3]);
        }
    }
}

/// A part of the screen as it looks now.
pub fn seen(stage: &Stage, part: Box4) -> Picture {
    let (wide, high) = ((part[2] - part[0]).max(0), (part[3] - part[1]).max(0));
    let mut sheet = Sheet {
        part,
        dots: Picture::new(wide as usize, high as usize),
    };
    let [l, t, r, b] = stage.piece.screen;
    sheet.fill([l, t, r - l, b - t], [40, 60, 80]);
    for win in stage.wins.iter().rev().filter(|w| w.seen()) {
        // The windows of the desk are left out by Windows
        if win.told.pid != stage.piece.own || stage.piece.own == 0 {
            sheet.window(win, stage);
        }
    }
    sheet.dots
}

/// The same, made smaller by leaving dots out.
pub fn shrunk(stage: &Stage, part: Box4, wide: usize, high: usize) -> Picture {
    let whole = seen(stage, part);
    let mut small = Picture::new(wide, high);
    for y in 0..high {
        for x in 0..wide {
            let from = (y * whole.high / high) * whole.wide + x * whole.wide / wide;
            small.dots[y * wide + x] = whole.dots[from];
        }
    }
    small
}
