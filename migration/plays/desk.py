"""The other end of the line in a piece: the user who speaks, and the AI with answers that were written beforehand."""

import ast
import zlib
from pathlib import Path


def task_scope(p):
    """The function of the task process, without loading all of it."""
    source = (Path(p.ROOT) / "ffdrive/host.py").read_text("utf-8")
    node = next(f for f in ast.parse(source).body if isinstance(f, ast.FunctionDef) and f.name == "task_scope")
    space = dict(L=p.launcher)
    exec(compile(ast.Module([node], []), "host", "exec"), space)
    return space["task_scope"]


ELSE = dict(see="stuck: nothing more", wish="no", scope="no", check="no: nothing of it is there", proof="ok", page="nothing", explain="It did not work.")


class Desk:
    """What the task process has in `Control`, on the clock of the stage."""

    apart = True

    def __init__(self, p, now, answers, yes=(), thinks=0.8, pace=0, first=0.3):
        self.p, self.now = p, now
        self.answers = {use: list(all_) for use, all_ in (dict(see=answers) if isinstance(answers, list) else answers).items()}
        self.yes, self.thinks, self.pace, self.first = list(yes), thinks, pace, first
        self.talking = self.speaking = False
        self.words, self.secrets, self.heard, self.early = [], [], 0, None
        self.asked, self.late = 0, {}
        p.voice.heard = self.hears

    def hears(self, words):
        what, _, text = words.partition(" ")
        if what == "stop":
            self.now.stopped = True
        elif what in ("hold", "speaks"):
            self.talking, self.speaking = True, what == "speaks" or self.speaking and self.talking
        elif what == "go":
            self.talking = self.speaking = False
        elif what == "said":
            self.words.append(text)
            self.talking = self.speaking = False
        elif what == "secret":
            self.secrets.append(dict(what=text.partition(" ")[0], text=text.partition(" ")[2], blind=True))
            self.talking = self.speaking = False

    def wait(self, seconds):
        self.p.sleep(seconds)

    def taken(self):
        words, self.words = self.words, []
        self.heard += len(words)
        return words

    def handed(self):
        found, self.secrets = self.secrets, []
        return found

    def ask(self, text, use="act", jpeg=None, effort="", timeout=110, parts=None):
        from ffdrive import eyes, router

        clock = self.p.time.monotonic
        self.asked += 1
        picture = self.p.voice.picture if jpeg else None
        told = dict(use=use, effort=effort, text=text)
        if picture:
            told["picture"] = [*picture.size, zlib.crc32(picture.convert("L").tobytes())]
        if parts:
            told["parts"] = parts
        self.p.stage("write", ["ask", told])
        self.p.stage("told", f"ask {self.asked}")
        left = self.answers.get(use) or []
        reply = left.pop(0) if left else ELSE[use]
        began, shown = clock(), 0
        while (gone := clock() - began) < self.thinks:
            if self.now.stopped:
                raise router._Stopped()
            if use == "see" and (self.words or self.secrets):
                self.late["token"] = began + self.thinks, reply
                raise eyes.Heard("token")
            size = min(len(reply), int((gone - self.first) * self.pace)) if self.pace else 0
            if size > shown and self.early:
                shown = size
                self.early(reply[:size])
            self.p.sleep(0.05)
        if self.now.stopped:
            raise router._Stopped()
        if reply.startswith("error:"):
            raise router._Unexpected(reply[6:].strip())
        return reply

    def later(self, token, timeout=6.0):
        clock = self.p.time.monotonic
        end = clock() + timeout
        there, reply = self.late.pop(token)
        while clock() < min(there, end):
            if self.now.stopped or self.words:
                return ""
            self.p.sleep(0.05)
        return reply if clock() >= there else ""

    def permit(self, what, why):
        self.p.stage("write", ["confirm", what, why])
        self.p.sleep(1.0)
        return bool(self.yes.pop(0) if self.yes else False) and not self.now.stopped


def do_work(p, now, task, answers, memo=None, ways=None, focus=0, seconds=1800, before=(), **more):
    """A whole task, from the first look to the end."""
    from ffdrive import eyes

    desk, scope = Desk(p, now, answers, **more), task_scope(p)
    for what, *args in before:
        if what == "prepare":
            eyes.prepare(now.own, *args)
        elif what == "begin":
            p.stage("write", ["begun", eyes.begin(now.own, *args[:2], lambda: len(args) > 2)])
        elif what == "wait":
            p.sleep(*args)
    if before and (there := eyes.only_that(task)):
        return there
    one = eyes.Eyes(
        now.emit, now.stop, ear=desk, scope=scope, memo=memo or {}, ask=desk.ask, confirm=desk.permit, apps=(), task=task,
        ui_pid=now.own, focus_hwnd=focus, named_apps=scope(task), **(ways or {}),
    )  # fmt: skip
    return one.work(seconds)
