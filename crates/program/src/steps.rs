//! Turns the syntax tree of a program into steps.

use crate::{
    compare::Cmp,
    number,
    scope::{Place, Scopes, key},
    syntax::{
        Wrong,
        ast::{Block, Comp, Constant, E, Ex, Handler, Keyword, Params, S, St, Than, Un},
    },
    tree::{Code, Fixed, Op, Whole},
};
use std::rc::Rc;

type Read<T> = Result<T, Wrong>;

/// So many loops and the like may lie in each other.
const BLOCKS: usize = 20;

/// What a jump out of here has to put in order.
#[derive(Clone)]
enum Around {
    /// Where `break` and `continue` lead, and whether something to go through lies on the stack.
    Loop {
        end: usize,
        next: usize,
        holds: bool,
    },
    Try,
    /// The number of its list of ways out.
    Finally(usize),
    InFinally,
    /// The variable of `except … as name`.
    Handler(Option<Rc<str>>),
}

/// A way out through `finally`: where it goes on from there.
struct Way {
    at: usize,
}

struct Unit {
    code: Code,
    scope: usize,
    line: u32,
    around: Vec<Around>,
    /// Places in the code that are not known yet.
    marks: Vec<u32>,
    ways: Vec<Vec<Way>>,
}

struct Maker<'s> {
    scopes: &'s Scopes,
    whole: Whole,
    unit: Unit,
}

pub fn steps(all: &Block) -> Read<Whole> {
    let scopes = Scopes::new(all)?;
    let mut maker = Maker {
        scopes: &scopes,
        whole: Whole::default(),
        unit: Unit::new(0, String::new()),
    };
    maker.whole.codes.push(Code::default());
    maker.block(all)?;
    maker.give(Fixed::None);
    maker.op(Op::Return);
    maker.whole.codes[0] = maker.done();
    Ok(maker.whole)
}

fn wrong<T>(line: u32, why: impl Into<String>) -> Read<T> {
    Err(Wrong {
        line,
        why: why.into(),
    })
}

impl Unit {
    fn new(scope: usize, name: String) -> Unit {
        Unit {
            code: Code {
                name,
                ..Code::default()
            },
            scope,
            line: 1,
            around: vec![],
            marks: vec![],
            ways: vec![],
        }
    }
}

fn fixed(one: &Constant) -> Fixed {
    match one {
        Constant::None => Fixed::None,
        Constant::True => Fixed::Bool(true),
        Constant::False => Fixed::Bool(false),
        Constant::Dots => Fixed::Dots,
        Constant::Int(n) => Fixed::Int(n.clone()),
        Constant::Float(x) => Fixed::Float(*x),
        Constant::Imaginary(x) => Fixed::Imaginary(*x),
        Constant::Str(text) => Fixed::Str(text.to_string()),
        Constant::Bytes(all) => Fixed::Bytes(all.to_vec()),
    }
}

/// What is known before the program runs: `-1`, `(1, 2)`.
fn known(one: &E) -> Option<Fixed> {
    match &one.what {
        Ex::Const(one) => Some(fixed(one)),
        Ex::Unary(Un::Minus, inner) => match known(inner)? {
            Fixed::Int(n) => Some(Fixed::Int(-n)),
            Fixed::Float(x) => Some(Fixed::Float(-x)),
            _ => None,
        },
        Ex::Tuple(all) => all
            .iter()
            .map(known)
            .collect::<Option<_>>()
            .map(Fixed::Tuple),
        _ => None,
    }
}

impl Maker<'_> {
    // ---- steps

    fn op(&mut self, op: Op) {
        self.unit.code.ops.push(op);
        self.unit.code.lines.push(self.unit.line);
    }

    fn op_at(&mut self, line: u32, op: Op) {
        self.unit.line = line;
        self.op(op);
    }

    /// A place that comes later.
    fn mark(&mut self) -> usize {
        self.unit.marks.push(0);
        self.unit.marks.len() - 1
    }

    /// It is here.
    fn here(&mut self, mark: usize) {
        self.unit.marks[mark] = self.unit.code.ops.len() as u32;
    }

    /// The steps are complete: jumps get their places.
    fn done(&mut self) -> Code {
        let (marks, frame) = (&self.unit.marks, self.scopes.frame(self.unit.scope));
        let ways: Vec<u32> = self
            .unit
            .ways
            .iter()
            .flatten()
            .map(|way| marks[way.at])
            .collect();
        // The ways of each `finally` lie behind those of the one before
        let mut first = vec![];
        let mut many = 0;
        for one in &self.unit.ways {
            first.push(many);
            many += one.len() as u32;
        }
        let at = |mark: u32| marks[mark as usize];
        for op in &mut self.unit.code.ops {
            *op = match *op {
                Op::Jump(n) => Op::Jump(at(n)),
                Op::JumpIf(n) => Op::JumpIf(at(n)),
                Op::JumpUnless(n) => Op::JumpUnless(at(n)),
                Op::Or(n) => Op::Or(at(n)),
                Op::And(n) => Op::And(at(n)),
                Op::Next(n) => Op::Next(at(n)),
                Op::Try(n) => Op::Try(at(n)),
                Op::Leave(n, holds) => {
                    let (which, way) = (n >> 16, n & 0xffff);
                    Op::Leave(ways[(first[which as usize] + way) as usize], holds)
                }
                op => op,
            };
        }
        let mut code = std::mem::take(&mut self.unit.code);
        code.vars = frame.vars.iter().map(|one| one.to_string()).collect();
        code.cells = frame.cells.iter().map(|one| one.to_string()).collect();
        code.own_cells = frame.own_cells;
        code.from.clone_from(&frame.from);
        for (n, name) in frame.vars.iter().enumerate().take(code.count()) {
            if let Place::Cell(cell) = self.scopes.place(self.unit.scope, name) {
                code.moved.push((n as u32, cell));
            }
        }
        code
    }

    fn give(&mut self, one: Fixed) {
        let all = &mut self.whole.fixed;
        let known = match &one {
            Fixed::Float(_) | Fixed::Tuple(_) => None,
            one => all.iter().position(|other| other == one),
        };
        let n = known.unwrap_or_else(|| {
            all.push(one);
            all.len() - 1
        });
        self.op(Op::Const(n as u32));
    }

    fn name(&mut self, name: &str) -> u32 {
        let all = &mut self.whole.names;
        let n = all.iter().position(|one| one == name).unwrap_or_else(|| {
            all.push(name.to_owned());
            all.len() - 1
        });
        n as u32
    }

    fn global(&mut self, name: &str) -> u32 {
        let all = &mut self.whole.globals;
        let n = all.iter().position(|one| one == name).unwrap_or_else(|| {
            all.push(name.to_owned());
            all.len() - 1
        });
        n as u32
    }

    fn place(&self, name: &Rc<str>) -> Place {
        self.scopes.place(self.unit.scope, name)
    }

    fn read(&mut self, name: &Rc<str>) {
        let op = match self.place(name) {
            Place::Global => Op::Global(self.global(name)),
            Place::Own(n) => Op::Var(n),
            Place::Cell(n) => Op::Cell(n),
        };
        self.op(op);
    }

    fn write(&mut self, name: &Rc<str>) {
        let op = match self.place(name) {
            Place::Global => Op::SetGlobal(self.global(name)),
            Place::Own(n) => Op::SetVar(n),
            Place::Cell(n) => Op::SetCell(n),
        };
        self.op(op);
    }

    fn remove(&mut self, name: &Rc<str>) {
        let op = match self.place(name) {
            Place::Global => Op::DelGlobal(self.global(name)),
            Place::Own(n) => Op::DelVar(n),
            Place::Cell(n) => Op::DelCell(n),
        };
        self.op(op);
    }

    // ---- statements

    fn block(&mut self, all: &Block) -> Read<()> {
        all.iter().try_for_each(|one| self.stmt(one))
    }

    fn within(&mut self, line: u32, around: Around) -> Read<()> {
        if self.unit.around.len() >= BLOCKS {
            return wrong(line, "too many statically nested blocks");
        }
        self.unit.around.push(around);
        Ok(())
    }

    fn stmt(&mut self, one: &S) -> Read<()> {
        let line = one.line;
        self.unit.line = line;
        match &one.what {
            St::Expr(e) => {
                if !matches!(e.what, Ex::Const(_)) {
                    self.expr(e)?;
                    self.op(Op::Pop);
                }
            }
            St::Assign(targets, value) => {
                self.expr(value)?;
                for (n, target) in targets.iter().enumerate() {
                    if n + 1 < targets.len() {
                        self.op(Op::Dup);
                    }
                    self.target(target)?;
                }
            }
            St::Augment(target, op, value) => self.augment(line, target, *op, value)?,
            St::For(target, iter, body, orelse) => self.each(line, target, iter, body, orelse)?,
            St::While(test, body, orelse) => {
                let (next, no, end) = (self.mark(), self.mark(), self.mark());
                self.within(
                    line,
                    Around::Loop {
                        end,
                        next,
                        holds: false,
                    },
                )?;
                self.here(next);
                self.jump(test, false, no)?;
                self.op_at(line, Op::Tick);
                self.block(body)?;
                self.op(Op::Jump(next as u32));
                self.unit.around.pop();
                self.here(no);
                self.block(orelse)?;
                self.here(end);
            }
            St::If(test, body, orelse) => {
                let (no, end) = (self.mark(), self.mark());
                self.jump(test, false, no)?;
                self.block(body)?;
                if !orelse.is_empty() {
                    self.op(Op::Jump(end as u32));
                }
                self.here(no);
                self.block(orelse)?;
                self.here(end);
            }
            St::Break | St::Continue => {
                let is_break = matches!(one.what, St::Break);
                let found = self
                    .unit
                    .around
                    .iter()
                    .rposition(|one| matches!(one, Around::Loop { .. }));
                let Some(at) = found else {
                    return wrong(
                        line,
                        if is_break {
                            "'break' outside loop"
                        } else {
                            "'continue' not properly in loop"
                        },
                    );
                };
                self.leave(at + 1, false);
                if let Around::Loop { end, next, holds } = self.unit.around[at] {
                    if is_break && holds {
                        self.op(Op::Pop);
                    }
                    self.op(Op::Jump(if is_break { end } else { next } as u32));
                }
            }
            St::Def {
                name, params, body, ..
            } => {
                self.function(key(one), name, params, |me| {
                    me.op_at(line, Op::Tick);
                    me.block(body)?;
                    me.give(Fixed::None);
                    me.op(Op::Return);
                    Ok(())
                })?;
                self.unit.line = line;
                self.write(name);
            }
            St::Return(value) => {
                if self.unit.scope == 0 {
                    return wrong(line, "'return' outside function");
                }
                match value {
                    Some(value) => self.expr(value)?,
                    None => self.give(Fixed::None),
                }
                self.unit.line = line;
                self.leave(0, true);
                self.op(Op::Return);
            }
            St::Try {
                body,
                handlers,
                orelse,
                finally,
            } => {
                if finally.is_empty() {
                    self.attempt(line, body, handlers, orelse)?;
                } else {
                    self.finally(line, finally, |me| {
                        if handlers.is_empty() {
                            me.block(body)?;
                            me.block(orelse)
                        } else {
                            me.attempt(line, body, handlers, orelse)
                        }
                    })?;
                }
            }
            St::Assert(test, more) => {
                let fine = self.mark();
                self.jump(test, true, fine)?;
                if let Some(more) = more {
                    self.expr(more)?;
                }
                self.op_at(line, Op::Raise(if more.is_some() { 4 } else { 3 }));
                self.here(fine);
            }
            St::Raise(what, from) => {
                let mut many = 0;
                for one in what.iter().chain(from) {
                    self.expr(one)?;
                    many += 1;
                }
                self.op_at(line, Op::Raise(many));
            }
            St::Delete(all) => all.iter().try_for_each(|one| self.delete(one))?,
            _ => {}
        }
        Ok(())
    }

    /// Puts in order what lies between here and the place that is meant. `holds`: a value on the stack goes along.
    fn leave(&mut self, to: usize, holds: bool) {
        let kept = self.unit.around.clone();
        while self.unit.around.len() > to {
            match self.unit.around.pop() {
                Some(Around::Loop { holds: true, .. }) => {
                    if holds {
                        self.op(Op::Swap);
                    }
                    self.op(Op::Pop);
                }
                Some(Around::Try) => self.op(Op::EndTry),
                Some(Around::Finally(which)) => {
                    self.op(Op::EndTry);
                    let at = self.mark();
                    let way = self.unit.ways[which].len();
                    self.unit.ways[which].push(Way { at });
                    self.op(Op::Leave((which << 16 | way) as u32, holds));
                    let first = self.unit.ways[which][0].at;
                    self.op(Op::Jump(first as u32));
                    self.here(at);
                }
                Some(Around::InFinally) => self.op(Op::Forget),
                Some(Around::Handler(name)) => {
                    if let Some(name) = name {
                        self.op(Op::EndTry);
                        self.forget(&name);
                    }
                    self.op(Op::Settled);
                }
                _ => {}
            }
        }
        self.unit.around = kept;
    }

    /// The name of `except … as name` is gone behind it.
    fn forget(&mut self, name: &Rc<str>) {
        self.give(Fixed::None);
        self.write(name);
        self.remove(name);
    }

    fn finally(
        &mut self,
        line: u32,
        last: &Block,
        body: impl FnOnce(&mut Self) -> Read<()>,
    ) -> Read<()> {
        let begin = self.mark();
        let which = self.unit.ways.len();
        // The first of its ways is the beginning of `finally` itself
        self.unit.ways.push(vec![Way { at: begin }]);
        self.within(line, Around::Finally(which))?;
        self.op(Op::Try(begin as u32));
        body(self)?;
        self.op(Op::EndTry);
        self.op(Op::Calm);
        self.unit.around.pop();
        self.here(begin);
        self.within(line, Around::InFinally)?;
        self.block(last)?;
        self.op(Op::Finally);
        self.unit.around.pop();
        Ok(())
    }

    fn attempt(
        &mut self,
        line: u32,
        body: &Block,
        handlers: &[Rc<Handler>],
        orelse: &Block,
    ) -> Read<()> {
        let (caught, end) = (self.mark(), self.mark());
        self.within(line, Around::Try)?;
        self.op(Op::Try(caught as u32));
        self.block(body)?;
        self.op(Op::EndTry);
        self.unit.around.pop();
        self.block(orelse)?;
        self.op(Op::Jump(end as u32));
        self.here(caught);
        for one in handlers {
            let other = self.mark();
            if let Some(kind) = &one.kind {
                self.unit.line = one.line;
                self.expr(kind)?;
                self.op_at(one.line, Op::Fits);
                self.op(Op::JumpUnless(other as u32));
            }
            self.within(one.line, Around::Handler(one.name.clone()))?;
            if let Some(name) = &one.name {
                let broken = self.mark();
                self.op(Op::Caught);
                self.write(name);
                self.op(Op::Try(broken as u32));
                self.block(&one.body)?;
                self.op(Op::EndTry);
                self.forget(name);
                self.op(Op::Settled);
                self.op(Op::Jump(end as u32));
                self.here(broken);
                self.forget(name);
                self.op(Op::Again);
            } else {
                self.block(&one.body)?;
                self.op(Op::Settled);
                self.op(Op::Jump(end as u32));
            }
            self.unit.around.pop();
            self.here(other);
        }
        self.op(Op::Again);
        self.here(end);
        Ok(())
    }

    fn each(&mut self, line: u32, target: &E, iter: &E, body: &Block, orelse: &Block) -> Read<()> {
        let (next, over, end) = (self.mark(), self.mark(), self.mark());
        self.within(
            line,
            Around::Loop {
                end,
                next,
                holds: true,
            },
        )?;
        self.expr(iter)?;
        self.op_at(iter.line, Op::Iter);
        self.here(next);
        self.op_at(iter.line, Op::Next(over as u32));
        self.target(target)?;
        self.op_at(line, Op::Tick);
        self.block(body)?;
        self.op(Op::Jump(next as u32));
        self.unit.around.pop();
        self.here(over);
        self.block(orelse)?;
        self.here(end);
        Ok(())
    }

    fn augment(&mut self, line: u32, target: &E, op: number::Op, value: &E) -> Read<()> {
        match &target.what {
            Ex::Attribute(inner, name) => {
                self.expr(inner)?;
                let at = target.end;
                let name = self.name(name);
                self.op_at(at, Op::Dup);
                self.op(Op::Part(name));
                self.expr(value)?;
                self.op_at(line, Op::Into(op));
                self.op_at(at, Op::Swap);
                self.op(Op::SetPart(name));
            }
            Ex::Subscript(inner, at) => {
                self.expr(inner)?;
                self.expr(at)?;
                self.op_at(target.line, Op::Dup2);
                self.op(Op::At);
                self.expr(value)?;
                self.op_at(line, Op::Into(op));
                self.op_at(target.line, Op::Down);
                self.op(Op::SetAt);
            }
            _ => {
                self.expr(target)?;
                self.expr(value)?;
                self.op_at(line, Op::Into(op));
                self.target(target)?;
            }
        }
        Ok(())
    }

    /// Takes the value from the stack.
    fn target(&mut self, one: &E) -> Read<()> {
        self.unit.line = one.line;
        match &one.what {
            Ex::Name(name) => self.write(name),
            Ex::Attribute(inner, name) => {
                self.expr(inner)?;
                let name = self.name(name);
                self.op_at(one.end, Op::SetPart(name));
            }
            Ex::Subscript(inner, at) => {
                self.expr(inner)?;
                self.expr(at)?;
                self.op_at(one.line, Op::SetAt);
            }
            Ex::List(all) | Ex::Tuple(all) => {
                let is_star = |one: &E| matches!(one.what, Ex::Starred(_));
                let star = all.iter().position(is_star);
                if let Some(n) = star {
                    if all[n + 1..].iter().any(is_star) {
                        return wrong(one.line, "multiple starred expressions in assignment");
                    }
                    if n >= 256 {
                        return wrong(
                            one.line,
                            "too many expressions in star-unpacking assignment",
                        );
                    }
                }
                self.op(match star {
                    Some(n) => Op::UnpackMore(n as u16, (all.len() - n - 1) as u16),
                    None => Op::Unpack(all.len() as u32),
                });
                for one in all {
                    match &one.what {
                        Ex::Starred(inner) => self.target(inner)?,
                        _ => self.target(one)?,
                    }
                }
            }
            Ex::Starred(_) => {
                return wrong(
                    one.line,
                    "starred assignment target must be in a list or tuple",
                );
            }
            _ => return wrong(one.line, "invalid syntax"),
        }
        Ok(())
    }

    fn delete(&mut self, one: &E) -> Read<()> {
        self.unit.line = one.line;
        match &one.what {
            Ex::Name(name) => self.remove(name),
            Ex::Attribute(inner, name) => {
                self.expr(inner)?;
                let name = self.name(name);
                self.op_at(one.end, Op::DelPart(name));
            }
            Ex::Subscript(inner, at) => {
                self.expr(inner)?;
                self.expr(at)?;
                self.op_at(one.line, Op::DelAt);
            }
            Ex::List(all) | Ex::Tuple(all) => all.iter().try_for_each(|one| self.delete(one))?,
            _ => {}
        }
        Ok(())
    }

    // ---- values

    fn exprs(&mut self, all: &[E]) -> Read<()> {
        all.iter().try_for_each(|one| self.expr(one))
    }

    /// Goes there when it is so, and leaves nothing behind.
    fn jump(&mut self, test: &E, so: bool, to: usize) -> Read<()> {
        match &test.what {
            Ex::Unary(Un::Not, inner) => return self.jump(inner, !so, to),
            Ex::And(all) | Ex::Or(all) => {
                let Some((last, first)) = all.split_last() else {
                    return Ok(());
                };
                let is_or = matches!(test.what, Ex::Or(_));
                let behind = self.mark();
                // `or` that shall lead there when it is true goes at the first true one. Else that one ends the question
                let early = if is_or == so { to } else { behind };
                first
                    .iter()
                    .try_for_each(|one| self.jump(one, is_or, early))?;
                self.jump(last, so, to)?;
                self.here(behind);
                return Ok(());
            }
            _ => {}
        }
        self.expr(test)?;
        self.unit.line = test.line;
        self.op(if so {
            Op::JumpIf(to as u32)
        } else {
            Op::JumpUnless(to as u32)
        });
        Ok(())
    }

    fn expr(&mut self, one: &E) -> Read<()> {
        let line = one.line;
        self.unit.line = line;
        if let Some(fixed) = known(one) {
            self.give(fixed);
            return Ok(());
        }
        match &one.what {
            Ex::Name(name) => self.read(name),
            Ex::Const(_) | Ex::Not(_) => {}
            Ex::Binary(a, op, b) => {
                self.expr(a)?;
                self.expr(b)?;
                let written = |one: &E| {
                    matches!(
                        one.what,
                        Ex::List(_)
                            | Ex::Tuple(_)
                            | Ex::ListComp(..)
                            | Ex::Joined(_)
                            | Ex::Const(Constant::Str(_) | Constant::Bytes(_))
                    )
                };
                self.op_at(
                    line,
                    match op {
                        number::Op::Pow => Op::Power,
                        number::Op::Left => Op::Shift,
                        number::Op::Mul if written(a) || written(b) => Op::Times,
                        op => Op::Binary(*op),
                    },
                );
            }
            Ex::Unary(op, a) => {
                self.expr(a)?;
                self.op_at(line, Op::Unary(*op));
            }
            Ex::And(all) | Ex::Or(all) => {
                let end = self.mark();
                for (n, part) in all.iter().enumerate() {
                    self.expr(part)?;
                    if n + 1 < all.len() {
                        self.op_at(
                            line,
                            match one.what {
                                Ex::Or(_) => Op::Or(end as u32),
                                _ => Op::And(end as u32),
                            },
                        );
                    }
                }
                self.here(end);
            }
            Ex::Compare(first, more) => self.compare(line, first, more)?,
            Ex::If(test, body, orelse) => {
                let (no, end) = (self.mark(), self.mark());
                self.jump(test, false, no)?;
                self.expr(body)?;
                self.op(Op::Jump(end as u32));
                self.here(no);
                self.expr(orelse)?;
                self.here(end);
            }
            Ex::List(all) => self.several(line, all, Op::List)?,
            Ex::Set(all) => match all.iter().map(known).collect::<Option<Vec<_>>>() {
                // Python makes a set of them beforehand, and takes that in: then their order is another one
                Some(all) if all.len() > 2 => {
                    self.op(Op::Set(0));
                    self.give(Fixed::Tuple(all));
                    self.op(Op::MergeSet);
                }
                _ => self.several(line, all, Op::Set)?,
            },
            Ex::Tuple(all) => self.several(line, all, Op::Tuple)?,
            Ex::Dict(all) => self.dict(line, all)?,
            Ex::ListComp(elt, comps) => {
                self.brackets(one, Op::List(0), comps, |me, deep| {
                    me.expr(elt)?;
                    me.op_at(elt.line, Op::Append(deep));
                    Ok(())
                })?;
            }
            Ex::SetComp(elt, comps) => {
                self.brackets(one, Op::Set(0), comps, |me, deep| {
                    me.expr(elt)?;
                    me.op_at(elt.line, Op::Enter(deep));
                    Ok(())
                })?;
            }
            Ex::DictComp(a, b, comps) => {
                self.brackets(one, Op::Dict(0), comps, |me, deep| {
                    me.expr(a)?;
                    me.expr(b)?;
                    me.op_at(a.line, Op::Put(deep));
                    Ok(())
                })?;
            }
            Ex::Gen(elt, comps) => self.generator(one, elt, comps)?,
            Ex::Subscript(a, b) => {
                self.expr(a)?;
                self.expr(b)?;
                self.op_at(line, Op::At);
            }
            Ex::Slice(a, b, c) => {
                for one in [a, b, c] {
                    match one {
                        Some(one) => self.expr(one)?,
                        None => self.give(Fixed::None),
                    }
                }
                self.op_at(line, Op::Slice);
            }
            Ex::Starred(_) => return wrong(line, "can't use starred expression here"),
            Ex::Attribute(a, name) => {
                self.expr(a)?;
                let name = self.name(name);
                self.op_at(one.end, Op::Part(name));
            }
            Ex::Joined(all) => {
                self.exprs(all)?;
                self.op_at(line, Op::Join(all.len() as u32));
            }
            Ex::Formatted(a, how, spec) => {
                self.expr(a)?;
                self.unit.line = line;
                if let Some(how) = how {
                    self.op(Op::Shown(*how));
                }
                match spec {
                    Some(spec) => {
                        self.expr(spec)?;
                        self.op_at(line, Op::Format);
                    }
                    None => self.op(Op::Plain),
                }
            }
            Ex::Named(a, b) => {
                self.expr(b)?;
                self.op_at(line, Op::Dup);
                self.target(a)?;
            }
            Ex::Lambda(params, body) => {
                self.function(key(one), "<lambda>", params, |me| {
                    me.op_at(line, Op::Tick);
                    me.expr(body)?;
                    me.op(Op::Return);
                    Ok(())
                })?;
            }
            Ex::Call(func, plain, named) => self.call(one, func, plain, named)?,
        }
        Ok(())
    }

    /// `[a, *b, c]`
    fn several(&mut self, line: u32, all: &[E], make: fn(u32) -> Op) -> Read<()> {
        let is_star = |one: &&E| matches!(one.what, Ex::Starred(_));
        let first = all
            .iter()
            .position(|one| is_star(&one))
            .unwrap_or(all.len());
        self.exprs(&all[..first])?;
        if first == all.len() {
            self.op_at(line, make(first as u32));
            return Ok(());
        }
        let is_set = make(0) == Op::Set(0);
        self.op_at(
            line,
            if is_set {
                make(first as u32)
            } else {
                Op::List(first as u32)
            },
        );
        for one in &all[first..] {
            match &one.what {
                Ex::Starred(inner) => {
                    self.expr(inner)?;
                    self.op_at(line, if is_set { Op::Merge } else { Op::Extend });
                }
                _ => {
                    self.expr(one)?;
                    self.op_at(line, if is_set { Op::Enter(0) } else { Op::Append(0) });
                }
            }
        }
        if make(0) == Op::Tuple(0) {
            self.op(Op::ToTuple);
        }
        Ok(())
    }

    fn dict(&mut self, line: u32, all: &[(Option<E>, E)]) -> Read<()> {
        self.op(Op::Dict(0));
        for (key, value) in all {
            match key {
                Some(key) => {
                    self.expr(key)?;
                    self.expr(value)?;
                    self.op_at(line, Op::Put(0));
                }
                None => {
                    self.expr(value)?;
                    self.op_at(line, Op::Update);
                }
            }
        }
        Ok(())
    }

    fn compare(&mut self, line: u32, first: &E, more: &[(Than, E)]) -> Read<()> {
        self.expr(first)?;
        let (no, end) = (self.mark(), self.mark());
        for (n, (how, other)) in more.iter().enumerate() {
            self.expr(other)?;
            self.unit.line = line;
            let last = n + 1 == more.len();
            if !last {
                self.op(Op::Dup);
                self.op(Op::Down);
            }
            self.op(match how {
                Than::Eq => Op::Same(true),
                Than::NotEq => Op::Same(false),
                Than::Lt => Op::Compare(Cmp::Lt),
                Than::LtE => Op::Compare(Cmp::Le),
                Than::Gt => Op::Compare(Cmp::Gt),
                Than::GtE => Op::Compare(Cmp::Ge),
                Than::Is => Op::Is(true),
                Than::IsNot => Op::Is(false),
                Than::In => Op::In(true),
                Than::NotIn => Op::In(false),
            });
            if !last {
                self.op(Op::And(no as u32));
            }
        }
        if more.len() > 1 {
            self.op(Op::Jump(end as u32));
            self.here(no);
            self.op(Op::Swap);
            self.op(Op::Pop);
        }
        self.here(end);
        Ok(())
    }

    /// `f(a, *b, c=d, **e)`
    fn call(&mut self, one: &E, func: &E, plain: &[E], named: &[Keyword]) -> Read<()> {
        let line = one.line;
        for (n, key) in named.iter().enumerate() {
            if let Some(name) = &key.name
                && let Some(twice) = named[n + 1..]
                    .iter()
                    .find(|one| one.name.as_ref() == Some(name))
            {
                return wrong(twice.line, format!("keyword argument repeated: {name}"));
            }
        }
        self.expr(func)?;
        let star = plain.iter().any(|one| matches!(one.what, Ex::Starred(_)));
        if !star && named.iter().all(|one| one.name.is_some()) {
            // A part that stands on another line than what it belongs to counts there
            let line = match func.what {
                Ex::Attribute(..) => func.end,
                _ => line,
            };
            self.exprs(plain)?;
            if named.is_empty() {
                self.op_at(line, Op::Call(plain.len() as u32));
                return Ok(());
            }
            named.iter().try_for_each(|one| self.expr(&one.value))?;
            let names = named.iter().flat_map(|one| &one.name);
            let names = names.map(|name| Fixed::Str(name.to_string())).collect();
            self.whole.fixed.push(Fixed::Tuple(names));
            let names = self.whole.fixed.len() as u32 - 1;
            self.op_at(
                line,
                Op::CallNamed((plain.len() + named.len()) as u32, names),
            );
            return Ok(());
        }
        if let [only] = plain
            && let Ex::Starred(inner) = &only.what
        {
            self.expr(inner)?;
            self.op_at(line, Op::Spread);
        } else {
            self.several(line, plain, Op::Tuple)?;
        }
        if !named.is_empty() {
            self.op(Op::Dict(0));
            for one in named {
                self.expr(&one.value)?;
                match &one.name {
                    Some(name) => {
                        self.give(Fixed::Str(name.to_string()));
                        self.op_at(line, Op::Swap);
                        self.op(Op::Dict(1));
                        self.op(Op::More);
                    }
                    None => self.op_at(line, Op::More),
                }
            }
        }
        self.op_at(line, Op::CallAll(!named.is_empty()));
        Ok(())
    }

    // ---- functions

    fn function(
        &mut self,
        key: usize,
        name: &str,
        params: &Params,
        body: impl FnOnce(&mut Self) -> Read<()>,
    ) -> Read<()> {
        let line = self.unit.line;
        self.exprs(&params.defaults)?;
        for one in params.named_defaults.iter().flatten() {
            self.expr(one)?;
        }
        self.unit.line = line;
        let outer = &self.unit.code.name;
        let long = if self.unit.scope_is_program() {
            name.to_owned()
        } else {
            format!("{outer}.<locals>.{name}")
        };
        let mut unit = Unit::new(self.scopes.scope(key), long);
        let text = |all: &[crate::syntax::ast::Param]| -> Vec<String> {
            all.iter().map(|one| one.name.to_string()).collect()
        };
        let code = &mut unit.code;
        code.names = [
            text(&params.nameless),
            text(&params.plain),
            text(&params.named),
        ]
        .concat();
        code.nameless = params.nameless.len();
        code.plain = code.nameless + params.plain.len();
        code.all = params.all.as_ref().map(|one| one.name.to_string());
        code.more = params.more.as_ref().map(|one| one.name.to_string());
        code.defaults = params.defaults.len();
        code.named_defaults = params.named_defaults.iter().map(Option::is_some).collect();
        let n = self.inside(unit, body)?;
        self.op_at(line, Op::Function(n));
        Ok(())
    }

    /// Makes the steps of a function of its own, and gives its number.
    fn inside(&mut self, unit: Unit, body: impl FnOnce(&mut Self) -> Read<()>) -> Read<u32> {
        let outer = std::mem::replace(&mut self.unit, unit);
        body(self)?;
        let code = self.done();
        self.unit = outer;
        self.whole.codes.push(code);
        Ok(self.whole.codes.len() as u32 - 1)
    }

    fn generator(&mut self, one: &E, elt: &E, comps: &[Comp]) -> Read<()> {
        let first = &comps[0].iter;
        self.expr(first)?;
        self.op_at(first.line, Op::Iter);
        let name = if self.unit.scope_is_program() {
            "<genexpr>".to_owned()
        } else {
            format!("{}.<locals>.<genexpr>", self.unit.code.name)
        };
        let mut unit = Unit::new(self.scopes.scope(key(one)), name);
        unit.code.is_generator = true;
        let n = self.inside(unit, |me| {
            me.op_at(first.line, Op::Var(0));
            me.clauses(comps, 0, &mut |me, _| {
                me.expr(elt)?;
                me.op_at(elt.line, Op::Yield);
                Ok(())
            })?;
            me.give(Fixed::None);
            me.op(Op::Return);
            Ok(())
        })?;
        self.op_at(one.line, Op::Generator(n));
        Ok(())
    }

    fn brackets(
        &mut self,
        one: &E,
        make: Op,
        comps: &[Comp],
        mut put: impl FnMut(&mut Self, u32) -> Read<()>,
    ) -> Read<()> {
        let first = &comps[0].iter;
        self.op(make);
        self.expr(first)?;
        self.op_at(first.line, Op::Iter);
        let outer = std::mem::replace(&mut self.unit.scope, self.scopes.scope(key(one)));
        let scopes = self.scopes;
        for place in scopes.own(self.unit.scope) {
            match place {
                Place::Own(n) => self.op(Op::Clear(n)),
                Place::Cell(n) => self.op(Op::NewCell(n)),
                Place::Global => {}
            }
        }
        self.clauses(comps, 0, &mut put)?;
        self.unit.scope = outer;
        Ok(())
    }

    /// `for … in … if …`, and what stands behind it. What the first one goes through lies on the stack already.
    fn clauses(
        &mut self,
        comps: &[Comp],
        n: usize,
        put: &mut dyn FnMut(&mut Self, u32) -> Read<()>,
    ) -> Read<()> {
        let one = &comps[n];
        if n > 0 {
            self.expr(&one.iter)?;
            self.op_at(one.iter.line, Op::Iter);
        }
        let (next, over) = (self.mark(), self.mark());
        self.here(next);
        self.op_at(one.iter.line, Op::Next(over as u32));
        self.target(&one.target)?;
        self.op(Op::Tick);
        for test in &one.ifs {
            self.jump(test, false, next)?;
        }
        if n + 1 < comps.len() {
            self.clauses(comps, n + 1, put)?;
        } else {
            put(self, comps.len() as u32)?;
        }
        self.op(Op::Jump(next as u32));
        self.here(over);
        Ok(())
    }
}

impl Unit {
    fn scope_is_program(&self) -> bool {
        self.code.name.is_empty()
    }
}

impl Code {
    /// How many variables get their value from whoever calls.
    pub fn count(&self) -> usize {
        self.names.len() + usize::from(self.all.is_some()) + usize::from(self.more.is_some())
    }
}
