"""Download verified desktop code from immutable Xenode Ease GitHub releases."""
from dataclasses import dataclass
import hashlib
import json
from pathlib import Path
import re
import tempfile
from urllib.parse import urlsplit
from urllib.request import HTTPRedirectHandler, Request, build_opener
from zipfile import ZipFile

from xenode_paths import ROOT, VERSION

REPO = "santhoshkumar-dev/freefall-windows"
PREFIX = "xenode-ease-desktop-v"
ASSET = "xenode-ease-windows.zip"
STORE = ROOT / ".xenode-updates"
VERSION_PATTERN = r"(?:0|[1-9][0-9]{0,5})(?:\.(?:0|[1-9][0-9]{0,5})){2}"
MAX_ZIP = 16 * 1024 * 1024
MAX_EXPANDED = 32 * 1024 * 1024
ROOT_FILES = {"XenodeEase.pyw", "Start.bat", "xenode_paths.py", "xenode-version.txt"}
RUNTIME_FILES = {"Approve.py", "PanelBrain.py", "PanelHost.ps1", "fast.toml", "local.toml", "ui-mate.toml",
                 "profiles.json", "voice/speak.py"}
REQUIRED = ROOT_FILES | {"ffdesk/__init__.py", "ffdesk/main.py", "ffdesk/update.py", "ffdrive/__init__.py", "ffdrive/host.py"}
HOSTS = {"api.github.com", "github.com", "objects.githubusercontent.com", "release-assets.githubusercontent.com"}


class UpdateError(Exception):
    pass


@dataclass(frozen=True)
class Release:
    version: str
    digest: str
    size: int

    @property
    def url(self):
        return f"https://github.com/{REPO}/releases/download/{PREFIX}{self.version}/{ASSET}"


def number(version):
    return tuple(map(int, version.split(".")))


def select(releases, current):
    """Require GitHub's immutable release flag and an asset SHA-256 digest."""
    if not isinstance(releases, list):
        raise UpdateError("GitHub returned an unexpected release list.")
    found = []
    for release in releases:
        if not isinstance(release, dict) or release.get("draft") is not False or release.get("prerelease") is not False:
            continue
        tag = release.get("tag_name")
        if not isinstance(tag, str) or not tag.startswith(PREFIX):
            continue
        version = tag[len(PREFIX):]
        if not re.fullmatch(VERSION_PATTERN, version) or number(version) <= number(current):
            continue
        for asset in release.get("assets") or []:
            if not isinstance(asset, dict) or asset.get("name") != ASSET:
                continue
            digest, size = asset.get("digest"), asset.get("size")
            if (release.get("immutable") is not True or asset.get("state") != "uploaded"
                    or not isinstance(digest, str) or not re.fullmatch(r"sha256:[0-9a-f]{64}", digest)
                    or type(size) is not int or not 0 < size <= MAX_ZIP):
                raise UpdateError(f"GitHub could not verify the release for Xenode Ease {version}.")
            found.append(Release(version, digest[7:], size))
    return max(found, key=lambda release: number(release.version), default=None)


def check_url(url):
    parsed = urlsplit(url)
    if parsed.scheme != "https" or parsed.netloc.lower() not in HOSTS:
        raise UpdateError("An update request left GitHub's HTTPS release hosts.")


class GitHubRedirects(HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        check_url(newurl)
        return super().redirect_request(req, fp, code, msg, headers, newurl)


def fetch(url, accept):
    check_url(url)
    request = Request(url, headers={"Accept": accept, "User-Agent": "Xenode-Ease-update"})
    return build_opener(GitHubRedirects()).open(request, timeout=15)


def check():
    url = f"https://api.github.com/repos/{REPO}/releases?per_page=30"
    with fetch(url, "application/vnd.github+json") as response:
        raw = response.read(4 * 1024 * 1024 + 1)
    if len(raw) > 4 * 1024 * 1024:
        raise UpdateError("GitHub's release list was too large.")
    return select(json.loads(raw), VERSION)


def allowed_file(name):
    return (name in ROOT_FILES | RUNTIME_FILES
            or bool(re.fullmatch(r"(?:ffdesk|ffdrive)/(?:__init__|[a-z][a-z0-9_]*)\.(?:py|ps1)", name)))


def unpack(archive, destination, version):
    """Extract regular files into a new slot. Never write to the installation itself."""
    with ZipFile(archive) as bundle:
        entries = bundle.infolist()
        names = {entry.filename for entry in entries}
        if (len(entries) > 300 or len(names) != len(entries) or not REQUIRED <= names
                or any(not allowed_file(name) for name in names)
                or sum(entry.file_size for entry in entries) > MAX_EXPANDED):
            raise UpdateError("The release archive contains unexpected files.")
        if bundle.read("xenode-version.txt").decode("ascii").strip() != version:
            raise UpdateError("The release archive has the wrong version.")
        for entry in entries:
            output = destination / entry.filename
            output.parent.mkdir(parents=True, exist_ok=True)
            output.write_bytes(bundle.read(entry))


def mark(name, version, store):
    with tempfile.NamedTemporaryFile(mode="w", encoding="ascii", dir=store, delete=False) as stream:
        temporary = Path(stream.name)
        try:
            stream.write(version + "\n")
            stream.close()
            temporary.replace(store / name)
        finally:
            temporary.unlink(missing_ok=True)


def ready(store=STORE, current=VERSION):
    try:
        version = (store / "ready").read_text(encoding="ascii").strip()
        if (re.fullmatch(VERSION_PATTERN, version) and number(version) > number(current)
                and (store / version / "ffdesk" / "main.py").is_file()):
            return version
    except (OSError, UnicodeError):
        pass
    return None


def stage(release, store=STORE):
    store.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="download-", dir=store) as tmp:
        archive = Path(tmp) / ASSET
        digest = hashlib.sha256()
        size = 0
        with fetch(release.url, "application/octet-stream") as response, archive.open("wb") as output:
            while chunk := response.read(128 * 1024):
                size += len(chunk)
                if size > release.size:
                    raise UpdateError("The update download exceeded its expected size.")
                digest.update(chunk)
                output.write(chunk)
        if size != release.size or digest.hexdigest() != release.digest:
            raise UpdateError("The download did not match GitHub's release checksum.")
        code = Path(tmp) / "code"
        unpack(archive, code, release.version)
        target = store / release.version
        if target.exists():
            if any(not (target / item.relative_to(code)).is_file()
                   or (target / item.relative_to(code)).read_bytes() != item.read_bytes()
                   for item in code.rglob("*") if item.is_file()):
                raise UpdateError("The existing update slot differs from the verified release.")
        else:
            code.rename(target)
        mark("ready", release.version, store)
    return release.version


def activate(version, store=STORE, current=VERSION):
    if version != ready(store, current):
        raise UpdateError("The prepared update is no longer available.")
    mark("current", version, store)
