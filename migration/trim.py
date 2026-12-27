"""Keeps an even selection of the recorded cases, small enough for the repository.

    python -X utf8 migration/trim.py FULL [KILOBYTES per function]

FULL is the folder that record.py has written to. The selection goes to migration/fixtures. That of `said` is called more-said.json there: it asks the
same functions as the other groups. `rules` is kept whole, as more-rules.json."""

import json
import random
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent


def main(full, room="24"):
    for file in sorted(Path(full).glob("*.json")):
        if not (HERE / "groups" / file.name.replace(".json", ".py")).exists():
            continue
        whole, more = file.stem == "rules", file.stem in ("rules", "said")
        dice, lines, many = random.Random(3), [], 0
        for name, cases in json.loads(file.read_text("utf-8")).items():
            if more and not cases:
                continue
            dice.shuffle(cases)
            seen, kept, size = set(), [], 0
            # First one of each result, then the others: rare results say more than the hundredth None.
            first = [c for c in cases if (key := json.dumps(c.get("result"), sort_keys=True)[:200]) not in seen and not seen.add(key)]
            for case in [*first, *(c for c in cases if c not in first)] if len(cases) < 1500 else first + cases[:200]:
                text = json.dumps(case, ensure_ascii=False, separators=(",", ":"))
                if not whole and size + len(text) > int(room) * 1024 and len(kept) >= 6:
                    continue
                size += len(text)
                kept.append(text)
                if not whole and len(kept) >= 260:
                    break
            many += len(kept)
            lines.append(f"{json.dumps(name)}:[\n" + ",\n".join(kept) + "\n]")
        out = HERE / "fixtures" / (("more-" if more else "") + file.name)
        out.write_text("{\n" + ",\n".join(lines) + "\n}\n", "utf-8", newline="\n")
        print(file.name, many, "cases", out.stat().st_size // 1024, "KB")


main(*sys.argv[1:])
