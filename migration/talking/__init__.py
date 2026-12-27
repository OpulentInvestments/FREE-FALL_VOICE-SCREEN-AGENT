"""Conversations for migration/talks.py: what is said, typed and told by a task process, step by step. All of it invented.

Each file here holds some of them in its function `talks()`. `python -B migration/talks.py ROOT PACKAGES plan` plays those of plan.py.
"""

OUT = []


def talk(title, *steps, **more):
    OUT.append(dict(title=title, steps=[list(step) for step in steps], **more))


def tell(ev, **more):
    return "tell", dict(ev=ev, **more)


def result(status="done", summary="", **more):
    return tell("result", status=status, summary=summary, **more)


END, NOW = ("end", 0), ("wait", 0.0)
ASK = tell("ask", id="q1", use="see", text="In front: Notes, window \"Notes\"\nlist", effort="low")


def over(status="done", summary="", **more):
    """The task process has reported, and is gone."""
    return result(status, summary, **more), END, NOW
