"""Stable launcher for Xenode Ease, including installed desktop updates."""
import re
import runpy
import sys
from pathlib import Path


def active_code(root):
    updates = root / ".xenode-updates"
    try:
        version = (updates / "current").read_text(encoding="ascii").strip()
        if re.fullmatch(r"(?:0|[1-9][0-9]{0,5})(?:\.(?:0|[1-9][0-9]{0,5})){2}", version):
            def number(value):
                return tuple(map(int, value.split(".")))

            base = (root / "xenode-version.txt").read_text(encoding="ascii").strip()
            code = updates / version
            if number(version) > number(base) and (code / "ffdesk" / "main.py").is_file():
                return code
    except (OSError, ValueError):
        pass
    return root


if __name__ == "__main__":
    sys.dont_write_bytecode = True
    root = Path(__file__).resolve().parent
    code = root if "--base" in sys.argv else active_code(root)
    sys.path.insert(0, str(code))
    runpy.run_module("ffdesk.main", run_name="__main__", alter_sys=True)
