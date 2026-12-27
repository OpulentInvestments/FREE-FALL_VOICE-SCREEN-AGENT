//! Whose variable a name is: the one of a function, of the function around it, or of the whole program. The rules and the complaints are those of
//! Python (`symtable.c`).

use crate::syntax::{
    Wrong,
    ast::{Block, Comp, E, Ex, Params, St},
};
use std::{collections::HashMap, rc::Rc};

const GLOBAL: u8 = 1;
const LOCAL: u8 = 2;
const PARAM: u8 = 4;
const NONLOCAL: u8 = 8;
const USE: u8 = 16;
/// It goes through a list in brackets: `[x for x in all]`.
const EACH: u8 = 32;

type Read<T> = Result<T, Wrong>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sort {
    Program,
    Function,
    /// `[… for …]` in square or curly brackets: it runs in the function around it, with variables of its own.
    Comp,
    /// The same in round brackets: that is a function.
    Gen,
}

struct Scope {
    sort: Sort,
    parent: usize,
    /// In the order in which they came.
    names: Vec<(Rc<str>, u8)>,
    /// Where `global` and the like stand, and `:=` in brackets.
    said: Vec<(Rc<str>, u32)>,
    is_target: bool,
}

/// Where a variable lies.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Global,
    /// In the function itself.
    Own(u32),
    /// Where functions in it can reach it.
    Cell(u32),
}

/// The variables of a function.
#[derive(Default, Debug)]
pub struct Frame {
    pub vars: Vec<Rc<str>>,
    /// Its own that others reach as well, then those of the functions around it.
    pub cells: Vec<Rc<str>>,
    pub own_cells: usize,
    /// Which cells of the function around it become its last ones.
    pub from: Vec<u32>,
}

pub struct Scopes {
    all: Vec<Scope>,
    /// The scope that begins with this part of the program.
    of: HashMap<usize, usize>,
    now: usize,
    in_iter: u32,
    /// (scope, name) → its place, and the frame it is seen from.
    places: HashMap<(usize, usize, Rc<str>), Place>,
    frames: HashMap<usize, Frame>,
}

/// What a part of the program is known by.
pub fn key<T>(one: &Rc<T>) -> usize {
    Rc::as_ptr(one).cast::<()>() as usize
}

fn wrong<T>(line: u32, why: String) -> Read<T> {
    Err(Wrong { line, why })
}

impl Scopes {
    pub fn new(all: &Block) -> Read<Scopes> {
        let mut scopes = Scopes {
            all: vec![Scope::new(Sort::Program, 0)],
            of: HashMap::new(),
            now: 0,
            in_iter: 0,
            places: HashMap::new(),
            frames: HashMap::new(),
        };
        scopes.block(all)?;
        scopes.check(0)?;
        scopes.arrange();
        Ok(scopes)
    }

    pub fn scope(&self, key: usize) -> usize {
        self.of.get(&key).copied().unwrap_or(0)
    }

    pub fn frame(&self, scope: usize) -> &Frame {
        &self.frames[&self.frame_of(scope)]
    }

    /// The variables that brackets have for themselves.
    pub fn own(&self, scope: usize) -> impl Iterator<Item = Place> {
        let names = self.all[scope].names.iter();
        let own = names.filter(|one| one.1 & LOCAL != 0 && one.1 & (GLOBAL | NONLOCAL) == 0);
        own.map(move |one| self.place(scope, &one.0))
    }

    /// Where the variable with this name lies, seen from this scope.
    pub fn place(&self, scope: usize, name: &Rc<str>) -> Place {
        let Some(from) = self.home(scope, name) else {
            return Place::Global;
        };
        let key = (self.frame_of(scope), from, name.clone());
        self.places.get(&key).copied().unwrap_or(Place::Global)
    }

    // ---- which names there are

    fn enter<T>(
        &mut self,
        sort: Sort,
        key: usize,
        doing: impl FnOnce(&mut Self) -> Read<T>,
    ) -> Read<T> {
        let was = self.now;
        self.all.push(Scope::new(sort, was));
        self.now = self.all.len() - 1;
        self.of.insert(key, self.now);
        let done = doing(self)?;
        self.now = was;
        Ok(done)
    }

    fn add_to(&mut self, scope: usize, name: &Rc<str>, flag: u8, line: u32) -> Read<()> {
        let scope = &mut self.all[scope];
        let was = scope.flags(name);
        if flag & PARAM != 0 && was & PARAM != 0 {
            return wrong(
                line,
                format!("duplicate argument '{name}' in function definition"),
            );
        }
        let mut flag = was | flag;
        if scope.is_target {
            if flag & (GLOBAL | NONLOCAL) != 0 {
                return wrong(
                    line,
                    format!(
                        "comprehension inner loop cannot rebind assignment expression target '{name}'"
                    ),
                );
            }
            flag |= EACH;
        }
        match scope.names.iter_mut().find(|one| one.0 == *name) {
            Some(one) => one.1 = flag,
            None => scope.names.push((name.clone(), flag)),
        }
        Ok(())
    }

    fn add(&mut self, name: &Rc<str>, flag: u8, line: u32) -> Read<()> {
        self.add_to(self.now, name, flag, line)
    }

    fn block(&mut self, all: &Block) -> Read<()> {
        for one in all {
            let line = one.line;
            match &one.what {
                St::Expr(e) => self.expr(e)?,
                St::Return(e) => self.exprs(e)?,
                St::Assign(targets, value) => {
                    targets.iter().try_for_each(|one| self.target(one))?;
                    self.expr(value)?;
                }
                St::Augment(target, _, value) => {
                    self.target(target)?;
                    self.expr(value)?;
                }
                St::For(target, iter, body, orelse) => {
                    self.target(target)?;
                    self.expr(iter)?;
                    self.block(body)?;
                    self.block(orelse)?;
                }
                St::While(test, body, orelse) | St::If(test, body, orelse) => {
                    self.expr(test)?;
                    self.block(body)?;
                    self.block(orelse)?;
                }
                St::Def {
                    name, params, body, ..
                } => {
                    self.add(name, LOCAL, line)?;
                    self.defaults(params)?;
                    self.enter(Sort::Function, key(one), |me| {
                        me.params(params)?;
                        me.block(body)
                    })?;
                }
                St::Try {
                    body,
                    handlers,
                    orelse,
                    finally,
                } => {
                    self.block(body)?;
                    for one in handlers {
                        self.exprs(&one.kind)?;
                        if let Some(name) = &one.name {
                            self.add(name, LOCAL, one.line)?;
                        }
                        self.block(&one.body)?;
                    }
                    self.block(orelse)?;
                    self.block(finally)?;
                }
                St::Assert(test, more) => {
                    self.expr(test)?;
                    self.exprs(more)?;
                }
                St::Raise(what, from) => {
                    self.exprs(what)?;
                    self.exprs(from)?;
                }
                St::Delete(all) => all.iter().try_for_each(|one| self.target(one))?,
                St::Global(names) => self.said(names, GLOBAL, "global", line)?,
                St::Nonlocal(names) => self.said(names, NONLOCAL, "nonlocal", line)?,
                _ => {}
            }
        }
        Ok(())
    }

    fn said(&mut self, names: &[Rc<str>], flag: u8, word: &str, line: u32) -> Read<()> {
        for name in names {
            let was = self.all[self.now].flags(name);
            let why = if was & PARAM != 0 {
                format!("name '{name}' is parameter and {word}")
            } else if was & USE != 0 {
                format!("name '{name}' is used prior to {word} declaration")
            } else if was & LOCAL != 0 {
                format!("name '{name}' is assigned to before {word} declaration")
            } else {
                self.add(name, flag, line)?;
                self.all[self.now].said.push((name.clone(), line));
                continue;
            };
            return wrong(line, why);
        }
        Ok(())
    }

    fn defaults(&mut self, params: &Params) -> Read<()> {
        params.defaults.iter().try_for_each(|one| self.expr(one))?;
        let named = params.named_defaults.iter().flatten();
        named.into_iter().try_for_each(|one| self.expr(one))
    }

    fn params(&mut self, params: &Params) -> Read<()> {
        let plain = params
            .nameless
            .iter()
            .chain(&params.plain)
            .chain(&params.named);
        for one in plain.chain(&params.all).chain(&params.more) {
            self.add(&one.name, PARAM, one.line)?;
        }
        Ok(())
    }

    fn target(&mut self, one: &E) -> Read<()> {
        match &one.what {
            Ex::Name(name) => self.add(name, LOCAL, one.line),
            Ex::List(all) | Ex::Tuple(all) => all.iter().try_for_each(|one| self.target(one)),
            Ex::Starred(inner) => self.target(inner),
            _ => self.expr(one),
        }
    }

    fn exprs<'a>(&mut self, all: impl IntoIterator<Item = &'a E>) -> Read<()> {
        all.into_iter().try_for_each(|one| self.expr(one))
    }

    fn expr(&mut self, one: &E) -> Read<()> {
        match &one.what {
            Ex::Name(name) => self.add(name, USE, one.line),
            Ex::Named(target, value) => {
                if self.in_iter > 0 {
                    return wrong(
                        one.line,
                        "assignment expression cannot be used in a comprehension iterable expression".into(),
                    );
                }
                if let Ex::Name(name) = &target.what
                    && matches!(self.all[self.now].sort, Sort::Comp | Sort::Gen)
                {
                    self.out_of_brackets(name, target.line)?;
                }
                self.expr(value)?;
                self.target(target)
            }
            Ex::Lambda(params, body) => {
                self.defaults(params)?;
                self.enter(Sort::Function, key(one), |me| {
                    me.params(params)?;
                    me.expr(body)
                })
            }
            Ex::ListComp(elt, comps) | Ex::SetComp(elt, comps) => {
                self.comps(one, Sort::Comp, comps, &[elt])
            }
            Ex::DictComp(key, value, comps) => self.comps(one, Sort::Comp, comps, &[value, key]),
            Ex::Gen(elt, comps) => self.comps(one, Sort::Gen, comps, &[elt]),
            _ => self.exprs(one.parts()),
        }
    }

    fn comps(&mut self, one: &E, sort: Sort, comps: &[Comp], what: &[&E]) -> Read<()> {
        // The first one is looked at from outside
        self.in_iter += 1;
        self.expr(&comps[0].iter)?;
        self.in_iter -= 1;
        self.enter(sort, key(one), |me| {
            for (n, one) in comps.iter().enumerate() {
                me.all[me.now].is_target = true;
                me.target(&one.target)?;
                me.all[me.now].is_target = false;
                if n > 0 {
                    me.in_iter += 1;
                    me.expr(&one.iter)?;
                    me.in_iter -= 1;
                }
                me.exprs(&one.ifs)?;
            }
            me.exprs(what.iter().copied())
        })
    }

    /// `[y := x for x in all]`: `y` belongs to whoever is around the brackets.
    fn out_of_brackets(&mut self, name: &Rc<str>, line: u32) -> Read<()> {
        let mut at = self.now;
        while matches!(self.all[at].sort, Sort::Comp | Sort::Gen) {
            let flags = self.all[at].flags(name);
            if flags & EACH != 0 && flags & (LOCAL | GLOBAL) != 0 {
                return wrong(
                    line,
                    format!(
                        "assignment expression cannot rebind comprehension iteration variable '{name}'"
                    ),
                );
            }
            at = self.all[at].parent;
        }
        let (here, there) = if self.all[at].sort == Sort::Program {
            (GLOBAL, GLOBAL)
        } else if self.all[at].flags(name) & GLOBAL != 0 {
            (GLOBAL, LOCAL)
        } else {
            (NONLOCAL, LOCAL)
        };
        self.add(name, here, line)?;
        self.all[self.now].said.push((name.clone(), line));
        self.add_to(at, name, there, line)
    }

    // ---- where they lie

    fn check(&self, scope: usize) -> Read<()> {
        let own = &self.all[scope];
        for (name, flags) in &own.names {
            let line = own
                .said
                .iter()
                .find(|one| one.0 == *name)
                .map_or(1, |one| one.1);
            if flags & NONLOCAL == 0 {
                continue;
            }
            if flags & GLOBAL != 0 {
                return wrong(line, format!("name '{name}' is nonlocal and global"));
            }
            if scope == 0 {
                return wrong(
                    line,
                    "nonlocal declaration not allowed at module level".into(),
                );
            }
            if self.home(scope, name).is_none() {
                return wrong(line, format!("no binding for nonlocal '{name}' found"));
            }
        }
        let inner = (1..self.all.len()).filter(|n| self.all[*n].parent == scope);
        inner.into_iter().try_for_each(|n| self.check(n))
    }

    /// The scope whose variable this is. None: it is one of the whole program.
    fn home(&self, mut scope: usize, name: &str) -> Option<usize> {
        loop {
            let flags = self.all[scope].flags(name);
            if flags & GLOBAL != 0 || scope == 0 {
                return None;
            }
            if flags & (LOCAL | PARAM) != 0 && flags & NONLOCAL == 0 {
                return Some(scope);
            }
            scope = self.all[scope].parent;
        }
    }

    fn frame_of(&self, mut scope: usize) -> usize {
        while self.all[scope].sort == Sort::Comp {
            scope = self.all[scope].parent;
        }
        scope
    }

    fn arrange(&mut self) {
        // (the frame that sees it, the scope that has it, its name)
        let mut seen: Vec<(usize, usize, Rc<str>)> = vec![];
        for scope in 0..self.all.len() {
            for (name, _) in &self.all[scope].names {
                if let Some(home) = self.home(scope, name) {
                    seen.push((self.frame_of(scope), home, name.clone()));
                }
            }
        }
        let far = |one: &&(usize, usize, Rc<str>)| self.frame_of(one.1) != one.0;
        let mut celled: Vec<(usize, Rc<str>)> = vec![];
        for (_, home, name) in seen.iter().filter(far) {
            if !celled.iter().any(|one| one.0 == *home && one.1 == *name) {
                celled.push((*home, name.clone()));
            }
        }
        let sorts: Vec<usize> = (0..self.all.len())
            .filter(|n| self.all[*n].sort != Sort::Comp)
            .collect();
        for scope in &sorts {
            let mut frame = Frame::default();
            if self.all[*scope].sort == Sort::Gen {
                frame.vars.push(".0".into());
            }
            self.frames.insert(*scope, frame);
        }
        // First what each frame has itself. Its parameters come first of all, as they are the first names of a function
        for scope in 0..self.all.len() {
            let of = self.frame_of(scope);
            let names: Vec<Rc<str>> = self.all[scope]
                .names
                .iter()
                .map(|one| one.0.clone())
                .collect();
            for name in names {
                if self.home(scope, &name) != Some(scope) {
                    continue;
                }
                let is_param = self.all[scope].flags(&name) & PARAM != 0;
                let in_cell = celled.iter().any(|one| one.0 == scope && one.1 == name);
                let Some(frame) = self.frames.get_mut(&of) else {
                    continue;
                };
                if is_param || !in_cell {
                    frame.vars.push(name.clone());
                }
                let place = if in_cell {
                    frame.cells.push(name.clone());
                    Place::Cell(frame.cells.len() as u32 - 1)
                } else {
                    Place::Own(frame.vars.len() as u32 - 1)
                };
                self.places.insert((of, scope, name), place);
            }
        }
        for frame in self.frames.values_mut() {
            frame.own_cells = frame.cells.len();
        }
        // Then what comes from outside, also when only a function further inside needs it
        for (frame, home, name) in seen {
            self.reach(frame, home, &name);
        }
    }

    /// The place of a variable of another scope, seen from this frame.
    fn reach(&mut self, frame: usize, home: usize, name: &Rc<str>) -> Place {
        let key = (frame, home, name.clone());
        if let Some(place) = self.places.get(&key) {
            return *place;
        }
        if frame == 0 {
            return Place::Global;
        }
        let outer = self.frame_of(self.all[frame].parent);
        let from = match self.reach(outer, home, name) {
            Place::Cell(n) => n,
            place => return place,
        };
        let Some(own) = self.frames.get_mut(&frame) else {
            return Place::Global;
        };
        own.cells.push(name.clone());
        own.from.push(from);
        let place = Place::Cell(own.cells.len() as u32 - 1);
        self.places.insert(key, place);
        place
    }
}

impl Scope {
    fn new(sort: Sort, parent: usize) -> Scope {
        Scope {
            sort,
            parent,
            names: vec![],
            said: vec![],
            is_target: false,
        }
    }

    fn flags(&self, name: &str) -> u8 {
        self.names
            .iter()
            .find(|one| &*one.0 == name)
            .map_or(0, |one| one.1)
    }
}
