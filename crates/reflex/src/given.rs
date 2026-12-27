//! What a program is given: the eyes and the hands under the names that the AI knows, with everything that they take. A place may come as two
//! numbers, as a pair or as a thing that was found, and a box in as many ways.

use crate::{
    Stop as Ends,
    colour::{Color, Wanted},
    senses::Reflex,
    spot::Spot,
};
use std::{cell::RefCell, rc::Rc};
use xenode_hands::{input::Which, strokes};
use xenode_program::{Args, Do, Kind, Run, Stop, Takes, Thing, Value, clock, compare};
use xenode_py::Str;
use xenode_screen::picture::Box4;

/// The eyes and hands, for all functions of a program together.
pub type Shared = Rc<RefCell<Reflex>>;

/// More letters than that are not kept of what a program prints, and of one line.
const PRINTS: usize = 4000;
const LINE: isize = 600;
/// So many clicks at once, and points of one line. Python tries more, until there is no memory left.
const MANY: usize = 100_000;

impl From<Ends> for Stop {
    fn from(why: Ends) -> Stop {
        match why {
            Ends::Raise("OSError", why) => Stop::new(Kind::OSError, why),
            Ends::Raise("OverflowError", why) => Stop::new(Kind::OverflowError, why),
            Ends::Raise("RuntimeError", why) => Stop::new(Kind::RuntimeError, why),
            Ends::Raise(_, why) => Stop::value(why),
            Ends::Over(why) => Stop::halt(why),
            // Whoever plays the program knows that already, and tells it
            Ends::Halt(_) => Stop::halt("the user stopped it"),
        }
    }
}

// ---- things that a program can hold

/// A thing on the screen, as a program has it.
pub struct Held(pub Rc<Spot>);

impl Thing for Held {
    fn kind(&self) -> &'static str {
        "Spot"
    }

    fn part(&self, name: &str) -> Do<Option<Value>> {
        let one = &*self.0;
        Ok(Some(match name {
            "x" => one.x.into(),
            "y" => one.y.into(),
            "w" | "width" => one.w.into(),
            "h" | "height" => one.h.into(),
            "left" => one.left.into(),
            "top" => one.top.into(),
            "right" => one.right.into(),
            "bottom" => one.bottom.into(),
            "size" => one.size().into(),
            "t" => one.t.into(),
            "box" => Value::tuple(
                [one.left, one.top, one.right, one.bottom]
                    .map(Value::from)
                    .into(),
            ),
            "middle" | "center" => Value::tuple(vec![one.x.into(), one.y.into()]),
            "color" => Value::thing(one.color()),
            "text" => one
                .text()
                .map_err(|why| Stop::new(Kind::RuntimeError, why))?
                .into(),
            _ => return Ok(None),
        }))
    }

    fn shown(&self) -> String {
        self.0.to_string()
    }

    fn parts(&self) -> Option<Vec<Value>> {
        Some(vec![self.0.x.into(), self.0.y.into()])
    }

    /// The same thing in another look.
    fn same(&self, other: &Value) -> Do<Option<bool>> {
        let other = other.as_thing::<Held>();
        Ok(Some(other.is_some_and(|other| self.0.same(&other.0))))
    }

    fn hash(&self) -> Option<i64> {
        Some(0) // two that are the same may lie some dots apart
    }
}

impl Thing for Color {
    fn kind(&self) -> &'static str {
        "Color"
    }

    fn part(&self, name: &str) -> Do<Option<Value>> {
        Ok(Some(match name {
            "r" => i64::from(self.0[0]).into(),
            "g" => i64::from(self.0[1]).into(),
            "b" => i64::from(self.0[2]).into(),
            "name" => self.name().into(),
            _ => return Ok(None),
        }))
    }

    fn shown(&self) -> String {
        self.to_string()
    }

    fn parts(&self) -> Option<Vec<Value>> {
        Some(self.0.map(|one| i64::from(one).into()).into())
    }

    fn is_tuple(&self) -> bool {
        true
    }

    /// It can be compared with a name, and with a colour that is nearly the same.
    fn same(&self, other: &Value) -> Do<Option<bool>> {
        if let Some(name) = other.as_str() {
            return Ok(Some(self.is(name)));
        }
        let Some(all) = other.items().filter(|all| all.len() == 3) else {
            return Ok(Some(false));
        };
        let mut near = true;
        for (own, other) in self.0.into_iter().zip(&all) {
            let Some(one) = number(other) else {
                return Err(Stop::kind(format!(
                    "unsupported operand type(s) for -: 'int' and '{}'",
                    other.kind()
                )));
            };
            near &= (f64::from(own) - one).abs() <= 24.0;
        }
        Ok(Some(near))
    }
}

/// A number as Python calculates with it. None: it is none.
fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Bool(one) => Some(f64::from(u8::from(*one))),
        Value::Int(one) => Some(*one as f64),
        Value::Float(one) => Some(*one),
        Value::Big(one) => one.to_string().parse().ok(),
        _ => None,
    }
}

fn spot(value: &Value) -> Option<&Rc<Spot>> {
    value.as_thing::<Held>().map(|one| &one.0)
}

/// `isinstance(value, (tuple, list))`
fn several(value: &Value) -> bool {
    value.items().is_some()
}

fn things(all: Vec<Rc<Spot>>) -> Value {
    Value::list(all.into_iter().map(|one| Value::thing(Held(one))).collect())
}

// ---- places and boxes

/// Where something is, in dots of the window.
type Place = (f64, f64);

struct Eyes<'a, 'b> {
    run: &'a mut Run<'b>,
    all: &'a Shared,
}

impl Eyes<'_, '_> {
    /// A place: two numbers, a pair, or a thing that was found.
    fn place(&mut self, place: &[Value]) -> Do<Place> {
        let (told, two) = match place {
            [Value::None] => {
                return Err(Stop::value(
                    "there is nothing at this place: what was looked for was not found",
                ));
            }
            [one] => (one.clone(), self.run.list(one)),
            all => (Value::tuple(all.to_vec()), Ok(all.to_vec())),
        };
        let scale = self.all.borrow().scale;
        let at = two.and_then(|two| match &two[..] {
            [x, y] => Ok((self.run.float(x)? / scale.0, self.run.float(y)? / scale.1)),
            _ => Err(Stop::value("two numbers are needed")),
        });
        match at {
            Err(Stop::Raise(why)) if [Kind::TypeError, Kind::ValueError].contains(&why.kind) => {
                let told = self.run.text(&told)?;
                Err(Stop::value(format!(
                    "{} is no place. Give x, y or a spot",
                    told.head(60)
                )))
            }
            at => at,
        }
    }

    /// One place, or several that shall be taken one after the other.
    fn places(&mut self, said: &[Value]) -> Do<Vec<Place>> {
        if let [one] = said {
            let all = match one {
                Value::Set(some) if !some.fixed => Some(some.all()),
                one => one.items(),
            };
            let place = |one: &Value| spot(one).is_some() || several(one);
            if let Some(all) = all.filter(|all| !all.is_empty() && all.iter().all(place)) {
                return all
                    .iter()
                    .map(|one| self.place(std::slice::from_ref(one)))
                    .collect();
            }
        }
        Ok(vec![self.place(said)?])
    }

    /// A box, and what else was said. It may come as four numbers in one, as four single ones, as a thing, or not at all.
    fn part(&mut self, said: &Value) -> Do<(Box4, Vec<Value>)> {
        let mut rest = said.items().unwrap_or_default();
        let four = |all: &[Value]| all.len() == 4 && all.iter().all(Value::is_number);
        let first = rest.first();
        let edges: Option<Vec<Value>> = if let Some(one) = first.and_then(spot) {
            let edges = [one.left, one.top, one.right, one.bottom].map(Value::from);
            rest.remove(0);
            Some(edges.into())
        } else if let Some(all) = first.and_then(Value::items).filter(|all| four(all)) {
            rest.remove(0);
            Some(all)
        } else if rest.len() >= 4 && four(&rest[..4]) {
            Some(rest.drain(..4).collect())
        } else {
            if first.is_some_and(Value::is_none) {
                rest.remove(0);
            }
            None
        };
        let Some(edges) = edges else {
            return Ok((self.all.borrow().page, rest));
        };
        let mut part = [0.0; 4];
        for (to, one) in part.iter_mut().zip(&edges) {
            *to = self.run.float(one)?;
        }
        Ok((self.all.borrow().area(part)?, rest))
    }

    fn seconds(&mut self, rest: &[Value], other: &Value) -> Do<f64> {
        self.run.float(rest.first().unwrap_or(other))
    }

    // ---- looking

    fn color(&mut self, all: &[Value]) -> Do<Value> {
        let (x, y) = self.place(&all[0].items().unwrap_or_default())?;
        Ok(Value::thing(self.all.borrow_mut().color(x, y)?))
    }

    /// `color`, `small`, `*box`
    fn spots(&mut self, all: &[Value]) -> Do<Value> {
        let [color, small, part] = all else {
            return Ok(Value::None);
        };
        let (part, rest) = self.part(part)?;
        let color = match rest.first() {
            Some(first) if color.is_none() => first,
            _ => color,
        };
        let told = self.run.text(color)?;
        let wanted = self.wanted(color)?;
        let (least, wrong) = self.small(small);
        let mut eyes = self.all.borrow_mut();
        let found = eyes.spots(part, wanted.as_ref(), told, least)?;
        wrong.map_or(Ok(things(found)), Err)
    }

    /// How small a part may be. What is no number is only noticed once there is a part to hold against it.
    fn small(&self, small: &Value) -> (f64, Option<Stop>) {
        match number(small) {
            Some(small) => (small, None),
            None => {
                let kind = small.kind();
                let why = format!("unsupported operand type(s) for /: '{kind}' and 'float'");
                (0.0, Some(Stop::kind(why)))
            }
        }
    }

    /// The colour that is asked for: a name, "#2b87d1" or three numbers.
    fn wanted(&mut self, color: &Value) -> Do<Option<Wanted>> {
        if color.is_none() {
            return Ok(None);
        }
        if let Some(name) = color.as_str() {
            return Ok(Some(Wanted::of(name)));
        }
        let mut exact = vec![];
        for one in self.run.list(color)? {
            exact.push(self.run.float(&one)?);
        }
        match exact[..] {
            [r, g, b] => Ok(Some(Wanted::Exact(
                [r, g, b].map(|one| one.round_ties_even().clamp(0.0, 255.0) as u8),
            ))),
            _ => Err(Stop::value(
                "a colour has three numbers: red, green and blue",
            )),
        }
    }

    /// `digits`, `*box`
    fn texts(&mut self, all: &[Value]) -> Do<Value> {
        let (part, _) = self.part(&all[1])?;
        let digits = self.run.truth(&all[0]);
        Ok(things(self.all.borrow_mut().texts(part, digits)?))
    }

    fn read(&mut self, all: &[Value]) -> Do<Value> {
        let (part, _) = self.part(&all[1])?;
        let digits = self.run.truth(&all[0]);
        Ok(self.all.borrow_mut().read(part, digits)?.into())
    }

    /// `text`, `*box`
    fn find(&mut self, all: &[Value]) -> Do<Value> {
        let text = self.run.text(&all[0])?;
        let (part, _) = self.part(&all[1])?;
        let found = self.all.borrow_mut().find(&text, part)?;
        Ok(found.map_or(Value::None, |one| Value::thing(Held(one))))
    }

    // ---- waiting

    fn wait(&mut self, all: &[Value]) -> Do<Value> {
        let seconds = self.run.float(&all[0])?;
        self.all.borrow_mut().wait(seconds)?;
        Ok(Value::None)
    }

    /// Waits until something is true, and gives it back. None when the time is over.
    fn until(&mut self, all: &[Value]) -> Do<Value> {
        let test = &all[0];
        if !self.run.callable(test) {
            return Err(Stop::value(
                "until needs something to ask again and again: until(lambda: color(300, 200) == 'green', 10)",
            ));
        }
        let end = self.all.borrow().clock() + self.run.float(&all[1])?;
        loop {
            self.all.borrow_mut().stale = true;
            // Nothing is held while it asks: that looks and clicks itself
            let came = self.run.call(test, Args::default())?;
            if self.run.truth(&came) {
                return Ok(came);
            }
            self.all.borrow_mut().alive()?;
            if self.all.borrow().clock() > end {
                return Ok(Value::None);
            }
        }
    }

    /// `seconds`, `small`, `*box`
    fn change(&mut self, all: &[Value]) -> Do<Value> {
        let (part, rest) = self.part(&all[2])?;
        let seconds = self.seconds(&rest, &all[0])?;
        let (least, wrong) = self.small(&all[1]);
        let found = self.all.borrow_mut().change(part, seconds, least)?;
        match wrong {
            Some(stop) if !found.is_empty() => Err(stop),
            _ => Ok(things(found)),
        }
    }

    /// `quiet`, `seconds`, `*box`
    fn still(&mut self, all: &[Value]) -> Do<Value> {
        let (part, rest) = self.part(&all[2])?;
        let (quiet, seconds) = (self.seconds(&rest, &all[0])?, self.run.float(&all[1])?);
        Ok(self.all.borrow_mut().still(part, quiet, seconds)?.into())
    }

    /// `count`, `quiet`, `seconds`, `*box`
    fn flashes(&mut self, all: &[Value]) -> Do<Value> {
        let (part, rest) = self.part(&all[3])?;
        let quiet = self.seconds(&rest, &all[1])?;
        let seconds = self.run.float(&all[2])?;
        let Some(count) = number(&all[0]) else {
            return Err(compare::unordered(">", &all[0], &0.into()));
        };
        let many = count.max(0.0).ceil() as usize;
        let found = self.all.borrow_mut().flashes(part, many, quiet, seconds)?;
        if count != 0.0 && !all[0].is_whole() {
            return Err(Stop::kind(
                "slice indices must be integers or None or have an __index__ method",
            ));
        }
        Ok(things(found))
    }

    // ---- doing

    /// `hold`, `button`, `times`, `*where`
    fn click(&mut self, all: &[Value]) -> Do<Value> {
        let [hold, button, times, said] = all else {
            return Ok(Value::None);
        };
        let said = said.items().unwrap_or_default();
        if let [one @ (Value::List(_) | Value::Set(_))] = &said[..]
            && !self.run.truth(one)
        {
            return Err(Stop::value("there is nothing to click: the list is empty"));
        }
        let which = match button.as_str() {
            Some("right") => Which::Right,
            Some("middle") => Which::Middle,
            _ => Which::Left,
        };
        for place in self.places(&said)? {
            let hold = self.run.float(hold)?;
            let times = usize::try_from(self.run.index(times)?).unwrap_or(0);
            if times > MANY {
                return Err(Stop::new(Kind::MemoryError, ""));
            }
            self.all.borrow_mut().click(place, which, times, hold)?;
        }
        Ok(Value::None)
    }

    fn double(&mut self, all: &[Value]) -> Do<Value> {
        self.click(&[0.0.into(), "left".into(), 2.into(), all[0].clone()])
    }

    fn right(&mut self, all: &[Value]) -> Do<Value> {
        self.click(&[0.0.into(), "right".into(), 1.into(), all[0].clone()])
    }

    fn go(&mut self, all: &[Value]) -> Do<Value> {
        let place = self.place(&all[0].items().unwrap_or_default())?;
        self.all.borrow_mut().go(place)?;
        Ok(Value::None)
    }

    /// From one place to another, or along a path: `drag(a, b)`, `drag(x, y, x2, y2)`, `drag([a, b, c])`. `seconds`, `*way`
    fn drag(&mut self, all: &[Value]) -> Do<Value> {
        let (mut seconds, mut way) = (all[0].clone(), all[1].items().unwrap_or_default());
        let pair = |a: &Value, b: &Value| Value::tuple(vec![a.clone(), b.clone()]);
        if way.len() >= 4 && way[..4].iter().all(Value::is_number) {
            if let Some(last) = way.get(4) {
                seconds = last.clone();
            }
            way = vec![pair(&way[0], &way[1]), pair(&way[2], &way[3])];
        } else if let [one] = &way[..]
            && let Some(all) = one.items()
        {
            way = all;
        } else if way.len() == 3 && way[2].is_number() {
            seconds = way.remove(2);
        }
        if way.len() < 2 {
            return Err(Stop::value("a drag needs two places"));
        }
        self.all.borrow_mut().alive()?;
        let mut places = vec![];
        for one in &way {
            places.push(self.place(std::slice::from_ref(one))?);
        }
        let seconds = self.run.float(&seconds)?;
        self.all.borrow_mut().drag(&places, seconds)?;
        Ok(Value::None)
    }

    // ---- drawing with the pen or brush of the program in front

    fn follow(&mut self, line: &[Value]) -> Do<Value> {
        let mut all = vec![];
        for one in line {
            let two = self.run.list(one).map_err(|stop| match stop {
                Stop::Raise(why) if why.kind == Kind::TypeError => Stop::kind(format!(
                    "ffdrive.reflex.Reflex.point() argument after * must be an iterable, not {}",
                    one.kind()
                )),
                stop => stop,
            })?;
            self.place(&two)?;
            all.push((self.run.float(&two[0])?, self.run.float(&two[1])?));
        }
        self.all.borrow_mut().follow(&all)?;
        Ok(Value::None)
    }

    /// `closed`, `*points`
    fn draw_path(&mut self, all: &[Value]) -> Do<Value> {
        let closed = self.run.truth(&all[0]);
        let mut points = all[1].items().unwrap_or_default();
        if let [one] = &points[..]
            && let Some(some) = one.items()
            && some.first().is_some_and(|first| !first.is_number())
        {
            points = some;
        }
        if points.len() < 2 {
            return Err(Stop::value("a line needs two places"));
        }
        if closed {
            points.push(points[0].clone());
        }
        self.follow(&points)
    }

    fn draw_line(&mut self, all: &[Value]) -> Do<Value> {
        let mut ends = all[0].items().unwrap_or_default();
        if ends.len() == 4 && ends.iter().all(Value::is_number) {
            ends = ends
                .chunks(2)
                .map(|two| Value::tuple(two.to_vec()))
                .collect();
        }
        self.draw_path(&[false.into(), Value::tuple(ends)])
    }

    fn floats<const N: usize>(&mut self, all: &[Value]) -> Do<[f64; N]> {
        let mut out = [0.0; N];
        for (to, one) in out.iter_mut().zip(all) {
            *to = self.run.float(one)?;
        }
        Ok(out)
    }

    /// One line, whose places are numbers already.
    fn along(&mut self, line: &[Place]) -> Do<Value> {
        self.all.borrow_mut().follow(line)?;
        Ok(Value::None)
    }

    fn draw_circle(&mut self, all: &[Value]) -> Do<Value> {
        let [x, y, radius] = self.floats(all)?;
        let high = match self.run.truth(&all[3]) {
            true => Some(self.run.float(&all[3])?),
            false => None,
        };
        self.along(&strokes::circle(x, y, radius.max(1.0), high))
    }

    fn draw_arc(&mut self, all: &[Value]) -> Do<Value> {
        let [x, y, radius, begin, end] = self.floats(all)?;
        if (end - begin).abs() / 6.0 > MANY as f64 {
            return Err(Stop::new(Kind::MemoryError, ""));
        }
        self.along(&strokes::arc(x, y, radius, radius, begin, end, 6.0))
    }

    /// `draw_box(left, top, right, bottom)`
    fn draw_box(&mut self, all: &[Value]) -> Do<Value> {
        let mut edges = all[0].items().unwrap_or_default();
        if let [one] = &edges[..]
            && let Some(some) = one.items()
        {
            edges = some;
        }
        for one in edges.iter().take(5) {
            self.run.float(one)?;
        }
        if edges.len() != 4 {
            return Err(Stop::value(if edges.len() < 4 {
                format!(
                    "not enough values to unpack (expected 4, got {})",
                    edges.len()
                )
            } else {
                "too many values to unpack (expected 4)".into()
            }));
        }
        let [a, u, e, d] = self.floats(&edges)?;
        self.along(&strokes::square(a.min(e), u.min(d), a.max(e), u.max(d)))
    }

    /// Words as lines of the pen, their middle at x, y.
    fn draw_text(&mut self, all: &[Value]) -> Do<Value> {
        let [x, y] = self.floats(all)?;
        let text = self.run.text(&all[2])?;
        let size = self.run.float(&all[3])?;
        for line in strokes::letters(x, y, &text, size).map_err(Stop::value)? {
            self.along(&line)?;
        }
        Ok(Value::None)
    }

    // ---- the keyboard

    /// The name of a key.
    fn key(&mut self, name: &Value) -> Do<String> {
        match name {
            Value::List(_) | Value::Dict(_) | Value::Set(_) | Value::Deque(_) => {
                Err(Stop::kind(format!("unhashable type: '{}'", name.kind())))
            }
            name => self.run.text(name),
        }
    }

    /// `times`, `*keys`
    fn press(&mut self, all: &[Value]) -> Do<Value> {
        let (mut times, mut keys) = (all[0].clone(), all[1].items().unwrap_or_default());
        if keys.len() == 2 && keys[1].is_whole() {
            times = keys.remove(1);
        }
        for name in &keys {
            for _ in 0..self.run.int(&times)?.min(200) {
                let name = self.key(name)?;
                self.all.borrow_mut().press(&name)?;
            }
        }
        self.all.borrow_mut().stale = true;
        Ok(Value::None)
    }

    fn hold(&mut self, all: &[Value]) -> Do<Value> {
        let keys = match &all[0] {
            one @ Value::Str(_) => vec![one.clone()],
            some => self.run.list(some)?,
        };
        let mut names = vec![];
        for one in &keys {
            names.push(self.key(one)?);
        }
        // The keys go down before anybody looks at the time, and up again in any case
        let seconds = self.run.float(&all[1]);
        let time = *seconds.as_ref().unwrap_or(&0.0);
        let done = self.all.borrow_mut().hold(&names, time);
        seconds?;
        done?;
        Ok(Value::None)
    }

    fn keys(&mut self, all: &[Value], down: bool) -> Do<Value> {
        for one in all[0].items().unwrap_or_default() {
            let name = self.key(&one)?;
            self.all.borrow_mut().key(&name, down)?;
        }
        self.all.borrow_mut().stale = true;
        Ok(Value::None)
    }

    fn write(&mut self, all: &[Value]) -> Do<Value> {
        self.all.borrow_mut().alive()?;
        let text = self.run.text(&all[0])?;
        self.all.borrow_mut().write(&text)?;
        Ok(Value::None)
    }

    /// `notches`, `*where`
    fn scroll(&mut self, all: &[Value]) -> Do<Value> {
        if self.run.truth(&all[1]) {
            self.go(&all[1..])?;
        }
        let notches = self.run.int(&all[0])?;
        let notches = notches.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        self.all.borrow_mut().scroll(notches)?;
        Ok(Value::None)
    }

    // ---- telling

    /// The words, joined by something.
    fn joined(&mut self, words: &Value, by: &str) -> Do<String> {
        let mut out = vec![];
        for one in words.items().unwrap_or_default() {
            out.push(self.run.text(&one)?);
        }
        Ok(out.join(by))
    }

    /// `sep`, `end`, `*words`
    fn print(&mut self, all: &[Value]) -> Do<Value> {
        let much: usize = self.all.borrow().words.iter().map(|one| one.size()).sum();
        if much < PRINTS {
            let by = self.run.text(&all[0])?;
            let line = self.joined(&all[2], &by)?.head(LINE).to_owned();
            self.all.borrow_mut().words.push(line);
        }
        Ok(Value::None)
    }

    fn stop(&mut self, all: &[Value]) -> Do<Value> {
        let why = self.joined(&all[0], " ")?;
        Err(Stop::halt(if why.is_empty() { "stop".into() } else { why }))
    }
}

type Way = fn(&mut Eyes, &[Value]) -> Do<Value>;

/// Name, what it takes, and what it does. What needs its name comes before `*box` and the like when it is handed over.
const WAYS: &[(&str, &str, Way)] = &[
    ("color", "self, *where", |e, all| e.color(all)),
    ("spots", "self, *box, color=None, small=8", |e, all| {
        e.spots(all)
    }),
    ("texts", "self, *box, digits=False", |e, all| e.texts(all)),
    ("read", "self, *box, digits=False", |e, all| e.read(all)),
    ("find", "self, text, *box", |e, all| e.find(all)),
    ("change", "self, *box, seconds=5, small=6", |e, all| {
        e.change(all)
    }),
    (
        "flashes",
        "self, *box, count=0, quiet=0.6, seconds=12",
        |e, all| e.flashes(all),
    ),
    ("still", "self, *box, quiet=0.15, seconds=5", |e, all| {
        e.still(all)
    }),
    ("until", "self, test, seconds=10", |e, all| e.until(all)),
    ("wait", "self, seconds=0.05", |e, all| e.wait(all)),
    (
        "click",
        "self, *where, hold=0.0, button='left', times=1",
        |e, all| e.click(all),
    ),
    ("double", "self, *where", |e, all| e.double(all)),
    ("right", "self, *where", |e, all| e.right(all)),
    ("move", "self, *where", |e, all| e.go(all)),
    ("drag", "self, *way, seconds=0.12", |e, all| e.drag(all)),
    ("press", "self, *keys, times=1", |e, all| e.press(all)),
    ("hold", "self, keys, seconds=0.1", |e, all| e.hold(all)),
    ("down", "self, *names", |e, all| e.keys(all, true)),
    ("up", "self, *names", |e, all| e.keys(all, false)),
    ("type", "self, text", |e, all| e.write(all)),
    ("scroll", "self, notches=3, *where", |e, all| e.scroll(all)),
    ("print", "self, *words, sep=' ', end='\\n'", |e, all| {
        e.print(all)
    }),
    ("stop", "self, *why", |e, all| e.stop(all)),
    ("draw_path", "self, *points, closed=False", |e, all| {
        e.draw_path(all)
    }),
    ("draw_line", "self, *ends", |e, all| e.draw_line(all)),
    (
        "draw_circle",
        "self, x, y, radius=30, high=None",
        |e, all| e.draw_circle(all),
    ),
    ("draw_arc", "self, x, y, radius, begin, end", |e, all| {
        e.draw_arc(all)
    }),
    ("draw_box", "self, *edges", |e, all| e.draw_box(all)),
    ("draw_text", "self, x, y, text, size=26", |e, all| {
        e.draw_text(all)
    }),
];

/// The names of all that a program is given.
pub fn names() -> Vec<&'static str> {
    WAYS.iter()
        .map(|one| one.0)
        .chain(["now", "time"])
        .collect()
}

/// All that a program is given.
pub fn given(all: &Shared) -> Vec<(&'static str, Value)> {
    let way = |(name, takes, act): &(&'static str, &'static str, Way)| {
        let long = format!("Reflex.{name}");
        let (takes, act, all) = (Takes::new(&long, takes), *act, all.clone());
        let what = move |run: &mut Run<'_>, args: Args| {
            let args = takes.bind(args)?;
            act(&mut Eyes { run, all: &all }, &args)
        };
        (*name, Value::method(&long, what))
    };
    let mut out: Vec<(&str, Value)> = WAYS.iter().map(way).collect();
    let own = all.clone();
    let takes = Takes::new("Reflex.names.<locals>.<lambda>", "");
    let now = Value::function("Reflex.names.<locals>.<lambda>", move |_, args| {
        takes.bind(args)?;
        Ok(own.borrow().time().into())
    });
    let own = all.clone();
    let wait = out
        .iter()
        .find(|one| one.0 == "wait")
        .map(|one| one.1.clone());
    let time = clock(move || own.borrow().clock(), wait.unwrap_or(Value::None));
    out.extend([("now", now), ("time", time)]);
    out
}
