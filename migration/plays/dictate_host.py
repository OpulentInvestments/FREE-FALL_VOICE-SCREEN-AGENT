"""Dictation through the task process: one step from its order to its result, as the desk gets it."""

import json

from plays import EDIT, browser, piece, row, win, dictate as writing, host


def do_host(p, now, **more):
    writing.wire(p, ["Meier"])
    usual = host.Desk

    class Desk(usual):
        def hears(self, words):
            what, _, text = words.partition(" ")
            if what == "words":
                self.replies["words"] = json.loads(text)
            else:
                super().hears(words)

    host.Desk = Desk
    try:
        return host.do_host(p, now, **more)
    finally:
        host.Desk = usual


def all():
    def one(title, stage, kind, focus=0, before=(), **order):
        return title, stage, "host", dict(step=dict(dict(kind=kind, arg=""), **order), focus=focus, before=list(before))

    word, web, said = writing.word, writing.web, writing.said
    yield one("write", word("I met"), "dictate", text=["Meier.", "Tomorrow."], how="heard")
    yield one("write what is being said", word("Dear Asha,\n", later=said("I will come to.", "I will come tomorrow.|", "I will come tomorrow at nine.")), "dictate", text=[], how="heard", live=True)
    yield one("stop while it is being said", word("Hello", later=[*said("my dear friend and.|", "my dear friend"), [0.2, [dict(voice="stop")]]]), "dictate", text=[], live=True)
    yield one("a password field", web("", sealed=True, name="Password"), "dictate", text=["my friend"])
    yield one("no field", word("Hello", focused=False), "dictate", text=["my friend"])
    yield one("only to look", word("Hello"), "dictate", text=[])
    yield one("into a named field", piece([win(31, "Form", "form.exe", page="home")], pages=dict(home=dict(rows=[row("Title", EDIT, 40, 60, 300, 24), row("My note", EDIT, 40, 100, 300, 24)]))), "dictate", text=["buy milk"], place="my note")
    yield one("our own window in front", piece([win(93, "Settings", "xenode.exe", pid=990), win(31, "Letter", "winword.exe", page="home")], pages=writing.page("Hello"), own=990), "dictate", focus=31, text=["my friend"])
    yield one("a small window lies over it", piece([win(70, "Film", "film.exe", rect=(100, 120, 700, 400), float=True), win(31, "Letter", "winword.exe", page="home")], pages=writing.page("Hello"), front=31), "dictate", text=["my friend"])
    yield one("replace", word("tea and tea"), "edit", act="replace", a="tea", b="milk", which="last")
    yield one("replace, and there are several", word("tea and tea"), "edit", act="replace", a="tea", b="milk")
    yield one("undo, and there is nothing", word("tea and tea"), "edit", act="undo")
    yield one("an app of the administrator", piece([win(31, "Setup", "setup.exe", page="home", elevated=True)], pages=writing.page("Hello")), "edit", act="undo")
    yield one("nothing is open", piece([], front=0), "dictate", text=["my friend"])
    yield one("Windows asks for something", word("Hello", later=[[0.0, [dict(shut=True)]]]), "dictate", before=[["wait", 0.1]], text=["my friend"])
    yield one("on a page, in the message box", piece([browser(21, ("Chat", "https://chat.example/", "home"))], pages=dict(home=dict(rows=[row("Type a message", EDIT, 40, 600, 700, 40)]))), "dictate", text=["on my way"], how="typed", look=True)
