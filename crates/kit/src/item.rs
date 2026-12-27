//! What is on a window, as data. Whoever builds a page says what is there, not where: the places are found by `layout`.
//!
//! Everything that can be pressed or filled in has a name of its own, its `id`. With that it is told what happened to it.

/// The roles of words: they decide size and colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Role {
    Title,
    Head,
    #[default]
    Text,
    Small,
    /// What went wrong.
    Bad,
}

impl Role {
    pub fn size(self) -> f64 {
        use xenode_glass::kit;
        match self {
            Role::Title => kit::TITLE,
            Role::Head => kit::HEAD,
            Role::Text => kit::TEXT,
            Role::Small | Role::Bad => kit::SMALL,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Words {
    pub text: String,
    pub role: Role,
    /// It may take several lines.
    pub wrap: bool,
    /// Air around it: left, top, right, bottom.
    pub air: [i32; 4],
    pub middle: bool,
    /// As high as this, whatever stands in it.
    pub high: Option<i32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    /// The one that goes on.
    Main,
    #[default]
    Plain,
    /// Only words.
    Quiet,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Button {
    pub id: String,
    pub title: String,
    pub look: Look,
    /// What it is about, for those who have the window read to them: three buttons may all be called “Choose”.
    pub about: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Switch {
    pub id: String,
    pub title: String,
    pub detail: String,
    pub on: bool,
}

/// One of several, with some words about it. `note`: a short remark at its right side.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub id: String,
    pub title: String,
    pub detail: String,
    pub note: String,
    pub on: bool,
    /// How it is called, when that is more than its title.
    pub name: String,
}

/// A few short words, one of which counts.
#[derive(Clone, Debug, PartialEq)]
pub struct Pick {
    pub id: String,
    pub name: String,
    pub options: Vec<String>,
    pub now: usize,
}

/// One colour set: the blossom as it looks with it.
#[derive(Clone, Debug, PartialEq)]
pub struct Dot {
    pub id: String,
    pub set: String,
    pub on: bool,
}

/// A line of the list at the left side of the settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub id: String,
    pub title: String,
    pub sign: char,
    pub on: bool,
}

/// Something is typed here.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub id: String,
    pub hint: String,
    pub text: String,
    pub name: String,
    pub secret: bool,
}

/// A list that opens. `writes`: something else can be typed as well.
#[derive(Clone, Debug, PartialEq)]
pub struct Drop {
    pub id: String,
    pub name: String,
    /// "" is a fine line between two of them.
    pub options: Vec<String>,
    pub now: Option<usize>,
    pub writes: bool,
    pub text: String,
    pub hint: String,
}

/// A line of a group: what it is about, and at the right side what can be changed. `below`: the things need the whole width.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub title: String,
    pub detail: String,
    pub things: Vec<(Item, i32)>,
    pub below: bool,
    pub more: Vec<Item>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Words(Words),
    Button(Button),
    Switch(Switch),
    Choice(Choice),
    Pick(Pick),
    Dot(Dot),
    Page(Page),
    Line(Line),
    Drop(Drop),
    /// How much of something is left, 0 to 1.
    Gauge(f64),
    /// The blossom, large, and alive.
    Flower(f64),
    /// Which page of how many.
    Steps {
        many: usize,
        now: usize,
    },
    /// A short promise with a sign before it.
    Point {
        sign: char,
        title: String,
        detail: String,
    },
    /// A card with one thing below the other, and a fine line between them.
    Group(Vec<Item>),
    Row(Row),
    Column {
        gap: i32,
        air: [i32; 4],
        items: Vec<(Item, i32)>,
    },
    Across {
        gap: i32,
        items: Vec<(Item, i32)>,
    },
    Grid {
        columns: usize,
        gap: i32,
        items: Vec<Item>,
    },
    /// Free room that takes what is left.
    Stretch(i32),
    Space(i32),
    /// It has this width.
    Wide(i32, Box<Item>),
    /// A part that scrolls. There is one at most on a window.
    Scroll(Box<Item>),
}

pub fn words(text: &str, role: Role) -> Item {
    Item::Words(Words {
        text: text.to_owned(),
        role,
        wrap: true,
        ..Words::default()
    })
}

/// Words that never take a second line.
pub fn short(text: &str, role: Role) -> Item {
    Item::Words(Words {
        text: text.to_owned(),
        role,
        ..Words::default()
    })
}

pub fn button(id: &str, title: &str) -> Button {
    Button {
        id: id.to_owned(),
        title: title.to_owned(),
        look: Look::Plain,
        about: String::new(),
        enabled: true,
    }
}

impl Button {
    pub fn main(mut self) -> Button {
        self.look = Look::Main;
        self
    }

    pub fn quiet(mut self) -> Button {
        self.look = Look::Quiet;
        self
    }

    pub fn about(mut self, about: &str) -> Button {
        self.about = about.to_owned();
        self
    }

    pub fn enabled(mut self, on: bool) -> Button {
        self.enabled = on;
        self
    }
}

pub fn row(title: &str, detail: &str, things: Vec<Item>) -> Row {
    Row {
        title: title.to_owned(),
        detail: detail.to_owned(),
        things: things.into_iter().map(|one| (one, 0)).collect(),
        ..Row::default()
    }
}

/// A row whose things stand below its words. Each has its share of the room, 0 for as much as it needs.
pub fn below(title: &str, detail: &str, things: Vec<(Item, i32)>) -> Row {
    Row {
        title: title.to_owned(),
        detail: detail.to_owned(),
        things,
        below: true,
        ..Row::default()
    }
}

/// Things side by side. `Stretch` is the free room between them.
pub fn beside(items: Vec<Item>) -> Item {
    Item::Across {
        gap: 8,
        items: items.into_iter().map(|one| (one, 0)).collect(),
    }
}

macro_rules! from {
    ($($kind:ident),*) => { $(impl From<$kind> for Item { fn from(one: $kind) -> Item { Item::$kind(one) } })* };
}

from!(
    Words, Button, Switch, Choice, Pick, Dot, Page, Line, Drop, Row
);

impl Item {
    /// The same with every text changed like this. What the user has typed or chosen themselves stays.
    pub fn with(self, change: &dyn Fn(&str) -> String) -> Item {
        let all = |items: Vec<Item>| items.into_iter().map(|one| one.with(change)).collect();
        let pairs = |items: Vec<(Item, i32)>| {
            items
                .into_iter()
                .map(|(one, share)| (one.with(change), share))
                .collect()
        };
        match self {
            Item::Words(one) => Item::Words(Words {
                text: change(&one.text),
                ..one
            }),
            Item::Button(one) => Item::Button(Button {
                title: change(&one.title),
                about: change(&one.about),
                ..one
            }),
            Item::Switch(one) => Item::Switch(Switch {
                title: change(&one.title),
                detail: change(&one.detail),
                ..one
            }),
            Item::Choice(one) => Item::Choice(Choice {
                title: change(&one.title),
                detail: change(&one.detail),
                note: change(&one.note),
                ..one
            }),
            Item::Pick(one) => Item::Pick(Pick {
                name: change(&one.name),
                options: one.options.iter().map(|one| change(one)).collect(),
                ..one
            }),
            Item::Line(one) => Item::Line(Line {
                hint: change(&one.hint),
                name: change(&one.name),
                ..one
            }),
            Item::Drop(one) if !one.writes => Item::Drop(Drop {
                name: change(&one.name),
                options: one.options.iter().map(|one| change(one)).collect(),
                ..one
            }),
            Item::Row(one) => Item::Row(Row {
                title: change(&one.title),
                detail: change(&one.detail),
                things: pairs(one.things),
                more: all(one.more),
                ..one
            }),
            Item::Point {
                sign,
                title,
                detail,
            } => Item::Point {
                sign,
                title: change(&title),
                detail: change(&detail),
            },
            Item::Group(items) => Item::Group(all(items)),
            Item::Column { gap, air, items } => Item::Column {
                gap,
                air,
                items: pairs(items),
            },
            Item::Across { gap, items } => Item::Across {
                gap,
                items: pairs(items),
            },
            Item::Grid {
                columns,
                gap,
                items,
            } => Item::Grid {
                columns,
                gap,
                items: all(items),
            },
            Item::Wide(wide, one) => Item::Wide(wide, Box::new(one.with(change))),
            Item::Scroll(one) => Item::Scroll(Box::new(one.with(change))),
            other => other,
        }
    }

    /// The parts that a row, a group or a promise is made of.
    pub(crate) fn parts(&self) -> Option<Item> {
        match self {
            Item::Row(row) => {
                let mut told = vec![(words(&row.title, Role::Text), 0)];
                if !row.detail.is_empty() {
                    told.push((words(&row.detail, Role::Small), 0));
                }
                let told = Item::Column {
                    gap: 2,
                    air: [0; 4],
                    items: told,
                };
                let mut items = Vec::new();
                if row.below {
                    items.push((told, 0));
                    if !row.things.is_empty() {
                        let mut things = row.things.clone();
                        // They fill the line when one of them may grow
                        if things.iter().all(|one| one.1 == 0) {
                            things.push((Item::Stretch(1), 0));
                        }
                        items.push((
                            Item::Across {
                                gap: 8,
                                items: things,
                            },
                            0,
                        ));
                    }
                } else {
                    let mut things = vec![(told, 1)];
                    things.extend(row.things.iter().cloned());
                    items.push((
                        Item::Across {
                            gap: 14,
                            items: things,
                        },
                        0,
                    ));
                }
                items.extend(row.more.iter().map(|one| (one.clone(), 0)));
                Some(Item::Column {
                    gap: 9,
                    air: [16, 11, 16, 11],
                    items,
                })
            }
            Item::Group(items) => Some(Item::Column {
                gap: 0,
                air: [0, 3, 0, 3],
                items: items.iter().map(|one| (one.clone(), 0)).collect(),
            }),
            Item::Point { title, detail, .. } => Some(Item::Column {
                gap: 2,
                air: [52, 9, 14, 9],
                items: vec![
                    (words(title, Role::Text), 0),
                    (words(detail, Role::Small), 0),
                ],
            }),
            _ => None,
        }
    }
}
