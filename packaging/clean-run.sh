#!/bin/bash
# Run <folder>/focus-stacker --version in a sandbox that hides the host's libraries (PKG-40).
#   packaging/clean-run.sh <folder>
# bwrap keeps the whole filesystem read-only, empties /usr/lib/x86_64-linux-gnu and /usr/local/lib, and
# binds back only the libraries allow-linux.txt names (each name to its real file, so a symlink chain
# becomes one file under the soname). `env -i` removes LD_LIBRARY_PATH and friends. Exit 0 only when
# the program prints four lines and exits 0.
set -euo pipefail

FOLDER=$(realpath "${1:?usage: clean-run.sh <folder>}")
HERE=$(cd "$(dirname "$0")" && pwd)
ALLOW=$HERE/allow-linux.txt
[ -x "$FOLDER/focus-stacker" ] || { echo "clean-run: $FOLDER/focus-stacker not found" >&2; exit 1; }
command -v bwrap >/dev/null || { echo "clean-run: bwrap is not installed" >&2; exit 1; }

DIRS=(/usr/lib/x86_64-linux-gnu /usr/local/lib)
args=(--ro-bind / / --dev /dev --proc /proc)
for d in "${DIRS[@]}"; do args+=(--tmpfs "$d"); done

mapfile -t patterns < <(sed 's/#.*//; s/[[:space:]]//g; /^$/d' "$ALLOW")
for d in "${DIRS[@]}"; do
    for pat in "${patterns[@]}"; do
        for f in "$d"/$pat; do
            [ -e "$f" ] || continue
            args+=(--ro-bind "$(realpath "$f")" "$f")
        done
    done
done

set +e
out=$(bwrap "${args[@]}" env -i "$FOLDER/focus-stacker" --version 2>&1)
rc=$?
set -e
printf '%s\n' "$out"
lines=$(printf '%s\n' "$out" | wc -l)
if [ $rc -ne 0 ] || [ "$lines" -ne 4 ]; then
    echo "clean-run: failed (exit $rc, $lines lines; wanted exit 0 and 4 lines)" >&2
    exit 1
fi
echo "clean-run: ok"
