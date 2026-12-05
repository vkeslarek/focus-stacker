import fcntl
import hashlib
import io
import os
import sys
import tarfile
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import msys2_fetch as common  # noqa: E402
import vendor as v  # noqa: E402


def make_tarball():
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w:gz") as tar:
        data = b"cmake_minimum_required(VERSION 3.5)\n"
        info = tarfile.TarInfo("lib-1.0/CMakeLists.txt")
        info.size = len(data)
        tar.addfile(info, io.BytesIO(data))
    return buf.getvalue()


class VendorTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        patcher = mock.patch.dict(os.environ, {
            "FOCUS_STACKER_CACHE": str(self.root / "cache"),
            "FOCUS_STACKER_BUILD_LOCK": str(self.root / "build.lock"),
        })
        patcher.start()
        self.addCleanup(patcher.stop)
        self.tarball = make_tarball()
        self.sha = hashlib.sha256(self.tarball).hexdigest()
        self.pin = self.root / "vendors.toml"
        self.write_pin(self.sha)

    def write_pin(self, sha):
        self.pin.write_text(
            '[lib]\nversion = "1.0"\nurl = "https://example.invalid/lib-1.0.tar.gz"\n'
            f'archive = "lib-1.0.tar.gz"\nsha256 = "{sha}"\nrecipe = "lib"\n'
            'targets = ["x86_64-pc-windows-gnu"]\n')

    def fake_get(self, payload):
        def get(url, dest):
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(payload)
        return get

    def test_sha_mismatch_deletes_and_names_archive(self):
        self.write_pin("0" * 64)
        with mock.patch.object(common, "http_get", self.fake_get(self.tarball)), \
                mock.patch.object(v, "run_recipe") as rr:
            with self.assertRaises(common.FetchError) as cm:
                v.vendor("x86_64-pc-windows-gnu", pin_file=self.pin)
        self.assertIn("lib-1.0.tar.gz", str(cm.exception))
        self.assertIn("mismatch", str(cm.exception))
        self.assertFalse((common.downloads_dir() / "lib-1.0.tar.gz").exists())
        rr.assert_not_called()

    def test_stamped_library_is_skipped(self):
        stamp = v.prefix_dir("x86_64-pc-windows-gnu") / ".done" / "lib"
        stamp.parent.mkdir(parents=True)
        stamp.write_text(self.sha + "\n")
        out = io.StringIO()
        with mock.patch.object(common, "http_get") as get, mock.patch.object(v, "run_recipe") as rr, \
                mock.patch("sys.stdout", out):
            v.vendor("x86_64-pc-windows-gnu", pin_file=self.pin)
        get.assert_not_called()
        rr.assert_not_called()
        self.assertIn("cached lib", out.getvalue())

    def test_recipe_gets_two_jobs_and_lock(self):
        seen = {}

        def recipe(path, env):
            with open(env["FOCUS_STACKER_BUILD_LOCK"], "a") as other:
                try:
                    fcntl.flock(other, fcntl.LOCK_EX | fcntl.LOCK_NB)
                    seen["held"] = False
                except BlockingIOError:
                    seen["held"] = True
            seen["env"] = env
            seen["recipe"] = path
            seen["src_has_cmake"] = (Path(env["SRC"]) / "CMakeLists.txt").exists()

        with mock.patch.object(common, "http_get", self.fake_get(self.tarball)), \
                mock.patch.object(v, "run_recipe", recipe), \
                mock.patch.object(v, "PIN_FILE", self.pin), \
                mock.patch.object(common, "fetch_all"):
            self.assertEqual(v.main(["x86_64-pc-windows-gnu"]), 0)
        self.assertTrue(seen["held"])
        self.assertEqual(seen["env"]["JOBS"], "2")
        self.assertEqual(seen["env"]["TARGET"], "x86_64-pc-windows-gnu")
        self.assertTrue(seen["env"]["PREFIX"].endswith("x86_64-pc-windows-gnu/prefix"))
        self.assertEqual(seen["recipe"].name, "lib.sh")
        self.assertTrue(seen["src_has_cmake"])
        self.assertEqual((v.prefix_dir("x86_64-pc-windows-gnu") / ".done" / "lib").read_text().strip(), self.sha)


if __name__ == "__main__":
    unittest.main()
