#!/usr/bin/env python3
"""Generate the package's licence notices (PKG-30, PKG-31, PKG-33, PKG-35, PKG-44).

    notices.py <target> <shipped-list> <out-dir>

Reads `cargo metadata --filter-platform <target>` for the release graph of `stacker-ui` (normal
dependencies only), checks the crate licence expressions, looks up every shipped library in
linux-libs.toml, msys2.toml (one row per DLL) or vendors.toml, checks its licence against the
GPL-3.0-compatible list, and writes `<out-dir>/LICENSES/THIRD-PARTY-NOTICES.txt` and the licence texts beside it in `<out-dir>/LICENSES/`.
"""
import fnmatch
import json
import re
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
ROOT_CRATE = "stacker-ui"

CRATE_ACCEPTED = {
    "MIT", "Apache-2.0", "Apache-2.0 WITH LLVM-exception", "BSD-2-Clause", "BSD-3-Clause", "ISC",
    "0BSD", "Zlib", "Unicode-3.0", "Unicode-DFS-2016", "CC0-1.0", "BSL-1.0", "MPL-2.0", "OFL-1.1",
    "LGPL-3.0-or-later",
}
# Shipped libraries may also be copyleft, as long as they can join a GPL-3.0 work.
LIB_ACCEPTED = CRATE_ACCEPTED | {
    "LGPL-2.0-only", "LGPL-2.0-or-later", "LGPL-2.1-only", "LGPL-2.1-or-later", "LGPL-3.0-only",
    "GPL-2.0-or-later", "GPL-3.0-only", "GPL-3.0-or-later",
    "GPL-3.0-or-later WITH GCC-exception-3.1", "GPL-3.0-only WITH GCC-exception-3.1",
    "libtiff", "libpng-2.0", "IJG", "bzip2-1.0.6", "curl", "X11", "OLDAP-2.8",
    "Public-Domain", "FTL",  # FTL is compatible with GPL-3.0 (not with GPL-2.0-only)
    "NCSA", "HPND", "ICU", "Libpng", "BSD-1-Clause", "0BSD", "MIT-0", "Python-2.0", "CFITSIO",
    # Cyrus SASL (libsasl2, pulled in by libldap <- libcurl <- libcfitsio <- libvips): BSD-3-Clause plus
    # a clause that redistributions retain a CMU acknowledgement. GPL-3.0 section 7(b) allows terms
    # that require preserving specified reasonable legal notices, and the notices carry the text.
    "BSD-3-Clause-Attribution",
    "GFDL-1.3-or-later", "GFDL-1.2-or-later",  # documentation licences of the GCC runtime packages
}
LICENSE_FILE_RX = re.compile(r"^(licen[sc]e|copying|notice)", re.I)


class NoticeError(Exception):
    pass


# ---------------------------------------------------------------- licence expressions

def _tokens(expr):
    return re.findall(r"\(|\)|[^\s()]+", expr)


def _norm_id(tok):
    return tok[:-1] + "-or-later" if tok.endswith("+") else tok


def eval_license(expr, accepted):
    """True if the SPDX expression is accepted: OR needs one side, AND needs every side."""
    toks = _tokens(re.sub(r"\s*/\s*", " OR ", expr))  # old Cargo style: "MIT/Apache-2.0", "MIT / Apache-2.0"
    pos = 0

    def peek():
        return toks[pos] if pos < len(toks) else None

    def or_expr():
        nonlocal pos
        value = and_expr()
        while peek() == "OR":
            pos += 1
            rhs = and_expr()
            value = value or rhs
        return value

    def and_expr():
        nonlocal pos
        value = atom()
        while peek() == "AND":
            pos += 1
            rhs = atom()
            value = value and rhs
        return value

    def atom():
        nonlocal pos
        t = peek()
        if t is None:
            raise NoticeError(f"licence expression {expr!r} ends early")
        pos += 1
        if t == "(":
            value = or_expr()
            if peek() != ")":
                raise NoticeError(f"licence expression {expr!r} has an unclosed parenthesis")
            pos += 1
            return value
        lic = _norm_id(t)
        if peek() == "WITH":
            pos += 1
            exc = peek()
            pos += 1
            return f"{lic} WITH {exc}" in accepted or lic in accepted
        return lic in accepted

    if not toks:
        return False
    value = or_expr()
    if pos != len(toks):
        raise NoticeError(f"licence expression {expr!r} has trailing text at {toks[pos]!r}")
    return value


# ---------------------------------------------------------------- crates

def release_crates(metadata, root=ROOT_CRATE):
    """Packages reachable from `root` through normal dependencies, root excluded, sorted by name."""
    pkgs = {p["id"]: p for p in metadata["packages"]}
    nodes = {n["id"]: n for n in metadata["resolve"]["nodes"]}
    start = next((i for i, p in pkgs.items() if p["name"] == root), None)
    if start is None:
        raise NoticeError(f"cargo metadata has no package {root}")
    seen, stack = {start}, [start]
    while stack:
        for dep in nodes[stack.pop()]["deps"]:
            if any(k.get("kind") is None for k in dep.get("dep_kinds", [{"kind": None}])) and dep["pkg"] not in seen:
                seen.add(dep["pkg"])
                stack.append(dep["pkg"])
    seen.discard(start)
    members = set(metadata.get("workspace_members", []))
    out = []
    for i in seen:
        p = pkgs[i]
        out.append({"name": p["name"], "version": p["version"], "license": p.get("license"),
                    "dir": Path(p["manifest_path"]).parent, "license_file": p.get("license_file"),
                    "member": i in members})
    return sorted(out, key=lambda c: (c["name"], c["version"]))


def check_crates(crates):
    bad = []
    for c in crates:
        if not c["license"]:
            bad.append(f"crate {c['name']} {c['version']} declares no licence expression")
        elif not eval_license(c["license"], CRATE_ACCEPTED):
            bad.append(f"crate {c['name']} {c['version']} has licence {c['license']}, which is not accepted")
    if bad:
        raise NoticeError("\n".join(bad))


def crate_license_files(crate):
    files = []
    d = crate["dir"]
    if d.is_dir():
        files = sorted(p for p in d.iterdir() if p.is_file() and LICENSE_FILE_RX.match(p.name))
    lf = crate.get("license_file")
    if lf and (d / lf).is_file() and (d / lf) not in files:
        files.append(d / lf)
    return files


# ---------------------------------------------------------------- bundled assets

FONT_SUFFIXES = {".ttf", ".otf", ".woff", ".woff2"}
ASSET_LICENSE_RX = re.compile(r"^(licen[sc]e|copying|notice|ofl)", re.I)


def asset_licenses(crates):
    """Licence files of the fonts that workspace members compile in: [{name, license, files}], sorted.

    A font folder is a directory under `<member>/assets` that holds a font file. Its licence files are
    the files beside the fonts named LICENSE, COPYING, NOTICE or OFL. A font folder without one is an
    error (the OFL says the licence travels with the font).
    """
    out, missing = [], []
    for c in crates:
        assets = c["dir"] / "assets"
        if not c["member"] or not assets.is_dir():
            continue
        folders = sorted({p.parent for p in assets.rglob("*") if p.is_file() and p.suffix.lower() in FONT_SUFFIXES})
        for folder in folders:
            files = sorted(p for p in folder.iterdir() if p.is_file() and ASSET_LICENSE_RX.match(p.name))
            name = folder.name
            if not files:
                missing.append(f"bundled font folder {folder.relative_to(c['dir'])} of {c['name']} has no licence file")
                continue
            lic = "OFL-1.1" if any(f.name.lower().startswith("ofl") for f in files) else "see the licence file"
            out.append({"name": name, "license": lic, "files": files})
    if missing:
        raise NoticeError("\n".join(missing))
    return out


# ---------------------------------------------------------------- shipped libraries

REPO_PREFIX = "@repo/"  # a licence text kept in this repository, relative to the repository root


def _expand(base, patterns):
    out = []
    for pat in patterns:
        if pat.startswith(REPO_PREFIX):
            hits = sorted(ROOT.glob(pat[len(REPO_PREFIX):]))
            out.extend(p for p in hits if p.is_file())
            continue
        hits = sorted(base.glob(pat))
        out.extend(p for p in hits if p.is_file())
    return out


def lookup_library(name, linux, msys2, vendors, msys2_root, prefix_root):
    """The row for a shipped file: {file, version, license, files, source}, or None."""
    low = name.lower()
    for glob, row in linux.get("lib", {}).items():
        if fnmatch.fnmatchcase(name, glob):
            return {"file": name, "version": row.get("version", "?"), "license": row.get("license", ""),
                    "files": [p for p in map(Path, row.get("license_files", [])) if p.is_file()],
                    "source": f"Debian package {row.get('package', '?')}"}
    for dll, row in msys2.get("dll", {}).items():
        if dll.lower() == low:
            pkg = row.get("package", "")
            version = msys2.get("package", {}).get(pkg, {}).get("version", "?")
            return {"file": name, "version": version, "license": row.get("license", ""),
                    "files": _expand(msys2_root, row.get("license_files", [])),
                    "source": f"MSYS2 UCRT64 package {pkg.removeprefix('mingw-w64-ucrt-x86_64-')}"}
    for lib, row in vendors.items():
        if any(fnmatch.fnmatchcase(low, g.lower()) for g in row.get("dlls", [])):
            return {"file": name, "version": row.get("version", "?"), "license": row.get("license", ""),
                    "files": _expand(prefix_root, row.get("license_files", [])),
                    "source": f"{lib} {row.get('version', '?')} built from the upstream source by packaging/vendor.py"}
    return None


def resolve_libraries(shipped, **tables):
    entries, bad = [], []
    for name in shipped:
        row = lookup_library(name, **tables)
        if row is None:
            bad.append(f"shipped library {name} has no licence row")
        elif not row["license"] or not eval_license(row["license"], LIB_ACCEPTED):
            bad.append(f"shipped library {name} has licence {row['license'] or '(none)'}, "
                       "which cannot join a GPL-3.0 work")
        elif not row["files"]:
            bad.append(f"shipped library {name} has no licence text: add one under packaging/licenses/ "
                       "and list it in its row")
        else:
            entries.append(row)
    if bad:
        raise NoticeError("\n".join(bad))
    return entries


# ---------------------------------------------------------------- output

STATEMENT = (
    "Focus Stacker: third-party notices\n"
    "==================================\n\n"
    "The package as a whole is distributed under the terms of the GNU General Public License,\n"
    "version 3 (GPL-3.0; the text is in LICENSES/GPL-3.0.txt). The project's own source code is\n"
    "licensed LGPL-3.0-or-later (LICENSES/LGPL-3.0.txt) and may be combined into a GPL-3.0 work.\n"
    "The libraries and crates below keep their own licences.\n"
)


def render(crates, libs):
    out = [STATEMENT, "\nLibraries shipped in this package\n---------------------------------\n"]
    for lib in libs:
        out.append(f"\n{lib['file']}\n  version: {lib['version']}\n  licence: {lib['license']}\n"
                   f"  ships as: {lib['file']}\n  source: {lib['source']}\n")
        if "LGPL" in lib["license"]:
            out.append(f"  This library is licensed under the LGPL: you may replace {lib['file']} with a "
                       "compatible build of the same library.\n")
    assets = asset_licenses(crates)
    if assets:
        out.append("\nFonts compiled into the executable\n----------------------------------\n")
        for a in assets:
            out.append(f"\n{a['name']}\n  licence: {a['license']}\n  ships as: compiled into the executable\n"
                       f"  licence text: LICENSES/assets/{a['name']}/\n")
    out.append("\nRust crates linked into the executable\n--------------------------------------\n")
    for c in crates:
        if c["member"]:
            continue
        out.append(f"\n{c['name']} {c['version']}\n  licence: {c['license']}\n")
    return "".join(out)


def write_outputs(out_dir, crates, libs, gpl_text, lgpl_text=None):
    out_dir = Path(out_dir)
    lic = out_dir / "LICENSES"
    if lic.exists():
        shutil.rmtree(lic)
    lic.mkdir(parents=True)
    (lic / "GPL-3.0.txt").write_text(gpl_text)
    if lgpl_text:
        (lic / "LGPL-3.0.txt").write_text(lgpl_text)
    for c in crates:
        if c["member"]:
            continue
        files = crate_license_files(c)
        for f in files:
            dest = lic / "crates" / f"{c['name']}-{c['version']}"
            dest.mkdir(parents=True, exist_ok=True)
            shutil.copy(f, dest / f.name)
    for a in asset_licenses(crates):
        dest = lic / "assets" / a["name"]
        dest.mkdir(parents=True, exist_ok=True)
        for f in a["files"]:
            shutil.copy(f, dest / f.name)
    for lib in libs:
        for f in lib["files"]:
            dest = lic / "libs" / lib["file"]
            dest.mkdir(parents=True, exist_ok=True)
            shutil.copy(f, dest / f.name)
    (lic / "THIRD-PARTY-NOTICES.txt").write_text(render(crates, libs))


def load_toml(path):
    path = Path(path)
    return tomllib.loads(path.read_text()) if path.exists() else {}


def cargo_metadata(target):
    res = subprocess.run(["cargo", "metadata", "--format-version", "1", "--filter-platform", target, "--locked"],
                         cwd=ROOT, capture_output=True, text=True, check=False)
    if res.returncode != 0:
        raise NoticeError(f"cargo metadata failed: {res.stderr.strip()}")
    return json.loads(res.stdout)


def main(argv):
    if len(argv) != 3:
        print(__doc__, file=sys.stderr)
        return 2
    target, shipped_file, out_dir = argv
    sys.path.insert(0, str(HERE))
    import msys2_fetch as common
    shipped = [l.strip() for l in Path(shipped_file).read_text().splitlines() if l.strip()]
    try:
        crates = release_crates(cargo_metadata(target))
        check_crates(crates)
        asset_licenses(crates)
        libs = resolve_libraries(
            shipped, linux=load_toml(HERE / "linux-libs.toml"), msys2=load_toml(HERE / "msys2.toml"),
            vendors=load_toml(HERE / "vendors.toml"), msys2_root=common.msys2_dir() / "ucrt64",
            prefix_root=common.cache_root() / target / "prefix")
        write_outputs(out_dir, crates, libs, (ROOT / "COPYING").read_text(), (ROOT / "COPYING.LESSER").read_text())
    except NoticeError as e:
        print(f"notices: {e}", file=sys.stderr)
        return 1
    print(f"notices: {len(crates)} crates, {len(libs)} libraries -> {out_dir}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
