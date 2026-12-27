"""Regression tests for the macOS patches (MAC-PATCHES.md sections 1, 2, 6).

Each test fails on upstream (release/v0.3.2 and main): the gate has no
confirm_closes switch, the command set has no quit verb, and _clean keeps
<tool_call> residue that rejected whole lines. They pass with the patches.

Run:  .venv/bin/python -m pytest tests/test_macos_patches.py -q
"""

from __future__ import annotations

import brain_host

from freefall.commands import Rejected, parse_line
from freefall.safety.gate import SafetyGate, Verdict


def _confirm() -> Verdict:
    return Verdict("confirm", "quits or closes: cmd+q", None, 0.0, "rules")


def test_confirm_closes_off_allows_close_combos_without_the_now_card(monkeypatch):
    brain_host.as_brain_host(monkeypatch, "macos")
    gate = SafetyGate(confirmations=True, confirm_closes=False, platform="macos")
    cmd = parse_line("press cmd+q")
    assert not isinstance(cmd, Rejected)
    assert gate.closes(cmd) is not None
    v = gate.ordered_verdict(cmd, _confirm())
    assert v.action == "allow"
    assert "confirm_closes off" in v.reason


def test_confirm_closes_on_still_asks_for_close_combos(monkeypatch):
    brain_host.as_brain_host(monkeypatch, "macos")
    gate = SafetyGate(confirmations=True, confirm_closes=True, platform="macos")
    cmd = parse_line("press cmd+q")
    v = gate.ordered_verdict(cmd, _confirm())
    assert v.action == "confirm"


def test_confirmations_off_keeps_asking_closes_when_confirm_closes_on(monkeypatch):
    brain_host.as_brain_host(monkeypatch, "macos")
    gate = SafetyGate(confirmations=False, confirm_closes=True, platform="macos")
    cmd = parse_line("press cmd+q")
    v = gate.ordered_verdict(cmd, Verdict("confirm", "risky", None, 0.0, "rules"))
    assert v.action == "confirm"
    assert v.reason.startswith("quits or closes")


def test_quit_verbs_parse_and_need_an_app_name():
    cmd = parse_line("quit 夸克网盘")
    assert not isinstance(cmd, Rejected)
    assert cmd.verb == "quit"
    assert cmd.args["text"] == "夸克网盘"
    bad = parse_line("quit")
    assert isinstance(bad, Rejected)
    assert "quit needs an app name" in bad.reason


def test_tool_call_residue_is_stripped_before_parsing():
    cmd = parse_line("<tool_call>press cmd+q</tool_call>")
    assert not isinstance(cmd, Rejected)
    assert cmd.verb == "press"
