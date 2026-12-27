"""Runs the live Python code and writes down what its functions make of what they get. The Rust tests read that.

    PYTHON -X utf8 -B migration/record.py ROOT OUT GROUP [TEST ...]

ROOT   a copy of the Python app (ffdesk, ffdrive, tests). It is not changed, and nothing is started, shown, heard or asked.
OUT    the folder for the results
GROUP  a file in migration/groups: which functions, and more inputs for them
TEST   names of tests in ROOT/tests/benchmark. While they run, every call of these functions is noted as well.

The data folder of the user is out of reach: LOCALAPPDATA points to an empty one, and no .env file is read.
"""

import contextlib
import dataclasses
import importlib
import importlib.abc
import importlib.util
import inspect
import io
import json
import os
import re
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
EMPTY = Path(tempfile.mkdtemp(prefix="port-record-"))
os.environ.update(LOCALAPPDATA=str(EMPTY), APPDATA=str(EMPTY), QT_QPA_PLATFORM="offscreen", PYTHONIOENCODING="utf-8")
for name in [n for n in os.environ if re.search(r"KEY|TOKEN|SECRET|FREEFALL|XENODE|AZURE|FOUNDRY", n)]:
    del os.environ[name]


class Foreign(Exception):
    """A value that cannot be written down."""


def plain(value, deep=0):
    if value is None or isinstance(value, (bool, int, str)):
        return value
    if isinstance(value, float):
        return {"$float": repr(value)} if value != value or value in (float("inf"), float("-inf")) else value
    if deep > 12:
        raise Foreign
    if isinstance(value, (list, tuple)):
        return [plain(v, deep + 1) for v in value]
    if isinstance(value, (set, frozenset)):
        return {"$set": sorted((plain(v, deep + 1) for v in value), key=lambda v: json.dumps(v, sort_keys=True))}
    if isinstance(value, bytes):
        return {"$bytes": value.hex()} if len(value) < 4000 else {"$size": len(value)}
    if isinstance(value, dict):
        if all(isinstance(k, str) for k in value):
            return {k: plain(v, deep + 1) for k, v in value.items()}
        return {"$dict": [[plain(k, deep + 1), plain(v, deep + 1)] for k, v in value.items()]}
    if isinstance(value, re.Match):
        return {"$match": [value.group(), *value.groups()], "at": list(value.span())}
    if isinstance(value, re.Pattern):
        return {"$pattern": value.pattern, "flags": value.flags}
    if dataclasses.is_dataclass(value) and not isinstance(value, type):
        return {"$": type(value).__name__, **{f.name: plain(getattr(value, f.name), deep + 1) for f in dataclasses.fields(value)}}
    if isinstance(value, (type({}.keys()), type({}.values()), type({}.items()), range)) or inspect.isgenerator(value):
        return [plain(v, deep + 1) for v in value]
    if type(value).__name__ in PLAIN_CLASSES:
        return {"$": type(value).__name__, **{k: plain(v, deep + 1) for k, v in PLAIN_CLASSES[type(value).__name__](value).items()}}
    raise Foreign(type(value).__name__)


PLAIN_CLASSES = {}  # a group may add classes: name -> how one becomes a dict


class Notes:
    def __init__(self, wanted, most):
        self.wanted, self.most, self.cases, self.busy, self.left_out = wanted, most, {}, False, {}

    def add(self, name, args, result):
        """A case for something that is no function of its own, such as a pattern with a name."""
        args = plain(list(args))
        self.cases.setdefault(name, {}).setdefault(json.dumps(args, ensure_ascii=False), dict(args=args, more={}, result=plain(result)))

    def wrap(self, module, name):
        full, real = f"{module.__name__.rpartition('.')[2]}.{name}", getattr(module, name)
        kept, most = self.cases.setdefault(full, {}), self.wanted[full] or self.most
        state = STATE.get(full)

        def noted(*args, **more):
            if self.busy or len(kept) >= most:
                return real(*args, **more)
            try:
                before = plain([list(args), more] + ([state()] if state else []))
                key = json.dumps(before, ensure_ascii=False, sort_keys=True)
            except (Foreign, ValueError):
                self.left_out[full] = self.left_out.get(full, 0) + 1
                return real(*args, **more)
            try:
                result = real(*args, **more)
            except Exception as error:
                kept.setdefault(key, dict(zip(("args", "more", "state"), before), error=type(error).__name__))
                raise
            if inspect.isgenerator(result):
                result = list(result)
            with contextlib.suppress(Foreign):
                if len(key) < 60000:
                    kept.setdefault(key, dict(zip(("args", "more", "state"), before), result=plain(result)))
            return result

        noted.__wrapped__, noted.__name__, noted.__doc__ = real, name, real.__doc__
        for extra in dir(real):
            if not extra.startswith("__"):
                setattr(noted, extra, getattr(real, extra))
        setattr(module, name, noted)


STATE = {}  # a group may add: function -> what it depends on besides its arguments


class Hook(importlib.abc.MetaPathFinder, importlib.abc.Loader):
    """Wraps the functions as soon as their module is there, before another module takes them from it."""

    def __init__(self, notes, after):
        self.notes, self.after, self.inside = notes, after, set()

    def find_spec(self, name, path, target=None):
        if name.partition(".")[0] not in ("ffdrive", "ffdesk") or name in self.inside:
            return None
        self.inside.add(name)
        try:
            spec = importlib.util.find_spec(name)
        finally:
            self.inside.discard(name)
        if spec and spec.loader:
            spec.loader = Loader(spec.loader, self)
        return spec


class Loader(importlib.abc.Loader):
    def __init__(self, real, hook):
        self.real, self.hook = real, hook

    def create_module(self, spec):
        return self.real.create_module(spec)

    def exec_module(self, module):
        self.real.exec_module(module)
        short = module.__name__.rpartition(".")[2]
        for full in self.hook.notes.wanted:
            where, _, name = full.partition(".")
            if where == short and callable(one := getattr(module, name, None)) and not isinstance(one, type):
                self.hook.notes.wrap(module, name)
        if short in self.hook.after:
            self.hook.after[short](module)

    def __getattr__(self, name):
        return getattr(self.real, name)


def main(root, out, group, *tests):
    root, out = Path(root).resolve(), Path(out).resolve()
    os.chdir(root)
    sys.path[:0] = [str(root), str(root / "tests/benchmark"), str(HERE / "groups")]
    spec = importlib.util.spec_from_file_location("group", HERE / "groups" / f"{group}.py")
    wanted = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(wanted)
    PLAIN_CLASSES.update(getattr(wanted, "CLASSES", {}))
    STATE.update(getattr(wanted, "STATE", {}))
    notes = Notes(dict.fromkeys(wanted.WANTED) if isinstance(wanted.WANTED, list) else wanted.WANTED, getattr(wanted, "MOST", 1500))
    sys.meta_path.insert(0, Hook(notes, getattr(wanted, "AFTER", {})))
    before = out / f"{group}.json"
    if before.exists() and not getattr(wanted, "ANEW", True):
        return
    ran = failed = 0
    for name in tests:
        noise = io.StringIO()
        with contextlib.redirect_stdout(noise), contextlib.redirect_stderr(noise):
            suite = unittest.defaultTestLoader.loadTestsFromName(f"test_{name}")
            result = unittest.TextTestRunner(stream=noise, verbosity=0).run(suite)
        ran, failed = ran + result.testsRun, failed + len(result.failures) + len(result.errors)
    if hasattr(wanted, "more"):
        wanted.more(notes)
    out.mkdir(parents=True, exist_ok=True)
    lines = []
    for full in dict.fromkeys([*notes.wanted, *notes.cases]):
        cases = list(notes.cases.get(full, {}).values())
        for case in cases:
            if not case["more"]:
                del case["more"]
        body = ",\n".join("  " + json.dumps(case, ensure_ascii=False) for case in cases)
        lines.append(f" {json.dumps(full)}: [\n{body}\n ]")
    before.write_text("{\n" + ",\n".join(lines) + "\n}\n", "utf-8", newline="\n")
    print(f"{group}: {ran} tests ({failed} not ok here), " + ", ".join(f"{k} {len(v)}" for k, v in notes.cases.items()) + (f"; left out {notes.left_out}" if notes.left_out else ""), f"-> {before.stat().st_size // 1024} KB")
    sys.stdout.flush()
    os._exit(0)


if __name__ == "__main__":
    main(*sys.argv[1:])
