//! The types that a program can meet, with their names as Python tells them.

macro_rules! kinds {
    ($($id:ident $name:literal $up:ident)*) => {
        /// A type: `int`, `list`, `ValueError`.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Kind { $($id),* }

        impl Kind {
            /// As errors name it: `int`, `collections.deque`.
            pub fn name(self) -> &'static str {
                match self { $(Kind::$id => $name),* }
            }

            fn up(self) -> Kind {
                match self { $(Kind::$id => Kind::$up),* }
            }
        }
    };
}

kinds! {
    Object "object" Object
    NoneType "NoneType" Object
    Ellipsis "ellipsis" Object
    Int "int" Object
    Bool "bool" Int
    Flag "RegexFlag" Int
    Float "float" Object
    Complex "complex" Object
    Str "str" Object
    Bytes "bytes" Object
    Tuple "tuple" Object
    List "list" Object
    Dict "dict" Object
    Counter "Counter" Dict
    DefaultDict "collections.defaultdict" Dict
    OrderedDict "collections.OrderedDict" Dict
    Set "set" Object
    FrozenSet "frozenset" Object
    Deque "collections.deque" Object
    Range "range" Object
    Slice "slice" Object
    Keys "dict_keys" Object
    Values "dict_values" Object
    Items "dict_items" Object
    OrderedKeys "odict_keys" Keys
    OrderedValues "odict_values" Values
    OrderedItems "odict_items" Items
    Function "function" Object
    Method "method" Object
    Builtin "builtin_function_or_method" Object
    Descriptor "method_descriptor" Object
    ClassMethod "classmethod_descriptor" Object
    Type "type" Object
    Union "types.UnionType" Object
    Space "types.SimpleNamespace" Object
    Match "re.Match" Object
    Generator "generator" Object
    ListIter "list_iterator" Object
    ListBack "list_reverseiterator" Object
    TupleIter "tuple_iterator" Object
    StrIter "str_iterator" Object
    AsciiIter "str_ascii_iterator" Object
    BytesIter "bytes_iterator" Object
    RangeIter "range_iterator" Object
    LongRangeIter "longrange_iterator" Object
    KeyIter "dict_keyiterator" Object
    ValueIter "dict_valueiterator" Object
    ItemIter "dict_itemiterator" Object
    KeyBack "dict_reversekeyiterator" Object
    ValueBack "dict_reversevalueiterator" Object
    ItemBack "dict_reverseitemiterator" Object
    OrderedIter "odict_iterator" Object
    SetIter "set_iterator" Object
    DequeIter "collections._deque_iterator" Object
    DequeBack "collections._deque_reverse_iterator" Object
    PartIter "iterator" Object
    CallIter "callable_iterator" Object
    Enumerate "enumerate" Object
    Zip "zip" Object
    Map "map" Object
    Filter "filter" Object
    Reversed "reversed" Object
    Product "itertools.product" Object
    Permutations "itertools.permutations" Object
    Combinations "itertools.combinations" Object
    CombinationsAgain "itertools.combinations_with_replacement" Object
    Chain "itertools.chain" Object
    Islice "itertools.islice" Object
    Accumulate "itertools.accumulate" Object
    GroupBy "itertools.groupby" Object
    Grouper "itertools._grouper" Object
    Pairwise "itertools.pairwise" Object
    ZipLongest "itertools.zip_longest" Object
    StarMap "itertools.starmap" Object
    TakeWhile "itertools.takewhile" Object
    DropWhile "itertools.dropwhile" Object
    Batched "itertools.batched" Object
    BaseException "BaseException" Object
    Exception "Exception" BaseException
    ArithmeticError "ArithmeticError" Exception
    ZeroDivisionError "ZeroDivisionError" ArithmeticError
    OverflowError "OverflowError" ArithmeticError
    AssertionError "AssertionError" Exception
    AttributeError "AttributeError" Exception
    LookupError "LookupError" Exception
    IndexError "IndexError" LookupError
    KeyError "KeyError" LookupError
    MemoryError "MemoryError" Exception
    NameError "NameError" Exception
    UnboundLocalError "UnboundLocalError" NameError
    OSError "OSError" Exception
    PatternError "PatternError" Exception
    RuntimeError "RuntimeError" Exception
    RecursionError "RecursionError" RuntimeError
    StopIteration "StopIteration" Exception
    TypeError "TypeError" Exception
    ValueError "ValueError" Exception
    GetSetDescriptor "getset_descriptor" Object
    MemberDescriptor "member_descriptor" Object
}

impl Kind {
    /// Whether everything of this type also is one of that type.
    pub fn is(self, other: Kind) -> bool {
        let mut one = self;
        loop {
            if one == other {
                return true;
            }
            if one == Kind::Object {
                return false;
            }
            one = one.up();
        }
    }

    /// `__name__`
    pub fn short(self) -> &'static str {
        let name = self.name();
        name.rsplit_once('.').map_or(name, |one| one.1)
    }

    /// As `repr(type)` has it: `<class 'collections.Counter'>`.
    pub fn path(self) -> &'static str {
        match self {
            Kind::Counter => "collections.Counter",
            Kind::PatternError => "re.PatternError",
            Kind::Flag => "re.RegexFlag",
            _ => self.name(),
        }
    }
}
