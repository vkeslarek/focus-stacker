import fcntl
import hashlib
import io
import os
import sys
import tarfile
import tempfile
import tomllib
import unittest
import urllib.error
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import msys2_fetch as m  # noqa: E402

P = "mingw-w64-ucrt-x86_64-"


def desc(name, version, sha, depends=(), provides=()):
    parts = [f"%FILENAME%\n{name}-{version}-any.pkg.tar.zst", f"%NAME%\n{name}", f"%VERSION%\n{version}",
             f"%SHA256SUM%\n{sha}"]
    if depends:
        parts.append("%DEPENDS%\n" + "\n".join(depends))
    if provides:
        parts.append("%PROVIDES%\n" + "\n".join(provides))
    return "\n\n".join(parts) + "\n"


def make_db(entries):
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w") as tar:
        for name, version, sha, deps, provs in entries:
            data = desc(name, version, sha, deps, provs).encode()
            info = tarfile.TarInfo(f"{name}-{version}/desc")
            info.size = len(data)
            tar.addfile(info, io.BytesIO(data))
    return m.db_from_tar_bytes(buf.getvalue())


class Env(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        patcher = mock.patch.dict(os.environ, {
            "FOCUS_STACKER_CACHE": str(self.root / "cache"),
            "FOCUS_STACKER_BUILD_LOCK": str(self.root / "build.lock"),
        })
        patcher.start()
        self.addCleanup(patcher.stop)


class LockTests(Env):
    def test_lock_walks_depends_and_skips(self):
        db = make_db([
            (P + "app", "1.0-1", "a" * 64, [P + "lib>=2", P + "jpeg", "python"], []),
            (P + "lib", "2.1-3", "b" * 64, [P + "zlib", P + "pytool"], []),
            (P + "libjpeg-turbo", "3.0-1", "c" * 64, [], [P + "jpeg=3.0"]),
            (P + "zlib", "1.3-1", "d" * 64, [], []),
            (P + "pytool", "1-1", "e" * 64, [], []),
            (P + "unrelated", "9-1", "f" * 64, [], []),
            ("python", "3-1", "0" * 64, [], []),
        ])
        pin = self.root / "msys2.toml"
        pin.write_text('[dll."libx.dll"]\nlicense = "MIT"\n')
        names = m.lock(db, [P + "app"], [P + "pytool", "python"], pin_file=pin)
        self.assertEqual(names, sorted([P + "app", P + "lib", P + "libjpeg-turbo", P + "zlib"]))
        data = tomllib.loads(pin.read_text())
        self.assertEqual(data["package"][P + "lib"],
                         {"file": P + "lib-2.1-3-any.pkg.tar.zst", "version": "2.1-3", "sha256": "b" * 64})
        self.assertEqual(data["package"][P + "libjpeg-turbo"]["sha256"], "c" * 64)
        self.assertNotIn(P + "pytool", data["package"])
        self.assertNotIn(P + "unrelated", data["package"])
        self.assertNotIn("python", data["package"])
        self.assertEqual(data["meta"]["skip"], sorted(["python", P + "pytool"]))
        self.assertEqual(data["dll"]["libx.dll"]["license"], "MIT")

    def _db(self):
        return make_db([
            (P + "app", "1.0-1", "a" * 64, [P + "lib", "virt"], []),
            (P + "lib", "2.0-1", "b" * 64, [], []),
            (P + "other", "3.0-1", "c" * 64, [P + "dep"], []),
            (P + "dep", "1.0-1", "d" * 64, [], []),
            (P + "impl", "1.0-1", "e" * 64, [], ["virt=1"]),
        ])

    def test_partial_relock_keeps_earlier_pins_and_roots_consistent(self):
        db = self._db()
        pin = self.root / "msys2.toml"
        m.lock(db, [P + "app"], [], pin_file=pin)
        m.lock(db, [P + "other"], [], pin_file=pin)
        data = tomllib.loads(pin.read_text())
        self.assertEqual(data["meta"]["roots"], sorted([P + "app", P + "other"]))
        self.assertEqual(sorted(data["package"]),
                         sorted([P + "app", P + "lib", P + "impl", P + "other", P + "dep"]))

    def test_skip_naming_a_virtual_package_is_applied(self):
        pin = self.root / "msys2.toml"
        names = m.lock(self._db(), [P + "app"], ["virt"], pin_file=pin)
        self.assertEqual(names, sorted([P + "app", P + "lib"]))
        self.assertNotIn(P + "impl", tomllib.loads(pin.read_text())["package"])


def write_pin(root, name, payload):
    sha = hashlib.sha256(payload).hexdigest()
    pin = root / "msys2.toml"
    pin.write_text(f'[package."{name}"]\nfile = "{name}.pkg.tar.zst"\nversion = "1-1"\nsha256 = "{sha}"\n')
    return pin, sha


class FetchTests(Env):
    def test_msys2_sha_mismatch_deletes_and_names_archive(self):
        pin, _ = write_pin(self.root, "pkg-a", b"expected")

        def fake_get(url, dest):
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(b"corrupt")

        with mock.patch.object(m, "http_get", fake_get), mock.patch.object(m, "extract") as ex:
            with self.assertRaises(m.FetchError) as cm:
                m.fetch_all(pin)
        self.assertIn("pkg-a.pkg.tar.zst", str(cm.exception))
        self.assertIn("mismatch", str(cm.exception))
        self.assertFalse((m.downloads_dir() / "msys2" / "pkg-a.pkg.tar.zst").exists())
        ex.assert_not_called()

    def test_msys2_cached_package_is_skipped(self):
        pin, sha = write_pin(self.root, "pkg-a", b"payload")
        stamps = m.msys2_dir() / ".done"
        stamps.mkdir(parents=True)
        (stamps / "pkg-a").write_text(sha + "\n")
        out = io.StringIO()
        with mock.patch.object(m, "http_get") as get, mock.patch.object(m, "extract") as ex, \
                mock.patch("sys.stdout", out):
            m.fetch_all(pin)
        get.assert_not_called()
        ex.assert_not_called()
        self.assertIn("cached pkg-a", out.getvalue())

    def test_missing_msys2_pin_is_named(self):
        pin, _ = write_pin(self.root, "pkg-gone", b"payload")

        def gone(url, dest):
            raise urllib.error.HTTPError(url, 404, "Not Found", {}, None)

        with mock.patch.object(m, "http_get", gone):
            with self.assertRaises(m.FetchError) as cm:
                m.fetch_all(pin)
        self.assertIn("pkg-gone", str(cm.exception))
        self.assertIn("404", str(cm.exception))
        # the entry point turns it into exit status 1
        with mock.patch.object(m, "http_get", gone), mock.patch.object(m, "PIN_FILE", pin), \
                mock.patch("sys.stderr", io.StringIO()) as err:
            self.assertEqual(m.main([]), 1)
        self.assertIn("pkg-gone", err.getvalue())

    def test_pc_prefix_is_rewritten_to_cache(self):
        tree = m.msys2_dir()
        pcdir = tree / "ucrt64" / "lib" / "pkgconfig"
        pcdir.mkdir(parents=True)
        (pcdir / "zlib.pc").write_text(
            "prefix=/ucrt64\nlibdir=${prefix}/lib\nincludedir=/ucrt64/include\nName: zlib\n"
            "Libs: -L/ucrt64/lib -L${libdir} -lz\nCflags: -I/ucrt64/include/zlib -I${includedir}\n")
        m.rewrite_pc_prefix(tree)
        m.rewrite_pc_prefix(tree)  # idempotent
        text = (pcdir / "zlib.pc").read_text()
        want = str((tree / "ucrt64").resolve())
        self.assertIn(f"prefix={want}\n", text)
        self.assertIn(f"includedir={want}/include\n", text)
        self.assertIn(f"Libs: -L{want}/lib -L${{libdir}} -lz\n", text)
        self.assertIn(f"Cflags: -I{want}/include/zlib -I${{includedir}}\n", text)
        self.assertEqual(text.count(want), 4)
        self.assertNotIn("=/ucrt64", text)

    def test_msys2_fetch_holds_lock(self):
        pin, sha = write_pin(self.root, "pkg-a", b"payload")
        seen = {}

        def fake_get(url, dest):
            with open(os.environ["FOCUS_STACKER_BUILD_LOCK"], "a") as other:
                try:
                    fcntl.flock(other, fcntl.LOCK_EX | fcntl.LOCK_NB)
                    seen["held"] = False
                except BlockingIOError:
                    seen["held"] = True
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(b"payload")

        with mock.patch.object(m, "http_get", fake_get), mock.patch.object(m, "extract"), \
                mock.patch.object(m, "PIN_FILE", pin):
            self.assertEqual(m.main([]), 0)
        self.assertTrue(seen["held"])


if __name__ == "__main__":
    unittest.main()
