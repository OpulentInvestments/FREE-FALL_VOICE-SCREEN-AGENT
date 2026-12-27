//! What a program can hold: numbers, texts, lists, functions, and things of the outside such as a place on the screen.

use crate::{
    calls::Args, dict::Dict, kind::Kind, machine::Run, set::Set, streams::Stream, tree::Function,
};
use num_bigint::BigInt;
use num_traits::ToPrimitive;
use std::{any::Any, cell::Cell, cell::RefCell, collections::VecDeque, rc::Rc};
use xenode_py::Kind as Sort;

/// Something goes on, or it stops for this reason.
pub type Do<T> = Result<T, Stop>;

/// Why something in a program does not go on.
#[derive(Clone, Debug)]
pub enum Stop {
    /// An error of Python. The program can catch it.
    Raise(Rc<Raised>),
    /// The program is over: it said so itself, its time is up, or the user wants something. No `except` in it holds that back.
    Halt(Box<String>),
}

impl Stop {
    pub fn new(kind: Kind, why: impl Into<String>) -> Stop {
        let why: String = why.into();
        Stop::Raise(Raised::new(kind, vec![why.into()]))
    }

    /// `raise ValueError(why)`
    pub fn value(why: impl Into<String>) -> Stop {
        Stop::new(Kind::ValueError, why)
    }

    /// `raise TypeError(why)`
    pub fn kind(why: impl Into<String>) -> Stop {
        Stop::new(Kind::TypeError, why)
    }

    /// `raise Halt(why)`
    pub fn halt(why: impl Into<String>) -> Stop {
        Stop::Halt(Box::new(why.into()))
    }
}

/// Something of the outside that a program can hold: a place on the screen, a colour.
pub trait Thing: Any {
    /// Its name in errors: `Spot`.
    fn kind(&self) -> &'static str;
    /// `spot.text`. None: it has no such part.
    fn part(&self, name: &str) -> Do<Option<Value>>;
    /// `repr(spot)`, which is `str(spot)` as well.
    fn shown(&self) -> String;
    /// What it is taken apart into: `x, y = spot`, `spot[0]`, `len(spot)`. None: it cannot be.
    fn parts(&self) -> Option<Vec<Value>> {
        None
    }
    /// It is a tuple of its parts as well, such as a colour: then it can be compared, added and cut like one.
    fn is_tuple(&self) -> bool {
        false
    }
    /// `spot == other`. None: it has no opinion. Then it is only the same as itself, or as a tuple with the same parts when it is one.
    fn same(&self, _other: &Value) -> Do<Option<bool>> {
        Ok(None)
    }
    /// `hash(spot)`. None: that of its parts when it is a tuple, else one of its own.
    fn hash(&self) -> Option<i64> {
        None
    }
}

/// Everything that a program can hold.
#[derive(Clone)]
pub enum Value {
    /// A variable without a value. A program never gets to see it.
    Unset,
    None,
    Ellipsis,
    Bool(bool),
    Int(i64),
    /// Always outside of what `Int` can hold.
    Big(Rc<BigInt>),
    Float(f64),
    Complex(Rc<(f64, f64)>),
    Str(Rc<Text>),
    Bytes(Rc<Vec<u8>>),
    Tuple(Rc<Row>),
    List(Rc<List>),
    Dict(Rc<Dict>),
    Set(Rc<Set>),
    Deque(Rc<Deque>),
    Range(Rc<Range>),
    /// Its start, stop and step.
    Slice(Rc<Row>),
    /// The keys, the values or the items of a dict.
    View(Rc<View>),
    /// Everything that gives one after the other.
    Stream(Rc<Stream>),
    /// A function of the program.
    Function(Rc<Function>),
    /// A function that is there without the program.
    Native(Rc<Native>),
    /// An attribute read through its type, such as `int.real`.
    Attribute(Kind, NumericAttribute),
    Kind(Kind),
    /// `int | float`
    Union(Rc<Vec<Kind>>),
    /// An error, as something to hold.
    Raised(Rc<Raised>),
    /// `math`, `time`
    Space(Rc<Space>),
    /// What a pattern has found.
    Found(Rc<Found>),
    /// `re.IGNORECASE`
    Flag(i64),
    Thing(Rc<Holder>),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum NumericAttribute {
    Real,
    Imag,
    Numerator,
    Denominator,
}

impl NumericAttribute {
    pub fn name(self) -> &'static str {
        match self {
            Self::Real => "real",
            Self::Imag => "imag",
            Self::Numerator => "numerator",
            Self::Denominator => "denominator",
        }
    }
}

/// A text. Python counts in characters, so it knows how many it has.
pub struct Text {
    text: Box<str>,
    size: usize,
    hash: Cell<i64>,
}

impl Text {
    pub fn new(text: impl Into<Box<str>>) -> Text {
        let text = text.into();
        let size = if text.is_ascii() {
            text.len()
        } else {
            text.chars().count()
        };
        Text {
            text,
            size,
            hash: Cell::new(-1),
        }
    }

    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// `len(text)`
    pub fn size(&self) -> usize {
        self.size
    }

    pub fn is_ascii(&self) -> bool {
        self.size == self.text.len()
    }

    /// Where the character with this number begins, in bytes.
    pub fn byte(&self, n: usize) -> usize {
        if self.is_ascii() {
            n.min(self.text.len())
        } else {
            self.text
                .char_indices()
                .nth(n)
                .map_or(self.text.len(), |one| one.0)
        }
    }

    pub fn at(&self, n: usize) -> Option<char> {
        if self.is_ascii() {
            self.text.as_bytes().get(n).map(|b| *b as char)
        } else {
            self.text.chars().nth(n)
        }
    }

    /// The number of the character that begins at this byte.
    pub fn number(&self, byte: usize) -> usize {
        if self.is_ascii() {
            byte
        } else {
            self.text[..byte].chars().count()
        }
    }

    pub(crate) fn hash(&self) -> i64 {
        if self.hash.get() == -1 {
            // In Python it is another one in each process. FNV with a last stir
            let mut n = 0xcbf2_9ce4_8422_2325u64;
            for b in self.text.bytes() {
                n = (n ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
            }
            n = (n ^ n >> 32).wrapping_mul(0x9e37_79b9_7f4a_7c15);
            n ^= n >> 29;
            self.hash.set(match n as i64 {
                -1 => -2,
                n => n,
            });
        }
        self.hash.get()
    }
}

/// What is in a tuple.
pub struct Row(pub Vec<Value>);

impl std::ops::Deref for Row {
    type Target = [Value];

    fn deref(&self) -> &[Value] {
        &self.0
    }
}

/// A list, which can change.
pub struct List(pub RefCell<Vec<Value>>);

/// A list that is quick at both ends, and may have a longest size.
pub struct Deque {
    pub all: RefCell<VecDeque<Value>>,
    pub most: Option<usize>,
    /// Changes with every change of its size: whoever goes through it notices that.
    pub state: Cell<u64>,
}

/// `range(start, stop, step)`
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    pub start: i128,
    pub stop: i128,
    pub step: i128,
    pub size: usize,
}

impl Range {
    pub fn at(&self, n: usize) -> Value {
        whole(self.start + self.step * n as i128)
    }
}

pub struct View {
    /// `Keys`, `Values` or `Items`
    pub what: Kind,
    pub dict: Rc<Dict>,
}

/// An error: its type, what it was made with, and where it happened first.
pub struct Raised {
    pub kind: Kind,
    pub args: Vec<Value>,
    /// The line of the program. 0: nobody has noted it yet.
    pub line: Cell<u32>,
    /// `error.name`, for a name or a part that is not there, and what the program has noted on it.
    pub parts: RefCell<Names>,
}

impl Raised {
    pub fn new(kind: Kind, args: Vec<Value>) -> Rc<Raised> {
        Rc::new(Raised {
            kind,
            args,
            line: Cell::new(0),
            parts: RefCell::default(),
        })
    }

    /// One about a name or a part that is not there.
    pub fn about(kind: Kind, why: String, name: &str) -> Stop {
        let one = Raised::new(kind, vec![why.into()]);
        one.parts.borrow_mut().push(("name".into(), name.into()));
        Stop::Raise(one)
    }
}

impl std::fmt::Debug for Raised {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let why = crate::show::error(self).unwrap_or_default();
        write!(f, "{}: {why} (line {})", self.kind.name(), self.line.get())
    }
}

/// Names with their values.
pub type Names = Vec<(Rc<str>, Value)>;

/// `one.name`, among names that somebody has given it.
pub fn named(all: &RefCell<Names>, name: &str) -> Option<Value> {
    let all = all.borrow();
    all.iter()
        .find(|one| &*one.0 == name)
        .map(|one| one.1.clone())
}

/// `one.name = value`. Without a value the name goes away. The answer is whether it was there.
pub fn set_named(all: &RefCell<Names>, name: &str, value: Option<Value>) -> bool {
    let mut all = all.borrow_mut();
    let at = all.iter().position(|one| &*one.0 == name);
    let old = match (at, value) {
        (Some(n), Some(value)) => std::mem::replace(&mut all[n].1, value),
        (Some(n), None) => all.remove(n).1,
        (None, Some(value)) => {
            all.push((name.into(), value));
            return false;
        }
        (None, None) => return false,
    };
    drop(all);
    drop(old);
    true
}

/// Names with what they stand for, such as `math`.
pub struct Space(pub RefCell<Names>);

impl Space {
    pub fn with_names(all: impl IntoIterator<Item = (&'static str, Value)>) -> Value {
        let all = all.into_iter().map(|(name, value)| (name.into(), value));
        Value::Space(Rc::new(Space(RefCell::new(all.collect()))))
    }

    pub fn get(&self, name: &str) -> Option<Value> {
        named(&self.0, name)
    }
}

/// What a pattern has found: all of it, and its groups, in characters.
pub struct Found {
    pub text: Rc<Text>,
    /// In bytes. None: this group took no part.
    pub spans: Vec<Option<(usize, usize)>>,
    pub names: Rc<Vec<(String, usize)>>,
}

/// A thing of the outside.
pub struct Holder(pub Box<dyn Thing>);

/// What a function of the outside does.
pub type Doing = Rc<dyn Fn(&mut Run<'_>, Args) -> Do<Value>>;
/// A function that belongs to a type: what it is called on, and what it is given.
pub type Way = fn(&mut Run<'_>, &Value, Args) -> Do<Value>;

pub enum Native {
    /// A sense or a hand.
    Given {
        name: Box<str>,
        /// `Method` when it belongs to something, `Function` when it stands alone.
        kind: Kind,
        what: Doing,
    },
    /// `len`, `math.sqrt`
    Plain {
        name: &'static str,
        /// `Builtin` or `Function`
        kind: Kind,
        what: fn(&mut Run<'_>, Args) -> Do<Value>,
    },
    /// `[1].append`
    Bound {
        name: &'static str,
        this: Value,
        what: Way,
    },
    /// `str.lower`
    Loose {
        name: &'static str,
        of: Kind,
        what: Way,
    },
}

/// A whole number, however large it is.
pub fn whole(n: i128) -> Value {
    match i64::try_from(n) {
        Ok(n) => Value::Int(n),
        Err(_) => Value::Big(Rc::new(BigInt::from(n))),
    }
}

impl From<BigInt> for Value {
    fn from(n: BigInt) -> Value {
        match n.to_i64() {
            Some(n) => Value::Int(n),
            None => Value::Big(Rc::new(n)),
        }
    }
}

macro_rules! from {
    ($($from:ty, $one:ident => $to:expr;)*) => {
        $(impl From<$from> for Value {
            fn from($one: $from) -> Value { $to }
        })*
    };
}

from! {
    bool, one => Value::Bool(one);
    i64, one => Value::Int(one);
    i32, one => Value::Int(one.into());
    u32, one => Value::Int(one.into());
    usize, one => whole(one as i128);
    i128, one => whole(one);
    f64, one => Value::Float(one);
    &str, one => Value::Str(Rc::new(Text::new(one)));
    String, one => Value::Str(Rc::new(Text::new(one)));
    char, one => Value::Str(Rc::new(Text::new(one.to_string())));
}

impl<T: Into<Value>> From<Option<T>> for Value {
    fn from(one: Option<T>) -> Value {
        one.map_or(Value::None, Into::into)
    }
}

impl Value {
    pub fn list(all: Vec<Value>) -> Value {
        Value::List(Rc::new(List(RefCell::new(all))))
    }

    pub fn tuple(all: Vec<Value>) -> Value {
        Value::Tuple(Rc::new(Row(all)))
    }

    pub fn thing(one: impl Thing) -> Value {
        Value::Thing(Rc::new(Holder(Box::new(one))))
    }

    /// A sense or a hand: a function that belongs to something. Its name is the long one, such as `Reflex.click`.
    pub fn method(name: &str, what: impl Fn(&mut Run<'_>, Args) -> Do<Value> + 'static) -> Value {
        Value::Native(Rc::new(Native::Given {
            name: name.into(),
            kind: Kind::Method,
            what: Rc::new(what),
        }))
    }

    /// A function that Python has in C. Its name is `perf_counter`, or `Random.random` when it belongs to something.
    pub fn builtin(name: &str, what: impl Fn(&mut Run<'_>, Args) -> Do<Value> + 'static) -> Value {
        Value::Native(Rc::new(Native::Given {
            name: name.into(),
            kind: Kind::Builtin,
            what: Rc::new(what),
        }))
    }

    /// A function that stands alone.
    pub fn function(name: &str, what: impl Fn(&mut Run<'_>, Args) -> Do<Value> + 'static) -> Value {
        Value::Native(Rc::new(Native::Given {
            name: name.into(),
            kind: Kind::Function,
            what: Rc::new(what),
        }))
    }

    /// The thing of the outside that this is.
    pub fn as_thing<T: Thing>(&self) -> Option<&T> {
        match self {
            Value::Thing(one) => (&*one.0 as &dyn Any).downcast_ref(),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(text) => Some(text.as_str()),
            _ => None,
        }
    }

    /// A number, as one with a point. Not what stands in a text.
    pub fn as_float(&self) -> Option<f64> {
        crate::number::float(self)?.ok()
    }

    pub fn is_none(&self) -> bool {
        matches!(self, Value::None)
    }

    /// `isinstance(value, (int, float))`
    pub fn is_number(&self) -> bool {
        self.is_whole() || matches!(self, Value::Float(_))
    }

    /// `isinstance(value, int)`
    pub fn is_whole(&self) -> bool {
        matches!(
            self,
            Value::Bool(_) | Value::Int(_) | Value::Big(_) | Value::Flag(_)
        )
    }

    /// What is in a list or a tuple.
    pub fn items(&self) -> Option<Vec<Value>> {
        match self {
            Value::Tuple(all) => Some(all.to_vec()),
            Value::List(all) => Some(all.0.borrow().clone()),
            Value::Thing(one) if one.0.is_tuple() => one.0.parts(),
            _ => None,
        }
    }

    /// Its type.
    pub fn sort(&self) -> Kind {
        match self {
            Value::Unset | Value::None => Kind::NoneType,
            Value::Ellipsis => Kind::Ellipsis,
            Value::Bool(_) => Kind::Bool,
            Value::Int(_) | Value::Big(_) => Kind::Int,
            Value::Float(_) => Kind::Float,
            Value::Complex(_) => Kind::Complex,
            Value::Str(_) => Kind::Str,
            Value::Bytes(_) => Kind::Bytes,
            Value::Tuple(_) => Kind::Tuple,
            Value::List(_) => Kind::List,
            Value::Dict(one) => one.kind(),
            Value::Set(one) if one.fixed => Kind::FrozenSet,
            Value::Set(_) => Kind::Set,
            Value::Deque(_) => Kind::Deque,
            Value::Range(_) => Kind::Range,
            Value::Slice(_) => Kind::Slice,
            Value::View(one) => one.sort(),
            Value::Stream(one) => one.kind,
            Value::Function(_) => Kind::Function,
            Value::Native(one) => one.sort(),
            Value::Attribute(Kind::Complex, _) => Kind::MemberDescriptor,
            Value::Attribute(..) => Kind::GetSetDescriptor,
            Value::Kind(_) => Kind::Type,
            Value::Union(_) => Kind::Union,
            Value::Raised(one) => one.kind,
            Value::Space(_) => Kind::Space,
            Value::Found(_) => Kind::Match,
            Value::Flag(_) => Kind::Flag,
            Value::Thing(one) if one.0.is_tuple() => Kind::Tuple,
            Value::Thing(_) => Kind::Object,
        }
    }

    /// The name of its type, as errors tell it.
    pub fn kind(&self) -> &'static str {
        match self {
            Value::Thing(one) => one.0.kind(),
            _ => self.sort().name(),
        }
    }

    /// `a is b`
    pub fn is(&self, other: &Value) -> bool {
        use Value::*;
        match (self, other) {
            (Unset, Unset) | (None, None) | (Ellipsis, Ellipsis) => true,
            (Bool(a), Bool(b)) => a == b,
            (Int(a), Int(b)) => a == b,
            (Float(a), Float(b)) => a.to_bits() == b.to_bits(),
            (Str(a), Str(b)) => {
                Rc::ptr_eq(a, b)
                    || a.as_str() == b.as_str()
                        && (a.size() < 2 || a.as_str().chars().all(|c| c == '_' || c.is_alnum()))
            }
            (Tuple(a), Tuple(b)) => Rc::ptr_eq(a, b) || a.is_empty() && b.is_empty(),
            (Kind(a), Kind(b)) => a == b,
            (Attribute(a, x), Attribute(b, y)) => a == b && x == y,
            (Flag(a), Flag(b)) => a == b,
            _ => self.address() != 0 && self.address() == other.address(),
        }
    }

    /// Where it lies. 0: it is no object of its own.
    pub(crate) fn address(&self) -> usize {
        fn of<T: ?Sized>(one: &Rc<T>) -> usize {
            Rc::as_ptr(one).cast::<()>() as usize
        }
        match self {
            Value::Big(one) => of(one),
            Value::Complex(one) => of(one),
            Value::Str(one) => of(one),
            Value::Bytes(one) => of(one),
            Value::Tuple(one) => of(one),
            Value::List(one) => of(one),
            Value::Dict(one) => of(one),
            Value::Set(one) => of(one),
            Value::Deque(one) => of(one),
            Value::Range(one) => of(one),
            Value::Slice(one) => of(one),
            Value::View(one) => of(one),
            Value::Stream(one) => of(one),
            Value::Function(one) => of(one),
            Value::Native(one) => of(one),
            Value::Union(one) => of(one),
            Value::Raised(one) => of(one),
            Value::Space(one) => of(one),
            Value::Found(one) => of(one),
            Value::Thing(one) => of(one),
            _ => 0,
        }
    }
}

impl View {
    pub fn sort(&self) -> Kind {
        match (self.dict.kind(), self.what) {
            (Kind::OrderedDict, Kind::Keys) => Kind::OrderedKeys,
            (Kind::OrderedDict, Kind::Values) => Kind::OrderedValues,
            (Kind::OrderedDict, Kind::Items) => Kind::OrderedItems,
            (_, what) => what,
        }
    }
}

impl Native {
    pub fn sort(&self) -> Kind {
        match self {
            Native::Given { kind, .. } | Native::Plain { kind, .. } => *kind,
            Native::Bound {
                this: Value::Dict(one),
                ..
            } if one.kind() == Kind::Counter => Kind::Method,
            Native::Bound { .. } => Kind::Builtin,
            Native::Loose {
                of: Kind::Counter, ..
            } => Kind::Function,
            Native::Loose { .. } => Kind::Descriptor,
        }
    }
}

impl std::fmt::Debug for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Unset => write!(f, "unset"),
            _ => write!(f, "{}", crate::show::repr(self).unwrap_or_default()),
        }
    }
}
