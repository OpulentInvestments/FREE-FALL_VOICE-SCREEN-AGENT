"""Build the source-only Windows desktop bundle. No machine data is packaged."""
import argparse
from pathlib import Path
import sys
import re
from tempfile import TemporaryDirectory
from zipfile import ZIP_DEFLATED, ZipFile

SOURCE = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(SOURCE))

from ffdesk.update import PREFIX, REQUIRED, ROOT_FILES, RUNTIME_FILES, VERSION, VERSION_PATTERN, unpack  # noqa: E402


def build(output, tag):
    if not re.fullmatch(VERSION_PATTERN, VERSION) or tag != PREFIX + VERSION:
        raise SystemExit(f"The release tag must be {PREFIX}{VERSION}.")
    names = set(ROOT_FILES | RUNTIME_FILES)
    for folder in ("ffdesk", "ffdrive"):
        names.update(p.relative_to(SOURCE).as_posix() for p in (SOURCE / folder).glob("*.py"))
    names.add("ffdrive/windows_ear.ps1")
    if not REQUIRED <= names:
        raise SystemExit("The desktop bundle is missing required files.")
    with ZipFile(output, "w", ZIP_DEFLATED) as archive:
        for name in sorted(names):
            archive.write(SOURCE / name, name)
    with TemporaryDirectory(dir=output.parent) as directory:
        unpack(output, Path(directory), VERSION)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--tag", required=True)
    args = parser.parse_args()
    build(args.output, args.tag)
