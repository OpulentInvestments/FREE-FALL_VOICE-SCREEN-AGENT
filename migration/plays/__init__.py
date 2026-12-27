"""Pieces for the invented stage: see migration/play.py"""

BUTTON, CHECK, COMBO, EDIT, LINK, IMAGE, ROW, LIST, MENU, OPTION, SPIN, TAB, TEXT, TREE, CUSTOM, GROUP, CELL, DOC, SPLIT = (
    50000, 50002, 50003, 50004, 50005, 50006, 50007, 50008, 50011, 50013, 50016, 50019, 50020, 50024, 50025, 50026, 50029, 50030,
    50031,
)  # fmt: skip
SCREEN = [0, 0, 1280, 800]


def row(title, kind, x, y, w=120, h=30, **more):
    return dict(dict(title=title, kind=kind, rect=[x, y, w, h], enabled=True, selected=False), **more)


def win(hwnd, title, exe, rect=(0, 0, 1000, 700), **more):
    return dict(
        dict(hwnd=hwnd, title=title, exe=exe, cls="Window", pid=hwnd * 10, rect=list(rect), product=""), **more
    )


def browser(hwnd, *tabs, active=0, **more):
    """Edge with these tabs: (title, address, page)"""
    return win(
        hwnd,
        "",
        "msedge.exe",
        cls="Chrome_WidgetWin_1",
        tabs=[dict(title=t, url=u, page=p, active=n == active) for n, (t, u, p) in enumerate(tabs)],
        **more,
    )


def rule(when, *does, **more):
    return dict(when=when, do=list(does), **more)


def piece(windows, front=None, **more):
    return dict(dict(windows=windows, front=windows[0]["hwnd"] if front is None else front, cursor=[640, 400], screen=SCREEN, volume=40), **more)
