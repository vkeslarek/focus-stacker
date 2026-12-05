#!/usr/bin/env python3
"""Collect the DLLs a Windows executable needs, from its PE import tables.

    dll_collect.py collect <exe> <out-folder> <allowlist> --search <dir>... [--list <file>]
    dll_collect.py check <folder> <allowlist>

`collect` walks the import closure breadth-first with `x86_64-w64-mingw32ucrt-objdump -p`, resolves
each DLL name case-insensitively in the search directories, keeps allowlisted names on the system,
and copies the rest beside the .exe. It fails on an unresolved DLL (naming its importer), on an
imported symbol the resolved DLL does not export, and on any msvcrt.dll import. `check` re-walks a
folder and fails on a missing DLL or on a DLL outside the closure.
"""
import argparse
import fnmatch
import os
import re
import shutil
import subprocess
import sys
from collections import deque
from pathlib import Path

OBJDUMP = "x86_64-w64-mingw32ucrt-objdump"


class CollectError(Exception):
    pass


# ---------------------------------------------------------------- pure parsing

_DLL_NAME = re.compile(r"^\s*DLL Name:\s*(\S+)\s*$")
_IMPORT_ROW = re.compile(r"^\s*[0-9a-fA-F]+\s+(\S+)\s+([0-9a-fA-F]+)\s+(\S+)\s*$")
_EXPORT_ROW = re.compile(r"^\s*\[\s*\d+\]\s+\+base\[\s*\d+\]\s+[0-9a-fA-F]+\s+(\S+)\s*$")


def parse_imports(text):
    """`objdump -p` text -> {dll name: [imported symbol names]} in file order.

    Ordinal-only imports have no name and are skipped. Output must be in the C locale."""
    imports = {}
    current = None
    for line in text.splitlines():
        m = _DLL_NAME.match(line)
        if m:
            current = imports.setdefault(m.group(1), [])
            continue
        if current is None:
            continue
        if not line.strip():
            current = None
            continue
        m = _IMPORT_ROW.match(line)
        if m and m.group(1) == "<none>":
            current.append(m.group(3))
    return imports


def parse_exports(text):
    """`objdump -p` text -> set of exported symbol names."""
    names = set()
    in_table = False
    for line in text.splitlines():
        if "[Ordinal/Name Pointer]" in line:
            in_table = True
            continue
        if in_table:
            m = _EXPORT_ROW.match(line)
            if m:
                names.add(m.group(1))
            elif not line.strip() and names:
                in_table = False
    return names


def parse_allowlist(text):
    """One name or glob per line; `#` starts a comment. Names compare case-insensitively without `.dll`."""
    out = []
    for line in text.splitlines():
        line = line.split("#", 1)[0].strip()
        if line:
            out.append(_stem(line))
    return out


def _stem(name):
    name = name.lower()
    return name[:-4] if name.endswith(".dll") else name


def is_allowed(name, allow):
    stem = _stem(name)
    return any(fnmatch.fnmatchcase(stem, pat) for pat in allow)


# ---------------------------------------------------------------- walking

def objdump_text(path):
    env = dict(os.environ, LC_ALL="C", LANG="C", LANGUAGE="C")
    res = subprocess.run([OBJDUMP, "-p", str(path)], capture_output=True, text=True, env=env, check=False)
    if res.returncode != 0:
        raise CollectError(f"{OBJDUMP} failed on {path}: {res.stderr.strip()}")
    return res.stdout


def index_dirs(dirs):
    """lower-case file name -> path; the first directory wins."""
    found = {}
    for d in dirs:
        d = Path(d)
        if not d.is_dir():
            continue
        for p in sorted(d.iterdir()):
            if p.is_file():
                found.setdefault(p.name.lower(), p)
    return found


def walk(roots, allow, search, dump=objdump_text):
    """Breadth-first import closure. Returns {lower dll name: path} of the non-allowlisted DLLs."""
    found = index_dirs(search)
    closure = {}
    exports = {}
    queue = deque((Path(r), Path(r).name) for r in roots)
    seen_modules = {Path(r).name.lower() for r in roots}
    while queue:
        module, module_name = queue.popleft()
        for dll, symbols in parse_imports(dump(module)).items():
            low = dll.lower()
            if low == "msvcrt.dll":
                raise CollectError(f"{module_name} imports msvcrt.dll (the process must use the UCRT only)")
            if is_allowed(dll, allow):
                continue
            path = found.get(low)
            if path is None:
                raise CollectError(f"{dll} not found (imported by {module_name})")
            if low not in exports:
                exports[low] = parse_exports(dump(path))
            for sym in symbols:
                if sym not in exports[low]:
                    raise CollectError(f"{module_name} imports {sym} from {dll}, which does not export it ({path})")
            if low not in seen_modules:
                seen_modules.add(low)
                closure[low] = path
                queue.append((path, path.name))
    return closure


def collect(exe, out, allow, search, dump=objdump_text, list_file=None):
    exe, out = Path(exe), Path(out)
    closure = walk([exe], allow, search, dump)
    out.mkdir(parents=True, exist_ok=True)
    for path in closure.values():
        shutil.copy2(path, out / path.name)
    names = sorted(p.name for p in closure.values())
    if list_file:
        Path(list_file).write_text("".join(n + "\n" for n in names))
    return names


def check(folder, allow, dump=objdump_text):
    folder = Path(folder)
    exes = sorted(folder.glob("*.exe"))
    if not exes:
        raise CollectError(f"{folder} holds no .exe")
    closure = walk(exes, allow, [folder], dump)
    have = {p.name.lower() for p in folder.glob("*.dll")}
    extra = sorted(have - set(closure))
    if extra:
        raise CollectError(f"{folder} holds a DLL outside the import closure: {', '.join(extra)}")
    return sorted(p.name for p in closure.values())


def main(argv):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    c = sub.add_parser("collect")
    c.add_argument("exe")
    c.add_argument("out")
    c.add_argument("allowlist")
    c.add_argument("--search", nargs="+", required=True)
    c.add_argument("--list")
    k = sub.add_parser("check")
    k.add_argument("folder")
    k.add_argument("allowlist")
    args = ap.parse_args(argv)
    allow = parse_allowlist(Path(args.allowlist).read_text())
    try:
        if args.cmd == "collect":
            names = collect(args.exe, args.out, allow, args.search, list_file=args.list)
            print(f"collected {len(names)} DLLs into {args.out}")
        else:
            names = check(args.folder, allow)
            print(f"ok: {len(names)} DLLs match the import closure")
    except CollectError as e:
        print(f"dll_collect: {e}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
