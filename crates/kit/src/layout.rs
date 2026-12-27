//! Where everything is on a window. Room is shared out as the box layouts of Qt do it, to the pixel.

use crate::{
    flow::flow,
    item::{Item, Look, Role, Words},
};
use xenode_glass::{
    Area, area,
    geometry::even,
    text::{self, Font},
};

/// Without a limit, as Qt has it.
const MOST: i32 = 16_777_215;

pub fn face(role: Role) -> Font {
    text::face(role.size(), 430)
}

/// How large something is, wants to be, and can be. All are (width, height).
#[derive(Clone, Copy, Debug)]
struct Size {
    hint: (i32, i32),
    least: (i32, i32),
    most: (i32, i32),
    /// It takes more than it needs when there is some.
    grows: (bool, bool),
    /// How high it is depends on how wide it is.
    flows: bool,
    /// Only room, nothing that can be seen.
    empty: bool,
}

impl Size {
    fn fixed(wide: i32, high: i32) -> Size {
        Size {
            hint: (wide, high),
            least: (wide, high),
            most: (wide, high),
            grows: (false, false),
            flows: false,
            empty: false,
        }
    }
}

/// A box in a row of boxes: Qt's `QLayoutStruct`.
#[derive(Clone, Copy, Debug)]
struct Cell {
    stretch: i32,
    hint: i32,
    most: i32,
    least: i32,
    grows: bool,
    empty: bool,
    done: bool,
    pos: i32,
    size: i32,
    space: i32,
}

impl Cell {
    fn smart(&self) -> i32 {
        if self.stretch > 0 {
            self.least
        } else {
            self.hint
        }
    }

    fn smallest(&self) -> i32 {
        self.least
    }
}

/// `qGeomCalc`: gives each cell its place and size.
fn share(cells: &mut [Cell], pos: i32, space: i32) {
    let count = cells.len();
    let (mut hints, mut least, mut stretches, mut spaces, mut growing) = (0, 0, 0, 0, 0);
    let mut wants = false;
    let mut all_empty = true;
    let mut before: Option<i32> = None;
    let mut spacers = 0;
    for cell in cells.iter_mut() {
        cell.done = false;
        hints += cell.smart();
        least += cell.smallest();
        stretches += cell.stretch;
        if !cell.empty {
            // The space after the last one that can be seen does not count
            if let Some(space) = before {
                spaces += space;
                spacers += 1;
            }
            before = Some(cell.space);
        }
        if cell.grows {
            growing += 1;
        }
        wants = wants || cell.grows || cell.stretch > 0;
        all_empty = all_empty && cell.empty && !cell.grows && cell.stretch <= 0;
    }
    _ = spacers;
    let room = space - spaces;
    if space < least + spaces {
        // Even the smallest sizes do not fit: all shrink together
        let mut sizes: Vec<i32> = cells.iter().map(Cell::smallest).collect();
        sizes.sort_unstable();
        let (mut sum, mut max) = (0, 0);
        for (n, size) in sizes.iter().enumerate() {
            let left = (count - n) as i32;
            if sum + size * left > room {
                max = ((room - sum) / left).max(0);
                break;
            }
            sum += size;
            max = *size;
        }
        for cell in cells.iter_mut() {
            cell.size = cell.smallest().min(max);
            cell.done = true;
        }
    } else if space < hints + spaces {
        // Less than they want, but not less than they need
        let mut left = cells.iter().filter(|one| !one.done).count() as i32;
        let mut over = hints - room;
        // First what is fixed
        for cell in cells.iter_mut() {
            if !cell.done && cell.smallest() >= cell.smart() {
                cell.size = cell.smart();
                cell.done = true;
                left -= 1;
            }
        }
        let mut finished = left == 0;
        while !finished {
            finished = true;
            let mut carry = 0.0;
            for cell in cells.iter_mut().filter(|one| !one.done) {
                carry += over as f64 / left as f64;
                let part = carry.round() as i32;
                cell.size = cell.smart() - part;
                carry -= part as f64;
                if cell.size < cell.smallest() {
                    cell.done = true;
                    cell.size = cell.smallest();
                    finished = false;
                    over -= cell.smart() - cell.smallest();
                    left -= 1;
                    break;
                }
            }
        }
    } else {
        let mut n = count as i32;
        let mut left = room;
        // First the fixed ones, and those that do not want more
        for cell in cells.iter_mut() {
            if !cell.done
                && (cell.most <= cell.smart()
                    || wants && !cell.grows && cell.stretch == 0
                    || !all_empty && cell.empty && !cell.grows && cell.stretch == 0)
            {
                cell.size = cell.smart();
                cell.done = true;
                left -= cell.size;
                stretches -= cell.stretch;
                if cell.grows {
                    growing -= 1;
                }
                n -= 1;
            }
        }
        // Try, and see how much that is off. Whoever gets too little or too much is done first
        while n > 0 {
            let (mut surplus, mut deficit) = (0, 0);
            let mut carry = 0.0;
            for cell in cells.iter_mut().filter(|one| !one.done) {
                if stretches > 0 {
                    carry += left as f64 * cell.stretch as f64 / stretches as f64;
                } else if growing > 0 {
                    carry += left as f64 * cell.grows as i32 as f64 / growing as f64;
                } else {
                    carry += left as f64 / n as f64;
                }
                let part = (carry + 0.5).floor() as i32;
                cell.size = part;
                carry -= part as f64;
                if part < cell.smart() {
                    deficit += cell.smart() - part;
                } else if part > cell.most {
                    surplus += part - cell.most;
                }
            }
            if deficit > 0 && surplus <= deficit {
                // Give to those that have too little
                for cell in cells.iter_mut() {
                    if !cell.done && cell.size < cell.smart() {
                        cell.size = cell.smart();
                        cell.done = true;
                        left -= cell.size;
                        stretches -= cell.stretch;
                        growing -= cell.grows as i32;
                        n -= 1;
                    }
                }
            }
            if surplus > 0 && surplus >= deficit {
                // Take from those that have too much
                for cell in cells.iter_mut() {
                    if !cell.done && cell.size > cell.most {
                        cell.size = cell.most;
                        cell.done = true;
                        left -= cell.size;
                        stretches -= cell.stretch;
                        growing -= cell.grows as i32;
                        n -= 1;
                    }
                }
            }
            if surplus == deficit {
                break;
            }
        }
    }
    let mut at = pos;
    for cell in cells {
        cell.pos = at;
        at += cell.size + if cell.empty { 0 } else { cell.space };
    }
}

/// How large a text is, with its air.
fn words_size(one: &Words, wide: Option<i32>) -> (i32, i32) {
    let [l, t, r, b] = one.air;
    let made = flow(
        &one.text,
        &face(one.role),
        wide.filter(|_| one.wrap)
            .map_or(if one.wrap { 420.0 } else { 100_000.0 }, |wide| {
                (wide - l - r) as f64
            }),
    );
    (
        made.wide.ceil() as i32 + 1 + l + r,
        one.high.unwrap_or(made.high.ceil() as i32 + t + b),
    )
}

/// The title and the words below it, for what is as high as its words need.
pub(crate) fn tall(title: &str, detail: &str, room: i32, pad: i32) -> i32 {
    let high = |text: &str, role| {
        if text.is_empty() {
            0.0
        } else {
            flow(text, &face(role), room as f64).high
        }
    };
    let (title, detail) = (high(title, Role::Text), high(detail, Role::Small));
    even(2.0 * pad as f64 + title + if detail > 0.0 { detail + 3.0 } else { 0.0 })
}

/// The room for the words of a switch and of a choice.
pub(crate) fn switch_room(wide: i32) -> i32 {
    wide - 2 * 16 - 54
}

pub(crate) fn choice_room(wide: i32, note: &str) -> f64 {
    let note = if note.is_empty() {
        0.0
    } else {
        face(Role::Small).advance(note) + 14.0
    };
    (wide - 2 * 18 - 30) as f64 - note
}

pub(crate) fn segment(title: &str) -> i32 {
    even(face(Role::Small).advance(title)) + 26
}

fn size(item: &Item) -> Size {
    match item {
        Item::Words(one) => {
            let hint = words_size(one, None);
            if !one.wrap {
                return Size::fixed(hint.0, hint.1);
            }
            Size {
                hint,
                least: (40, one.high.unwrap_or(hint.1)),
                most: (MOST, one.high.unwrap_or(MOST)),
                grows: (false, false),
                flows: one.high.is_none(),
                empty: false,
            }
        }
        Item::Button(one) => {
            let (more, high) = match one.look {
                Look::Main => (44, 38),
                Look::Plain => (30, 33),
                Look::Quiet => (16, 30),
            };
            Size::fixed(even(face(Role::Text).advance(&one.title)) + more, high)
        }
        Item::Switch(_) | Item::Choice(_) => Size {
            hint: (260, high(item, 260)),
            least: (120, 20),
            most: (MOST, MOST),
            grows: (true, false),
            flows: true,
            empty: false,
        },
        Item::Pick(one) => {
            let wide: i32 = one.options.iter().map(|one| segment(one)).sum();
            Size::fixed(wide + 2 * (one.options.len() as i32 - 1) + 6, 34)
        }
        Item::Dot(_) => Size::fixed(42, 42),
        Item::Page(_) => Size {
            most: (MOST, 36),
            ..Size::fixed(60, 36)
        },
        Item::Line(_) => Size {
            hint: (142, 36),
            least: (30, 36),
            most: (MOST, 36),
            grows: (true, false),
            flows: false,
            empty: false,
        },
        Item::Drop(_) => {
            let wide = 12 * face(Role::Text).advance("X").round() as i32 + 74;
            Size {
                most: (MOST, 36),
                ..Size::fixed(wide, 36)
            }
        }
        Item::Gauge(_) => Size {
            most: (MOST, 6),
            ..Size::fixed(0, 6)
        },
        Item::Flower(wide) => Size {
            most: (MOST, even(wide * 1.35)),
            ..Size::fixed(0, even(wide * 1.35))
        },
        Item::Steps { many, .. } => Size::fixed(22 * *many as i32, 8),
        Item::Stretch(_) => Size {
            hint: (0, 0),
            least: (0, 0),
            most: (MOST, MOST),
            grows: (false, false),
            flows: false,
            empty: true,
        },
        Item::Space(wide) => Size {
            empty: true,
            ..Size::fixed(*wide, *wide)
        },
        Item::Wide(wide, one) => {
            let inside = size(one);
            Size {
                hint: (*wide, inside.hint.1),
                least: (*wide, inside.least.1),
                most: (*wide, inside.most.1),
                ..inside
            }
        }
        Item::Scroll(_) => Size {
            hint: (100, 100),
            least: (60, 60),
            most: (MOST, MOST),
            grows: (true, true),
            flows: false,
            empty: false,
        },
        Item::Grid {
            columns,
            gap,
            items,
        } => {
            let all: Vec<Size> = items.iter().map(size).collect();
            let wide = |of: fn(&Size) -> i32| {
                (0..*columns)
                    .map(|n| {
                        all.iter()
                            .skip(n)
                            .step_by(*columns)
                            .map(of)
                            .max()
                            .unwrap_or(0)
                    })
                    .sum::<i32>()
                    + gap * (*columns as i32 - 1)
            };
            let hint = wide(|one| one.hint.0);
            Size {
                hint: (hint, high(item, hint)),
                least: (wide(|one| one.least.0), 20),
                most: (MOST, MOST),
                grows: (true, false),
                flows: true,
                empty: false,
            }
        }
        Item::Column { gap, air, items } => {
            let all: Vec<Size> = items.iter().map(|one| size(&one.0)).collect();
            let gaps = gap * (all.iter().filter(|one| !one.empty).count() as i32 - 1).max(0);
            let (across, down) = (air[0] + air[2], air[1] + air[3]);
            let sum = |of: fn(&Size) -> i32| all.iter().map(of).sum::<i32>() + gaps + down;
            let most = |of: fn(&Size) -> i32| all.iter().map(of).max().unwrap_or(0) + across;
            Size {
                hint: (most(|one| one.hint.0), sum(|one| one.hint.1)),
                least: (most(|one| one.least.0), sum(|one| one.least.1)),
                most: (MOST, MOST),
                grows: (
                    all.iter().any(|one| one.grows.0),
                    all.iter()
                        .zip(items)
                        .any(|(one, item)| one.grows.1 || item.1 > 0),
                ),
                flows: all.iter().any(|one| one.flows),
                empty: false,
            }
        }
        Item::Across { gap, items } => {
            let all: Vec<Size> = items.iter().map(|one| size(&one.0)).collect();
            let gaps = gap * (all.iter().filter(|one| !one.empty).count() as i32 - 1).max(0);
            let sum = |of: fn(&Size) -> i32| all.iter().map(of).sum::<i32>() + gaps;
            let most = |of: fn(&Size) -> i32| {
                all.iter()
                    .filter(|one| !one.empty)
                    .map(of)
                    .max()
                    .unwrap_or(0)
            };
            Size {
                hint: (sum(|one| one.hint.0), most(|one| one.hint.1)),
                least: (sum(|one| one.least.0), most(|one| one.least.1)),
                most: (MOST, MOST),
                grows: (
                    all.iter()
                        .zip(items)
                        .any(|(one, item)| one.grows.0 || item.1 > 0),
                    all.iter().any(|one| one.grows.1),
                ),
                flows: all.iter().any(|one| one.flows),
                empty: false,
            }
        }
        Item::Row(_) | Item::Group(_) | Item::Point { .. } => {
            size(&item.parts().unwrap_or(Item::Stretch(0)))
        }
    }
}

/// How high something is when it is so wide.
pub(crate) fn high(item: &Item, wide: i32) -> i32 {
    match item {
        Item::Words(one) if one.wrap => words_size(one, Some(wide)).1,
        Item::Switch(one) => tall(&one.title, &one.detail, switch_room(wide), 13),
        Item::Choice(one) => {
            let room = choice_room(wide, &one.note);
            let text = |text: &str, role| {
                if text.is_empty() {
                    0.0
                } else {
                    flow(text, &face(role), room).high
                }
            };
            let (title, detail) = (text(&one.title, Role::Text), text(&one.detail, Role::Small));
            even(30.0 + title + if detail > 0.0 { detail + 3.0 } else { 0.0 })
        }
        Item::Column { gap, air, items } => {
            let inside = wide - air[0] - air[2];
            let mut sum = air[1] + air[3];
            let mut seen = 0;
            for (one, _) in items {
                let about = size(one);
                sum += if about.flows {
                    high(one, inside)
                } else {
                    about.hint.1
                };
                seen += !about.empty as i32;
            }
            sum + gap * (seen - 1).max(0)
        }
        Item::Across { items, .. } => {
            let cells = across(item, 0, wide);
            items
                .iter()
                .zip(cells)
                .map(|((one, _), cell)| {
                    let about = size(one);
                    match (about.empty, about.flows) {
                        (true, _) => 0,
                        (_, true) => high(one, cell.size),
                        _ => about.hint.1,
                    }
                })
                .max()
                .unwrap_or(0)
        }
        Item::Grid {
            columns,
            gap,
            items,
        } => {
            let cells = columns_of(*columns, *gap, items, 0, wide);
            let rows: Vec<i32> = items
                .chunks(*columns)
                .map(|row| row_high(row, &cells))
                .collect();
            rows.iter().sum::<i32>() + gap * (rows.len() as i32 - 1).max(0)
        }
        Item::Wide(own, one) => high(one, *own),
        Item::Row(_) | Item::Group(_) | Item::Point { .. } => {
            high(&item.parts().unwrap_or(Item::Stretch(0)), wide)
        }
        _ => size(item).hint.1,
    }
}

fn row_high(row: &[Item], cells: &[Cell]) -> i32 {
    row.iter()
        .zip(cells)
        .map(|(one, cell)| {
            if size(one).flows {
                high(one, cell.size)
            } else {
                size(one).hint.1
            }
        })
        .max()
        .unwrap_or(0)
}

fn columns_of(columns: usize, gap: i32, items: &[Item], pos: i32, wide: i32) -> Vec<Cell> {
    let all: Vec<Size> = items.iter().map(size).collect();
    let mut cells: Vec<Cell> = (0..columns)
        .map(|n| {
            let of = |of: fn(&Size) -> i32| {
                all.iter()
                    .skip(n)
                    .step_by(columns)
                    .map(of)
                    .max()
                    .unwrap_or(0)
            };
            Cell {
                stretch: 1,
                hint: of(|one| one.hint.0),
                most: MOST,
                least: of(|one| one.least.0),
                grows: true,
                empty: false,
                done: false,
                pos: 0,
                size: 0,
                space: gap,
            }
        })
        .collect();
    share(&mut cells, pos, wide);
    cells
}

fn cell(stretch: i32, about: &Size, item: &Item, down: bool, gap: i32) -> Cell {
    let of = |pair: (i32, i32)| if down { pair.1 } else { pair.0 };
    let stretch = if let Item::Stretch(own) = item {
        *own
    } else {
        stretch
    };
    Cell {
        stretch,
        hint: of(about.hint),
        most: of(about.most),
        least: of(about.least),
        grows: stretch > 0 || if down { about.grows.1 } else { about.grows.0 },
        empty: about.empty,
        done: false,
        pos: 0,
        size: 0,
        space: gap,
    }
}

fn across(item: &Item, pos: i32, wide: i32) -> Vec<Cell> {
    let Item::Across { gap, items } = item else {
        return Vec::new();
    };
    let mut cells: Vec<Cell> = items
        .iter()
        .map(|(one, stretch)| cell(*stretch, &size(one), one, false, *gap))
        .collect();
    share(&mut cells, pos, wide);
    cells
}

/// One thing with its place in the window.
#[derive(Clone, Debug)]
pub struct Placed {
    pub item: Item,
    pub area: Area,
    /// It lies in the part that scrolls.
    pub inside: bool,
    /// For a group: where the fine lines are. They count from its upper edge.
    pub lines: Vec<i32>,
}

/// Everything that is on a window, in the order in which it is painted, and the part that scrolls.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub placed: Vec<Placed>,
    /// The part of the window in which something scrolls, and how high all of that is.
    pub view: Option<(Area, i32)>,
}

impl Plan {
    /// Whether there is a scroll bar.
    pub fn scrolls(&self) -> bool {
        self.view.is_some_and(|(view, high)| high > view.h)
    }
}

pub fn plan(item: &Item, room: Area) -> Plan {
    let mut plan = Plan::default();
    put(item, room, false, &mut plan);
    plan
}

fn put(item: &Item, room: Area, inside: bool, plan: &mut Plan) {
    let leaf = |plan: &mut Plan, lines: Vec<i32>| {
        plan.placed.push(Placed {
            item: item.clone(),
            area: room,
            inside,
            lines,
        });
    };
    match item {
        Item::Column { gap, air, items } => {
            let r = room.adjusted(air[0], air[1], -air[2], -air[3]);
            let all: Vec<Size> = items.iter().map(|one| size(&one.0)).collect();
            let mut cells: Vec<Cell> = items
                .iter()
                .zip(&all)
                .map(|((one, stretch), about)| {
                    let mut made = cell(*stretch, about, one, true, *gap);
                    if about.flows {
                        let wide = r.w.clamp(about.least.0.min(about.most.0), about.most.0);
                        made.hint = high(one, wide);
                        made.least = made.hint;
                    }
                    made
                })
                .collect();
            share(&mut cells, r.y, r.h);
            for (((one, _), about), cell) in items.iter().zip(&all).zip(cells) {
                if !about.empty {
                    put(
                        one,
                        settle(area(r.x, cell.pos, r.w, cell.size), about),
                        inside,
                        plan,
                    );
                }
            }
        }
        Item::Across { items, .. } => {
            for ((one, _), cell) in items.iter().zip(across(item, room.x, room.w)) {
                let about = size(one);
                if !about.empty {
                    put(
                        one,
                        settle(area(cell.pos, room.y, cell.size, room.h), &about),
                        inside,
                        plan,
                    );
                }
            }
        }
        Item::Grid {
            columns,
            gap,
            items,
        } => {
            let cells = columns_of(*columns, *gap, items, room.x, room.w);
            let mut y = room.y;
            for row in items.chunks(*columns) {
                let high = row_high(row, &cells);
                for (one, cell) in row.iter().zip(&cells) {
                    put(one, area(cell.pos, y, cell.size, high), inside, plan);
                }
                y += high + gap;
            }
        }
        Item::Wide(_, one) => put(one, room, inside, plan),
        Item::Row(_) => put(
            &item.parts().unwrap_or(Item::Stretch(0)),
            room,
            inside,
            plan,
        ),
        Item::Point { .. } => {
            leaf(plan, Vec::new());
            put(
                &item.parts().unwrap_or(Item::Stretch(0)),
                room,
                inside,
                plan,
            );
        }
        Item::Group(items) => {
            let at = plan.placed.len();
            leaf(plan, Vec::new());
            // Its parts one after the other, to know where each begins
            let mut lines = Vec::new();
            let mut y = room.y + 3;
            let highs: Vec<i32> = items
                .iter()
                .map(|one| {
                    if size(one).flows {
                        high(one, room.w)
                    } else {
                        size(one).hint.1
                    }
                })
                .collect();
            for (n, (one, high)) in items.iter().zip(highs).enumerate() {
                if n > 0 {
                    lines.push(y - room.y);
                }
                put(one, area(room.x, y, room.w, high), inside, plan);
                y += high;
            }
            plan.placed[at].lines = lines;
        }
        Item::Scroll(one) => {
            // Qt also asks how high everything is at least. There each text counts as if it were 420 wide
            let least = size(one).least.1;
            let whole = high(one, room.w).max(least);
            let (wide, whole) = if whole > room.h {
                (room.w - 10, high(one, room.w - 10).max(least))
            } else {
                (room.w, room.h)
            };
            plan.view = Some((room, whole));
            put(
                one,
                area(room.x, room.y, wide, whole.max(room.h)),
                true,
                plan,
            );
        }
        Item::Stretch(_) | Item::Space(_) => {}
        _ => leaf(plan, Vec::new()),
    }
}

/// What cannot be as large as its room stands in the middle of it.
fn settle(room: Area, about: &Size) -> Area {
    let (w, h) = (room.w.min(about.most.0), room.h.min(about.most.1));
    area(room.x + (room.w - w) / 2, room.y + (room.h - h) / 2, w, h)
}
