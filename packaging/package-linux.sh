#!/bin/bash
# Build dist/focus-stacker-<version>-linux-x86_64.tar.gz: the executable, its bundled libraries in lib/
# (RPATH $ORIGIN/lib), the notices, a README, checked in a sandbox without the host libraries.
# PKG-14: the script holds a build lock (flock on $FOCUS_STACKER_PACKAGE_LOCK, default
# ~/.cache/focus-stacker-package.lock) for the whole run, so a second package command waits, and caps
# cargo at CARGO_BUILD_JOBS (default 1) unless the caller sets it. The lock file is not the one a
# machine wrapper such as light.sh takes, so the two never deadlock.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"
TARGET=x86_64-unknown-linux-gnu
VER=$(awk -F'"' '/^version *=/ {print $2; exit}' Cargo.toml)
NAME=focus-stacker-$VER
WORK=$ROOT/target/package-linux
STAGE=$WORK/$NAME
TAR=$ROOT/dist/$NAME-linux-x86_64.tar.gz

LOCK=${FOCUS_STACKER_PACKAGE_LOCK:-$HOME/.cache/focus-stacker-package.lock}
mkdir -p "$(dirname "$LOCK")"
exec 9>"$LOCK"
flock 9
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-1}

# Any failure removes this run's output.
cleanup() {
    rc=$?
    if [ $rc -ne 0 ]; then
        rm -f "$TAR" "$TAR.tmp"
        rm -rf "$STAGE"
        echo "package-linux.sh: failed (exit $rc); removed this run's output" >&2
    fi
}
trap cleanup EXIT

rm -rf "$STAGE"
mkdir -p "$STAGE" "$ROOT/dist"
rm -f "$TAR"

echo "== 1/6 release build (package mode)"
eval "$(packaging/package-env.sh "$TARGET")"
# The notices file is embedded for --licenses. The first build embeds the file of the previous run
# (or a dev placeholder); step 4 rebuilds once if the notices changed.
EMBED=$WORK/embedded-notices.txt
build() {
    if [ -f "$EMBED" ]; then
        FOCUS_STACKER_NOTICES=$EMBED cargo build --release --target "$TARGET" -p stacker-ui
    else
        cargo build --release --target "$TARGET" -p stacker-ui
    fi
}
build
EXE=$ROOT/target/$TARGET/release/focus-stacker

stage_exe() {
    cp "$EXE" "$STAGE/focus-stacker"
    strip --strip-all "$STAGE/focus-stacker"
}

echo "== 2/6 library closure"
stage_exe
python3 packaging/so_collect.py collect "$STAGE/focus-stacker" "$STAGE" packaging/allow-linux.txt \
    --list "$WORK/shipped-libs.txt" | tee "$WORK/collect.log"

echo "== 3/6 notices"
python3 packaging/notices.py "$TARGET" "$WORK/shipped-libs.txt" "$STAGE"

echo "== 4/6 embed notices"
if ! cmp -s "$STAGE/LICENSES/THIRD-PARTY-NOTICES.txt" "$EMBED" 2>/dev/null; then
    cp "$STAGE/LICENSES/THIRD-PARTY-NOTICES.txt" "$EMBED"
    build
    stage_exe
fi
python3 packaging/so_collect.py check "$STAGE" packaging/allow-linux.txt

echo "== 5/6 README and clean run"
{
    echo "Focus Stacker $VER (Linux x86_64)"
    echo "Run ./focus-stacker. Keep the lib/ folder beside it; it holds the libraries this package bundles."
    echo
    awk '/^## /{keep = ($0 == "## System requirements" || $0 == "## Licence")} keep' README.md
} > "$STAGE/README.txt"
if [ -x packaging/clean-run.sh ]; then
    packaging/clean-run.sh "$STAGE"
else
    echo "clean-run.sh not present yet: skipped"
fi

echo "== 6/6 tar.gz"
tar --sort=name --owner=0 --group=0 --numeric-owner -C "$WORK" -czf "$TAR.tmp" "$NAME"
mv "$TAR.tmp" "$TAR"
echo "package: $TAR ($(du -h "$TAR" | cut -f1), $(ls "$STAGE/lib" | wc -l) libraries)"
grep '^glibc floor:' "$WORK/collect.log"
