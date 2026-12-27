"""Speaks to a whole ear process as the desk does, a tenth of a second of sound every tenth of a second, and measures how long after the last sound its
words are there. The sound comes from files, and nothing is played.

    PYTHON -X utf8 -B migration/timing.py FOLDER OUT.json N,N,… -- COMMAND …

FOLDER has 0.pcm, 1.pcm … (16 kHz, 16 bits) as crates/sound/examples/say.rs writes them. COMMAND is the ear, such as `xenode-desktop.exe --ear 0`.
"""

import array
import json
import subprocess
import sys
import threading
import time
from pathlib import Path

FRAME = 3200
at = sys.argv.index("--")
folder, out, numbers = sys.argv[1], sys.argv[2], sys.argv[3].split(",")
ear = subprocess.Popen(sys.argv[at + 1 :], stdin=subprocess.PIPE, stdout=subprocess.PIPE, creationflags=0x08000000)
heard, ready = [], threading.Event()


def listen():
    for line in ear.stdout:
        event = json.loads(line)
        heard.append((time.perf_counter(), event))
        if event["event"] in ("ready", "error"):
            ready.set()
    ready.set()


threading.Thread(target=listen, daemon=True).start()
began = time.perf_counter()
ready.wait(90)
print(f"ready after {time.perf_counter() - began:.2f} s", file=sys.stderr)
found, due = [], time.perf_counter()
for n in numbers:
    pcm = Path(folder, f"{n}.pcm").read_bytes()
    ints = array.array("h", pcm)
    voice = max(k for k, v in enumerate(ints) if abs(v) > 300) // (FRAME // 2)  # the frame with the last sound in it
    pcm = bytes(FRAME * 4) + pcm + bytes(-len(pcm) % FRAME) + bytes(FRAME * 16)
    heard.clear()
    over = 0
    for k in range(0, len(pcm), FRAME):
        due += 0.1
        time.sleep(max(0, due - time.perf_counter()))
        ear.stdin.write(pcm[k : k + FRAME])
        ear.stdin.flush()
        if k // FRAME == voice + 4:
            over = time.perf_counter()
    finals = [(when, event) for when, event in heard if event["event"] == "final"]
    found.append([n, [event["text"] for _, event in finals], [round(1000 * (when - over)) for when, _ in finals], [event["ms"] for _, event in finals]])
ear.stdin.close()
code = ear.wait(10)
Path(out).write_text(json.dumps(found, ensure_ascii=False), "utf-8")
last = sorted(one[2][-1] for one in found if one[2])
print(f"ended with {code}; {len(last)} of {len(found)} heard; after the last sound {last} ms, the middle one {last[len(last) // 2] if last else None}", file=sys.stderr)
