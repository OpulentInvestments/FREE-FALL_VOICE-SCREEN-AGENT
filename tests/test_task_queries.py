"""Task reads should skip unrelated history, and writes stay atomic."""

import sqlite3
from contextlib import closing

import pytest

from freefall.tasks import TaskStore


def test_session_notes_skip_unrelated_tasks():
    with closing(TaskStore()) as store:
        first = store.add("first")
        second = store.add("second")
        store.note_for(first.id, "first")
        for i in range(2000):
            store.note_for(second.id, str(i))
        store.note_for(None, "unassigned")

        # Interrupt a full scan well before it can visit all 2,000 unrelated rows.
        store.db.set_progress_handler(lambda: 1, 1000)
        assert store.notes(first.id) == ["first"]
        assert store.notes(second.id) == [str(i) for i in range(1990, 2000)]
        assert store.notes(second.id + 1) == []
        assert store.notes(limit=3) == ["1998", "1999", "unassigned"]


def test_summary_fetches_only_unfinished_tasks_in_id_order(tmp_path):
    with closing(TaskStore(tmp_path / "tasks.sqlite")) as store:
        finished = store.add("finished")
        queued = store.add("waiting")
        active = store.add("current", activate=True)
        store.done(finished.id)
        fetched = []

        def record_row(cursor, row):
            fetched.append(row)
            return row

        store.db.row_factory = record_row
        assert store.summary() == f"#{queued.id} [queued] waiting\n#{active.id} [active] current"
        assert len(fetched) == 2

        store.done(queued.id)
        store.done(active.id)
        fetched.clear()
        assert store.summary() == "none"
        assert not fetched


def test_failed_activation_cannot_queue_the_active_task(tmp_path):
    path = tmp_path / "tasks.sqlite"
    with closing(TaskStore(path)) as store:
        first = store.add("first")
        second = store.add("second")
        store.db.execute("""
            CREATE TRIGGER reject_activation BEFORE UPDATE OF status ON tasks
            WHEN NEW.status = 'active'
            BEGIN SELECT RAISE(ABORT, 'activation failed'); END
        """)
        with pytest.raises(sqlite3.IntegrityError, match="activation failed"):
            store.activate(second.id)
        store.note("still belongs to the first task")

    with closing(TaskStore(path)) as store:
        assert store.active() == first
        assert store.get(second.id) == second
        assert store.notes(first.id) == ["still belongs to the first task"]


@pytest.mark.parametrize("operation", ["add", "activate", "done"])
def test_failed_history_insert_rolls_back_the_task_change(tmp_path, operation):
    path = tmp_path / "tasks.sqlite"
    with closing(TaskStore(path)) as store:
        first = store.add("first")
        second = store.add("second")
        before = store.list()
        store.db.execute("""
            CREATE TRIGGER reject_history BEFORE INSERT ON history
            BEGIN SELECT RAISE(ABORT, 'history write failed'); END
        """)
        with pytest.raises(sqlite3.IntegrityError, match="history write failed"):
            match operation:
                case "add":
                    store.add("third", activate=True)
                case "activate":
                    store.activate(second.id)
                case "done":
                    store.done(first.id)
        assert not store.db.in_transaction

    with closing(TaskStore(path)) as store:
        assert store.list() == before


PASTED = "Fill this form with my resume\n\nRESUME\n" + "experience " * 400


def test_summary_keeps_each_task_to_one_short_line(tmp_path):
    with closing(TaskStore(tmp_path / "tasks.sqlite")) as store:
        current = store.add(PASTED, activate=True)
        old = store.add("\n" + PASTED)
        wide = store.add("word " * 40)
        first, second, third = store.summary(current=PASTED).splitlines()
        assert first == f"#{current.id} [active] Fill this form with my resume..."
        assert second == f"#{old.id} [queued] Fill this form with my resume..."
        title = third.removeprefix(f"#{wide.id} [queued] ")
        assert title.startswith("word word") and title.endswith("...") and len(title) <= 80


def test_summary_shows_an_active_task_whole_when_the_prompt_has_another_text(tmp_path):
    # After `task activate` the Task line still holds the request the run began
    # with, so a cut title would hide what the active task asks for.
    with closing(TaskStore(tmp_path / "tasks.sqlite")) as store:
        older = store.add(PASTED)
        store.add("new job", activate=True)
        assert "experience" not in store.summary(current="new job")
        store.activate(older.id)
        assert f"#{older.id} [active] {PASTED}" in store.summary(current="new job")


def test_summary_keeps_every_unfinished_task_resumable(tmp_path):
    # Unfinished requests stay listed on purpose (#3034): none is dropped.
    with closing(TaskStore(tmp_path / "tasks.sqlite")) as store:
        tasks = [store.add(f"task {i}\n" + PASTED) for i in range(30)]
        lines = store.summary(current=tasks[0].title).splitlines()
        assert lines == [f"#{t.id} [{t.status}] task {i}..." for i, t in enumerate(tasks)]
