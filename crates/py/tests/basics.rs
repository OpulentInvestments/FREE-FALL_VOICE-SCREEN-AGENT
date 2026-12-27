//! Text, ratios, numbers and JSON, held against what Python gives (migration/basics.py).

use std::{fmt::Debug, fs, path::PathBuf};

use serde_json::{Value, json};
use xenode_py::{
    Kind, Str,
    difflib::{Matcher, Tag},
    json as J, number,
    text::normal,
};

fn cases() -> Value {
    let file = std::env::var("XENODE_BASICS")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../migration/fixtures/basics.json")
        });
    serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap()
}

struct Check(usize, Vec<String>);

impl Check {
    fn same<T: PartialEq + Debug>(&mut self, what: &str, of: &Value, got: T, want: T) {
        self.0 += 1;
        if got != want {
            self.1
                .push(format!("{what} of {of}: {got:?}, Python: {want:?}"));
        }
    }
    fn over(self) {
        self.1
            .iter()
            .take(30)
            .for_each(|line| println!("{}", line.head(400)));
        println!("{} checks, {} different", self.0, self.1.len());
        assert!(self.0 > 100 && self.1.is_empty());
    }
}

#[test]
fn strings() {
    let mut check = Check(0, vec![]);
    for case in cases()["strings"].as_array().unwrap() {
        let of = &case["t"];
        let t = of.as_str().unwrap();
        let text = |k: &str| case[k].as_str().unwrap().to_owned();
        let list = |k: &str| -> Vec<String> {
            case[k]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap().into())
                .collect()
        };
        let owned = |v: Vec<&str>| -> Vec<String> { v.into_iter().map(Into::into).collect() };
        let int = |k: &str| case[k].as_i64().unwrap() as isize;
        check.same("casefold", of, t.casefold(), text("casefold"));
        check.same("lower", of, t.low(), text("lower"));
        check.same("upper", of, t.up(), text("upper"));
        check.same("title", of, t.title(), text("title"));
        check.same("capitalize", of, t.capitalize(), text("capitalize"));
        check.same("strip", of, t.bare().to_owned(), text("strip"));
        check.same(
            "stripped",
            of,
            t.strip("a.' \"-").to_owned(),
            text("stripped"),
        );
        check.same("split", of, owned(t.words()), list("split"));
        check.same("split2", of, owned(t.words_some(2)), list("split2"));
        check.same("splitlines", of, owned(t.splitlines()), list("splitlines"));
        let part = text("part");
        let (a, b, c) = t.partition(&part);
        check.same("partition", of, owned(vec![a, b, c]), list("partition"));
        let (a, b, c) = t.rpartition(&part);
        check.same("rpartition", of, owned(vec![a, b, c]), list("rpartition"));
        check.same("count", of, t.times(&part) as isize, int("count"));
        check.same(
            "find",
            of,
            t.place(&part).map_or(-1, |n| n as isize),
            int("find"),
        );
        check.same(
            "rfind",
            of,
            t.rplace(&part).map_or(-1, |n| n as isize),
            int("rfind"),
        );
        check.same("cut", of, t.cut(int("a"), int("b")).to_owned(), text("cut"));
        check.same("head", of, t.head(int("a")).to_owned(), text("head"));
        check.same("tail", of, t.tail(int("b")).to_owned(), text("tail"));
        check.same("repr", of, t.repr(), text("repr"));
        check.same("zfill", of, t.zfill(7), text("zfill"));
        check.same("nfkd", of, normal::nfkd(t), text("nfkd"));
        check.same("nfc", of, normal::nfc(t), text("nfc"));
        let kinds = [
            t.is_space(),
            t.is_alpha(),
            t.is_alnum(),
            t.is_decimal(),
            t.is_digit(),
            t.is_printable(),
            t.is_upper(),
            t.is_lower(),
        ];
        check.same("kinds", of, json!(kinds), case["kinds"].clone());
    }
    check.over();
}

#[test]
fn ratios() {
    let mut check = Check(0, vec![]);
    for case in cases()["pairs"].as_array().unwrap() {
        let (a, b) = (case["a"].as_str().unwrap(), case["b"].as_str().unwrap());
        let m = Matcher::text(a, b);
        check.same("ratio", case, m.ratio(), case["ratio"].as_f64().unwrap());
        check.same(
            "quick",
            case,
            m.quick_ratio(),
            case["quick"].as_f64().unwrap(),
        );
        check.same(
            "exact",
            case,
            Matcher::exact(a, b).ratio(),
            case["exact"].as_f64().unwrap(),
        );
        check.same("blocks", case, json!(m.blocks()), case["blocks"].clone());
        let codes: Vec<Value> = m
            .opcodes()
            .into_iter()
            .map(|(tag, a, b, c, d)| {
                let tag = match tag {
                    Tag::Equal => "equal",
                    Tag::Replace => "replace",
                    Tag::Delete => "delete",
                    Tag::Insert => "insert",
                };
                json!([tag, a, b, c, d])
            })
            .collect();
        check.same("codes", case, json!(codes), case["codes"].clone());
    }
    check.over();
}

#[test]
fn numbers() {
    let mut check = Check(0, vec![]);
    for case in cases()["numbers"].as_array().unwrap() {
        let x = case[0].as_f64().unwrap();
        let text = |n: usize| case[n].as_str().unwrap().to_owned();
        check.same("repr", case, number::repr(x), text(1));
        check.same("g", case, number::general(x), text(2));
        check.same(".3g", case, number::general_to(x, 3), text(3));
        check.same(".0f", case, format!("{x:.0}"), text(4));
        check.same(".1f", case, format!("{x:.1}"), text(5));
        check.same(".2f", case, format!("{x:.2}"), text(6));
        if x.abs() < 1e18 {
            check.same("round", case, number::round(x), case[7].as_i64().unwrap());
            check.same("grouped", case, number::grouped(x as i64), text(10));
        }
        check.same(
            "round 1",
            case,
            number::round_to(x, 1),
            case[8].as_f64().unwrap(),
        );
        check.same(
            "round 2",
            case,
            number::round_to(x, 2),
            case[9].as_f64().unwrap(),
        );
    }
    check.over();
}

#[test]
fn json_texts() {
    let mut check = Check(0, vec![]);
    let indent = J::Style {
        indent: Some(1),
        ..J::LETTERS
    };
    let sorted = J::Style {
        sorted: true,
        ..J::PLAIN
    };
    for case in cases()["dumped"].as_array().unwrap() {
        for (name, style) in [
            ("plain", J::PLAIN),
            ("letters", J::LETTERS),
            ("tight", J::TIGHT),
            ("indent", indent),
            ("sorted", sorted),
        ] {
            check.same(
                name,
                case,
                J::dumps(&case["v"], style),
                case[name].as_str().unwrap().to_owned(),
            );
        }
    }
    check.over();
}

/// Of two shortest numbers that are equally near Python takes the even one. 399,592 numbers were compared once, these are the kinds of them.
#[test]
fn the_shortest_digits_of_a_half_end_even() {
    let known = [
        (f64::from_bits(4639863813871501312), "160.86111450195312"),
        (
            f64::from_bits(4494592428115755008),
            "2.9802322387695312e-08",
        ),
        (f64::from_bits(13852068964747706368), "-28.434890747070312"),
        (f64::from_bits(4651319521905213440), "921.8076782226562"),
        (f64::from_bits(4649874443651252224), "757.5213012695312"),
    ];
    for (x, shown) in known {
        assert_eq!(number::repr(x), shown);
    }
}
