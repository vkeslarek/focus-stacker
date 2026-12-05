import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import notices as n  # noqa: E402


def metadata(root, tmp, crates):
    """Fixture cargo metadata: root depends on each crate; crates = {name: (license, kind)}."""
    packages = [{"id": "root", "name": root, "version": "0.1.0", "license": "LGPL-3.0-or-later",
                 "manifest_path": str(tmp / "root" / "Cargo.toml")}]
    deps = []
    for name, (lic, kind) in crates.items():
        d = tmp / name
        d.mkdir(exist_ok=True)
        (d / "LICENSE-MIT").write_text(f"MIT text of {name}\n")
        (d / "NOTICE").write_text(f"notice of {name}\n")
        (d / "src.rs").write_text("")
        packages.append({"id": name, "name": name, "version": "1.0.0", "license": lic,
                         "manifest_path": str(d / "Cargo.toml")})
        deps.append({"pkg": name, "dep_kinds": [{"kind": kind}]})
    nodes = [{"id": "root", "deps": deps}] + [{"id": c, "deps": []} for c in crates]
    return {"packages": packages, "resolve": {"nodes": nodes}, "workspace_members": ["root"]}


class NoticesTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.tmp = Path(tmp.name)
        self.msys2_root = self.tmp / "ucrt64"
        (self.msys2_root / "share/licenses/libfoo").mkdir(parents=True)
        (self.msys2_root / "share/licenses/libfoo/COPYING").write_text("LGPL text\n")
        self.msys2 = {
            "package": {"mingw-w64-ucrt-x86_64-foo": {"version": "2.3-1"},
                        "mingw-w64-ucrt-x86_64-bar": {"version": "1.0-1"}},
            "dll": {"libfoo-1.dll": {"package": "mingw-w64-ucrt-x86_64-foo", "license": "LGPL-2.1-or-later",
                                     "license_files": ["share/licenses/libfoo/COPYING"]},
                    "libbar-1.dll": {"package": "mingw-w64-ucrt-x86_64-bar", "license": "GPL-2.0-only",
                                     "license_files": []}},
        }
        self.tables = dict(linux={}, msys2=self.msys2, vendors={}, msys2_root=self.msys2_root,
                           prefix_root=self.tmp / "prefix")

    def test_or_expression_accepts_one_side(self):
        acc = n.CRATE_ACCEPTED
        self.assertTrue(n.eval_license("MIT OR Apache-2.0", acc))
        self.assertTrue(n.eval_license("GPL-2.0-only OR MIT", acc))
        self.assertTrue(n.eval_license("MIT/Apache-2.0", acc))
        self.assertTrue(n.eval_license("Apache-2.0 / MIT", acc))
        self.assertFalse(n.eval_license("GPL-2.0-only OR AGPL-3.0-only", acc))

    def test_and_expression_needs_both(self):
        acc = n.CRATE_ACCEPTED
        self.assertTrue(n.eval_license("MIT AND BSD-3-Clause", acc))
        self.assertFalse(n.eval_license("MIT AND AGPL-3.0-only", acc))
        self.assertTrue(n.eval_license("(MIT OR AGPL-3.0-only) AND ISC", acc))
        self.assertFalse(n.eval_license("(AGPL-3.0-only OR CDDL-1.0) AND ISC", acc))

    def test_unaccepted_crate_is_named_and_fails(self):
        md = metadata("stacker-ui", self.tmp, {"good": ("MIT", None), "evil": ("AGPL-3.0-only", None),
                                               "nolic": (None, None)})
        crates = n.release_crates(md)
        with self.assertRaises(n.NoticeError) as cm:
            n.check_crates(crates)
        msg = str(cm.exception)
        self.assertIn("evil", msg)
        self.assertIn("AGPL-3.0-only", msg)
        self.assertIn("nolic", msg)
        self.assertNotIn("crate good", msg)

    def test_shipped_library_without_row_or_incompatible_licence_fails(self):
        with self.assertRaises(n.NoticeError) as cm:
            n.resolve_libraries(["libmissing-9.dll"], **self.tables)
        self.assertIn("libmissing-9.dll", str(cm.exception))
        with self.assertRaises(n.NoticeError) as cm:
            n.resolve_libraries(["libbar-1.dll"], **self.tables)
        self.assertIn("libbar-1.dll", str(cm.exception))
        self.assertIn("GPL-2.0-only", str(cm.exception))
        with self.assertRaises(n.NoticeError):
            n.resolve_libraries(["LIBFOO-1.DLL", "libmissing-9.dll"], **self.tables)
        self.assertEqual(len(n.resolve_libraries(["LibFoo-1.dll"], **self.tables)), 1)

    def test_gpl2_or_later_and_gcc_runtime_exception_are_accepted(self):
        acc = n.LIB_ACCEPTED
        self.assertTrue(n.eval_license("GPL-2.0-or-later", acc))
        self.assertTrue(n.eval_license("GPL-3.0-or-later WITH GCC-exception-3.1", acc))
        self.assertTrue(n.eval_license("GPL-3.0-or-later WITH GCC-exception-3.1 AND GFDL-1.3-or-later", acc))
        self.assertFalse(n.eval_license("GPL-2.0-only", acc))
        self.assertFalse(n.eval_license("AGPL-3.0-only", acc))
        self.assertFalse(n.eval_license("CDDL-1.0", acc))

    def _write(self):
        md = metadata("stacker-ui", self.tmp, {"serde": ("MIT OR Apache-2.0", None),
                                               "devonly": ("MIT", "dev")})
        crates = n.release_crates(md)
        libs = n.resolve_libraries(["libfoo-1.dll"], **self.tables)
        out = self.tmp / "out"
        out.mkdir()
        n.write_outputs(out, crates, libs, "GPL TEXT\n", "LGPL TEXT\n")
        return out, crates

    def test_every_shipped_library_licence_included(self):
        out, crates = self._write()
        self.assertEqual([c["name"] for c in crates], ["serde"])  # dev-dependency excluded
        self.assertEqual((out / "LICENSES/libs/libfoo-1.dll/COPYING").read_text(), "LGPL text\n")
        self.assertEqual((out / "LICENSES/GPL-3.0.txt").read_text(), "GPL TEXT\n")
        self.assertTrue((out / "LICENSES/crates/serde-1.0.0/LICENSE-MIT").is_file())
        self.assertTrue((out / "LICENSES/crates/serde-1.0.0/NOTICE").is_file())

    def test_notices_file_lives_in_licenses_dir_not_the_root(self):
        out, _ = self._write()
        self.assertTrue((out / "LICENSES/THIRD-PARTY-NOTICES.txt").is_file())
        self.assertFalse((out / "THIRD-PARTY-NOTICES.txt").exists())

    def test_entry_states_version_licence_and_file(self):
        out, _ = self._write()
        text = (out / "LICENSES/THIRD-PARTY-NOTICES.txt").read_text()
        entry = text[text.index("libfoo-1.dll\n"):]
        self.assertIn("version: 2.3-1", entry)
        self.assertIn("licence: LGPL-2.1-or-later", entry)
        self.assertIn("ships as: libfoo-1.dll", entry)
        self.assertIn("replace libfoo-1.dll", entry)

    def test_notices_state_package_is_gpl3_as_a_whole(self):
        out, _ = self._write()
        text = (out / "LICENSES/THIRD-PARTY-NOTICES.txt").read_text()
        head = text[:text.index("Libraries shipped")]
        self.assertIn("package as a whole is distributed under the terms of the GNU General Public License", head)
        self.assertIn("GPL-3.0", head)
        self.assertIn("LGPL-3.0-or-later", head)


if __name__ == "__main__":
    unittest.main()
