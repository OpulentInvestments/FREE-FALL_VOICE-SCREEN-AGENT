"""The frozen baseline of the port: a hash of every live Python file.

    python -X utf8 -B migration/baseline.py write LIVE     writes baseline.json
    python -X utf8 -B migration/baseline.py check LIVE     says which files have changed since

LIVE is the folder of the Python app. It is only read.
"""

import hashlib
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
FILE = HERE / "baseline.json"
COMMIT = "5acb1a9"
BRANCH = "windows-local"


def files(live):
    for folder in ("ffdesk", "ffdrive"):
        for path in sorted((live / folder).iterdir()):
            if path.suffix in (".py", ".ps1"):
                data = path.read_bytes().replace(b"\r\n", b"\n")
                yield f"{folder}/{path.name}", dict(size=len(data), sha256=hashlib.sha256(data).hexdigest())


def main(what, live):
    now = dict(files(Path(live)))
    if what == "write":
        FILE.write_text(json.dumps(dict(commit=COMMIT, branch=BRANCH, files=now), indent=1) + "\n", "utf-8", newline="\n")
        print(len(now), "files")
        return 0
    was = json.loads(FILE.read_text("utf-8"))["files"]
    changed = [name for name in {**was, **now} if was.get(name) != now.get(name)]
    print("unchanged" if not changed else "changed: " + ", ".join(sorted(changed)))
    return 1 if changed else 0


if __name__ == "__main__":
    sys.exit(main(*sys.argv[1:3]))
