import pytest

from freefall.commands import MAX_TYPE_CHARS, Command, parse_line
from freefall.providers.gemini_computer_use import action_to_lines

M = MAX_TYPE_CHARS

CASES = [
    "hi\r",
    "x" * (M - 1) + "\r",
    "x" * (M - 1) + "\rnext",
    "x" * (M - 1) + "\r\r\nnext",
    "x" * (M - 2) + "\r\r\nnext",
    "x" * (M - 1) + "\r\n\r\nnext",
    "x" + "\r\n" * 3000,
    "a" * (M - 1) + "\r\n" + "b" * (M - 2) + "\r\nend",
    "😀" * (M - 1) + "\r\nnext",
]


@pytest.mark.parametrize("text", CASES)
@pytest.mark.parametrize("action", ["type", "type_text_at"])
def test_gemini_cu_type_chunks(text, action):
    if action == "type":
        args = {"text": text, "press_enter": True}
    else:
        args = {"text": text, "press_enter": True, "x": 100, "y": 200}
    lines = action_to_lines(action, args, width=1280, height=800)

    # press_enter must remain a separate trailing command.
    assert lines and lines[-1] == "press return"
    body = lines[:-1]

    # type_text_at must start with its click command.
    if action == "type_text_at":
        assert body and body[0].startswith("click ")
        body = body[1:]

    assert body, "expected at least one type command"

    parsed = []
    for line in body:
        cmd = parse_line(line, width=1280, height=800)
        assert cmd is not None and cmd.verb == "type", line
        chunk = cmd.args["text"]
        assert 1 <= len(chunk) <= M, (len(chunk), M)
        parsed.append(chunk)

    joined = "".join(parsed)
    expected = text.replace("\r\n", "\n").replace("\r", "\n")
    assert joined == expected


@pytest.mark.parametrize("action", ["type", "type_text_at"])
@pytest.mark.parametrize("tail", ["\r\nnext", "\r\n\nnext", "\r\n", "\nnext"])
def test_issue_3301_examples(action, tail):
    text = "x" * (MAX_TYPE_CHARS - 1) + tail
    args = {"text": text, "press_enter": True}
    if action == "type_text_at":
        args.update(x=500, y=250)
    lines = action_to_lines(action, args, width=1280, height=800)
    if action == "type_text_at":
        assert lines.pop(0).startswith("click ")
    assert lines.pop() == "press return"
    chunks = []
    for line in lines:
        cmd = parse_line(line)
        assert isinstance(cmd, Command) and cmd.verb == "type"
        assert 0 < len(cmd.args["text"]) <= MAX_TYPE_CHARS
        chunks.append(cmd.args["text"])
    assert "".join(chunks) == text.replace("\r\n", "\n")
