# Packaging Design

**Spec**: `.specs/features/packaging/spec.md`
**Context**: `.specs/features/packaging/context.md`
**Decisions**: AD-018 (LGPL-3.0-or-later), AD-019 (static in release, dynamic in debug), AD-020 (formats, mingw cross-build, manual Windows walks), AD-021 (gpui-pre-windows patch), AD-022 (platform floors)
**Status**: Draft

---

## Architecture Overview

All builds run on the developer's Debian 13 x86_64 machine. There are two build modes:

- **Dev mode** (default: `cargo build`, `cargo test`, debug or release). `build.rs` probes the system's shared LibRaw and libvips through pkg-config, and the `opencv` crate probes the system's OpenCV. This is today's behaviour (PKG-15).
- **Package mode** (`packaging/package-*.sh`). The scripts set `FOCUS_STACKER_VENDOR=<prefix>` and the `OPENCV_*` variables, and build `--release`. Everything links statically from a vendor prefix that is built once per target.

```mermaid
flowchart TD
    R[packaging/vendors.toml<br/>version, url, sha256, licence, recipe] --> V[packaging/vendor.py TARGET<br/>flock, -j2]
    V -->|cache miss: fetch, check sha256, build static| C[(~/.cache/focus-stacker-vendor/TARGET/prefix<br/>.a + headers + pkgconfig)]
    V -->|cache hit| C
    C --> B[cargo build --release --target TARGET<br/>FOCUS_STACKER_VENDOR, OPENCV_LINK_*]
    B --> X[one executable]
    X --> K[packaging/closure.py<br/>readelf / mingw objdump vs allowlist]
    K -->|not allowed: exit 1, dist/ cleaned| F[fail]
    K --> N[packaging/notices.py<br/>cargo metadata + vendor licences]
    N --> S[packaging/source.sh<br/>git archive + LGPL tarballs]
    S --> L[dist/focus-stacker-VER-linux-x86_64]
    S --> W[dist/focus-stacker-VER-windows-x86_64.zip]
    S --> T[dist/focus-stacker-VER-source.tar.gz]
```

---

## Toolchain (Windows cross-build)

| | **A. Debian mingw-w64 (chosen)** | B. cargo-xwin (MSVC ABI) | C. llvm-mingw / zig |
| - | - | - | - |
| Rust target | `x86_64-pc-windows-gnu` (tier 1) | `x86_64-pc-windows-msvc` | `x86_64-pc-windows-gnullvm` / zig linker |
| C/C++ | `gcc`/`g++-mingw-w64-x86-64-posix` (apt) | clang-cl + lld-link | clang + libc++ |
| Downloads | apt only | MSVC CRT + Windows SDK, Microsoft licence | a toolchain outside apt |
| Static C++ vendors | one libstdc++ for LibRaw, OpenCV, the libvips C++ files and the `opencv` crate shim | MSVC STL | libc++, which clashes with any libstdc++ archive |

Choice: **A**. The `posix` thread model is required for C++11 threads. `.cargo/config.toml` `[target.x86_64-pc-windows-gnu]` sets `linker = "x86_64-w64-mingw32-gcc-posix"` and the link arguments `-static -static-libgcc -static-libstdc++`, so winpthreads and the C++ runtime go in as well (PKG-23). Host builds are not affected. If spike S1 shows that gpui or the `opencv` crate cannot target `windows-gnu`, B becomes a new decision for the user.

---

## Vendor build (AD-019)

The same recipes, from the same pinned source tarballs, run for both targets. A per-target file selects the compiler: a CMake toolchain file and a meson cross file for mingw, native for Linux. Every library is built with `-Ddefault_library=static` / `BUILD_SHARED_LIBS=OFF`, `-fPIC` on Linux, and installed into `<target>/prefix`.

| # | Library | Pin (proposed) | Licence | Build system | Notes |
| - | ------- | -------------- | ------- | ------------ | ----- |
| 1 | zlib | 1.3.x | Zlib | cmake | |
| 2 | libjpeg-turbo | 3.x | IJG + BSD-3 + Zlib | cmake + nasm | |
| 3 | libpng | 1.6.x | libpng-2.0 | cmake | |
| 4 | libtiff | 4.7.x | libtiff (BSD-like) | cmake | jpeg + zlib only; no webp, zstd, lzma or jbig |
| 5 | lcms2 | 2.16+ | MIT | meson | |
| 6 | libexif | 0.6.x | LGPL-2.1+ | autotools | source goes into the source archive |
| 7 | expat | 2.6+ | MIT | cmake | |
| 8 | libffi | 3.4+ | MIT | meson (GLib subproject) or autotools | GLib dependency |
| 9 | pcre2 | 10.4x | BSD-3 | cmake | GLib dependency |
| 10 | proxy-libintl | 0.4+ | LGPL-2.1+ | meson | Windows only. On Linux, glibc provides gettext |
| 11 | GLib/GObject | 2.80+ | LGPL-2.1+ | meson | `-Dtests=false -Dintrospection=disabled`. On Windows, consumers need `GLIB_STATIC_COMPILATION` and `GOBJECT_STATIC_COMPILATION` (from GLib's `.pc` `Cflags`; verify in S4) |
| 12 | libvips | 8.16.1 (as installed now) | LGPL-2.1+ | meson | `-Dmodules=disabled`, every optional dependency disabled except jpeg, png, tiff, lcms, exif, expat, zlib (A19). Has C++ sources, so it links libstdc++ |
| 13 | LibRaw | 0.21.4 (as installed now) | LGPL-2.1 (chosen, AD-018) | its makefiles (`Makefile.dist` / `Makefile.mingw`; verify in S2) | thread-safe `libraw_r.a`, with zlib and libjpeg, without OpenMP (rayon parallelises across frames) |
| 14 | OpenCV | 4.10.0 (as installed now) | Apache-2.0 | cmake | `BUILD_LIST=core,imgproc,features2d,flann,calib3d,video`, `BUILD_SHARED_LIBS=OFF`, `WITH_IPP=OFF`, `WITH_ITT=OFF`, `WITH_OPENCL=OFF`, every GUI, codec and video-I/O option OFF, `BUILD_ZLIB=OFF` (uses #1). `dnn` is only an optional dependency of `video` (verify in S2) |

`vendors.toml` records each entry's licence. `vendor.py` refuses `GPL-*` and `AGPL-*` (PKG-30). A `.done` stamp holding the pin's hash marks a finished library, and a later run skips it (PKG-12). Build trees are deleted after install, and the downloaded tarballs stay in `downloads/` for the source archive (PKG-34).

### One-time cost (estimate, not measured)

| | Linux target | Windows target |
| - | - | - |
| Time at 2 jobs | ~50-80 min (OpenCV ~25-40, GLib + libvips ~20-30, the rest ~10) | the same, plus proxy-libintl |
| Disk, peak during the build | ~2-3 GB (OpenCV build tree) | ~2-3 GB |
| Disk, kept | ~150 MB tarballs (shared) + ~300-500 MB prefix | ~300-500 MB prefix |
| Memory | below ~1.5 GB at 2 jobs (OpenCV's largest units) | same |
| Rust release build per target | as today's release build | the same again, in `target/x86_64-pc-windows-gnu` (+3-5 GB) |

All of it runs under `flock "$FOCUS_STACKER_BUILD_LOCK"`, one step at a time, with `cmake --build -j2`, `ninja -j2` and `CARGO_BUILD_JOBS=2` (PKG-14). Apt packages to install once: `mingw-w64` (the posix g++), `meson`, `ninja-build`, `nasm`. `cmake`, `clang` and `pkg-config` are already installed. Downloads happen during Execute only, with the user's go-ahead.

### Spike S4: static libvips for Windows

Goal: archives 1-12 build for `x86_64-pc-windows-gnu`, and a tiny C program (`vips_init`, `jpegload`, `tiffsave`) links against them with no DLL import except system DLLs (checked with `objdump -p`).

Why not libvips/build-win64-mxe: its `build.sh` has an `x86_64-w64-mingw32.static` target and refuses GPL libraries for static builds. But it needs Podman or Docker, which this machine does not have. It builds with llvm-mingw (libc++), whose C++ archives would clash with the libstdc++ that OpenCV and LibRaw use. Whether its static target leaves reusable `.a` archives, or only a single DLL, is **unverified**. Its static target is kept as the source of the fallback below.

If S4 fails, stop and ask the user (A5): the fallback is one self-contained `libvips-42.dll`, with GLib and the codecs linked into it, shipped beside the `.exe`.

---

## Code changes

### `crates/stacker-core/build.rs`

- With `FOCUS_STACKER_VENDOR` unset, nothing changes (PKG-15).
- With it set:
  - Set `PKG_CONFIG_PATH=<prefix>/lib/pkgconfig`, `PKG_CONFIG_LIBDIR` to the same path (no fallback to the system), and `PKG_CONFIG_ALLOW_CROSS=1`.
  - Probe `libraw_r` and `vips` with `.statik(true)`, so `Libs.private` (GLib, codecs, `stdc++`, and on Windows `ws2_32`, `ole32` and the like) is emitted.
  - bindgen gets `--target=<clang triple>`, plus `--sysroot=/usr/x86_64-w64-mingw32` for Windows, and the `GLIB_STATIC_COMPILATION` define (verify in S1).
  - `cargo:rerun-if-env-changed=FOCUS_STACKER_VENDOR`.
- The `opencv` crate is configured by the scripts through its own variables: `OPENCV_LINK_LIBS=static=opencv_video,static=opencv_calib3d,static=opencv_features2d,static=opencv_flann,static=opencv_imgproc,static=opencv_core,static=z`, plus `OPENCV_LINK_PATHS`, `OPENCV_INCLUDE_PATHS`, and `CXX_x86_64_pc_windows_gnu=x86_64-w64-mingw32-g++-posix`.

### `stacker-core` portability (PKG-01 to PKG-10)

New module `crates/stacker-core/src/platform.rs`. It holds pure functions that take the OS and the environment explicitly, so the Windows rules are unit-tested on Linux:

- `enum Os { Linux, Windows }`, `Os::current()`.
- `cache_base_for(os, &dyn Fn(&str) -> Option<String>) -> Result<PathBuf>`. On Linux it is today's `cache_base_from` (PKG-10). On Windows it returns `<LOCALAPPDATA>\focus-stacker\cache`, or an `Error::Invalid` naming `LOCALAPPDATA` (PKG-03, PKG-04). `cache::cache_base()` calls it with `Os::current()`.
- `start_dir_for(os, arg, env) -> PathBuf`: the argument, else `USERPROFILE` (Windows) or `HOME` (Linux), else `.` (PKG-05).
- `direct_io_refused(os, raw_os_error: Option<i32>) -> bool`: `EINVAL` = 22 on Linux, `ERROR_INVALID_PARAMETER` = 87 on Windows (PKG-09).

| Site | Change |
| ---- | ------ |
| `io/raw.rs:48-52` | `cfg(unix)`: unchanged. `cfg(windows)`: memory-map the file and call `libraw_open_buffer`, keeping the mapping alive with the handle. `libraw_open_file` uses the ANSI code page. `libraw_open_wfile` is declared for MSVC only (verify in S2) |
| `io/cache.rs:155-162` `open_direct` | `cfg(unix)`: `O_DIRECT`. `cfg(windows)`: `custom_flags(FILE_FLAG_NO_BUFFERING)` (0x20000000). The writer already writes `BLOCK`-aligned chunks from an aligned buffer |
| `io/cache.rs:216` | `refused` calls `platform::direct_io_refused(Os::current(), e.raw_os_error())` |
| `io/cache.rs:488-524` | `cfg(unix)` around the advice calls. They do nothing on Windows (A16) |
| run cleanup | drop the `FrameCache` (its `Mmap`s) before `remove_dir_all` of the run directory (PKG-08) |
| `io/cache.rs:1290`, `tests/real_speed.rs`, `tests/real_memory.rs` | `cfg(target_os = "linux")` (A17) |
| `io/tiff.rs`, `io/thumb.rs` | unchanged: GLib on Windows takes UTF-8 file names (PKG-07, manual walk) |

### `crates/stacker-ui`

- `src/main.rs` uses `platform::start_dir_for`.
- `--version` and `--licenses` are parsed before gpui starts, in a small `cli` module:
  - `--version` prints `focus-stacker <ver>`, `LibRaw <x>`, `libvips <x>` and `OpenCV <x>`. The versions come from `libraw::version()`, a new `vips::version()` (`vips_version_string`) and `opencv::core::get_version_string()`.
  - `--licenses` prints the notices file that `notices.py` writes into `$OUT_DIR` through `FOCUS_STACKER_NOTICES`, or a one-line placeholder in dev mode.
- `#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]` (PKG-25). Before it prints, the CLI calls `AttachConsole(ATTACH_PARENT_PROCESS)` on Windows (PKG-26).
- `[[bin]] name = "focus-stacker"`, `path = "src/main.rs"`.

### gpui-pre-windows patch (AD-021)

`vendor/gpui-pre-windows/` is a copy of the 0.3.15 crate, with `[patch.crates-io] gpui-pre-windows = { path = "vendor/gpui-pre-windows" }` in the workspace `Cargo.toml`. Changes:

- `build.rs` no longer compiles shaders.
- `RawShaderBytes::new` always compiles with `D3DCompile` from `include_str!("shaders.hlsl")`, with optimisation flags in release (PKG-28).
- Linux builds never compile this crate.

---

## Packaging scripts

| File | Role |
| ---- | ---- |
| `packaging/vendors.toml` | Pins: name, version, URL, SHA-256, licence id, licence files, recipe, targets |
| `packaging/vendor.py <target>` | Checks the apt tools, holds the lock, fetches and verifies, builds what is missing, writes the stamps |
| `packaging/closure.py` | Parses `readelf -d` / `objdump -p` text, compares it with the allowlists, and prints the glibc floor (pure parsing, unit-tested with fixture text) |
| `packaging/notices.py` | `cargo metadata --filter-platform <target>` over the release graph of `stacker-ui` (no dev-dependencies). Checks licence expressions, collects licence files, adds the vendors' licences, and writes `THIRD-PARTY-NOTICES.txt` and `LICENSES/` (unit-tested with a fixture metadata JSON) |
| `packaging/source.sh` | `git archive HEAD` plus the LGPL tarballs from `downloads/` → `dist/focus-stacker-<ver>-source.tar.gz` |
| `packaging/package-linux.sh`, `packaging/package-windows.sh` | vendor → cargo build (release, package mode) → closure → notices → source → artifact; on any failure, removes its partial `dist/` output |
| `packaging/allow-linux.txt`, `packaging/allow-windows.txt` | Allowed system libraries, one per line, each with a comment saying why |
| `packaging/tests/` | `python3 -m unittest` tests for `closure.py` and `notices.py` |

Accepted crate licences (PKG-33): MIT, Apache-2.0, Apache-2.0 WITH LLVM-exception, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0, Unicode-DFS-2016, CC0-1.0, BSL-1.0, MPL-2.0, OFL-1.1, LGPL-3.0-or-later (the workspace's own crates). An `OR` expression passes if one side is accepted. An `AND` expression passes only if every side is.

`allow-linux.txt` (seed): `linux-vdso.so.1`, `ld-linux-x86-64.so.2`, `libc.so.6`, `libm.so.6`, `libdl.so.2`, `libpthread.so.0`, `librt.so.1`, `libgcc_s.so.1`, `libstdc++.so.6`, `libX11.so.6`, `libxcb*.so.*`, `libxkbcommon.so.0`, `libxkbcommon-x11.so.0`, `libfontconfig.so.1`, `libfreetype.so.6`. Vulkan and Wayland are loaded with `dlopen` (S3 confirms they are not `NEEDED`).

`allow-windows.txt` (seed): `KERNEL32`, `USER32`, `GDI32`, `ADVAPI32`, `SHELL32`, `OLE32`, `OLEAUT32`, `COMCTL32`, `COMDLG32`, `IMM32`, `WS2_32`, `BCRYPT`, `bcryptprimitives`, `ntdll`, `USERENV`, `CRYPT32`, `SECUR32`, `d3d11`, `dxgi`, `dcomp`, `DWrite`, `d3dcompiler_47`, `dwmapi`, `UxTheme`, `SHCORE`, `WINMM`, `VERSION`, `msvcrt`, `api-ms-win-crt-*`, `api-ms-win-core-*`, `propsys`, `windowscodecs`. Every addition after S1 needs a comment. All names are matched case-insensitively.

---

## Spikes (first phase; one heavy job at a time)

| # | Question | Pass | If it fails |
| - | -------- | ---- | ----------- |
| S1 | Do gpui (patched), the `windows` crate and the `opencv` crate (against the system headers, binding generation only) cross-build for `x86_64-pc-windows-gnu`? | `cargo check --release --target x86_64-pc-windows-gnu -p stacker-ui` succeeds with a stub vendor prefix | approach B, which goes to the user |
| S2 | Do LibRaw (static, mingw) and minimal OpenCV build? Does `video` build without `dnn`? Does mingw get `libraw_open_wfile`? | archives installed, a C++ test program links | add `dnn` to the build list, or use the buffer open |
| S3 | Linux closure of a package-mode build | `closure.py` passes, and the floor is printed | extend the allowlist with a reason, or link the library statically |
| S4 | Static libvips + GLib for Windows | the test program links with system DLL imports only | the A5 fallback, which goes to the user |

---

## Error Handling Strategy

| Error Scenario | Handling | User Impact |
| -------------- | -------- | ----------- |
| SHA-256 mismatch | delete, name, exit 1 (PKG-13) | the developer fixes the pin |
| Missing apt tool | `vendor.py` prints the `apt install` line and exits 1 | the developer installs it |
| GPL vendor in the recipes | exit 1, naming it (PKG-30) | nothing GPL is built |
| Library or DLL outside the allowlist | name it, exit 1, clean `dist/` (PKG-18, PKG-24) | no broken artifact |
| Crate licence not accepted | name the crate, exit 1 (PKG-33) | the developer decides |
| `LOCALAPPDATA` unset | `Error::Invalid` naming it (PKG-04) | readable failure |
| Unbuffered write refused | buffered fallback (PKG-09) | none |

---

## Risks & Concerns

| Concern | Location (file:line) | Impact | Mitigation |
| ------- | -------------------- | ------ | ---------- |
| gpui shaders are precompiled only on a Windows host | `gpui-pre-windows-0.3.15/build.rs:3-11`, `src/directx_renderer.rs:1887` | the release cross-build fails | AD-021 patch, S1 |
| gpui on `windows-gnu` is less exercised than on MSVC (unverified) | upstream | link or runtime faults | S1, then the user's walks |
| Static GLib on Windows needs the `*_STATIC_COMPILATION` defines; static libvips on mingw is not a common path | GLib, libvips | S4 fails | the A5 fallback, through the user |
| The `opencv` crate's binding generator targets the host by default | `opencv-binding-generator` | wrong bindings for the target | S1/S2; extra clang args via `OPENCV_CLANG_ARGS` |
| Unix-only APIs in the core | `io/raw.rs:49`, `io/cache.rs:156,161,216,488-524,1291` | no Windows compile | `platform.rs` and the `cfg` gates (PKG-02) |
| `cache_base` and `start_dir` read `HOME`/XDG only | `io/cache.rs:83-100`, `stacker-ui/src/main.rs:6-12` | stacking fails on Windows, and the wrong start folder | `platform.rs` (PKG-03 to PKG-05) |
| LibRaw narrow-path open | `io/raw.rs:48-52` | non-ASCII folders fail on Windows | `libraw_open_buffer` (PKG-06) |
| Mapped files cannot be deleted on Windows | `io/cache.rs` cleanup | the cache grows | drop before remove (PKG-08) |
| Windows memory behaviour is unproven | `io/cache.rs:470-530` | more resident memory on Windows | A16; measured later |
| The build host's glibc floor is 2.41 | host | Linux builds run only on new distributions | AD-022, printed (PKG-19) |
| Build load on the 7.8 GB machine | vendor and cargo builds | swapping next to the running worker | flock, 2 jobs, built once (PKG-14) |
| No automated Windows run | process | Windows defects found late | the user's walks per release (AD-020) |

---

## Tech Decisions

| Decision | Choice | Rationale |
| -------- | ------ | --------- |
| Cross toolchain | Debian mingw-w64 posix, `x86_64-pc-windows-gnu` | apt only, one libstdc++ for every static C++ archive |
| Vendor source | our own recipes from upstream tarballs, for both targets | build-win64-mxe needs a container and uses libc++ |
| libvips features | JPEG, PNG, TIFF, lcms2, EXIF only | what the app uses (A19) |
| Platform rules | pure functions in `platform.rs` taking the OS | the Windows rules get tested on Linux |
| Scripts | bash + standard-library Python | no new cargo tools to download |
