#!/bin/sh
# Install the build dependencies on a Debian 13 (trixie) container, then Rust stable.
# Use: .github/scripts/setup-debian.sh [linux|windows]
set -eu
what=${1:-linux}
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq --no-install-recommends \
    ca-certificates curl git build-essential pkg-config clang libclang-dev \
    cmake ninja-build python3 zstd xz-utils file binutils \
    libvips-dev libraw-dev libopencv-dev \
    libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libx11-xcb-dev libwayland-dev \
    libfontconfig-dev libfreetype-dev libvulkan-dev libssl-dev
case $what in
linux)
    apt-get install -y -qq --no-install-recommends bubblewrap
    ;;
windows)
    apt-get install -y -qq --no-install-recommends \
        gcc-mingw-w64-ucrt64 g++-mingw-w64-ucrt64 binutils-mingw-w64-ucrt64 mingw-w64-ucrt64-dev \
        binutils-mingw-w64-x86-64 gcc-mingw-w64-x86-64 g++-mingw-w64-x86-64
    ;;
esac
curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable -c rustfmt,clippy
. "$HOME/.cargo/env"
if [ "$what" = windows ]; then rustup target add x86_64-pc-windows-gnu; fi
echo "$HOME/.cargo/bin" >> "${GITHUB_PATH:-/dev/null}"
