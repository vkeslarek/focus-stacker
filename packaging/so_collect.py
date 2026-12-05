#!/usr/bin/env python3
"""Collect the shared libraries a Linux executable needs, from its `ldd` closure.

    so_collect.py collect <exe> <out-folder> <allowlist> [--list <file>]
    so_collect.py check <folder> <allowlist>

`collect` runs `ldd` on the executable, drops allowlisted names (the system libraries), copies every
other library into `<out-folder>/lib/` under its soname, fails on `not found` (naming the library) and
on a copied file with `DT_RUNPATH`, and prints `glibc floor: GLIBC_x GLIBCXX_y` from `objdump -T` over
the executable and `lib/*`. `check` re-runs `ldd` under `env -i` and fails when a non-allowlisted
library resolves outside `<folder>/lib`.
"""
import argparse
import fnmatch
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))


C_LOCALE = dict(os.environ, LC_ALL="C", LANG="C", LANGUAGE="C")


class CollectError(Exception):
    pass


# ---------------------------------------------------------------- pure parsing

def parse_allowlist(text):
    """One name or glob per line; `#` starts a comment. Sonames are case-sensitive (libGL* is not libglib*)."""
    return [line.split("#", 1)[0].strip() for line in text.splitlines() if line.split("#", 1)[0].strip()]


def is_allowed(name, allow):
    return any(fnmatch.fnmatchcase(name, pat) for pat in allow)


_NOT_FOUND = re.compile(r"^\s*(\S+)\s+=>\s+not found\s*$")
_RESOLVED = re.compile(r"^\s*(\S+)\s+=>\s+(\S+)\s+\(0x[0-9a-fA-F]+\)\s*$")
_VERSION = re.compile(r"\(?\b(GLIBCXX|GLIBC)_(\d+(?:\.\d+)*)\)?")


def parse_ldd(text):
    """`ldd` text (C locale) -> {name: path or None}. `None` is `not found`.

    Entries without `=>` are the vdso and the loader; both are allowlisted, so they are never copied."""
    out = {}
    for line in text.splitlines():
        m = _NOT_FOUND.match(line)
        if m:
            out[m.group(1)] = None
            continue
        m = _RESOLVED.match(line)
        if m:
            out[m.group(1)] = m.group(2)
            continue
        parts = line.split()
        if parts and parts[0].startswith("/"):
            out[os.path.basename(parts[0])] = parts[0]  # the loader, by absolute path
        elif parts:
            out[parts[0]] = parts[0]  # linux-vdso.so.1 (0x...): no file, always allowlisted
    return out


def parse_symbol_versions(text):
    """`objdump -T` text -> {'GLIBC': [...], 'GLIBCXX': [...]} of the versions the file requires.

    Only undefined symbols (`*UND*`) count: they are what the host must provide."""
    found = {"GLIBC": set(), "GLIBCXX": set()}
    for line in text.splitlines():
        if "*UND*" not in line:
            continue
        for fam, ver in _VERSION.findall(line):
            found[fam].add(tuple(int(x) for x in ver.split(".")))
    return {fam: sorted(v) for fam, v in found.items()}


def floor_of(version_texts):
    """Highest GLIBC and GLIBCXX version over several `objdump -T` texts -> (glibc, glibcxx) strings or None."""
    best = {"GLIBC": None, "GLIBCXX": None}
    for text in version_texts:
        for fam, versions in parse_symbol_versions(text).items():
            if versions and (best[fam] is None or versions[-1] > best[fam]):
                best[fam] = versions[-1]
    return tuple(".".join(map(str, best[f])) if best[f] else None for f in ("GLIBC", "GLIBCXX"))


def floor_line(glibc, glibcxx):
    return f"glibc floor: GLIBC_{glibc or 'none'} GLIBCXX_{glibcxx or 'none'}"


def has_runpath(readelf_text):
    return any("(RUNPATH)" in line for line in readelf_text.splitlines())


def plan_copies(ldd, allow):
    """Split a parsed ldd result into {soname: path} to bundle. Raises on `not found`."""
    missing = sorted(n for n, p in ldd.items() if p is None and not is_allowed(n, allow))
    if missing:
        raise CollectError(f"{missing[0]} not found" + (f" (and {len(missing) - 1} more)" if len(missing) > 1 else ""))
    return {n: p for n, p in ldd.items() if p and not is_allowed(n, allow)}


def outside_folder(ldd, allow, lib_dir):
    """Names of non-allowlisted libraries that resolve outside `lib_dir`, or are not found."""
    lib_dir = os.path.realpath(lib_dir)
    bad = []
    for name, path in ldd.items():
        if is_allowed(name, allow):
            continue
        if path is None or os.path.dirname(os.path.realpath(path)) != lib_dir:
            bad.append(f"{name} => {path or 'not found'}")
    return sorted(bad)


# ---------------------------------------------------------------- tools

def _run(cmd, env=None):
    res = subprocess.run(cmd, capture_output=True, text=True, env=env or C_LOCALE, check=False)
    return res


def ldd_text(exe, clean_env=False):
    env = {"LC_ALL": "C", "PATH": "/usr/bin:/bin"} if clean_env else None
    res = _run(["ldd", str(exe)], env)
    if res.returncode != 0 and "not a dynamic executable" in res.stderr + res.stdout:
        raise CollectError(f"{exe} is not a dynamic executable")
    return res.stdout


def objdump_text(path):
    res = _run(["objdump", "-T", str(path)])
    if res.returncode != 0:
        raise CollectError(f"objdump failed on {path}: {res.stderr.strip()}")
    return res.stdout


def readelf_text(path):
    return _run(["readelf", "-d", str(path)]).stdout


# ---------------------------------------------------------------- commands

def collect(exe, out, allow, list_file=None, ldd=ldd_text, dump=objdump_text, dyn=readelf_text):
    exe, out = Path(exe), Path(out)
    plan = plan_copies(parse_ldd(ldd(exe)), allow)
    lib = out / "lib"
    lib.mkdir(parents=True, exist_ok=True)
    for name, path in sorted(plan.items()):
        dest = lib / name
        shutil.copy(os.path.realpath(path), dest)  # the file behind the symlink chain, under the soname
        if has_runpath(dyn(dest)):
            raise CollectError(f"{name} carries DT_RUNPATH, which would override the package's RPATH")
    glibc, glibcxx = floor_of(dump(p) for p in [exe, *sorted(lib.iterdir())])
    names = sorted(plan)
    if list_file:
        Path(list_file).write_text("".join(n + "\n" for n in names))
    return names, floor_line(glibc, glibcxx)


def check(folder, allow, ldd=ldd_text):
    folder = Path(folder)
    exe = folder / "focus-stacker"
    if not exe.is_file():
        raise CollectError(f"{folder} holds no focus-stacker")
    parsed = parse_ldd(ldd(exe, clean_env=True))
    bad = outside_folder(parsed, allow, folder / "lib")
    if bad:
        raise CollectError("libraries resolved outside the package: " + "; ".join(bad))
    return sorted(n for n in parsed if not is_allowed(n, allow))


def main(argv):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = ap.add_subparsers(dest="cmd", required=True)
    c = sub.add_parser("collect")
    c.add_argument("exe")
    c.add_argument("out")
    c.add_argument("allowlist")
    c.add_argument("--list")
    k = sub.add_parser("check")
    k.add_argument("folder")
    k.add_argument("allowlist")
    args = ap.parse_args(argv)
    allow = parse_allowlist(Path(args.allowlist).read_text())
    try:
        if args.cmd == "collect":
            names, floor = collect(args.exe, args.out, allow, args.list)
            print(f"collected {len(names)} libraries into {args.out}/lib")
            print(floor)
        else:
            names = check(args.folder, allow)
            print(f"ok: {len(names)} libraries resolve inside {args.folder}/lib")
    except CollectError as e:
        print(f"so_collect: {e}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
