"""What the tests of the Python app ask about words, names and numbers: every call of them, none left out.

    PYTHON -X utf8 -B migration/record.py ROOT OUT rules guard onpage switching open_tabs everyday mind likeness numerals tamil offline

The result is kept whole, as migration/fixtures/more-rules.json.
"""

import importlib.util
from pathlib import Path


def group(name):
    spec = importlib.util.spec_from_file_location("group_" + name, Path(__file__).with_name(name + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


words, languages, private = map(group, ("words", "languages", "private"))
WANTED = dict.fromkeys([*words.WANTED, *languages.WANTED, *private.WANTED, "names.choose"], 100000)
AFTER = words.AFTER
STATE = {**words.STATE, "window_actions.plan": words.there}
CLASSES = dict(function=lambda one: dict(name=one.__name__))
