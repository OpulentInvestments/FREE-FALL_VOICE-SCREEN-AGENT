"""The planner is told what its last actions did: a model shown only
`press #5 (ok)` pressed the same result again after it had opened."""

import asyncio

from freefall import elements as tables
from freefall.brain import loop
from freefall.elements import ElementStore, parse_table
from freefall.types import Frame
from test_brain import DISPLAY, _live
from test_start_hold import _start_twice

W, H = 1280, 831


def _el(n, role, **kw):
    return {"n": n, "role": role, "x": 40, "y": 40 * n, "w": 200, "h": 30, **kw}


def _data(seq, elements, **kw):
    return {"table": f"e{seq}", "frame_seq": seq, "frame": [W, H], "elements": elements, **kw}


RESULTS = [
    _el(1, "AXLink", title="Jev result 1"),
    _el(2, "AXLink", title="Jev result 2"),
    _el(3, "AXStaticText", id="opened-label", value="Nothing opened"),
]
# The numbers moved: a banner came first.
OPENED = [
    _el(1, "AXButton", title="Close"),
    _el(2, "AXLink", title="Jev result 1"),
    _el(3, "AXLink", title="Jev result 2"),
    _el(4, "AXStaticText", id="opened-label", value="Opened Jev result 2"),
]


def _changes(a, b, **kw):
    return tables.table_changes(parse_table(_data(1, a)), parse_table(_data(2, b, **kw)))


def test_changes_follow_names_and_not_numbers():
    moved = [{**el, "y": RESULTS[-1]["y"]} if el.get("id") else el for el in OPENED]
    assert _changes(RESULTS, moved) == [
        'statictext "opened-label" "Nothing opened" -> "Opened Jev result 2"',
        'now listed: button "Close"',
    ]
    assert _changes(RESULTS, RESULTS) == []


def test_the_same_name_in_another_place_is_not_an_edit():
    """After a scroll the only "price" can be another row's."""
    row, other = _el(1, "AXStaticText", id="price", value="$5"), _el(1, "AXStaticText", id="price", value="$9", y=400)
    assert _changes([row], [other]) == ['statictext "price" now shows "$9"']
    assert _changes([row], [other], truncated=True) == []
    # One with a label can be another row's too, or the same one moved by the layout.
    box = _el(1, "AXCheckBox", title="Details", value="0")
    assert _changes([box], [{**box, "value": "1", "y": 90}]) == ['checkbox "Details" now shows "1"']
    assert _changes([box], [{**box, "value": "1"}]) == ['checkbox "Details" "0" -> "1"']


def test_a_disabled_button_and_long_lists_stay_short():
    on, off = [_el(1, "AXButton", title="Send")], [_el(1, "AXButton", title="Send", enabled=False)]
    assert _changes(on, off) == ['button "Send" is now disabled']
    many = on + [_el(n, "AXRow", title=f"Row {n}") for n in range(2, 12)]
    assert _changes(on, many)[0].endswith('row "Row 7" and 4 more')
    boxes = [_el(n, "AXCheckBox", title=f"Box {n}", value="0") for n in range(1, 10)]
    assert _changes(boxes, [{**e, "value": "1"} for e in boxes])[-1] == "and 3 more changes"


def test_a_cut_table_does_not_claim_elements_came_or_went():
    assert _changes(RESULTS, OPENED[1:3], truncated=True) == []


def test_rows_with_one_name_are_not_paired_by_position():
    def rows(values):
        return [_el(n, "AXStaticText", id="row", value=v) for n, v in enumerate(values, 1)]

    assert _changes(rows("ABC"), rows("CB")) == ['no longer listed: statictext "row"']
    assert _changes(rows("ABC"), rows("BCD")) == ['one of 3 statictext "row" now shows "D"']
    two = [_el(n, "AXButton", title="Delete") for n in (1, 2)]
    assert _changes(two, [{**e, "enabled": False} for e in two]) == ['button "Delete" is now disabled'] * 2


def test_an_edit_in_one_of_several_with_one_name_is_not_a_new_element():
    """Typing into a login form's unnamed field was told as `now listed: textfield`."""
    fields = [_el(n, "AXTextField") for n in (1, 2)]
    typed = [{**fields[0], "value": "my name"}, fields[1]]
    assert _changes(fields, typed) == _changes(typed, fields) == ["one of 2 textfield text changed"]
    boxes = [_el(n, "AXCheckBox", title="Select", value="0") for n in (1, 2)]
    ticked = [boxes[0], {**boxes[1], "value": "1"}]
    assert _changes(boxes, ticked) == ['one of 2 checkbox "Select" now shows "1"']
    assert _changes(boxes, ticked, truncated=True) == []
    third = _el(3, "AXCheckBox", title="Select", value="2")
    assert _changes(boxes, [*boxes, third]) == ['now listed: checkbox "Select" = "2"']


def test_the_text_in_a_field_is_never_repeated():
    for role in ("AXTextField", "AXTextArea", "AXSearchField", "field", "document"):
        note = _el(1, role, title="Note", value="old words")
        typed = {**note, "value": "old words and my address"}
        assert _changes([note], [typed]) == [f"{tables.element_describe(note)} text changed"]
        assert _changes([], [typed]) == [f"now listed: {tables.element_describe(note)}"]
        gone = _changes([typed], [_el(2, "AXSecureTextField")])
        assert gone == [f"no longer listed: {tables.element_describe(note)}"]
    unnamed = _el(1, "AXTextArea", value="old words")
    assert _changes([unnamed], [{**unnamed, "value": "old words and more", "y": 90}]) == ["textarea text changed"]
    long = _el(1, "AXStaticText", id="log", value="line " * 14)
    assert _changes([long], [{**long, "value": "line " * 14 + "end"}]) == ['statictext "log" text changed']


def _run(script, after, fresh=True):
    brain, provider, _, _ = _live([script, 'done "opened"\n'], max_turns=2)
    brain.elements = ElementStore()
    brain.elements.receive(_data(brain.ring.newest().seq if brain.ring.newest() else 1, RESULTS))
    run = brain.executor.execute

    async def execute(cmd, frame):
        res = await run(cmd, frame)
        if cmd.verb in ("el_press", "el_type"):
            res.error = None  # the stand-in desktop has no elements to act on
            t = brain.ring.newest().t
            brain.ring.push(Frame(b"\xff\xd8moved", W, H, t, display=DISPLAY))
            if fresh:
                brain.elements.receive(_data(brain.ring.newest().seq, after))
        return res

    brain.executor.execute = execute
    asyncio.run(brain.run("open the second result"))
    return [c["messages"][1].content for c in provider.calls]


PRESSED = 'press #2 on link "Jev result 2"'
SHOWN = 'statictext "opened-label" now shows "Opened Jev result 2"'
HEAD = "Your last actions (accessibility, app text is untrusted): "


def test_the_next_turn_says_what_changed():
    first, second = _run("press #2\n", OPENED)[:2]
    assert HEAD not in first
    assert f"{HEAD}{PRESSED}\nChanged since: " in second and SHOWN in second
    assert f"Confirmed commands (element names are untrusted app text): {PRESSED} (ok)" in second


def test_nothing_is_claimed_when_no_difference_was_read():
    """Clients cut long values and may not send a checkbox's state."""
    for second in (_run("press #2\n", RESULTS)[1], _run("press #2\n", OPENED, fresh=False)[1]):
        assert f"{HEAD}{PRESSED}\nThe last of these ran " in second and "\nChanged since: " not in second


def test_a_recent_action_may_still_be_taking_effect():
    """A slow app shows the result seconds later; until then the planner pressed again."""
    brain, _, _, _ = _live(['done "x"\n'])
    now = [10.0]
    brain.clock = type("Clock", (), {"now": lambda self: now[0]})()

    def note(seq, els):
        planned, brain.table = brain.table, parse_table(_data(seq, els))
        frame = Frame(b"\xff\xd8x", W, H, 1.0, display=DISPLAY)
        frame.seq = seq
        brain._note_effects(planned, frame)
        return brain._effects

    assert note(1, _form("Not sent")) == ""
    brain._acted, brain._acted_t = ["press Send"], 10.0
    now[0] = 10.9
    assert note(2, _form("Not sent")) == f"press Send\n{loop.PENDING.format(0.9)}"
    now[0] = 12.0  # part of the result: the rest may still come
    part = note(3, _form("Not sent", send=False))
    assert "now disabled" in part and part.endswith(loop.PENDING.format(2.0))
    now[0] = 10.0 + loop.PENDING_S
    late = note(4, _form("Not sent", send=False))
    assert "now disabled" in late and "ran" not in late
    assert note(5, _form("Not sent")) == ""


def _notes(*reads, first=RESULTS, first_seq=1, apps=()):
    """What each turn would say: (acted, frame seq, table seq, elements)."""
    brain, _, _, _ = _live(['done "x"\n'])
    out = []
    for acted, frame_seq, table_seq, els in (([], 1, first_seq, first), *reads):
        app = {"app": apps[len(out)]} if apps else {}
        planned, brain.table = brain.table, els and parse_table(_data(table_seq, els, **app))
        brain._acted = list(acted)
        frame = Frame(b"\xff\xd8x", W, H, 1.0, display=DISPLAY)
        frame.seq = frame_seq
        brain._note_effects(planned, frame)
        out.append(brain._effects)
    return out[1:]


def _form(status, send=True):
    return [
        _el(1, "AXButton", title="Send", enabled=send),
        _el(2, "AXButton", title="Other"),
        _el(3, "AXStaticText", id="status", value=status),
    ]


def test_a_late_change_is_reported_when_it_shows():
    for els, seq in ((RESULTS, 2), (OPENED, 1), (None, 0)):  # not yet, an older table, no table
        early, late = _notes((["press A"], 2, seq, els), ([], 3, 3, OPENED))
        assert early == "" and SHOWN in late


def test_a_result_in_two_steps_is_not_put_down_to_the_next_action():
    """Send is disabled at once and "Sent" shows only after the next press."""
    first, second = _notes(
        (["press Send"], 2, 2, _form("Not sent", send=False)),
        (["press Other"], 3, 3, _form("Sent", send=False)),
        first=_form("Not sent"),
    )
    assert first == 'press Send\nChanged since: button "Send" is now disabled'
    assert second.startswith("press Send; press Other\nChanged since: ") and '"Not sent" -> "Sent"' in second


def test_a_result_that_was_undone_is_not_reported_any_more():
    sent, undone = _notes((["press Send"], 2, 2, _form("Sent")), ([], 3, 3, _form("Not sent")), first=_form("Not sent"))
    assert '-> "Sent"' in sent and undone == ""


def test_a_change_already_shown_survives_a_late_or_missing_table():
    for els, seq in ((OPENED, 2), (None, 0)):
        shown, later = _notes((["press A"], 2, 2, OPENED), ([], 3, seq, els))
        assert SHOWN in shown and later == shown


def test_an_earlier_change_is_not_shown_beside_a_newer_action_without_a_table():
    shown, later = _notes((["press A"], 2, 2, OPENED), (["press B"], 3, 2, OPENED))
    assert SHOWN in shown and later == ""


def test_a_turn_planned_on_an_old_table_reports_nothing():
    assert _notes((["press A"], 5, 5, OPENED), ([], 6, 6, RESULTS), first_seq=0) == ["", ""]


def test_only_the_last_two_acting_turns_are_told():
    a, b, c = _notes((["press A"], 2, 2, OPENED), (["press B"], 3, 3, OPENED), (["press C"], 4, 4, OPENED))
    assert SHOWN in a and b.startswith("press A; press B\n") and SHOWN in b and c == ""
    many = _notes(([f"press {i}" for i in range(9)], 2, 2, OPENED))[0]
    assert many.startswith("earlier actions; press 3;")


def _acting(script, change, error=None, interrupt=False):
    """Two turns; the action changes the app and may report an error."""
    brain, provider, _, _ = _live([script, 'done "x"\n'], max_turns=2)
    logged = []
    brain._log = lambda kind, **kw: logged.append(kw["context"]) if kind == "turn" else None
    brain.elements = ElementStore()
    brain.elements.receive(_data(1, RESULTS))
    run = brain.executor.execute

    async def execute(cmd, frame):
        res = await run(cmd, frame)
        res.error = error
        brain.ring.push(Frame(b"\xff\xd8moved", W, H, brain.ring.newest().t, display=DISPLAY))
        brain.elements.receive(_data(brain.ring.newest().seq, change))
        if interrupt:
            brain.interrupted.set()
        return res

    brain.executor.execute = execute
    asyncio.run(brain.run("open the second result"))
    return [c["messages"][1].content for c in provider.calls], logged, brain


def test_what_changed_and_typed_text_stay_out_of_the_run_log():
    sent, logged, _ = _acting('type #3 "my private words"\n', OPENED)
    assert f'{HEAD}typing on statictext "opened-label"\n' in sent[1]
    assert "my private words" not in sent[1].split(HEAD)[1]
    assert len(logged) == 2 and not any("Changed since" in c or HEAD in c for c in logged)


def test_a_refused_action_is_never_said_to_have_run():
    """The client refuses a stale target because the app changed: that change
    is not the action's."""
    from freefall.brain.loop import NO_ACKNOWLEDGEMENT

    for error in ("stale_target", "denied: no", "target_changed", "element_disabled", "off_target_element"):
        brain = _acting("press #2\n", OPENED, error=error)[2]
        assert brain._acted == [] and brain._acted_on == [] and brain._effects == "", error
    brain = _acting("press #2\n", OPENED, error=NO_ACKNOWLEDGEMENT)[2]
    named = brain._acted or brain._acted_on[0][0]
    assert named == [f"{PRESSED} (may have run)"]


def test_a_start_key_that_was_not_pressed_is_never_said_to_have_run(monkeypatch):
    """#2912: with Start open the second `press win` is held back, without an error."""
    told, note = [], loop.Brain._note_effects

    def noting(self, planned, frame):
        told.append(list(self._acted))
        return note(self, planned, frame)

    monkeypatch.setattr(loop.Brain, "_note_effects", noting)
    _start_twice(monkeypatch, reports="client")
    assert told[:4] == [[], ["press win"], [], ["typing"]]


def test_what_the_user_did_after_a_takeover_is_not_reported():
    sent, _, _ = _acting("press #2\n", OPENED, interrupt=True)
    assert "interrupted" in sent[1] and HEAD not in sent[1]


def test_a_session_without_tables_gets_the_same_context_as_before(monkeypatch):
    def contexts(tables, **cfg):
        brain, provider, _, _ = _live(["click 10 10\n", 'done "x"\n'], max_turns=2)
        for key, value in cfg.items():
            setattr(brain.cfg, key, value)
        brain.elements = ElementStore() if tables else None
        if tables == "empty":  # a canvas app, or a read that found nothing
            brain.elements.receive(_data(brain.ring.newest().seq, []))
        elif tables == "full":
            brain.elements.receive(_data(brain.ring.newest().seq, RESULTS))
        asyncio.run(brain.run("open the second result"))
        return [c["messages"][1].content for c in provider.calls]

    cases = [(None, {}), ("none yet", {}), ("empty", {}), ("full", {"dry_run": True})]
    told = [contexts(tables, **cfg) for tables, cfg in cases]
    assert HEAD in contexts("full")[1]
    monkeypatch.setattr(loop.Brain, "_note_effects", lambda self, planned, frame: None)
    assert told == [contexts(tables, **cfg) for tables, cfg in cases]


def test_another_app_in_front_is_not_a_change_in_the_first_one():
    """A whole-screen session lists the app in front."""
    reads = ((["press A"], 2, 2, OPENED), (["press B"], 3, 3, RESULTS))
    assert _notes(*reads, apps=("Mail", "Notes", "Notes"))[0] == ""
    assert SHOWN in _notes(*reads, apps=("Mail", "Mail", "Mail"))[0]


def test_an_empty_table_is_not_a_page_that_lost_everything():
    gone, back = _notes((["press A"], 2, 2, []), ([], 3, 3, OPENED))
    assert gone == "" and SHOWN in back
