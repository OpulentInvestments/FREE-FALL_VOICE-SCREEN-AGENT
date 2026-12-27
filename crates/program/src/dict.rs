//! A dict: it keeps the order in which its keys came.

use crate::{
    compare::{hash, same},
    kind::Kind,
    value::{Do, Stop, Value},
};
use std::cell::{Cell, RefCell};

const EMPTY: u32 = u32::MAX;
const GONE: u32 = u32::MAX - 1;

struct Entry {
    hash: i64,
    /// `Unset` once it was removed.
    key: Value,
    value: Value,
}

/// What more it can do than a plain one.
pub enum Extra {
    None,
    /// What is missing counts as 0.
    Counter,
    /// What is missing is made with this.
    Default(Value),
    /// Its order counts when it is compared.
    Ordered,
}

pub struct Dict {
    all: RefCell<Vec<Entry>>,
    /// Where in `all` a key lies, by its hash.
    index: RefCell<Vec<u32>>,
    used: Cell<usize>,
    pub extra: Extra,
}

impl Default for Dict {
    fn default() -> Dict {
        Dict::new(Extra::None)
    }
}

impl Drop for Dict {
    fn drop(&mut self) {
        let all = self.all.take();
        let mut gone = Vec::with_capacity(all.len() * 2);
        for one in all {
            gone.extend([one.key, one.value]);
        }
        if let Extra::Default(make) = &mut self.extra {
            gone.push(std::mem::replace(make, Value::None));
        }
        crate::room::bury(gone);
    }
}

impl Dict {
    pub fn new(extra: Extra) -> Dict {
        Dict {
            all: RefCell::default(),
            index: RefCell::new(vec![EMPTY; 8]),
            used: Cell::new(0),
            extra,
        }
    }

    /// One of the same kind, with nothing in it.
    pub fn like(&self) -> Dict {
        Dict::new(match &self.extra {
            Extra::None => Extra::None,
            Extra::Counter => Extra::Counter,
            Extra::Default(make) => Extra::Default(make.clone()),
            Extra::Ordered => Extra::Ordered,
        })
    }

    pub fn copy(&self) -> Dict {
        let new = self.like();
        for (key, value) in self.pairs() {
            // The keys have a hash, and each is there once
            _ = new.put(key, value);
        }
        new
    }

    pub fn kind(&self) -> Kind {
        match self.extra {
            Extra::None => Kind::Dict,
            Extra::Counter => Kind::Counter,
            Extra::Default(_) => Kind::DefaultDict,
            Extra::Ordered => Kind::OrderedDict,
        }
    }

    /// `len(dict)`
    pub fn size(&self) -> usize {
        self.used.get()
    }

    /// (the place in the index, the place in `all`) of a key.
    fn find(&self, key: &Value, hash: i64) -> Do<Option<(usize, usize)>> {
        let mask = self.index.borrow().len() - 1;
        let mut at = hash as usize & mask;
        let mut stir = hash as u64;
        loop {
            let n = self.index.borrow()[at];
            if n == EMPTY {
                return Ok(None);
            }
            if n != GONE {
                let known = {
                    let all = self.all.borrow();
                    let one = &all[n as usize];
                    (one.hash == hash).then(|| one.key.clone())
                };
                if let Some(known) = known
                    && (known.is(key) || same(&known, key)?)
                {
                    return Ok(Some((at, n as usize)));
                }
            }
            stir >>= 5;
            at = (at * 5 + 1 + stir as usize) & mask;
        }
    }

    pub fn get(&self, key: &Value) -> Do<Option<Value>> {
        if self.used.get() == 0 {
            hash(key)?;
            return Ok(None);
        }
        let found = self.find(key, hash(key)?)?;
        Ok(found.map(|(_, n)| self.all.borrow()[n].value.clone()))
    }

    pub fn has(&self, key: &Value) -> Do<bool> {
        Ok(self.find(key, hash(key)?)?.is_some())
    }

    pub fn put(&self, key: Value, value: Value) -> Do<()> {
        let hash = hash(&key)?;
        if let Some((_, n)) = self.find(&key, hash)? {
            let old = std::mem::replace(&mut self.all.borrow_mut()[n].value, value);
            drop(old);
            return Ok(());
        }
        let (many, wide) = (self.all.borrow().len(), self.index.borrow().len());
        if (many + 1) * 3 >= wide * 2 {
            self.arrange((self.used.get() + 1) * 3);
        }
        let mut all = self.all.borrow_mut();
        self.place(hash, all.len() as u32);
        all.push(Entry { hash, key, value });
        self.used.set(self.used.get() + 1);
        Ok(())
    }

    /// Notes in the index that this hash lies there. It is known that it is new.
    fn place(&self, hash: i64, n: u32) {
        let mut index = self.index.borrow_mut();
        let mask = index.len() - 1;
        let mut at = hash as usize & mask;
        let mut stir = hash as u64;
        while index[at] < GONE {
            stir >>= 5;
            at = (at * 5 + 1 + stir as usize) & mask;
        }
        index[at] = n;
    }

    /// Makes the index anew, with room for so many, and leaves out what was removed.
    fn arrange(&self, room: usize) {
        self.all
            .borrow_mut()
            .retain(|one| !matches!(one.key, Value::Unset));
        *self.index.borrow_mut() = vec![EMPTY; room.max(8).next_power_of_two()];
        for (n, one) in self.all.borrow().iter().enumerate() {
            self.place(one.hash, n as u32);
        }
    }

    pub fn take(&self, key: &Value) -> Do<Option<Value>> {
        let hash = hash(key)?;
        if self.used.get() == 0 {
            return Ok(None);
        }
        let Some((at, n)) = self.find(key, hash)? else {
            return Ok(None);
        };
        self.index.borrow_mut()[at] = GONE;
        let (key, value) = {
            let mut all = self.all.borrow_mut();
            let one = &mut all[n];
            let gone = (
                std::mem::replace(&mut one.key, Value::Unset),
                std::mem::replace(&mut one.value, Value::Unset),
            );
            while matches!(all.last(), Some(one) if matches!(one.key, Value::Unset)) {
                all.pop();
            }
            gone
        };
        drop(key);
        self.used.set(self.used.get() - 1);
        Ok(Some(value))
    }

    pub fn clear(&self) {
        let old = std::mem::take(&mut *self.all.borrow_mut());
        *self.index.borrow_mut() = vec![EMPTY; 8];
        self.used.set(0);
        drop(old);
    }

    /// The first pair from this place on, and the place behind it.
    pub fn next(&self, mut at: usize) -> Option<(usize, Value, Value)> {
        let all = self.all.borrow();
        while let Some(one) = all.get(at) {
            at += 1;
            if !matches!(one.key, Value::Unset) {
                return Some((at, one.key.clone(), one.value.clone()));
            }
        }
        None
    }

    /// The last pair before this place, and its place.
    pub fn before(&self, mut at: usize) -> Option<(usize, Value, Value)> {
        let all = self.all.borrow();
        at = at.min(all.len());
        while at > 0 {
            at -= 1;
            if !matches!(all[at].key, Value::Unset) {
                return Some((at, all[at].key.clone(), all[at].value.clone()));
            }
        }
        None
    }

    pub fn pairs(&self) -> Vec<(Value, Value)> {
        let all = self.all.borrow();
        all.iter()
            .filter(|one| !matches!(one.key, Value::Unset))
            .map(|one| (one.key.clone(), one.value.clone()))
            .collect()
    }

    pub fn keys(&self) -> Vec<Value> {
        self.pairs().into_iter().map(|one| one.0).collect()
    }

    /// Puts a key that is there to the end, or to the beginning.
    pub fn put_first(&self, key: &Value) -> Do<bool> {
        let Some((_, n)) = self.find(key, hash(key)?)? else {
            return Ok(false);
        };
        let one = self.all.borrow_mut().remove(n);
        self.all.borrow_mut().insert(0, one);
        self.arrange(self.used.get() * 3);
        Ok(true)
    }

    /// `dict[key]` when it is missing there: a counter and one that can make it know what to say. None: nothing.
    pub fn missing(&self) -> Option<&Value> {
        const ZERO: Value = Value::Int(0);
        match &self.extra {
            Extra::Counter => Some(const { &ZERO }),
            _ => None,
        }
    }
}

/// `KeyError(key)`
pub fn no_key(key: &Value) -> Stop {
    Stop::Raise(crate::value::Raised::new(Kind::KeyError, vec![key.clone()]))
}
