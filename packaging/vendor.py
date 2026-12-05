#!/usr/bin/env python3
"""Build the libraries that MSYS2 does not ship in the version we need (OpenCV 4.10.0).

    vendor.py <target> [--only <lib>]

Reads vendors.toml, downloads and verifies each source archive, runs its recipe once, and writes
a `.done` stamp holding the pin's SHA-256. A stamped library is skipped: `cached <lib>`.
"""
import argparse
import os
import shutil
import subprocess
import sys
import tarfile
import tomllib
from pathlib import Path

import msys2_fetch as common

HERE = Path(__file__).resolve().parent
PIN_FILE = HERE / "vendors.toml"
JOBS = "2"  # PKG-14: at most 2 parallel compiler jobs


def prefix_dir(target):
    return common.cache_root() / target / "prefix"


def run_recipe(recipe, env):
    """Run one recipe script. Its own build tree is the caller's `BUILD` directory."""
    subprocess.run(["bash", str(recipe)], env=env, check=True)


def unpack(archive, dest):
    dest.mkdir(parents=True)
    with tarfile.open(archive) as tar:
        tar.extractall(dest, filter="data")
    (top,) = [p for p in dest.iterdir() if p.is_dir()]
    return top


def build_one(name, pin, target, pins_dir=None):
    prefix = prefix_dir(target)
    stamp = prefix / ".done" / name
    if common.stamp_matches(stamp, pin["sha256"]):
        print(f"cached {name}")
        return
    archive = common.fetch_verified(
        pin["url"], common.downloads_dir() / pin["archive"], pin["sha256"], name
    )
    build = common.cache_root() / target / "build" / name
    if build.exists():
        shutil.rmtree(build)
    src = unpack(archive, build / "src")
    env = dict(os.environ)
    env.update({
        "JOBS": JOBS,
        "PREFIX": str(prefix),
        "TARGET": target,
        "SRC": str(src),
        "BUILD": str(build / "out"),
        "VERSION": pin["version"],
        "MSYS2": str(common.msys2_dir() / "ucrt64"),
        "TOOLCHAIN_CMAKE": str(HERE / "toolchains" / "mingw-ucrt.cmake"),
        "TOOLCHAIN_MESON": str(HERE / "toolchains" / "mingw-ucrt.ini"),
        "FOCUS_STACKER_BUILD_LOCK": str(common.lock_path()),
        "PKG_CONFIG_LIBDIR": ":".join(str(common.msys2_dir() / "ucrt64" / d) for d in ("lib/pkgconfig", "share/pkgconfig")),
        "PKG_CONFIG_PATH": "",
    })
    prefix.mkdir(parents=True, exist_ok=True)
    run_recipe(HERE / "recipes" / f"{pin['recipe']}.sh", env)
    shutil.rmtree(build)
    stamp.parent.mkdir(parents=True, exist_ok=True)
    stamp.write_text(pin["sha256"] + "\n")
    print(f"built {name} {pin['version']}")


def vendor(target, only=None, pin_file=None):
    pins = tomllib.loads((pin_file or PIN_FILE).read_text())
    for name, pin in pins.items():
        if only and name != only:
            continue
        if target not in pin["targets"]:
            continue
        build_one(name, pin, target)


def main(argv):
    ap = argparse.ArgumentParser()
    ap.add_argument("target")
    ap.add_argument("--only")
    args = ap.parse_args(argv)
    try:
        with common.build_lock():
            if args.target == common.TARGET:
                common.fetch_all()  # the MSYS2 tree the recipes link against
            vendor(args.target, args.only)
    except (common.FetchError, subprocess.CalledProcessError) as err:
        print(f"vendor: {err}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
