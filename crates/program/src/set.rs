//! A set. Going through one gives the same order as in Python as long as there are no texts in it: there each start of Python has another order.
//! So the table, its growth and the way through it are those of Python (`setobject.c`).

use crate::{
    compare::{hash, same},
    value::{Do, Value},
};
use std::cell::{Cell, RefCell};

const NEAR: usize = 9;
const LEAST: usize = 8;

#[derive(Clone)]
enum Slot {
    Free,
    Gone,
    Has(i64, Value),
}

struct Table {
    slots: Vec<Slot>,
    /// Slots that are not free.
    fill: usize,
}

pub struct Set {
    table: RefCell<Table>,
    used: Cell<usize>,
    /// Where `pop` looks next.
    finger: Cell<usize>,
    /// `frozenset`
    pub fixed: bool,
}

/// What comes next when a way through the table begins: this place and the ones close to it, then another one.
struct Way {
    mask: usize,
    at: usize,
    stir: u64,
    near: usize,
    step: usize,
}

impl Way {
    fn new(hash: i64, mask: usize) -> Way {
        let mut way = Way {
            mask,
            at: hash as usize & mask,
            stir: hash as u64,
            near: 0,
            step: 0,
        };
        way.look();
        way
    }

    fn look(&mut self) {
        self.near = if self.at + NEAR <= self.mask { NEAR } else { 0 };
        self.step = 0;
    }
}

impl Iterator for Way {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        if self.step > self.near {
            self.stir >>= 5;
            self.at = (self
                .at
                .wrapping_mul(5)
                .wrapping_add(1)
                .wrapping_add(self.stir as usize))
                & self.mask;
            self.look();
        }
        self.step += 1;
        Some(self.at + self.step - 1)
    }
}

impl Drop for Set {
    fn drop(&mut self) {
        let slots = std::mem::take(&mut self.table.get_mut().slots);
        let keys = slots.into_iter().filter_map(|one| match one {
            Slot::Has(_, key) => Some(key),
            _ => None,
        });
        crate::room::bury(keys.collect());
    }
}

impl Set {
    pub fn new(fixed: bool) -> Set {
        Set {
            table: RefCell::new(Table {
                slots: vec![Slot::Free; LEAST],
                fill: 0,
            }),
            used: Cell::new(0),
            finger: Cell::new(0),
            fixed,
        }
    }

    pub fn of(all: impl IntoIterator<Item = Value>, fixed: bool) -> Do<Set> {
        let set = Set::new(fixed);
        for one in all {
            set.add(one)?;
        }
        Ok(set)
    }

    pub fn copy(&self, fixed: bool) -> Do<Set> {
        let new = Set::new(fixed);
        new.merge(self)?;
        Ok(new)
    }

    pub fn size(&self) -> usize {
        self.used.get()
    }

    fn find(&self, key: &Value, hash: i64) -> Do<Option<usize>> {
        let mask = self.table.borrow().slots.len() - 1;
        for at in Way::new(hash, mask) {
            let known = match &self.table.borrow().slots[at] {
                Slot::Free => return Ok(None),
                Slot::Has(its, known) if *its == hash => known.clone(),
                _ => continue,
            };
            if known.is(key) || same(&known, key)? {
                return Ok(Some(at));
            }
        }
        Ok(None)
    }

    pub fn has(&self, key: &Value) -> Do<bool> {
        Ok(self.find(key, hash(key)?)?.is_some())
    }

    pub fn add(&self, key: Value) -> Do<()> {
        let hash = hash(&key)?;
        self.enter(key, hash)
    }

    fn enter(&self, key: Value, hash: i64) -> Do<()> {
        if self.find(&key, hash)?.is_some() {
            return Ok(());
        }
        let mask = {
            let mut table = self.table.borrow_mut();
            let mask = table.slots.len() - 1;
            let free = Way::new(hash, mask).find(|at| matches!(table.slots[*at], Slot::Free));
            if let Some(at) = free {
                table.slots[at] = Slot::Has(hash, key);
            }
            table.fill += 1;
            mask
        };
        self.used.set(self.used.get() + 1);
        if self.table.borrow().fill * 5 >= mask * 3 {
            self.grow();
        }
        Ok(())
    }

    fn grow(&self) {
        let used = self.used.get();
        self.resize(if used > 50_000 { used * 2 } else { used * 4 });
    }

    fn resize(&self, least: usize) {
        let mut size = LEAST;
        while size <= least {
            size *= 2;
        }
        let mut table = self.table.borrow_mut();
        let old = std::mem::replace(&mut table.slots, vec![Slot::Free; size]);
        table.fill = self.used.get();
        for one in old {
            if let Slot::Has(hash, _) = one {
                clean(&mut table.slots, hash, one);
            }
        }
    }

    pub fn merge(&self, other: &Set) -> Do<()> {
        if std::ptr::eq(self, other) || other.size() == 0 {
            return Ok(());
        }
        let (fill, mask) = {
            let table = self.table.borrow();
            (table.fill, table.slots.len() - 1)
        };
        if (fill + other.size()) * 5 >= mask * 3 {
            self.resize((self.size() + other.size()) * 2);
        }
        let theirs = other.table.borrow().slots.clone();
        if fill == 0 {
            let mut table = self.table.borrow_mut();
            if table.slots.len() == theirs.len() && other.table.borrow().fill == other.size() {
                table.slots = theirs;
            } else {
                for one in theirs {
                    if let Slot::Has(hash, _) = one {
                        clean(&mut table.slots, hash, one);
                    }
                }
            }
            table.fill = other.size();
            self.used.set(other.size());
            return Ok(());
        }
        for one in theirs {
            if let Slot::Has(hash, key) = one {
                self.enter(key, hash)?;
            }
        }
        Ok(())
    }

    /// Takes in the keys of a dict.
    pub fn merge_keys(&self, keys: Vec<Value>) -> Do<()> {
        let (fill, mask) = {
            let table = self.table.borrow();
            (table.fill, table.slots.len() - 1)
        };
        if (fill + keys.len()) * 5 >= mask * 3 {
            self.resize((self.size() + keys.len()) * 2);
        }
        for key in keys {
            self.add(key)?;
        }
        Ok(())
    }

    /// Whether it was there.
    pub fn discard(&self, key: &Value) -> Do<bool> {
        let Some(at) = self.find(key, hash(key)?)? else {
            return Ok(false);
        };
        let old = std::mem::replace(&mut self.table.borrow_mut().slots[at], Slot::Gone);
        drop(old);
        self.used.set(self.used.get() - 1);
        Ok(true)
    }

    pub fn pop(&self) -> Option<Value> {
        if self.size() == 0 {
            return None;
        }
        let mut table = self.table.borrow_mut();
        let size = table.slots.len();
        let mut at = self.finger.get() & (size - 1);
        while !matches!(table.slots[at], Slot::Has(..)) {
            at = (at + 1) % size;
        }
        self.finger.set(at + 1);
        self.used.set(self.used.get() - 1);
        match std::mem::replace(&mut table.slots[at], Slot::Gone) {
            Slot::Has(_, key) => Some(key),
            _ => None,
        }
    }

    pub fn clear(&self) {
        let new = Table {
            slots: vec![Slot::Free; LEAST],
            fill: 0,
        };
        let old = std::mem::replace(&mut *self.table.borrow_mut(), new);
        self.used.set(0);
        self.finger.set(0);
        drop(old);
    }

    /// The first one from this place on, and the place behind it.
    pub fn next(&self, mut at: usize) -> Option<(usize, Value)> {
        let table = self.table.borrow();
        while let Some(one) = table.slots.get(at) {
            at += 1;
            if let Slot::Has(_, key) = one {
                return Some((at, key.clone()));
            }
        }
        None
    }

    pub fn all(&self) -> Vec<Value> {
        let table = self.table.borrow();
        let keys = table.slots.iter().filter_map(|one| match one {
            Slot::Has(_, key) => Some(key.clone()),
            _ => None,
        });
        keys.collect()
    }

    /// Takes everything out that is in the other one.
    pub fn without(&self, other: &Set) -> Do<()> {
        if std::ptr::eq(self, other) {
            self.clear();
            return Ok(());
        }
        for key in other.all() {
            self.discard(&key)?;
        }
        self.tidy();
        Ok(())
    }

    /// When a quarter of the table was removed it is made anew.
    pub fn tidy(&self) {
        let (fill, mask) = {
            let table = self.table.borrow();
            (table.fill, table.slots.len() - 1)
        };
        if fill - self.size() > mask / 4 {
            self.grow();
        }
    }

    pub fn difference(&self, other: &Set) -> Do<Set> {
        if self.size() >> 2 > other.size() {
            let new = self.copy(self.fixed)?;
            new.without(other)?;
            return Ok(new);
        }
        let new = Set::new(self.fixed);
        for key in self.all() {
            if !other.has(&key)? {
                new.add(key)?;
            }
        }
        Ok(new)
    }

    pub fn intersection(&self, other: &Set) -> Do<Set> {
        if std::ptr::eq(self, other) {
            return self.copy(self.fixed);
        }
        let new = Set::new(self.fixed);
        let (large, small) = if other.size() > self.size() {
            (other, self)
        } else {
            (self, other)
        };
        for key in small.all() {
            if large.has(&key)? {
                new.add(key)?;
            }
        }
        Ok(new)
    }

    /// What is in one of the two only. `other` is one of its own, and becomes the result.
    pub fn either(&self, other: Set) -> Do<Set> {
        for key in self.all() {
            if !other.discard(&key)? {
                other.add(key)?;
            }
        }
        Ok(other)
    }

    /// Whether all of it is in the other one.
    pub fn within(&self, other: &Set) -> Do<bool> {
        if self.size() > other.size() {
            return Ok(false);
        }
        for key in self.all() {
            if !other.has(&key)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// `hash(frozenset)`: the order does not count.
    pub fn hash(&self) -> i64 {
        let stir = |h: u64| ((h ^ 89_869_747) ^ (h << 16)).wrapping_mul(3_644_798_167);
        let mut sum = 0u64;
        for one in &self.table.borrow().slots {
            if let Slot::Has(hash, _) = one {
                sum ^= stir(*hash as u64);
            }
        }
        sum ^= (self.size() as u64 + 1).wrapping_mul(1_927_868_237);
        sum ^= (sum >> 11) ^ (sum >> 25);
        sum = sum.wrapping_mul(69069).wrapping_add(907_133_923);
        if sum == u64::MAX {
            590_923_713
        } else {
            sum as i64
        }
    }
}

/// Puts one into a table in which it is not yet, and from which nothing was removed.
fn clean(slots: &mut [Slot], hash: i64, one: Slot) {
    let mask = slots.len() - 1;
    if let Some(at) = Way::new(hash, mask).find(|at| matches!(slots[*at], Slot::Free)) {
        slots[at] = one;
    }
}
