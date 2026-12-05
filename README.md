# Focus Stacker

Focus Stacker merges a series of photos of the same subject, each focused at a different
distance, into one sharp image. It reads RAW and common image files, aligns the frames, and
writes a TIFF. The app is a desktop program written in Rust (LibRaw, libvips and OpenCV do the
image work; gpui draws the window).

## Run a package

Packages are built on Linux with `packaging/package-windows.sh` and `packaging/package-linux.sh`
and land in `dist/`.

- **Windows:** unzip `focus-stacker-<version>-windows-x86_64.zip` anywhere and run
  `focus-stacker.exe`. The DLLs beside it are part of the program; keep them in the same folder.
  `focus-stacker.exe --version` prints the program and library versions, and
  `focus-stacker.exe --licenses` prints the third-party notices.
- **Linux:** unpack `focus-stacker-<version>-linux-x86_64.tar.gz` anywhere and run
  `./focus-stacker`. The `lib/` folder beside it holds the bundled libraries; keep it there.

## System requirements

- **Linux:** x86_64 with a glibc at or above the floor that the package script prints (the
  build host's glibc, Debian 13), and a Vulkan driver for the window.
- **Windows:** Windows 10 22H2 or Windows 11, x64, with a GPU that supports Direct3D 11. The
  Universal CRT ships with both, so nothing needs installing.
- Image processing runs on the CPU. The GPU is used only to draw the window.

## Licence

The project's own source code is licensed LGPL-3.0-or-later (`COPYING.LESSER`, with the GPL-3.0
text in `COPYING`). Each package bundles libraries (libvips with its codecs, fftw, libtiff,
LibRaw, GLib, OpenCV and more), some of them GPL. Each package as a whole is therefore
distributed under the terms of the GPL-3.0. `THIRD-PARTY-NOTICES.txt` lists every library and
Rust crate with its version and licence, and `LICENSES/` holds the licence texts, including the
GPL-3.0.

## Replace a bundled library

The libraries are ordinary shared libraries beside the program (DLLs next to
`focus-stacker.exe`; `.so` files in `lib/` on Linux). To use your own build of an LGPL library,
such as libvips or LibRaw, build a compatible version (same major version and soname) and
overwrite the file named in `THIRD-PARTY-NOTICES.txt`. The program loads the file in its own
folder first.
