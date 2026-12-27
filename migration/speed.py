"""How long the two functions take that run while the user still speaks: python migration/speed.py ROOT
The same sentences go through Rust with crates/lines/examples/speed.rs."""

import json
import sys
import time
from pathlib import Path

sys.path.insert(0, sys.argv[1])
from ffdrive import listed, mind  # noqa: E402

HERE = Path(__file__).parent / "fixtures"
words, lines = (json.loads((HERE / f"{name}.json").read_text("utf-8")) for name in ("words", "lines"))
said = [one["args"][:1] for one in words["mind.tidy"] + words["mind.quick"]]
answers = [one["args"][:2] for one in lines["listed.parse"]]
for name, act, cases in (("mind.quick", mind.quick, said), ("listed.parse", listed.parse, answers)):
    for args in cases:
        act(*args)
    began, rounds = time.perf_counter(), 0
    while time.perf_counter() - began < 2:
        for args in cases:
            act(*args)
        rounds += 1
    each = (time.perf_counter() - began) * 1e6 / (rounds * len(cases))
    print(f"{name}: {each:.1f} µs for each of {len(cases)} texts, {rounds} rounds")
