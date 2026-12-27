"""“Go to Reddit” while Reddit is open: the tab comes to the front, and no second one is opened. The situations of test_open_tabs.py, for the whole agent."""

from plays import BUTTON, TEXT, browser, piece, row
from plays.desk import do_work  # noqa: F401

POST = ("A riddle for today : r/puzzles", "https://www.reddit.com/r/puzzles/1", "post")
CHAT, NEWS = ("(187) WhatsApp", "https://web.whatsapp.com/", "chats"), ("News", "https://example.org/", "news")
CHESS, MOON = ("Play", "https://lichess.org/abc", "chess"), ("Moon", "https://en.wikipedia.org/wiki/Moon", "moon")
PAGES = {name: dict(rows=[row(f"Menu of {name}", BUTTON, 40, 120), row(f"Words of {name}", TEXT, 40, 200, 300)]) for name in ("post", "chats", "news", "chess", "moon", "start")}
SITES = [
    dict(url=url, title=title, page="start")
    for url, title in (
        ("https://www.reddit.com/", "Reddit"), ("https://web.whatsapp.com/", "WhatsApp"), ("https://lichess.org/", "lichess"), ("https://lichess.org/training", "Puzzles"), ("https://www.youtube.com/", "YouTube"),
        ("https://www.google.com/", "Google"), ("https://github.com/", "GitHub"), ("https://www.google.com/maps", "Google Maps"), ("https://www.wikipedia.org/", "Wikipedia"),
    )
]  # fmt: skip
CLOSE = [("News about Reddit", "https://example.org/reddit", "news"), ("YouTube Music", "https://music.youtube.com/", "news"), ("Google Maps", "https://www.google.com/maps", "news"), ("x", "https://docs.google.com/document", "news")]


def all():
    def go(title, names, *windows, task="", **more):
        names = [names] if isinstance(names, str) else names
        answers = [f"open {name}" for name in names] + ["done: It is open."]
        return title, piece(list(windows), pages=PAGES, sites=SITES, **more), "work", dict(task=task or f"Go to {names[0]}", answers=answers)

    yield go("a post on Reddit has no Reddit in its title", "reddit", browser(1, CHAT, NEWS, POST))
    yield go("the address line is late", "whatsapp", browser(1, POST, CHAT, late=0.4))
    yield go("the address line is much too late", "whatsapp", browser(1, POST, CHAT, late=4.0))
    yield go("it is in another window", "reddit", browser(1, NEWS), browser(2, ("x", "https://example.org/x", "news"), POST))
    yield go("it is in front already", "reddit", browser(1, ("Reddit", "https://www.reddit.com/", "start"), POST))
    yield go("two of them, and the last one was opened last", "reddit", browser(1, NEWS, POST, ("Reddit", "https://www.reddit.com/r/gardening", "start")))
    yield go("a window that is put away", "reddit", browser(1, NEWS, POST, minimised=True), front=0)
    yield go("two windows that are put away", "reddit", browser(1, NEWS, minimised=True), browser(2, NEWS, POST, minimised=True), front=0)
    yield go("any site by its address", ["https://lichess.org/", "wikipedia", "https://lichess.org/training"], browser(1, NEWS, CHESS, MOON))
    for name in ("reddit", "youtube", "google", "github", "google maps"):
        yield go(f"not the same site: {name}", name, browser(1, *CLOSE))
    yield go("a new tab is asked for", "reddit", browser(1, NEWS, POST), task="Open Reddit in a new tab")
    yield go("a browser that tells no addresses, and the name is there", "whatsapp", browser(1, NEWS, ("(3) WhatsApp", "https://web.whatsapp.com/", "chats"), nameless=True))
    yield go("a browser that tells no addresses", "reddit", browser(1, NEWS, ("(3) WhatsApp", "https://web.whatsapp.com/", "chats"), nameless=True))
    yield go("the name in the title was not the site", "whatsapp", browser(1, NEWS, ("How WhatsApp works", "https://example.org/whatsapp", "news"), nameless=True))
    yield go("a window that never comes to the front", "reddit", browser(1, NEWS), browser(2, NEWS, POST, stubborn=True))
    yield go("a browser that does not answer", "reddit", browser(1, NEWS, POST, silent=-1))
    yield go("the site in a country", "https://wikipedia.org/", browser(1, NEWS, MOON))
