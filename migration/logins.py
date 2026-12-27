"""The other side of crates/secrets/tests/both.rs: the live Python app opens a file with invented logins and writes one.

    python -B migration/logins.py ROOT read FILE KEY          prints what is in it
    python -B migration/logins.py ROOT write FILE KEY SALT    keeps what comes in, as JSON

ROOT is the folder of the Python app. KEY and SALT are in hexadecimal digits, KEY is - when there is none. Only for files that the test has made.
"""

import json
import os
import sys
import tempfile
from dataclasses import asdict
from pathlib import Path

os.environ["LOCALAPPDATA"] = tempfile.gettempdir()  # the file of the user is out of reach
ROOT, WHAT, FILE, KEY, *SALT = sys.argv[1:]
sys.path.insert(0, ROOT)
from ffdrive import vault  # noqa: E402

key = b"" if KEY == "-" else bytes.fromhex(KEY)
if WHAT == "read":
    print(json.dumps([asdict(one) for one in vault.load(Path(FILE), key)]))
else:
    vault.save(Path(FILE), [vault.Login(**one) for one in json.loads(sys.stdin.read())], key, bytes.fromhex(SALT[0]))
