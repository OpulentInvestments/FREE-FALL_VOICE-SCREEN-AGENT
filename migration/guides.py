"""Takes the texts that the model is told out of the live Python code, byte by byte. Months of measuring are in them.

    PYTHON -X utf8 -B migration/guides.py ROOT          writes them
    PYTHON -X utf8 -B migration/guides.py ROOT check    says whether they are still the same"""

import hashlib
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(Path(sys.argv[1]).resolve()))

from ffdrive import chessboard, eyes, listed, mind, research  # noqa: E402

# crate, file: the text in Python
GUIDES = {
    "mind": {"mind-guide": mind.GUIDE},
    "lines": {
        "guide": listed.GUIDE,
        "see": listed.SEE,
        "talk": listed.TALK,
        "see-quick": listed.quick(listed.SEE),
        "talk-quick": listed.quick(listed.TALK),
        "tool": listed.TOOL,
        "fast": listed.FAST,
        "programs": listed.PROGRAMS,
        "review": listed.REVIEW,
        "scope": listed.SCOPE,
        "wish": listed.WISH,
        "proof": listed.PROOF,
        "explain": listed.EXPLAIN,
        "hint": listed.HINT,
        "unseen": listed.UNSEEN,
        "page": research.PAGE,
        "digest": research.DIGEST,
        "compose": research.COMPOSE,
        "chess-read": chessboard.READ,
    },
}
if __name__ == "__main__":
    wrong, hashes = [], {}
    for crate, texts in GUIDES.items():
        folder = HERE / "crates" / crate / "guides"
        folder.mkdir(parents=True, exist_ok=True)
        for name, text in texts.items():
            data, file = text.encode("utf-8"), folder / f"{name}.txt"
            hashes[f"{crate}/{name}"] = dict(letters=len(text), sha256=hashlib.sha256(data).hexdigest())
            if sys.argv[2:] == ["check"]:
                if file.read_bytes() != data:
                    wrong.append(name)
            else:
                file.write_bytes(data)
    if sys.argv[2:] != ["check"]:
        (HERE / "migration/fixtures/guides.json").write_text(json.dumps(hashes, indent=1) + "\n", "utf-8", newline="\n")
    print(f"{len(hashes)} guides", "different: " + ", ".join(wrong) if wrong else "the same", {k: v["letters"] for k, v in hashes.items()})
    sys.exit(bool(wrong))
