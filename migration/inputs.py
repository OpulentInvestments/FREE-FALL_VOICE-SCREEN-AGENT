"""What the live Python app hands to SendInput, byte for byte. Nothing is sent: python -B migration/inputs.py ROOT > migration/fixtures/inputs.json"""

import ctypes
import json
import sys

sys.path.insert(0, sys.argv[1])
from ffdrive import pointer, steps, window_actions, winutil as wu

records = []


class Quiet:
    """Everything that is asked gets an answer, and nothing is sent."""

    def SendInput(self, count, items, size):
        assert size == ctypes.sizeof(wu._INPUT) == 40
        for one in items[:count]:
            if one.type == wu.INPUT_KEYBOARD:
                records[-1]["raw"].append([1, one.ki.wVk, one.ki.wScan, one.ki.dwFlags, one.ki.time, one.ki.dwExtraInfo])
            else:
                mouse = one.mi
                records[-1]["raw"].append([0, mouse.dx, mouse.dy, mouse.mouseData, mouse.dwFlags, mouse.time, mouse.dwExtraInfo])
        return count

    def MapVirtualKeyW(self, code, how):
        return code * 7

    def GetSystemMetrics(self, n):
        return self.room[n - 76]


wu.user32 = window_actions.user32 = Quiet()
wu.time.sleep = lambda seconds: None


def told(name, act, *args):
    records.append(dict(what=name, args=list(args), raw=[]))
    act()


for names in ("ctrl+a", "ctrl+shift+t", "alt+f4", "win+d", "down", "insert", "menu", "ctrl+home", "shift+end", "enter", "numpad5", "pageup", "delete", "f11", "comma"):
    codes = [steps.VK.get(one) or ord(one.upper()) for one in names.split("+")]
    told("keys", lambda: wu._send([steps._key(c, False) for c in codes] + [steps._key(c, True) for c in reversed(codes)]), *codes)
for codes in ((0x12, 0x25), (0x11, 0x22), (0x11, 0x10, 0x54), (0x5B, 0x54)):
    told("shortcut", lambda: window_actions.combo(*codes), *codes)
for text, newline in (("Ab", (13,)), ("வண", (13,)), ("😀", (13,)), ("a\nb", (13,)), ("a\nb", (16, 13))):
    told("letters", lambda: [wu._send(keys) for keys in steps.letters(text, newline)], text, list(newline))
for name, act in (("left", wu.left_click), ("right", wu.right_click)):
    told(name, act)
for notches, sideways in ((1, False), (-1, False), (5, False), (-40, False), (3, True), (-2, True)):
    told("wheel", lambda: window_actions.wheel(notches, sideways), notches, sideways)
for room in ((0, 0, 2560, 1440), (-1920, -200, 4480, 1640)):
    Quiet.room = room
    for x, y in ((0, 0), (1, 1), (1279.5, 720.25), (2559, 1439), (-1919, -199), (9999, -9999), (333.3333, 777.7777)):
        told("move", lambda: wu._send([wu._move_input(x, y)]), x, y, list(room))
for how, flags in pointer.HOW.items():
    told("pointer " + how, lambda: [wu._send([pointer._mouse(flag)]) for flag in flags])
sys.stdout.reconfigure(encoding="utf-8", newline="\n")
print("[\n" + ",\n".join(json.dumps(one, ensure_ascii=False) for one in records) + "\n]")
