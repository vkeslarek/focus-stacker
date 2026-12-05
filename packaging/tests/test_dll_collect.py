import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import dll_collect as dc  # noqa: E402


def imports_text(imports):
    """Fixture `objdump -p` text: imports = {dll: [symbols]}."""
    out = ["", "The Import Tables (interpreted .idata section contents)", ""]
    for dll, syms in imports.items():
        out += [" 000a0000\t000a1000 00000000 00000000 000a2000 000a3000", "",
                f"\tDLL Name: {dll}", "\tvma:     Ordinal  Hint  Member-Name  Bound-To"]
        out += [f"\t000a40{i:02x}  <none>  00{i:02x}  {s}" for i, s in enumerate(syms)]
        out.append("")
    return "\n".join(out)


def exports_text(symbols):
    out = ["", "There is an Export Table in x.dll", "",
           "[Ordinal/Name Pointer] Table -- Ordinal Base 1", "\t          Ordinal   Hint Name"]
    out += [f"\t[{i:4d}] +base[{i + 1:4d}]  {i:04x} {s}" for i, s in enumerate(symbols)]
    out += ["", "PE File Base Relocations (interpreted .reloc section contents)"]
    return "\n".join(out)


class DllCollectTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.lib = self.root / "bin"
        self.lib.mkdir()
        self.table = {}  # file name -> objdump text
        self.allow = dc.parse_allowlist("KERNEL32  # core\napi-ms-win-crt-*\n")

    def add(self, directory, name, imports=None, exports=None):
        path = directory / name
        path.write_bytes(b"MZ")
        self.table[name] = (imports_text(imports or {}), exports_text(exports or []))
        return path

    def dump(self, path):
        text, exp = self.table[Path(path).name]
        return text + "\n" + exp

    def test_import_closure_is_recursive_and_case_insensitive(self):
        exe = self.add(self.root, "app.exe", {"LIBA-1.DLL": ["a_fn"], "KERNEL32.dll": ["Sleep"]})
        self.add(self.lib, "liba-1.dll", {"libb-2.dll": ["b_fn"]}, ["a_fn"])
        self.add(self.lib, "LibB-2.dll", {"api-ms-win-crt-heap-l1-1-0.dll": ["malloc"]}, ["b_fn"])
        out = self.root / "out"
        lst = self.root / "shipped.txt"
        names = dc.collect(exe, out, self.allow, [self.lib], dump=self.dump, list_file=lst)
        self.assertEqual(names, ["LibB-2.dll", "liba-1.dll"])
        self.assertEqual(sorted(p.name for p in out.iterdir()), ["LibB-2.dll", "liba-1.dll"])
        self.assertEqual(lst.read_text().split(), ["LibB-2.dll", "liba-1.dll"])
        self.assertEqual(dc.parse_imports(self.table["app.exe"][0])["KERNEL32.dll"], ["Sleep"])
        # check re-walks the folder: complete, then with a stray DLL
        self.add(out, "app.exe", {"LIBA-1.DLL": ["a_fn"]})
        self.assertEqual(len(dc.check(out, self.allow, dump=self.dump)), 2)
        self.add(out, "stray.dll", {}, [])
        with self.assertRaises(dc.CollectError) as cm:
            dc.check(out, self.allow, dump=self.dump)
        self.assertIn("stray.dll", str(cm.exception))
        (out / "stray.dll").unlink()
        (out / "LibB-2.dll").unlink()
        with self.assertRaises(dc.CollectError) as cm:
            dc.check(out, self.allow, dump=self.dump)
        self.assertIn("libb-2.dll", str(cm.exception).lower())

    def test_unresolved_dll_names_importer_and_fails(self):
        exe = self.add(self.root, "app.exe", {"liba-1.dll": ["a_fn"]})
        self.add(self.lib, "liba-1.dll", {"libgone-9.dll": ["g"]}, ["a_fn"])
        with self.assertRaises(dc.CollectError) as cm:
            dc.collect(exe, self.root / "out", self.allow, [self.lib], dump=self.dump)
        msg = str(cm.exception)
        self.assertIn("libgone-9.dll", msg)
        self.assertIn("liba-1.dll", msg)

    def test_missing_exported_symbol_is_named_and_fails(self):
        exe = self.add(self.root, "app.exe", {"liba-1.dll": ["present", "absent_fn"]})
        self.add(self.lib, "liba-1.dll", {}, ["present"])
        with self.assertRaises(dc.CollectError) as cm:
            dc.collect(exe, self.root / "out", self.allow, [self.lib], dump=self.dump)
        msg = str(cm.exception)
        for part in ("app.exe", "liba-1.dll", "absent_fn"):
            self.assertIn(part, msg)

    def test_msvcrt_import_is_named_and_fails(self):
        exe = self.add(self.root, "app.exe", {"liba-1.dll": ["a"]})
        self.add(self.lib, "liba-1.dll", {"MSVCRT.dll": ["printf"]}, ["a"])
        with self.assertRaises(dc.CollectError) as cm:
            dc.collect(exe, self.root / "out", self.allow, [self.lib], dump=self.dump)
        self.assertIn("liba-1.dll", str(cm.exception))
        self.assertIn("msvcrt.dll", str(cm.exception))

    def test_allowlisted_dll_is_not_copied(self):
        exe = self.add(self.root, "app.exe", {"kernel32.DLL": ["Sleep"],
                                              "api-ms-win-crt-math-l1-1-0.dll": ["sin"]})
        out = self.root / "out"
        names = dc.collect(exe, out, self.allow, [self.lib], dump=self.dump)
        self.assertEqual(names, [])
        self.assertEqual(list(out.iterdir()), [])
        self.assertTrue(dc.is_allowed("Kernel32.dll", self.allow))
        self.assertFalse(dc.is_allowed("msvcrt.dll", self.allow))


if __name__ == "__main__":
    unittest.main()
