"""Which ways of the Python app no recorded piece takes: every `if`, `and`, `or` and loop that always went the same way, and every line that never ran.

    PYTHON -B migration/unseen.py play ROOT theatre.dll eyes seen-eyes.json              once for each file with pieces, or eyes:0/4 for a part
    PYTHON -B migration/unseen.py tell ROOT eyes.py,agent.py seen-eyes.json seen-more.json …

PYTHON is the bundled one (3.13). The first plays the pieces of one file and notes the ways, the second tells what is left.
"""

import dis
import importlib
import json
import runpy
import sys
import zlib
from pathlib import Path

HERE = Path(__file__).resolve().parent
LONG = {"it is waited for ever", "a command that never ends"}  # they take minutes under this watch, and show nothing new


def key(code):
    return f"{code.co_qualname}:{code.co_firstlineno}:{zlib.crc32(code.co_code)}"


def play(root, dll, name, out):
    folder = str((Path(root) / "ffdrive").resolve()).lower()
    ours, seen, ran, often = {}, {}, {}, {}
    name, _, part = name.partition(":")
    nth, _, parts = part.partition("/")
    sys.path.insert(0, str(HERE))
    pieces = importlib.import_module("plays." + name)
    every = pieces.all

    def some():
        for one in every()[int(nth or 0) :: int(parts or 1)]:
            if one[0] in LONG:
                continue
            often.clear()
            sys.monitoring.restart_events()
            yield one

    pieces.all = some
    watch = sys.monitoring
    watch.use_tool_id(3, "unseen")

    def file(code):
        if code not in ours:
            path = Path(code.co_filename)
            ours[code] = path.name if str(path.resolve().parent).lower() == folder else ""
        return ours[code]

    def branch(code, at, to):
        if not file(code):
            return watch.DISABLE
        ways = seen.setdefault((code, at), set())
        ways.add(to)
        times = often[code, at] = often.get((code, at), 0) + 1
        return watch.DISABLE if len(ways) > 1 or times > 300 else None  # enough of it for this piece

    def start(code, at):
        if file(code):
            ran.setdefault(code, set())
        return watch.DISABLE

    def line(code, number):
        if file(code):
            ran.setdefault(code, set()).add(number)
        return watch.DISABLE

    watch.register_callback(3, watch.events.BRANCH, branch)
    watch.register_callback(3, watch.events.LINE, line)
    watch.register_callback(3, watch.events.PY_START, start)
    watch.set_events(3, watch.events.BRANCH | watch.events.LINE | watch.events.PY_START)
    sys.argv = ["play.py", root, dll, name]
    try:
        runpy.run_path(str(HERE / "play.py"), run_name="__main__")
    finally:
        watch.set_events(3, 0)
        ways = {}
        for (code, at), all_ in seen.items():
            ways.setdefault(f"{file(code)}|{key(code)}", {}).setdefault(str(at), []).extend(all_)
        lines = {}
        for code, all_ in ran.items():
            lines.setdefault(f"{file(code)}|{key(code)}", []).extend(all_)
        Path(out).write_text(json.dumps(dict(ways=ways, lines=lines)), "utf-8")


def inside(code):
    yield code
    for one in code.co_consts:
        if hasattr(one, "co_code"):
            yield from inside(one)


def tell(root, files, *notes):
    ways, ran = {}, {}
    for note in notes:
        note = json.loads(Path(note).read_text("utf-8"))
        for code, all_ in note["ways"].items():
            for at, to in all_.items():
                ways.setdefault((code, int(at)), set()).update(to)
        for code, all_ in note["lines"].items():
            ran.setdefault(code, set()).update(all_)
    count = 0
    for name in files.split(","):
        path = (Path(root) / "ffdrive" / name).resolve()
        text = path.read_text("utf-8")
        lines, told = text.splitlines(), set()
        raw = [line.encode() for line in lines]
        for code in inside(compile(text, str(path), "exec")):
            mine = f"{name}|{key(code)}"
            if mine not in ran:
                told.add((code.co_firstlineno, code.co_qualname, "never called", lines[code.co_firstlineno - 1].strip()))
                continue
            for number in {at[2] for at in code.co_lines() if at[2]} - {code.co_firstlineno, *ran[mine]}:
                told.add((number, code.co_qualname, "never ran", lines[number - 1].strip()))
            for step in dis.get_instructions(code):
                if "POP_JUMP" not in step.opname and step.opname != "FOR_ITER":
                    continue
                went = ways.get((mine, step.offset), set())
                if len(went) != 1:
                    continue
                sort = "for" if step.opname == "FOR_ITER" else step.opname.removeprefix("POP_JUMP_IF_").lower()
                stays, jumps = dict(false=("true", "false"), true=("false", "true"), none=("something", "None"), not_none=("None", "something")).get(
                    sort, ("never over", "always empty")
                )
                spot = step.positions
                first = spot.lineno or step.line_number or code.co_firstlineno
                part = raw[first - 1][spot.col_offset or 0 : spot.end_col_offset if spot.end_lineno == first else None].decode(errors="replace")
                told.add((first, code.co_qualname, f"always {jumps if step.argval in went else stays}", part.strip()))
        for one in sorted(told):
            print(name, *one, sep="\t")
        count += len(told)
    print(count, "ways were not taken", file=sys.stderr)


sys.stdout.reconfigure(encoding="utf-8", newline="\n")
play(*sys.argv[2:]) if sys.argv[1] == "play" else tell(*sys.argv[2:])
