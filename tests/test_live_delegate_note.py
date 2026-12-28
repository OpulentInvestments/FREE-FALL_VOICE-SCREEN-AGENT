import asyncio
from unittest.mock import AsyncMock

from freefall.live.agent import LiveAgent


class _Tasks:
    def __init__(self, descriptions):
        self._tasks = {task_id: object() for task_id in descriptions}

    def get(self, task_id):
        return self._tasks.get(task_id)


class _Session:
    def __init__(self, descriptions):
        self.tasks = _Tasks(descriptions)
        self._descriptions = descriptions
        self.list_job = None
        self.job = None

    def describe(self, task):
        for task_id, described in self._descriptions.items():
            if self.tasks.get(task_id) is task:
                return described
        raise KeyError(task)


def _list_note(descriptions):
    session = _Session(descriptions)
    backend = AsyncMock()
    agent = LiveAgent(session, backend, None, None)
    asyncio.run(agent._watch_delegate(next(iter(descriptions)), list(descriptions)))
    backend.send_text.assert_awaited_once()
    return backend.send_text.await_args.args[0]


def test_long_note_does_not_hide_later_task_state():
    descriptions = {
        1: {"state": "done", "notes": ["finished " + "a" * 600]},
        2: {"state": "stopped", "notes": ["stopped after an error"]},
    }
    msg = _list_note(descriptions)
    assert len(msg) <= 500
    assert "#1 done" in msg
    assert "#2 stopped" in msg
    assert "finished" in msg
    assert "stopped after an error" in msg


def test_short_notes_are_sent_unchanged():
    descriptions = {
        1: {"state": "done", "notes": ["all good"]},
        2: {"state": "done", "notes": []},
    }
    msg = _list_note(descriptions)
    assert msg == (
        "[Freefall note] Delegated task list ended. "
        "#1 done: all good; #2 done"
    )