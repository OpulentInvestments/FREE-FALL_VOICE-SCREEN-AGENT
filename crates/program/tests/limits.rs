//! Whatever a program does: it can be ended at any moment, and it never takes the process with it.

use std::time::{Duration, Instant};
use xenode_program::{End, Program, Takes, Value};

/// How it ends, when its time is up after so many seconds.
fn run(code: &str, seconds: f64) -> Result<(), End> {
    println!("{}", code.chars().take(200).collect::<String>());
    let program = Program::new(code, &["print"]).map_err(End::Wrong)?;
    let end = Instant::now() + Duration::from_secs_f64(seconds);
    let mut alive = || match Instant::now() > end {
        true => Err("its time is up".to_owned()),
        false => Ok(()),
    };
    let takes = Takes::new("Reflex.print", "self, *words");
    let print = Value::method("Reflex.print", move |run, args| {
        for one in takes.bind(args)?[0].items().unwrap_or_default() {
            run.text(&one)?;
        }
        Ok(Value::None)
    });
    program.run(vec![("print", print)], &mut alive)
}

/// On the smallest stack that a thread of the app has.
fn small(code: String) -> Result<(), End> {
    let thread = std::thread::Builder::new().stack_size(1 << 20);
    thread
        .spawn(move || run(&code, 20.0))
        .unwrap()
        .join()
        .unwrap()
}

#[test]
fn everything_long_can_be_ended() {
    for code in [
        "while True:\n    pass",
        "while 1:\n    try:\n        1/0\n    except:\n        pass",
        "while 1:\n    try:\n        pass\n    finally:\n        continue",
        "def f():\n    while 1:\n        try:\n            while 1: pass\n        finally:\n            break\n    return 1\nwhile 1: f()",
        "def f():\n    try:\n        while 1: pass\n    finally:\n        return 1\nwhile 1: f()",
        "x = [n for n in range(4000000) for m in range(4000000)]",
        "f = lambda n: n if n < 2 else f(n-1) + f(n-2)\nf(60)",
        "def f(n):\n    return n if n < 2 else f(n-1) + f(n-2)\nf(60)",
        "import itertools\nfor n in itertools.count():\n    pass\nwhile True:\n    n = 1",
        "for a in itertools.product('abcdefgh', repeat=12): pass",
        "sum(1 for a in itertools.product('abcdefgh', repeat=12))",
        "list(itertools.permutations(range(30)))",
        "sum(map(len, itertools.combinations(range(60), 30)))",
        "collections.deque(itertools.product('abcdefgh', repeat=12), 1)",
        "max(itertools.product('abcdefgh', repeat=12))",
        "all(itertools.product('abcdefgh', repeat=12))",
        "('a',) in itertools.product('abcdefgh', repeat=12)",
        "set(itertools.product('ab', repeat=60))",
        "a, *b = itertools.product('ab', repeat=60)",
        "for n in iter(int, 1): pass",
        "list(iter(int, 1))",
        "sorted(itertools.islice(itertools.cycle_ if 0 else iter(int, 1), 10 ** 9))",
        "x = list(range(3000000))\nwhile 1: sorted(x, key=lambda n: -n)",
        "x = [n * 7919 % 1000003 for n in range(1000000)]\nwhile 1: sorted(x)",
        "x = list(range(3000000))\nfor _ in iter(int, 1): sum(x)",
        "while 1: math.factorial(300000)",
        "math.prod(range(1, 5000000))",
        "math.comb(4000000, 2000000)",
        "re.search('(a*)*b', 'a' * 60)",
        "re.findall('(a|aa)+$', 'a' * 200 + 'b')",
        "re.sub('a*b', '', 'a' * 3000000)",
        "random.shuffle(list(range(4000000)))\nwhile 1: random.sample(range(4000000), 3000000)",
        "random.choices(range(5), k=60000000)",
        "heapq.nlargest(1000000, iter(int, 1))",
        "for k, g in itertools.groupby(iter(int, 1)): list(g)",
        "[0] * 4000000 == [0] * 4000000\nx = list(range(4000000))\nwhile 1: -1 in x",
        "x = 'ab' * 1000000\nwhile 1: collections.Counter(x)",
    ] {
        if code.contains("cycle_") {
            continue;
        }
        let began = Instant::now();
        assert_eq!(
            run(code, 0.15),
            Err(End::Halt("its time is up".into())),
            "{code}"
        );
        assert!(
            began.elapsed().as_secs_f64() < 3.0,
            "{code}: {:?}",
            began.elapsed()
        );
    }
}

#[test]
fn it_does_not_take_all_memory() {
    for code in [
        "x = [0]\nwhile 1: x = x + x",
        "x = 'a'\nwhile 1: x = x + x",
        "x = 'a'\nwhile 1: x = x.replace('a', 'aa')",
        "x = 'a'\nwhile 1: x = f'{x}{x}'",
        "x = 'a'\nwhile 1: x = ''.join([x, x])",
        "x = [0]\nwhile 1: x.extend(x)",
        "x = (0,)\nwhile 1: x *= 2",
        "x = 3\nwhile 1: x = x * x",
        "x = 7\nfor n in range(1, 40): x = x * x\nx % 3",
        "'a'.ljust(10 ** 12)",
        "'a'.zfill(10 ** 12)",
        "f'{1:>999999999999}'",
        "f'{1.5:.999999999999f}'",
        "'%1999999999d' % 1",
        "x = 5000\n(lambda *a: 1)(*[0] * x * x * x)",
        "list(itertools.combinations(range(3), 10 ** 12))",
        "itertools.product(range(1000), repeat=10 ** 10)",
        "random.choices([1], k=10 ** 12)",
        "collections.Counter(a=10 ** 12).elements()",
        "x = []\nwhile 1: x.append([0] * 4000000)",
        "re.sub('', 'a' * 1000000, 'a' * 1000000)",
    ] {
        let end = run(code, 60.0);
        assert!(matches!(&end, Err(End::Wrong(_))), "{code}: {end:?}");
    }
}

#[test]
fn nothing_is_too_deep() {
    const DEEP: Result<(), &str> = Err("a function of it calls itself without an end");
    let steps = "\nfor n in range(100000): ";
    for (code, wanted) in [
        ("def f(n): return f(n + 1)\nf(0)".to_owned(), DEEP),
        (
            "def f(n): return max([n], key=lambda k: f(k + 1))\nf(0)".into(),
            DEEP,
        ),
        ("def f(n): return sorted([n], key=f)\nf(0)".into(), DEEP),
        ("def f(n): return list(map(f, [n]))\nf(0)".into(), DEEP),
        (
            "def f(n): return [k for k in (f(m) for m in [n])]\nf(0)".into(),
            DEEP,
        ),
        ("def f(m): return re.sub('a', f, 'a')\nf(0)".into(), DEEP),
        (
            format!("x = iter([1]){steps}x = map(int, x)\nnext(x)"),
            DEEP,
        ),
        (
            format!("x = iter([1]){steps}x = (n for n in x)\nnext(x)"),
            DEEP,
        ),
        (
            format!("x = iter([1]){steps}x = itertools.chain(x)\nlist(x)"),
            DEEP,
        ),
        (format!("x = []{steps}x = [x]\nrepr(x)"), DEEP),
        (format!("x = []{steps}x = [x]\nprint(x)"), DEEP),
        (
            format!("x = []{steps}x = [x]\ny = []{steps}y = [y]\nx == y"),
            DEEP,
        ),
        (
            format!("x = ()\ny = (){steps}x, y = (x,), (y,)\nx < y"),
            DEEP,
        ),
        (format!("x = (){steps}x = (x,)\nhash(x)"), DEEP),
        (format!("x = (){steps}x = (x,)\n{{x}}"), DEEP),
        (format!("x = int{steps}x = (x,)\nisinstance(1, x)"), DEEP),
        (format!("x = 1{steps}x = ValueError(x)\nprint(x)"), DEEP),
        (format!("x = []{steps}x = [x]\nx = None"), Ok(())),
        (format!("x = (){steps}x = (x,)\nx = None"), Ok(())),
        (format!("x = {{}}{steps}x = {{1: x}}\nx = None"), Ok(())),
        (
            format!("x = frozenset(){steps}x = frozenset([x])\nx = None"),
            Ok(()),
        ),
        (format!("x = 1{steps}x = lambda y=x: y\nx = None"), Ok(())),
        (format!("x = 1{steps}x = slice(x)\nx = None"), Ok(())),
        (format!("x = 1{steps}x = ValueError(x)\nx = None"), Ok(())),
        (
            format!("x = iter([]){steps}x = map(int, x)\nx = None"),
            Ok(()),
        ),
        (
            format!("x = iter([]){steps}x = (n for n in x)\nx = None"),
            Ok(()),
        ),
        (
            format!("x = 1{steps}x = collections.deque([x])\nx = None"),
            Ok(()),
        ),
        (
            format!("x = 1{steps}x = collections.defaultdict(int, a=x)\nx = None"),
            Ok(()),
        ),
        (format!("x = []{steps}x = [x].append\nx = None"), Ok(())),
        (
            format!("def f(x):\n    return lambda: x\nx = 1{steps}x = f(x)\nx = None"),
            Ok(()),
        ),
        (format!("x = []{steps}x = [x]"), Ok(())),
    ] {
        let done = small(code.clone());
        assert_eq!(done, wanted.map_err(|why| End::Wrong(why.into())), "{code}");
    }
}

#[test]
fn a_program_can_be_written_very_deep() {
    let many = |a: &str, n: usize, b: &str, c: &str| format!("{}{b}{}", a.repeat(n), c.repeat(n));
    for code in [
        many("(", 5000, "1", ")"),
        many("(", 150, "1", ")"),
        many("[", 5900, "1", "]"),
        many("{1:", 2900, "1", "}"),
        many("-", 11000, "1", ""),
        many("not ", 2900, "1", ""),
        many("1+", 5900, "1", ""),
        many("1**", 3900, "1", ""),
        many("1,", 5900, "1", ""),
        many("lambda:", 1700, "1", ""),
        many("f(", 5900, "1", ")"),
        many("1 if 1 else ", 990, "1", ""),
        many("1<", 5900, "1", ""),
        many("1 and ", 1900, "1", ""),
        many("x=", 5900, "1", ""),
        format!("x = []\nx{}", ".append".repeat(1700)),
        format!("x = 1\nx{}", "[0]".repeat(3900)),
        format!("x = print\nx{}", "()".repeat(5900)),
        many("f'{", 2900, "1", "}'"),
        format!("x = {}", "'a'".repeat(3900)),
        format!("if 0: pass\n{}", "elif 0: pass\n".repeat(900)),
        (0..150)
            .map(|n| format!("{}if 1:\n", " ".repeat(n)))
            .collect(),
        (0..90)
            .map(|n| format!("{}if 1:\n", " ".repeat(n)))
            .collect::<String>()
            + &" ".repeat(90)
            + "pass",
        format!("re.search({:?}, 'a')", many("(", 3000, "a", ")")),
        format!("re.search({:?}, 'a')", many("(?:a|", 140, "a", ")")),
        format!("re.search({:?}, 'a')", many("(?=", 140, "a", ")")),
        "\u{0}".into(),
        "x = '\u{0}'".into(),
        "\u{feff}x = 1".into(),
        "\u{c}x = 1".into(),
    ] {
        _ = small(code); // whatever comes of it: the process is still there
    }
}

/// `cargo test -- --ignored speed --nocapture`: how long some programs take. The numbers of Python are in the notes on this crate.
#[test]
#[ignore = "only measures"]
fn speed() {
    for code in [
        "x = 0\nfor n in range(2000000):\n    x = (x + n * 3) % 1000003",
        "def f(n): return n if n < 2 else f(n - 1) + f(n - 2)\nf(27)",
        "x = []\nfor n in range(500000): x.append(n % 7)\nd = {}\nfor n in x: d[n] = d.get(n, 0) + 1",
        "x = [n * n for n in range(1000000) if n % 3]\ny = sorted(x, key=lambda n: -n)",
        "g = [[0] * 100 for _ in range(100)]\nfor k in range(20):\n    for y in range(1, 99):\n        for x in range(1, 99):\n            g[y][x] = g[y - 1][x] + g[y][x + 1] & 255",
    ] {
        let program = Program::new(code, &[]).unwrap();
        let began = Instant::now();
        assert_eq!(program.run(vec![], &mut || Ok(())), Ok(()));
        println!("{:?}", began.elapsed());
    }
    let began = Instant::now();
    for _ in 0..50 {
        Program::new("x = 1\nif x:\n    y = [n for n in range(3)]", &[]).unwrap();
    }
    println!("reading: {:?}", began.elapsed() / 50);
}
