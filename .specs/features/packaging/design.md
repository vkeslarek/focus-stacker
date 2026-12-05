# Packaging Design

**Spec**: `.specs/features/packaging/spec.md`
**Context**: `.specs/features/packaging/context.md`
**Decisions**: AD-018 (LGPL-3.0-or-later source; amended: packages GPL-3.0 as a whole), AD-021 (gpui-pre-windows patch), AD-022 (platform floors); AD-019 and AD-020 are superseded by the proposed AD-026 and AD-027 (spec.md, "Decisions to record on approval")
**Status**: Draft - revision for dynamic linking, needs re-approval
**Order**: the Windows zip first (S1, MSYS2, OpenCV, core, build/CLI, DLL collector and notices, Windows package and walk), then the Linux package (Q5 answer). No source archive until the first public release.

---

## Architecture Overview

All builds run on the developer's Debian 13 x86_64 machine. There are two build modes:

- **Dev mode** (default: `cargo build`, `cargo test`, debug or release). `build.rs` probes the system's shared LibRaw and libvips through pkg-config, and the `opencv` crate probes the system's OpenCV. No RPATH. This is today's behaviour (PKG-15).
- **Package mode** (`packaging/package-*.sh`). `packaging/package-env.sh <target>` prints the environment. Linux: the dev-mode probes plus the RPATH link arguments. Windows: pkg-config pointed at the MSYS2 tree only, the `OPENCV_*` variables for our OpenCV build, and the UCRT cross compilers. Everything links dynamically.

```mermaid
flowchart TD
    subgraph Windows inputs
      M[packaging/msys2.toml<br/>UCRT64 pins from ucrt64.db: version, sha256, per-DLL licence] --> MF[msys2_fetch.py<br/>download, sha256, tar --zstd -x, .pc rewrite]
      MF --> MT[(cache/x86_64-pc-windows-gnu/msys2/ucrt64)]
      V[packaging/vendors.toml<br/>OpenCV 4.10.0] --> VD[vendor.py<br/>flock, -j2]
      MT --> VD
      VD --> P[(cache/x86_64-pc-windows-gnu/prefix)]
    end
    P --> B[cargo build --release --target TARGET<br/>package-env.sh]
    MT --> B
    D[(Debian system libraries)] --> B
    B --> X[executable]
    X --> SC[so_collect.py: ldd closure minus allowlist -> lib/]
    X --> DC[dll_collect.py: objdump -p closure, symbols, CRT -> DLLs beside .exe]
    SC --> N[notices.py<br/>crates + linux-libs.toml / msys2.toml / vendors.toml<br/>GPL-3.0 compatibility]
    DC --> N
    N --> L[dist/...-linux-x86_64.tar.gz]
    N --> W[dist/...-windows-x86_64.zip]
    L --> CR[clean-run.sh: bwrap, allowlisted libs only, --version]
```

---

## Version check (2026-12-05, updated with the user's answers)

What the code needs: `build.rs` asks pkg-config for `libraw_r >= 0.21` and `vips >= 8.6`, and bindgen regenerates the bindings from each target's headers. The `opencv` crate 0.102 is built with the features `imgproc`, `features2d`, `calib3d`, `video`; the code calls `calib3d::find_homography`, `calib3d::estimate_affine_partial_2d` and modules from `core`, `features2d`, `imgproc`, `video`. Those are OpenCV 4 module names; OpenCV 5 renames and splits `calib3d` and `features2d`.

| Library | Linux (Debian 13, as shipped) | Windows source | Windows version | Why |
| ------- | ----------------------------- | -------------- | --------------- | --- |
| libvips | 8.16.1 | MSYS2 UCRT64 as shipped | 8.19.0-1 | Q2: GPL accepted; FFI compatible (below) |
| libtiff | 4.7.0 | MSYS2 as shipped | 4.7.2-2 (with jbigkit) | Q2 |
| LibRaw | 0.21.4 | MSYS2 as shipped | 0.22.3-1 (`libraw_r-25.dll`, OpenMP) | Q1 |
| OpenCV | 4.10.0 | **our own build**, six modules | 4.10.0 | MSYS2 has only 5.0.0-8 (DLLs `-500`, 27 dependencies incl. ffmpeg, tesseract-ocr, hdf5, ogre3d); re-checked 2026-12-05, no 4.x in UCRT64 and no MINGW64 build at all. Licence played no part, so the GPL answer changes nothing here |
| GLib | 2.84.4 | MSYS2 as shipped | 2.90.2-1 | |
| codecs (jpeg, png, lcms2, exif, expat, zlib) | Debian | MSYS2 as shipped | 3.2.1 / 1.6.59 / 2.20 / 0.6.26 / current / current | |
| GCC runtime | system (allowlisted) | MSYS2 `gcc-libs`, `libwinpthread` | 16.2.0-7 / 14.0.0 | A25 |
| everything else libvips pulls (fftw, cfitsio, matio, hdf5, librsvg, pango, cairo, harfbuzz, OpenEXR, libarchive, highway, libimagequant, libultrahdr, libwebp, openjpeg2, curl, ...) | Debian | MSYS2 as shipped | from `ucrt64.db` | Q2 |

### FFI compatibility: libvips 8.19 (Windows) versus 8.16 (Linux)

Read-only check against the libvips ChangeLog for 8.17-8.19 and `include/vips/vips.h` at master:

- The FFI binds `vips_init`, `vips_thread_shutdown`, `vips_error_buffer`, `vips_error_clear`, `vips_operation_new`, `vips_cache_operation_buildp`, `vips_object_set_from_string`, `vips_object_unref_outputs`, `vips_image_new_from_memory_copy`, `vips_image_write_to_memory`, `vips_image_get_{width,height,bands,format,type,as_string}`, `vips_image_set_blob_copy`, `vips_blob_copy`, `vips_blob_get_type`, `vips_area_unref`, the `g_object_*`/`g_value_*` calls, and `vips_version_string` (T11). No ChangeLog entry in 8.17-8.19 removes or renames any of them, and the soname stays `libvips-42`.
- `vips_thread_shutdown` is still declared `VIPS_API` in `vips.h` at master. 8.19 builds `deprecated` off by default, which drops only `vips7compat.h` (the vips7 `im_*` API); the FFI uses none of it.
- Operations and arguments used: `jpegload`, `pngload`, `tiffload`, `tiffsave` (`compression=deflate`, `predictor=horizontal`, `bitdepth`), `jpegsave`, `pngsave`, `thumbnail`/`thumbnail_buffer` (`width`, `height`, `size`), `icc_transform` (`output_profile`, `embedded`), `autorot`, `cast`. 8.17 renamed `thumbnail`'s import/export profile options (unused here); no other argument we pass changed.
- Behaviour differences to expect, not API breaks: 8.17 raises the tiffload memory limit and changes tiffsave resolution-unit handling; 8.19 fixes `icc_transform` on float images and passes `fail_on` through `thumbnail`. Output pixels can differ slightly between platforms. Covered by the user's walks (C7, C27).
- Verdict: compatible. The cross-build (C1) regenerates the bindings from the 8.19 headers and fails loudly if anything is missing.

### FFI compatibility: LibRaw 0.22.3 (Windows) versus 0.21.4 (Linux)

The FFI reads `params.{use_camera_wb, half_size, output_bps, no_auto_bright, gamm, output_color, user_qual}`, `idata.{make, model}`, `sizes.{iwidth, iheight, flip}`, `other.{timestamp, focal_len}`, `lens.Lens` and calls `libraw_init`, `libraw_open_file`/`libraw_open_buffer`, `libraw_unpack`, `libraw_unpack_thumb`, `libraw_dcraw_process`, `libraw_dcraw_make_mem_image`, `libraw_dcraw_make_mem_thumb`, `libraw_dcraw_clear_mem`, `libraw_set_output_bps`, `libraw_set_no_auto_bright`, `libraw_strerror`, `libraw_version`, `libraw_close`. The 0.22 Changelog lists only additions to these structures and no change to these calls or to the gamma, colour and auto-bright defaults; bindgen regenerates the struct layouts from the 0.22.3 headers. Behaviour differences: new camera support, Sony YCC and Phase One corrections, Canon auto-rotation only behind a new option bit, and OpenMP inside `libraw_r-25.dll` (`libgomp-1.dll`), which can oversubscribe threads next to rayon. Accepted with Q1.

## Toolchain and C runtime (Windows)

Debian's default mingw-w64 (12.0.0, GCC 14.2) targets **msvcrt**: `/usr/x86_64-w64-mingw32/lib/libmsvcrt.a` is byte-identical to `libmsvcrt-os.a`, `_mingw.h` defaults `__MSVCRT_VERSION__` to 0x700, and the specs link `-lmsvcrt`. MSYS2's MINGW64 environment is the msvcrt one, and UCRT64 the ucrt one. MSYS2 deprecated MINGW64 on 2026-03-15 and began dropping its leaf packages on 2026-10-24; libvips and OpenCV already have no MINGW64 build.

Mixing msvcrt and ucrt in one process gives two heaps, two `errno`s and two locale states. The whole Windows process therefore uses **UCRT**: Debian's `g++-mingw-w64-ucrt64` (installed 2026-12-05, `x86_64-w64-mingw32ucrt-g++` 14, POSIX threads, SEH), matching MSYS2 UCRT64. `.cargo/config.toml` `[target.x86_64-pc-windows-gnu]` sets `linker = "x86_64-w64-mingw32ucrt-gcc"`, with no `-static` flags: the GCC runtime ships as DLLs. Spike S1 proves that a Rust binary linked this way imports the UCRT (`api-ms-win-crt-*.dll` / `ucrtbase.dll`) and not `msvcrt.dll`; rustup's self-contained `crt2.o` is the msvcrt one, so the external linker's start files must be used (unverified; S1 decides). If S1 fails, stop: the toolchain goes back to the user.

---

## Own build: OpenCV for Windows (vendor.py)

| Library | Pin | Licence | Build | Notes |
| ------- | --- | ------- | ----- | ----- |
| OpenCV | 4.10.0 (the Linux version) | Apache-2.0 | cmake with `packaging/toolchains/mingw-ucrt.cmake` | `BUILD_SHARED_LIBS=ON`, `BUILD_LIST=core,imgproc,features2d,flann,calib3d,video`, `WITH_IPP=OFF`, `WITH_ITT=OFF`, `WITH_OPENCL=OFF`, `WITH_TBB=OFF`, `WITH_OPENMP=OFF`, every GUI, codec and video-I/O option OFF, `BUILD_ZLIB=OFF` (MSYS2 zlib). mingw DLL names carry the version, `libopencv_core4100.dll` (verify in T5). `video` must build without `dnn` (verify in T5; else add `dnn`) |

`vendors.toml` records version, URL, SHA-256, licence id, licence files and recipe. A `.done` stamp holding the pin's hash marks the finished build (PKG-12). The build tree is deleted after install; the tarball stays in `downloads/` for the source archive. Estimated one-time cost at 2 jobs (not measured): about 20-30 min, about 2 GB of peak disk, below about 1.5 GB of memory, under `flock "$FOCUS_STACKER_BUILD_LOCK"`.

## MSYS2 fetcher (msys2_fetch.py)

- `msys2_fetch.py lock <package>...` downloads `https://repo.msys2.org/mingw/ucrt64/ucrt64.db` (a zstd tar of `desc` files), walks `%DEPENDS%` from the roots (`mingw-w64-ucrt-x86_64-libvips`, `-libraw`, `-glib2`, `-gcc-libs`, `-libwinpthread`, `-zlib`), drops the names on the `skip` list (build-time or tool-only dependencies such as `python`, `python-packaging`), and writes `packaging/msys2.toml` with `%FILENAME%`, `%VERSION%` and `%SHA256SUM%` for each (PKG-43). The `dll` table (licence per DLL that may ship, licence files) and the `source` pins are filled per package; a DLL with no row fails the notices (PKG-30).
- `msys2_fetch.py` (fetch) downloads each pinned file into `downloads/msys2/`, checks the SHA-256 (PKG-13), and extracts with `tar --zstd -xf` (GNU tar 1.35 and `zstd` are installed; Python 3.13's standard library has no zstd) into `msys2/`, keeping `.PKGINFO`'s `license` and dropping `.BUILDINFO` and `.MTREE`.
- It rewrites `prefix=/ucrt64` in every `.pc` file to the absolute cache path (PKG-38).
- A pinned file that answers 404 is named and fails; a cached archive is reused (spec edge case).
- Source pins (MSYS2 source packages) are deferred with the source archive to the first public release (spec Out of Scope, Q5).

---

## Code changes

### `crates/stacker-core/build.rs`

- With `FOCUS_STACKER_PACKAGE` unset, nothing changes (PKG-15).
- With it set (by `package-env.sh`):
  - Linux: the probes stay as today (system pkg-config).
  - Windows: `PKG_CONFIG_LIBDIR=<msys2>/ucrt64/lib/pkgconfig` (no system fallback), `PKG_CONFIG_ALLOW_CROSS=1`; bindgen gets `--target=x86_64-w64-windows-gnu` and `--sysroot=/usr/x86_64-w64-mingw32ucrt` (verify in T10).
  - The probes stay dynamic (no `.statik`).
  - `cargo:rerun-if-env-changed=FOCUS_STACKER_PACKAGE`.
- The `opencv` crate on Windows is configured by `package-env.sh` through its own variables: `OPENCV_LINK_LIBS=opencv_video4100,opencv_calib3d4100,opencv_features2d4100,opencv_flann4100,opencv_imgproc4100,opencv_core4100` (names verified in T5), `OPENCV_LINK_PATHS`, `OPENCV_INCLUDE_PATHS`, and `CXX_x86_64_pc_windows_gnu=x86_64-w64-mingw32ucrt-g++`.
- Linux RPATH: `package-env.sh` sets `CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS="-C link-arg=-Wl,-rpath,\$ORIGIN/lib -C link-arg=-Wl,--disable-new-dtags"`. `--disable-new-dtags` writes `DT_RPATH`, which also serves the bundled libraries' own dependencies and is searched before `LD_LIBRARY_PATH`. No `patchelf` is needed (it is not installed); `so_collect.py` fails if a bundled library carries a `DT_RUNPATH` (PKG-39).

### `stacker-core` portability (PKG-01 to PKG-10)

New module `crates/stacker-core/src/platform.rs`. It holds pure functions that take the OS and the environment explicitly, so the Windows rules are unit-tested on Linux:

- `enum Os { Linux, Windows }`, `Os::current()`.
- `cache_base_for(os, &dyn Fn(&str) -> Option<String>) -> Result<PathBuf>`. On Linux it is today's `cache_base_from` (PKG-10). On Windows it returns `<LOCALAPPDATA>\focus-stacker\cache`, or an `Error::Invalid` naming `LOCALAPPDATA` (PKG-03, PKG-04). `cache::cache_base()` calls it with `Os::current()`.
- `start_dir_for(os, arg, env) -> PathBuf`: the argument, else `USERPROFILE` (Windows) or `HOME` (Linux), else `.` (PKG-05).
- `direct_io_refused(os, raw_os_error: Option<i32>) -> bool`: `EINVAL` = 22 on Linux, `ERROR_INVALID_PARAMETER` = 87 on Windows (PKG-09).

| Site | Change |
| ---- | ------ |
| `io/raw.rs:48-52` | `cfg(unix)`: unchanged. `cfg(windows)`: memory-map the file and call `libraw_open_buffer`, keeping the mapping alive with the handle. `libraw_open_file` uses the ANSI code page, and `libraw_open_wfile` is declared for MSVC only |
| `io/cache.rs:155-162` `open_direct` | `cfg(unix)`: `O_DIRECT`. `cfg(windows)`: `custom_flags(FILE_FLAG_NO_BUFFERING)` (0x20000000). The writer already writes `BLOCK`-aligned chunks from an aligned buffer |
| `io/cache.rs:216` | `refused` calls `platform::direct_io_refused(Os::current(), e.raw_os_error())` |
| `io/cache.rs:488-524` | `cfg(unix)` around the advice calls. They do nothing on Windows (A16) |
| run cleanup | drop the `FrameCache` (its `Mmap`s) before `remove_dir_all` of the run directory (PKG-08) |
| `io/cache.rs:1290`, `tests/real_speed.rs`, `tests/real_memory.rs` | `cfg(target_os = "linux")` (A17) |
| `io/tiff.rs`, `io/thumb.rs` | unchanged: GLib on Windows takes UTF-8 file names (PKG-07, manual walk) |

### `crates/stacker-ui`

- `src/main.rs` uses `platform::start_dir_for`.
- `--version` and `--licenses` are parsed before gpui starts, in a small `cli` module:
  - `--version` prints `focus-stacker <ver>`, `LibRaw <x>`, `libvips <x>` and `OpenCV <x>`. The versions come from the loaded libraries: `libraw::version()`, a new `vips::version()` (`vips_version_string`) and `opencv::core::get_version_string()`. Running it from the package is the headless proof that every library resolves (PKG-40).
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
| `packaging/msys2.toml`, `packaging/msys2_fetch.py` | UCRT64 pins from `ucrt64.db` with per-DLL licences; `lock`, download, SHA-256, extract, `.pc` rewrite (PKG-37, PKG-38, PKG-43) |
| `packaging/vendors.toml`, `packaging/vendor.py <target>` | The OpenCV pin; lock, fetch and verify, build if missing, write the stamp (PKG-11 to PKG-14) |
| `packaging/toolchains/` | CMake toolchain file and meson cross file for `x86_64-w64-mingw32ucrt` |
| `packaging/recipes/opencv.sh` | The shared OpenCV recipe |
| `packaging/package-env.sh <target>` | Prints the package-mode `export` lines |
| `packaging/so_collect.py` | Linux: parses `ldd` of the executable, drops allowlisted names, copies the rest into `lib/` (following symlinks to the soname), checks `readelf -d` of each copied file for `DT_RUNPATH`, fails on `not found`, and prints the glibc floor from `objdump -T` over the executable and `lib/*` (PKG-17 to PKG-19, PKG-39). Writes the shipped list. Pure parsing functions, unit-tested on fixture text |
| `packaging/dll_collect.py` | Windows: walks the import closure breadth-first with `x86_64-w64-mingw32ucrt-objdump -p`, resolving each DLL name case-insensitively in the own prefix's `bin/`, then the MSYS2 `ucrt64/bin/`; allowlisted names stay on the system. Fails on an unresolved DLL naming the importer (PKG-24), on an imported symbol the resolved DLL does not export (PKG-41), and on any `msvcrt.dll` import (PKG-42). Copies the closure beside the `.exe` and writes the shipped list. Pure parsing functions, unit-tested on fixture text |
| `packaging/linux-libs.toml` | One row per library that may land in `lib/`: soname glob, Debian package and version, SPDX licence and licence file path. Source pins are deferred to the first public release (Q5). Seeded from the first package-mode closure (T20) |
| `packaging/notices.py` | `cargo metadata --filter-platform <target>` over the release graph of `stacker-ui` (no dev-dependencies). Checks crate licence expressions; for every shipped library looks up its row in `linux-libs.toml`, `msys2.toml` or `vendors.toml`, and fails on a missing row or a licence outside the GPL-3.0-compatible list (PKG-30); collects licence files; writes `THIRD-PARTY-NOTICES.txt` (opening with the GPL-3.0 statement of PKG-44, then one entry per library: version, licence, file, source location, and for LGPL libraries the replacement note) and `LICENSES/`, including the GPL-3.0 text |
| `packaging/package-linux.sh`, `packaging/package-windows.sh` | fetch/vendor (Windows) → cargo build (release, package mode) → collect → notices → README → tar.gz / zip; on any failure, remove this run's `dist/` output |
| `packaging/clean-run.sh <folder>` | `bwrap --ro-bind / / --tmpfs /usr/lib/x86_64-linux-gnu --tmpfs /usr/local/lib`, then `--ro-bind` back each host library matching `allow-linux.txt` (resolved through its symlinks); runs `env -i <folder>/focus-stacker --version` (PKG-40). Debian 13 is merged-`/usr`, so `/lib` is covered. `bwrap` runs unprivileged on this host (checked 2026-12-05) |
| `packaging/allow-linux.txt`, `packaging/allow-windows.txt` | System libraries that stay on the system, one per line, each with a comment saying why |
| `packaging/tests/` | `python3 -m unittest` tests for `msys2_fetch.py`, `vendor.py`, `so_collect.py`, `dll_collect.py` and `notices.py` |

Accepted crate licences (PKG-33): MIT, Apache-2.0, Apache-2.0 WITH LLVM-exception, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0, Unicode-DFS-2016, CC0-1.0, BSL-1.0, MPL-2.0, OFL-1.1, LGPL-3.0-or-later (the workspace's own crates). An `OR` expression passes if one side is accepted. An `AND` expression passes only if every side is.

GPL-3.0-compatible licences for shipped libraries (PKG-30): the crate list above, plus LGPL-2.0/2.1/3.0 (`-only` or `-or-later`), GPL-2.0-or-later, GPL-3.0-only, GPL-3.0-or-later, the GCC runtime exceptions (`GPL-3.0-or-later WITH GCC-exception-3.1`), libtiff, libpng-2.0, IJG, bzip2-1.0.6, curl, X11, OpenSSL's Apache-2.0, OLDAP-2.8 (to confirm at T20), and public-domain dedications. Refused: GPL-2.0-only, AGPL (not expected; it would add network-use terms), CDDL, the original 4-clause BSD and other advertising clauses (Cyrus SASL's `libsasl2`, pulled through Debian's `libcurl-gnutls` ← `libcfitsio` ← libvips, must be classified at T20). The `OR` and `AND` rules are the same.

`allow-linux.txt` (seed, A23): `linux-vdso.so.1`, `ld-linux-x86-64.so.2`, `libc.so.6`, `libm.so.6`, `libdl.so.2`, `libpthread.so.0`, `librt.so.1`, `libresolv.so.2`, `libgcc_s.so.1`, `libstdc++.so.6`, `libX11.so.6`, `libX11-xcb.so.1`, `libXau.so.6`, `libXdmcp.so.6`, `libXext.so.6`, `libXrender.so.1`, `libxcb*.so.*`, `libxkbcommon.so.0`, `libxkbcommon-x11.so.0`, `libwayland-*.so.0`, `libvulkan.so.1`, `libGL*.so.*`, `libEGL.so.1`, `libdrm.so.2`, `libfontconfig.so.1`, `libfreetype.so.6`. Vulkan and Wayland are loaded with `dlopen` (S3 confirms they are not `NEEDED`).

`allow-windows.txt` (seed): `KERNEL32`, `USER32`, `GDI32`, `ADVAPI32`, `SHELL32`, `OLE32`, `OLEAUT32`, `COMCTL32`, `COMDLG32`, `IMM32`, `WS2_32`, `BCRYPT`, `bcryptprimitives`, `ntdll`, `USERENV`, `CRYPT32`, `SECUR32`, `IPHLPAPI`, `DNSAPI`, `SHLWAPI`, `WINHTTP`, `WLDAP32`, `NORMALIZ`, `d3d11`, `dxgi`, `dcomp`, `DWrite`, `d3dcompiler_47`, `dwmapi`, `UxTheme`, `SHCORE`, `WINMM`, `VERSION`, `ucrtbase`, `api-ms-win-crt-*`, `api-ms-win-core-*`, `propsys`, `windowscodecs`, `USP10`, `MSIMG32`. `msvcrt` is **not** on it (PKG-42). Every addition after S1 needs a comment. All names are matched case-insensitively.

---

## Spikes (first phase; one heavy job at a time)

| # | Question | Pass | If it fails |
| - | -------- | ---- | ----------- |
| S1 | Do gpui (patched), the `windows` crate and the `opencv` crate's binding generation cross-build for `x86_64-pc-windows-gnu` with the UCRT linker, and does a linked Rust binary import the UCRT and not `msvcrt.dll`? | `cargo check --release --target x86_64-pc-windows-gnu -p gpui-kit` succeeds, and a scratch hello-world built with the same `.cargo/config.toml` imports `api-ms-win-crt-*`/`ucrtbase` and no `msvcrt.dll` | stop; the toolchain goes to the user |
| S3 | Linux closure of today's binary | every `NEEDED` entry of the `ldd` closure of `target/release/stacker-ui` is classified as system (allowlist) or bundled | extend the allowlist with a reason |

**S1 result (2026-12-05): PASS.** `cargo check --release --target x86_64-pc-windows-gnu -p gpui-kit` exits 0 (85 s, with `vendor/gpui-pre-windows` patched: `build.rs` precompiles nothing, `RawShaderBytes::new` compiles `shaders.hlsl` plus the inlined `alpha_correction.hlsl` with `D3DCompile`, optimisation level 3 in release). A scratch hello-world built with the same `.cargo/config.toml` (`linker = "x86_64-w64-mingw32ucrt-gcc"`) imports `api-ms-win-crt-{environment,heap,math,private,runtime,stdio,string,time}-l1-1-0.dll`, `KERNEL32`, `bcryptprimitives`, `ntdll`, `USERENV`, `WS2_32` and no `msvcrt.dll`; it runs under wine and prints its output. Note: the registry crate's `build.rs` is gated on the host OS, so on a Linux host it compiled nothing and the release build would have failed to find `shaders_bytes.rs`; the patch removes that dependency. The `opencv` crate's binding generation is not exercised by this check (T10).

**T5 result (2026-12-05): OpenCV 4.10.0 built.** DLLs in `prefix/bin` (and import libraries `.dll.a` in `prefix/lib`): `libopencv_{core,imgproc,features2d,flann,calib3d,video}4100.dll`, so `OPENCV_LINK_LIBS=opencv_video4100,opencv_calib3d4100,opencv_features2d4100,opencv_flann4100,opencv_imgproc4100,opencv_core4100`; headers in `prefix/include/opencv4` (`opencv2/` below it). `video` builds without `dnn` (configure reports `To be built: calib3d core features2d flann imgproc video`). Imports: `libz-1.dll` (MSYS2 zlib), `libwinpthread-1.dll`, `libgcc_s_seh-1.dll`, `libstdc++-6.dll`, UCRT api sets, KERNEL32; no `msvcrt`. Cost at 2 jobs under `light.sh`: 330 ninja steps, 6 min 12 s wall, largest process 479 MB resident, machine usage peaked near 3.0 GB with the desktop; peak build tree not measured (deleted after install); prefix 47 MB, DLLs 27 MB. MSYS2 tree: 84 pinned packages, 107 MB downloaded, 849 MB extracted, `pkg-config --modversion vips` = 8.19.0.

**S3 result (2026-12-05): PASS.** `ldd` of the host binary (`target/debug/focus-stacker`; no release host binary existed and the closure is the same libraries) lists 129 entries (`linux-vdso`, the loader, 127 libraries): 22 are system under `allow-linux.txt` (the seed, plus `libGLX.so.0`/`libGLdispatch.so.0` through the `libGL*` glob), 107 are bundled. Maximum versions seen on the executable alone: `GLIBC_2.39`, `GLIBCXX_3.4.29`. Vulkan and Wayland are not `NEEDED`. The seed needed no additions.

**T20 result (2026-12-05): `libsasl2` and `libldap` classified.** `libldap.so.2`/`liblber.so.2` (OpenLDAP) are OLDAP-2.8, already on the compatible list (FSF lists it GPL-compatible). `libsasl2.so.2` (Cyrus SASL 2.1.28) is BSD-3-Clause-Attribution: three BSD clauses plus clause 4, "redistributions of any form whatsoever must retain" the CMU acknowledgement. That is not the original advertising clause (no advertising materials are named), and GPL-3.0 section 7(b) permits terms that require preserving specified reasonable legal notices. Decision: accepted as `BSD-3-Clause-Attribution` (added to `LIB_ACCEPTED` in `notices.py` with that comment); its copyright file, which holds the acknowledgement text, ships in `LICENSES/libs/libsasl2.so.2/`. Debian main links GPL programs to it on the same reading. The user may revisit this before a public release (a lawyer's call, not a technical one). The first Linux closure holds 106 libraries (`linux-libs.toml`, 106 rows; licence per row is the library's own SPDX licence, not its packaging's).

S2 (static LibRaw and OpenCV) and S4 (static libvips for Windows) are gone with the static plan, and the own builds of libvips, libtiff and LibRaw are gone with the answers to Q1 and Q2.

---

## Error Handling Strategy

| Error Scenario | Handling | User Impact |
| -------------- | -------- | ----------- |
| SHA-256 mismatch | delete, name, exit 1 (PKG-13) | the developer fixes the pin |
| Pinned MSYS2 file gone from the repo (404) | name the pin, exit 1; a cached archive is reused | the developer runs `lock` again |
| Missing apt tool | the script prints the `apt install` line and exits 1 | the developer installs it |
| A shipped library with no licence row, or a licence that cannot join a GPL-3.0 work | exit 1, naming it and its licence (PKG-30) | the developer classifies it or removes the dependency |
| Library or DLL not found for the closure | name it and its importer, exit 1, clean `dist/` (PKG-18, PKG-24) | no broken artifact |
| Imported symbol missing in the shipped DLL | name module, DLL and symbol, exit 1 (PKG-41) | no artifact that fails at start on Windows |
| `msvcrt.dll` import | name the module, exit 1 (PKG-42) | no mixed-CRT process |
| A bundled `.so` with `DT_RUNPATH` | name it, exit 1 (PKG-39) | the RPATH chain stays intact |
| Crate licence not accepted | name the crate, exit 1 (PKG-33) | the developer decides |
| `LOCALAPPDATA` unset | `Error::Invalid` naming it (PKG-04) | readable failure |
| Unbuffered write refused | buffered fallback (PKG-09) | none |

---

## Risks & Concerns

| Concern | Location (file:line) | Impact | Mitigation |
| ------- | -------------------- | ------ | ---------- |
| gpui shaders are precompiled only on a Windows host | `gpui-pre-windows-0.3.15/build.rs:3-11`, `src/directx_renderer.rs:1887` | the release cross-build fails | AD-021 patch, S1 |
| Rust's `windows-gnu` target with a UCRT linker is less common; rustup's self-contained `crt2.o` is the msvcrt one | toolchain | the exe imports `msvcrt.dll`, or fails to link | S1 checks the imports; PKG-42 guards every build |
| libvips 8.16 (Linux) versus 8.19 (Windows), LibRaw 0.21.4 versus 0.22.3 | `ffi/vips.rs`, `io/raw.rs` | slightly different pixels or metadata per platform | API checked above; bindings regenerate per target (C1); the user's walks |
| LibRaw 0.22.3 from MSYS2 uses OpenMP | `libraw_r-25.dll` | thread oversubscription next to rayon on Windows | measured later; `OMP_NUM_THREADS=1` in the process environment if it shows |
| The distributions' libvips pulls about a hundred libraries | Debian and MSYS2 closures | packages of 100 MB or more (unmeasured), long notices | accepted with Q2; sizes recorded in T17 and T22 |
| A bundled library's licence cannot join a GPL-3.0 work (candidates: Cyrus SASL, OpenLDAP) | Debian closure through `libcfitsio` → `libcurl-gnutls` | the Linux package fails PKG-30 | classify at T20; if refused, the user decides (drop the library is not possible without rebuilding libvips or cfitsio) |
| Debian's libvips loads `vips-modules-8.16` from the host if present | compiled-in module path | foreign modules in the process on hosts with libvips 8.16 | accepted (spec edge case) |
| MSYS2 is dropping MINGW64 and moves fast: pinned UCRT64 files may leave the repo | `repo.msys2.org` | a fresh machine cannot fetch a pin | archives stay in `downloads/`; `lock` re-pins; a 404 names the pin |
| MSYS2's GCC 16 runtime DLLs with code built by Debian's GCC 14 | `libstdc++-6.dll`, `libgcc_s_seh-1.dll` | a missing or changed symbol at load | libstdc++ is backward compatible; PKG-41 checks every imported symbol at package time |
| Debian security updates change the bundled libraries' versions | `linux-libs.toml` | rows go stale | the row's version is checked against the installed package; a mismatch names the library |
| The `opencv` crate's binding generator targets the host by default | `opencv-binding-generator` | wrong bindings for the target | S1; extra clang args via `OPENCV_CLANG_ARGS` |
| `video` may need `dnn` in OpenCV 4.10 | OpenCV CMake | the minimal Windows build fails | add `dnn` to `BUILD_LIST` (T5 records it) |
| Unix-only APIs in the core | `io/raw.rs:49`, `io/cache.rs:156,161,216,488-524,1291` | no Windows compile | `platform.rs` and the `cfg` gates (PKG-02) |
| `cache_base` and `start_dir` read `HOME`/XDG only | `io/cache.rs:83-100`, `stacker-ui/src/main.rs:6-12` | stacking fails on Windows, and the wrong start folder | `platform.rs` (PKG-03 to PKG-05) |
| LibRaw narrow-path open | `io/raw.rs:48-52` | non-ASCII folders fail on Windows | `libraw_open_buffer` (PKG-06) |
| Mapped files cannot be deleted on Windows | `io/cache.rs` cleanup | the cache grows | drop before remove (PKG-08) |
| Windows memory behaviour is unproven | `io/cache.rs:470-530` | more resident memory on Windows | A16; measured later |
| The build host's glibc floor is 2.41, and bundled Debian libraries carry their own | host | Linux builds run only on new distributions | AD-022, printed over `lib/` too (PKG-19) |
| Build load on the 7.8 GB machine | vendor and cargo builds | swapping next to the running worker | flock, 2 jobs, built once (PKG-14) |
| No automated Windows run | process | Windows defects found late | the user's walks per release (AD-027) |

---

## Tech Decisions

| Decision | Choice | Rationale |
| -------- | ------ | --------- |
| Link mode | dynamic, libraries bundled | the user's revision |
| Cross toolchain | Debian UCRT mingw-w64, `x86_64-pc-windows-gnu` | the CRT MSYS2 still maintains; one CRT per process |
| Windows DLL source | MSYS2 UCRT64 as shipped; own OpenCV 4.10.0 only | Q1, Q2; MSYS2 has only OpenCV 5.0 |
| Linux library source | build host's Debian packages as shipped | Q3; same versions as dev |
| Package licence | GPL-3.0 as a whole; project source LGPL-3.0-or-later | Q2 |
| MSYS2 pin set | closure of `%DEPENDS%` from `ucrt64.db`, with a skip list | complete and reproducible without pacman |
| Linux library lookup | `DT_RPATH` `$ORIGIN/lib` through link arguments | no `patchelf`; precedes `LD_LIBRARY_PATH` |
| Clean-environment proof | `bwrap` sandbox with allowlisted host libraries only | no VM on this machine |
| Platform rules | pure functions in `platform.rs` taking the OS | the Windows rules get tested on Linux |
| Scripts | bash + standard-library Python; `tar --zstd` for MSYS2 archives | no new cargo tools to download |
