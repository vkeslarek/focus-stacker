#!/usr/bin/env python3
"""Pin, download, verify and extract the MSYS2 UCRT64 packages the Windows package ships.

    msys2_fetch.py lock <package>...   pin the packages and their runtime dependencies
    msys2_fetch.py                     download, verify and extract every pinned package

The shared helpers (cache paths, build lock, download, stamps) are reused by vendor.py.
"""
import contextlib
import fcntl
import hashlib
import os
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import urllib.error
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
PIN_FILE = HERE / "msys2.toml"
REPO = "https://repo.msys2.org/mingw/ucrt64"
TARGET = "x86_64-pc-windows-gnu"
DEFAULT_ROOTS = [
    "mingw-w64-ucrt-x86_64-libvips",
    "mingw-w64-ucrt-x86_64-libraw",
    "mingw-w64-ucrt-x86_64-glib2",
    "mingw-w64-ucrt-x86_64-gcc-libs",
    "mingw-w64-ucrt-x86_64-libwinpthread",
    "mingw-w64-ucrt-x86_64-zlib",
]


class FetchError(Exception):
    pass


def cache_root():
    return Path(os.environ.get("FOCUS_STACKER_CACHE", Path.home() / ".cache" / "focus-stacker-vendor"))


def downloads_dir():
    return cache_root() / "downloads"


def msys2_dir():
    return cache_root() / TARGET / "msys2"


def lock_path():
    return Path(os.environ.get("FOCUS_STACKER_BUILD_LOCK") or cache_root() / "build.lock")


@contextlib.contextmanager
def build_lock():
    """Hold the build lock (flock on $FOCUS_STACKER_BUILD_LOCK) for the whole run (PKG-14)."""
    path = lock_path()
    path.parent.mkdir(parents=True, exist_ok=True)
    with open(path, "a") as fh:
        fcntl.flock(fh, fcntl.LOCK_EX)
        try:
            yield
        finally:
            fcntl.flock(fh, fcntl.LOCK_UN)


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def http_get(url, dest):
    """Download `url` to `dest`. Raises urllib.error.HTTPError on a bad status."""
    dest.parent.mkdir(parents=True, exist_ok=True)
    tmp = dest.with_name(dest.name + ".part")
    with urllib.request.urlopen(url) as resp, open(tmp, "wb") as out:
        shutil.copyfileobj(resp, out)
    tmp.replace(dest)


def fetch_verified(url, dest, sha256, label):
    """Return `dest` holding the file whose SHA-256 is `sha256`, downloading only when needed.

    A mismatch deletes the file and names it (PKG-13); a 404 names the pin (spec edge case).
    """
    if dest.exists() and sha256_file(dest) == sha256:
        return dest
    if dest.exists():
        dest.unlink()
    try:
        http_get(url, dest)
    except urllib.error.HTTPError as err:
        if err.code == 404:
            raise FetchError(f"pinned file for {label} is gone from the repository (404): {url}")
        raise FetchError(f"download of {label} failed ({err.code}): {url}")
    got = sha256_file(dest)
    if got != sha256:
        dest.unlink()
        raise FetchError(f"SHA-256 mismatch for {dest.name} ({label}): pinned {sha256}, got {got}; deleted")
    return dest


def stamp_matches(stamp, sha256):
    return stamp.exists() and stamp.read_text().strip() == sha256


# ---------------------------------------------------------------- toml (the subset we write)

def _fmt(value):
    if isinstance(value, str):
        return '"' + value.replace("\\", "\\\\").replace('"', '\\"') + '"'
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, list):
        return "[" + ", ".join(_fmt(v) for v in value) + "]"
    raise TypeError(f"cannot write {value!r}")


def dump_toml(data):
    """Write a dict of top-level scalars, tables and tables of tables (two levels at most)."""
    out = []
    for key, value in data.items():
        if not isinstance(value, dict):
            out.append(f"{key} = {_fmt(value)}")
    for key, table in data.items():
        if not isinstance(table, dict):
            continue
        if table and all(isinstance(v, dict) for v in table.values()):
            for name, row in table.items():
                out.append(f'\n[{key}."{name}"]')
                out.extend(f"{k} = {_fmt(v)}" for k, v in row.items())
        else:
            out.append(f"\n[{key}]")
            out.extend(f"{k} = {_fmt(v)}" for k, v in table.items())
    return "\n".join(out) + "\n"


# ---------------------------------------------------------------- lock

def parse_desc(text):
    """Parse a pacman `desc` file into {'%NAME%': [lines]}."""
    fields, key = {}, None
    for line in text.splitlines():
        if re.fullmatch(r"%[A-Z0-9]+%", line):
            key = line
            fields[key] = []
        elif line and key:
            fields[key].append(line)
    return fields


def read_db(db_path):
    """Return {package name: desc fields} from a `ucrt64.db` (a tar, zstd-compressed)."""
    raw = subprocess.run(["zstd", "-dc", str(db_path)], check=True, capture_output=True).stdout
    return db_from_tar_bytes(raw)


def db_from_tar_bytes(raw):
    import io
    db = {}
    with tarfile.open(fileobj=io.BytesIO(raw)) as tar:
        for member in tar:
            if member.isfile() and member.name.endswith("/desc"):
                fields = parse_desc(tar.extractfile(member).read().decode())
                db[fields["%NAME%"][0]] = fields
    return db


def _dep_name(dep):
    return re.split(r"[<>=]", dep, maxsplit=1)[0]


def walk_depends(db, roots, skip):
    """Breadth-first closure of %DEPENDS% from `roots`, minus `skip`. Returns sorted package names."""
    provides = {}
    for name, fields in db.items():
        for prov in fields.get("%PROVIDES%", []):
            provides.setdefault(_dep_name(prov), name)
    chosen, queue = set(), list(roots)
    while queue:
        name = queue.pop(0)
        if name in skip:  # a skip entry may name a virtual package: test the requested name first
            continue
        name = name if name in db else provides.get(name, name)
        if name in skip or name in chosen:
            continue
        if name not in db:
            raise FetchError(f"package {name} is not in ucrt64.db")
        chosen.add(name)
        queue.extend(_dep_name(d) for d in db[name].get("%DEPENDS%", []))
    return sorted(chosen)


def lock(db, roots, skip, pin_file=None):
    """Write `msys2.toml`: one pin per package; hand-written `dll` and `source` tables stay.

    The pins cover the closure of the union of the earlier roots and `roots`, so a partial re-lock
    keeps every earlier pin and `meta.roots` always lists what the pins were walked from."""
    pin_file = pin_file or PIN_FILE
    old = tomllib.loads(pin_file.read_text()) if pin_file.exists() else {}
    all_roots = sorted(set(roots) | set(old.get("meta", {}).get("roots", [])))
    names = walk_depends(db, all_roots, set(skip))
    package = {}
    for name in names:
        f = db[name]
        package[name] = {
            "file": f["%FILENAME%"][0],
            "version": f["%VERSION%"][0],
            "sha256": f["%SHA256SUM%"][0],
        }
    meta = dict(old.get("meta", {}))
    meta["roots"] = all_roots
    meta["skip"] = sorted(set(skip))
    data = {"meta": meta, "package": package}
    for key, value in old.items():
        if key not in data:
            data[key] = value
    pin_file.write_text(dump_toml(data))
    return names


# ---------------------------------------------------------------- fetch

def rewrite_pc_prefix(tree):
    """Point `/ucrt64` in every .pc file under `tree/ucrt64` at the extracted directory (PKG-38)."""
    prefix = str((tree / "ucrt64").resolve())
    # A bare /ucrt64 path, or one right after -L or -I; an already rewritten path has a word character before it.
    rx = re.compile(r"(?:(?<=-[LI])|(?<![\w./-]))/ucrt64(?=[/\s]|$)")
    for pc in (tree / "ucrt64").rglob("*.pc"):
        text = pc.read_text()
        new = rx.sub(lambda _m: prefix, text)
        if new != text:
            pc.write_text(new)


def extract(archive, dest, name):
    """Extract one package into `dest`; keep its .PKGINFO under `dest/.pkginfo/`, drop the rest."""
    with tempfile.TemporaryDirectory(dir=dest.parent) as tmp:
        subprocess.run(["tar", "--zstd", "-xf", str(archive), "-C", tmp], check=True)
        tmp = Path(tmp)
        info = tmp / ".PKGINFO"
        if info.exists():
            (dest / ".pkginfo").mkdir(parents=True, exist_ok=True)
            shutil.copy(info, dest / ".pkginfo" / name)
        tree = tmp / "ucrt64"
        if tree.exists():
            shutil.copytree(tree, dest / "ucrt64", dirs_exist_ok=True, symlinks=True)


def fetch_all(pin_file=None):
    pin_file = pin_file or PIN_FILE
    pins = tomllib.loads(pin_file.read_text()).get("package", {})
    if not pins:
        raise FetchError(f"{pin_file} pins no package; run `msys2_fetch.py lock` first")
    dest = msys2_dir()
    stamps = dest / ".done"
    stamps.mkdir(parents=True, exist_ok=True)
    for name, pin in pins.items():
        if stamp_matches(stamps / name, pin["sha256"]):
            print(f"cached {name}")
            continue
        archive = fetch_verified(
            f"{REPO}/{pin['file']}", downloads_dir() / "msys2" / pin["file"], pin["sha256"], name
        )
        extract(archive, dest, name)
        (stamps / name).write_text(pin["sha256"] + "\n")
        print(f"fetched {name} {pin['version']}")
    rewrite_pc_prefix(dest)


def main(argv):
    try:
        with build_lock():
            if argv[:1] == ["lock"]:
                if len(argv) < 2:
                    raise FetchError("usage: msys2_fetch.py lock <package>...")
                db_path = downloads_dir() / "msys2" / "ucrt64.db"
                http_get(f"{REPO}/ucrt64.db", db_path)
                old = tomllib.loads(PIN_FILE.read_text()) if PIN_FILE.exists() else {}
                skip = old.get("meta", {}).get("skip", [])
                names = lock(read_db(db_path), argv[1:], skip)
                print(f"pinned {len(names)} packages in {PIN_FILE}")
            elif not argv:
                fetch_all()
            else:
                raise FetchError("usage: msys2_fetch.py [lock <package>...]")
    except FetchError as err:
        print(f"msys2_fetch: {err}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
