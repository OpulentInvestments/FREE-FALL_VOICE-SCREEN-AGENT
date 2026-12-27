//! The controls of a page themselves: fields in documents, in frames, and those of the browser around them.

use crate::{
    Theatre,
    stage::{Page, Stage, Way, Win},
    world::bars,
};
use serde_json::json;
use xenode_mind::{
    rows::{DOC, Rect, Row},
    window::Window,
};
use xenode_screen::{
    Seen, Unseen,
    form::{El, Form, Is, Text},
};

/// The window itself.
const WINDOW: El = 1;
/// The bars of a browser begin here.
const BAR: El = 10;
/// The page of a browser, and then the documents inside of it.
const PAGE: El = 900;
/// The controls of the page.
const ROW: El = 2000;
/// So many numbers belong to one page. The next one has others.
const LOAD: El = 100_000;

pub struct Controls<'a> {
    pub stage: &'a Theatre,
    pub win: Window,
}

/// What a number stands for.
enum One {
    Window,
    Bar(Box<Row>),
    /// 0: the page itself, else the document inside of it with this number and one more.
    Document(usize),
    Row(usize),
}

fn gone<T>() -> Seen<T> {
    Err(Unseen::new("the control is gone"))
}

impl Page {
    fn way(&self, n: usize) -> Way {
        self.ways.get(&n).cloned().unwrap_or_default()
    }

    /// The document that this control lies in, as in `One::Document`.
    fn home(&self, n: usize, browser: bool) -> Option<usize> {
        if self.outside.contains(&n) {
            return None;
        }
        let frame = self.frames.iter().position(|one| one.rows.contains(&n));
        frame.map(|n| n + 1).or(browser.then_some(0))
    }
}

fn address(win: &Win) -> String {
    let tab = win.told.tabs.iter().find(|tab| tab.active);
    let said = win.page.url.clone();
    said.or_else(|| tab.map(|tab| tab.url.clone()))
        .unwrap_or_default()
}

fn chrome(win: &Win) -> Vec<Row> {
    if !win.browser() {
        return vec![];
    }
    let mut rows = bars(win);
    rows.retain(|row| row.kind != DOC);
    rows
}

/// Everything in the window, in the order in which it stands there.
fn everything(win: &Win) -> Vec<(El, i32)> {
    let base = win.load * LOAD;
    let mut all = vec![(WINDOW, 50032)];
    let bars = chrome(win);
    all.extend(bars.iter().enumerate().map(|(n, row)| (BAR + n, row.kind)));
    if win.browser() {
        all.push((base + PAGE, DOC));
    }
    for (n, row) in win.page.rows.iter().enumerate() {
        let first = |frame: &&(usize, &crate::Frame)| frame.1.rows.first() == Some(&n);
        let frames = win.page.frames.iter().enumerate();
        let frames: Vec<_> = frames.filter(|one| first(&one)).collect();
        all.extend(frames.iter().map(|(k, _)| (base + PAGE + 1 + k, DOC)));
        all.push((base + ROW + n, row.kind));
    }
    all
}

impl Controls<'_> {
    fn with<T>(&self, ask: impl FnOnce(&Win) -> Seen<T>) -> Seen<T> {
        self.stage.with(&self.win, |_, win| ask(win))
    }

    fn one(&self, win: &Win, el: El) -> Seen<One> {
        if el == WINDOW {
            return Ok(One::Window);
        }
        if el < PAGE {
            let mut bars = chrome(win);
            let n = el - BAR;
            return if n < bars.len() {
                Ok(One::Bar(Box::new(bars.remove(n))))
            } else {
                gone()
            };
        }
        if el / LOAD != win.load {
            return gone();
        }
        let n = el % LOAD;
        if n < ROW {
            let there =
                n == PAGE && win.browser() || n - PAGE > 0 && n - PAGE <= win.page.frames.len();
            return if there {
                Ok(One::Document(n - PAGE))
            } else {
                gone()
            };
        }
        if n - ROW < win.page.rows.len() {
            Ok(One::Row(n - ROW))
        } else {
            gone()
        }
    }

    fn ask<T>(&self, el: El, ask: impl FnOnce(&Win, One) -> Seen<T>) -> Seen<T> {
        self.with(|win| ask(win, self.one(win, el)?))
    }

    /// The same for something that is done.
    fn act<T>(&self, el: El, act: impl FnOnce(&mut Stage, One) -> Seen<T>) -> Seen<T> {
        let one = self.ask(el, |_, one| Ok(one))?;
        act(&mut self.stage.stage(), one)
    }

    /// Open it: the window has to be the same one still.
    pub fn open(&self) -> Seen<()> {
        self.with(|win| {
            if win.told.pid == self.win.pid {
                Ok(())
            } else {
                Err(Unseen::new("Accessibility identity changed"))
            }
        })
    }
}

fn dots(win: &Win, row: &Row) -> String {
    match row.sealed {
        true if win.browser() => "•".repeat(row.value().chars().count()),
        true => String::new(),
        false => row.value().to_owned(),
    }
}

impl Form for Controls<'_> {
    fn search(&self, kinds: &[i32]) -> Seen<Vec<El>> {
        self.with(|win| {
            let all = everything(win).into_iter();
            Ok(all
                .filter(|(_, kind)| kinds.contains(kind))
                .map(|(el, _)| el)
                .collect())
        })
    }

    fn above(&self, el: El) -> Seen<Option<El>> {
        self.ask(el, |win, one| {
            let base = win.load * LOAD + PAGE;
            Ok(match one {
                One::Window => None,
                One::Bar(_) | One::Document(0) => Some(WINDOW),
                One::Document(n) => Some(match win.page.frames[n - 1].inside {
                    Some(k) => base + 1 + k,
                    None if win.browser() => base,
                    None => WINDOW,
                }),
                One::Row(n) => {
                    let home = win.page.home(n, win.browser());
                    Some(home.map_or(WINDOW, |home| base + home))
                }
            })
        })
    }

    fn id(&self, el: El) -> Seen<Vec<i32>> {
        self.ask(el, |_, _| Ok(vec![42, el as i32]))
    }

    fn kind(&self, el: El) -> Seen<i32> {
        self.ask(el, |win, one| {
            Ok(match one {
                One::Window => 50032,
                One::Bar(row) => row.kind,
                One::Document(_) => DOC,
                One::Row(n) => win.page.rows[n].kind,
            })
        })
    }

    fn process(&self, el: El) -> Seen<u32> {
        self.ask(el, |win, one| {
            let strange = matches!(one, One::Row(n) if win.page.way(n).strange);
            Ok(win.told.pid + u32::from(strange))
        })
    }

    fn is(&self, el: El, what: Is) -> Seen<Option<bool>> {
        self.ask(el, |win, one| {
            let (row, away) = match one {
                One::Row(n) => (win.page.rows[n].clone(), win.page.way(n).away),
                One::Bar(row) => (*row, false),
                One::Window | One::Document(_) => {
                    let enabled = Row {
                        enabled: true,
                        ..Row::default()
                    };
                    (enabled, false)
                }
            };
            Ok(Some(match what {
                Is::Enabled => row.enabled,
                Is::Hidden => away,
                Is::Focused => row.focused,
                Is::Secret => row.sealed,
                Is::Readonly => row.readonly,
            }))
        })
    }

    fn text(&self, el: El, what: Text) -> Seen<Option<String>> {
        self.ask(el, |win, one| {
            let name = what == Text::Name;
            Ok(match one {
                One::Window if name => Some(win.told.title.clone()),
                One::Window => None,
                One::Bar(row) if name => Some(row.title),
                One::Bar(row) => row.value,
                One::Document(0) if name => Some(win.told.title.clone()),
                One::Document(_) if name => Some("Frame".into()),
                One::Document(0) => Some(address(win)),
                One::Document(n) => Some(win.page.frames[n - 1].url.clone()),
                One::Row(n) if name => Some(win.page.rows[n].title.clone()),
                One::Row(n) => Some(dots(win, &win.page.rows[n])),
            })
        })
    }

    fn place(&self, el: El) -> Seen<Option<Rect>> {
        self.ask(el, |win, one| {
            let [l, t, r, b] = win.told.rect;
            Ok(Some(match one {
                One::Window => [l, t, r - l, b - t],
                One::Bar(row) => row.rect,
                One::Document(0) => [l, t + 84, r - l, b - t - 84],
                One::Document(n) => win.page.frames[n - 1].rect,
                One::Row(n) => win.page.rows[n].rect,
            }))
        })
    }

    fn focus(&self, el: El) -> Seen<()> {
        let hwnd = self.win.hwnd;
        self.act(el, |stage, one| {
            let n = match one {
                One::Row(n) => Some(n),
                _ => None,
            };
            stage.write(json!(["focus itself", hwnd, el % LOAD]));
            let Some(win) = stage.win_mut(hwnd) else {
                return gone();
            };
            if win.page.holds && win.bar.is_some() || n.is_some_and(|n| win.page.way(n).deaf) {
                return Ok(());
            }
            win.bar = None;
            win.chosen = None;
            for (k, row) in win.page.rows.iter_mut().enumerate() {
                row.focused = Some(k) == n;
            }
            Ok(())
        })
    }

    fn put(&self, el: El, text: &str) -> Seen<()> {
        let hwnd = self.win.hwnd;
        self.act(el, |stage, one| {
            stage.write(json!(["put", hwnd, el % LOAD, text]));
            let One::Row(n) = one else {
                return Err(Unseen::new("no value pattern"));
            };
            let Some(win) = stage.win_mut(hwnd) else {
                return gone();
            };
            let way = win.page.way(n);
            if way.stiff {
                return Err(Unseen::new("no value pattern"));
            }
            if !way.numb {
                win.fill(n, text);
            }
            let title = win.page.rows[n].title.clone();
            _ = stage.told(&format!("put {title}"), hwnd) || stage.told(&format!("put #{n}"), hwnd);
            Ok(())
        })
    }

    fn press(&self, el: El) -> Seen<()> {
        let hwnd = self.win.hwnd;
        self.act(el, |stage, one| {
            let One::Row(n) = one else {
                return Err(Unseen::new("no invoke pattern"));
            };
            let title = stage.win(hwnd).map(|win| win.page.rows[n].title.clone());
            let title = title.unwrap_or_default();
            stage.write(json!(["press itself", hwnd, el % LOAD, title]));
            _ = stage.told(&format!("click #{n}"), hwnd)
                || stage.told(&format!("click {title}"), hwnd);
            Ok(())
        })
    }
}
