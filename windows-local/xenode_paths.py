"""Locate the active Windows code and the persistent installation it uses."""
from pathlib import Path

CODE = Path(__file__).resolve().parent
ROOT = CODE.parent.parent if CODE.parent.name == ".xenode-updates" else CODE
VERSION = (CODE / "xenode-version.txt").read_text(encoding="ascii").strip()
