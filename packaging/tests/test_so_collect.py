import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import so_collect as sc  # noqa: E402

LDD = """\
\tlinux-vdso.so.1 (0x00007ffd0b5f5000)
\tlibraw_r.so.23 => /lib/x86_64-linux-gnu/libraw_r.so.23 (0x00007fdf85ae0000)
\tlibstdc++.so.6 => /lib/x86_64-linux-gnu/libstdc++.so.6 (0x00007fdf85800000)
\tlibc.so.6 => /lib/x86_64-linux-gnu/libc.so.6 (0x00007fdf84c00000)
\tlibvips.so.42 => /lib/x86_64-linux-gnu/libvips.so.42 (0x00007fdf85200000)
\t/lib64/ld-linux-x86-64.so.2 (0x00007fdf8ca16000)
"""
ALLOW = sc.parse_allowlist("linux-vdso.so.1\nld-linux-x86-64.so.2 # loader\nlibc.so.6\nlibstdc++.so.6\n")


def objdump(*versions):
    rows = ["", "DYNAMIC SYMBOL TABLE:"]
    for i, v in enumerate(versions):
        rows.append(f"0000000000000000      DF *UND*\t0000000000000000  ({v}) sym{i}")
    rows.append("0000000000001000 g    DF .text\t0000000000000010  Base        defined_here")
    return "\n".join(rows)


class SoCollectTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)

    def fake_host(self, runpath=()):
        host = self.root / "host"
        host.mkdir(exist_ok=True)
        for n in ("libraw_r.so.23", "libvips.so.42"):
            (host / (n + ".1.2")).write_text(n)
            (host / n).symlink_to(n + ".1.2")  # soname is a symlink to the real file
        return host

    def test_ldd_closure_parsed(self):
        parsed = sc.parse_ldd(LDD)
        self.assertEqual(parsed["libraw_r.so.23"], "/lib/x86_64-linux-gnu/libraw_r.so.23")
        self.assertEqual(parsed["linux-vdso.so.1"], "linux-vdso.so.1")
        self.assertIn("ld-linux-x86-64.so.2", parsed)
        self.assertEqual(len(parsed), 6)

    def test_lib_dir_gets_no_allowlisted_lib_and_no_runpath(self):
        host = self.fake_host()
        ldd = LDD.replace("/lib/x86_64-linux-gnu", str(host))
        out = self.root / "out"
        names, _ = sc.collect(self.root / "exe", out, ALLOW, ldd=lambda e: ldd, dump=lambda p: objdump("GLIBC_2.2.5"),
                              dyn=lambda p: " 0x1 (NEEDED) Shared library: [libc.so.6]\n")
        self.assertEqual(sorted(p.name for p in (out / "lib").iterdir()), ["libraw_r.so.23", "libvips.so.42"])
        self.assertEqual(names, ["libraw_r.so.23", "libvips.so.42"])
        self.assertFalse((out / "lib" / "libraw_r.so.23").is_symlink())  # the file, under the soname
        with self.assertRaises(sc.CollectError) as cm:
            sc.collect(self.root / "exe", self.root / "out2", ALLOW, ldd=lambda e: ldd, dump=lambda p: objdump(),
                       dyn=lambda p: " 0x1d (RUNPATH) Library runpath: [/opt/x]\n")
        self.assertIn("RUNPATH", str(cm.exception))

    def test_allowlist_globs_are_case_sensitive(self):
        allow = sc.parse_allowlist("libGL*.so.*\n")
        self.assertTrue(sc.is_allowed("libGLX.so.0", allow))
        self.assertFalse(sc.is_allowed("libglib-2.0.so.0", allow))

    def test_not_found_is_named_and_fails(self):
        ldd = LDD + "\tlibgone.so.9 => not found\n"
        with self.assertRaises(sc.CollectError) as cm:
            sc.collect(self.root / "exe", self.root / "out", ALLOW, ldd=lambda e: ldd, dump=objdump)
        self.assertIn("libgone.so.9", str(cm.exception))

    def test_glibc_floor_is_highest_over_exe_and_libs(self):
        texts = [objdump("GLIBC_2.2.5", "GLIBC_2.34"), objdump("GLIBC_2.39", "GLIBC_2.4"), objdump("GLIBC_2.5")]
        glibc, _ = sc.floor_of(texts)
        self.assertEqual(glibc, "2.39")
        self.assertIn("GLIBC_2.39", sc.floor_line(glibc, None))

    def test_collect_floor_comes_from_a_file_in_lib_not_only_the_exe(self):
        host = self.fake_host()
        ldd = LDD.replace("/lib/x86_64-linux-gnu", str(host))
        versions = {"exe": "GLIBC_2.2.5", "libraw_r.so.23": "GLIBC_2.17", "libvips.so.42": "GLIBC_2.39"}
        names, floor = sc.collect(self.root / "exe", self.root / "out", ALLOW, ldd=lambda e: ldd,
                                  dump=lambda p: objdump(versions[Path(p).name]), dyn=lambda p: "")
        self.assertIn("GLIBC_2.39", floor)
        versions["libvips.so.42"] = "GLIBC_2.20"  # the highest now sits in another lib
        _, floor = sc.collect(self.root / "exe", self.root / "out2", ALLOW, ldd=lambda e: ldd,
                              dump=lambda p: objdump(versions[Path(p).name]), dyn=lambda p: "")
        self.assertIn("GLIBC_2.20", floor)
        self.assertNotIn("GLIBC_2.2.5", floor)

    def test_glibcxx_floor_reported(self):
        glibc, glibcxx = sc.floor_of([objdump("GLIBCXX_3.4.9", "GLIBCXX_3.4.29", "GLIBC_2.3")])
        self.assertEqual(glibcxx, "3.4.29")  # numeric, not lexical: 3.4.9 < 3.4.29
        self.assertEqual(sc.floor_line(glibc, glibcxx), "glibc floor: GLIBC_2.3 GLIBCXX_3.4.29")

    def test_check_mode_flags_lib_resolved_outside_folder(self):
        folder = self.root / "pkg"
        (folder / "lib").mkdir(parents=True)
        (folder / "focus-stacker").write_text("")
        inside = LDD.replace("/lib/x86_64-linux-gnu/libraw_r", f"{folder}/lib/libraw_r") \
                    .replace("/lib/x86_64-linux-gnu/libvips", f"{folder}/lib/libvips")
        self.assertEqual(sc.check(folder, ALLOW, ldd=lambda e, clean_env: inside), ["libraw_r.so.23", "libvips.so.42"])
        with self.assertRaises(sc.CollectError) as cm:
            sc.check(folder, ALLOW, ldd=lambda e, clean_env: LDD)
        self.assertIn("libvips.so.42", str(cm.exception))


if __name__ == "__main__":
    unittest.main()
