"""Test the desktop update without Windows, network access or real releases."""
import hashlib
import io
from pathlib import Path
import runpy
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))

from ffdesk import update  # noqa: E402


def release(version, digest="a" * 64, size=123):
    return {
        "tag_name": update.PREFIX + version,
        "draft": False,
        "prerelease": False,
        "immutable": True,
        "assets": [{"name": update.ASSET, "state": "uploaded", "size": size, "digest": "sha256:" + digest}],
    }


def bundle(version, extra=None):
    output = io.BytesIO()
    with ZipFile(output, "w") as archive:
        for name in update.REQUIRED:
            archive.writestr(name, version if name == "xenode-version.txt" else "")
        if extra:
            archive.writestr(extra, "unsafe")
    return output.getvalue()


class Updates(unittest.TestCase):
    def test_only_new_stable_releases_for_this_app(self):
        unrelated = dict(release("9.0.0"), tag_name="v9.0.0")
        draft = dict(release("5.0.0"), draft=True)
        prerelease = dict(release("4.0.0"), prerelease=True)
        self.assertEqual(update.select([unrelated, draft, prerelease, release("1.2.0"), release("1.10.0")], "1.0.0").version, "1.10.0")
        self.assertIsNone(update.select([release("1.0.0"), release("0.9.0")], "1.0.0"))

    def test_refuses_mutable_release_and_unapproved_urls(self):
        with self.assertRaises(update.UpdateError):
            update.select([dict(release("2.0.0"), immutable=False)], "1.0.0")
        for url in ("http://github.com/x", "https://github.com.example/x", "https://user@github.com/x"):
            with self.assertRaises(update.UpdateError):
                update.check_url(url)

    def test_stage_and_activate_without_replacing_local_files(self):
        version = "2.0.0"
        data = bundle(version)
        newer = update.select([release(version, hashlib.sha256(data).hexdigest(), len(data))], "1.0.0")
        app = runpy.run_path(str(ROOT / "XenodeEase.pyw"))
        with TemporaryDirectory() as tmp, patch.object(update, "fetch", side_effect=lambda *_: io.BytesIO(data)):
            folder = Path(tmp)
            store = folder / ".xenode-updates"
            (folder / "xenode-version.txt").write_text("1.0.0")
            settings = folder / "desk-settings.json"
            settings.write_text('{"speech": "ta"}')
            self.assertEqual(update.stage(newer, store), version)
            self.assertEqual(update.ready(store, "1.0.0"), version)
            self.assertEqual(app["active_code"](folder), folder)
            update.activate(version, store, "1.0.0")
            self.assertEqual(app["active_code"](folder), store / version)
            self.assertEqual(settings.read_text(), '{"speech": "ta"}')
            self.assertIsNone(update.ready(store, version))
            (folder / "xenode-version.txt").write_text("2.1.0")
            self.assertEqual(app["active_code"](folder), folder)

    def test_bad_download_and_zip_leave_no_staged_code(self):
        version = "2.0.0"
        data = bundle(version, "../desk-settings.json")
        digest = hashlib.sha256(data).hexdigest()
        for proof in (digest, "a" * 64):
            newer = update.select([release(version, proof, len(data))], "1.0.0")
            with TemporaryDirectory() as tmp, patch.object(update, "fetch", return_value=io.BytesIO(data)):
                store = Path(tmp)
                with self.assertRaises(update.UpdateError):
                    update.stage(newer, store)
                self.assertEqual(list(store.iterdir()), [])


if __name__ == "__main__":
    unittest.main()
