#!/bin/bash
# Build dist/focus-stacker-<version>-windows-x86_64.zip: the exe, its DLL closure, the notices and a README.
# Run it through the machine's light wrapper (one heavy job at a time). The script takes its own lock
# only when FOCUS_STACKER_PACKAGE_LOCK names a lock file.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
cd "$ROOT"
TARGET=x86_64-pc-windows-gnu
PREFIX=x86_64-w64-mingw32ucrt
CACHE=${FOCUS_STACKER_CACHE:-$HOME/.cache/focus-stacker-vendor}
VER=$(awk -F'"' '/^version *=/ {print $2; exit}' Cargo.toml)
NAME=focus-stacker-$VER
WORK=$ROOT/target/package-windows
STAGE=$WORK/$NAME
ZIP=$ROOT/dist/$NAME-windows-x86_64.zip

if [ -n "${FOCUS_STACKER_PACKAGE_LOCK:-}" ]; then
    exec 9>"$FOCUS_STACKER_PACKAGE_LOCK"
    flock 9
fi

# Any failure removes this run's output.
cleanup() {
    rc=$?
    if [ $rc -ne 0 ]; then
        rm -f "$ZIP" "$ZIP.tmp"
        rm -rf "$STAGE"
        echo "package-windows.sh: failed (exit $rc); removed this run's output" >&2
    fi
}
trap cleanup EXIT

rm -rf "$STAGE"
mkdir -p "$STAGE" "$ROOT/dist"
rm -f "$ZIP"

echo "== 1/6 libraries"
python3 packaging/msys2_fetch.py
python3 packaging/vendor.py "$TARGET"

echo "== 2/6 release build (package mode)"
eval "$(packaging/package-env.sh "$TARGET")"
# The notices file is embedded for --licenses. The first build embeds the file of the previous run
# (or a dev placeholder); step 5 rebuilds once if the notices changed.
EMBED=$WORK/embedded-notices.txt
build() {
    if [ -f "$EMBED" ]; then
        FOCUS_STACKER_NOTICES=$EMBED cargo build --release --target "$TARGET" -p stacker-ui
    else
        cargo build --release --target "$TARGET" -p stacker-ui
    fi
}
build
EXE=$ROOT/target/$TARGET/release/focus-stacker.exe

stage_exe() {
    cp "$EXE" "$STAGE/focus-stacker.exe"
    "$PREFIX-strip" --strip-all "$STAGE/focus-stacker.exe"
}

echo "== 3/6 DLL closure"
stage_exe
python3 packaging/dll_collect.py collect "$STAGE/focus-stacker.exe" "$STAGE" packaging/allow-windows.txt \
    --search "$CACHE/$TARGET/prefix/bin" "$CACHE/$TARGET/msys2/ucrt64/bin" --list "$WORK/shipped-dlls.txt"

echo "== 4/6 notices"
python3 packaging/notices.py "$TARGET" "$WORK/shipped-dlls.txt" "$STAGE"

echo "== 5/6 embed notices"
if ! cmp -s "$STAGE/LICENSES/THIRD-PARTY-NOTICES.txt" "$EMBED" 2>/dev/null; then
    cp "$STAGE/LICENSES/THIRD-PARTY-NOTICES.txt" "$EMBED"
    build
    stage_exe
fi
python3 packaging/dll_collect.py check "$STAGE" packaging/allow-windows.txt

echo "== 6/6 README and zip"
{
    echo "Focus Stacker $VER (Windows x86_64)"
    echo "Run focus-stacker.exe. Keep the DLLs beside it."
    echo
    awk '/^## /{keep = ($0 == "## System requirements" || $0 == "## Licence")} keep' README.md
} > "$STAGE/README.txt"
(cd "$WORK" && python3 -m zipfile -c "$ZIP.tmp" "$NAME")
mv "$ZIP.tmp" "$ZIP"
echo "package: $ZIP ($(du -h "$ZIP" | cut -f1), $(ls "$STAGE"/*.dll | wc -l) DLLs)"
