# Packaging Specification

**Status**: Approved
**Approved**: 2026-12-05 - user: "Claro que aprovo o empacotamento revisado, windows primeiro! Fui eu que pedi kkk"
**Decisions**: `context.md` (the user's words, including "Revision: dynamic linking (2026-12-05)"), AD-018 to AD-022 in `.specs/STATE.md`, and the "Decisions to record on approval" section below.

## Problem Statement

Focus Stacker runs only on the developer's Debian 13 machine. It loads the system's LibRaw, libvips and OpenCV as shared libraries found through pkg-config, and its core calls Linux-only APIs: `O_DIRECT`, `madvise`, `std::os::unix` and `$XDG_CACHE_HOME`. Nobody can run it without installing the same packages, and it does not compile for Windows. The user wants a package per platform that can be handed to anyone: a Linux tar.gz and a Windows zip, each holding the executable and the shared libraries it needs. Both are built on the user's Linux machine while the app is a prototype.

## Goals

- [ ] One command on the developer's Linux machine produces `focus-stacker-<version>-linux-x86_64.tar.gz`: one folder with the executable, `lib/` holding every non-system shared library it loads (found through RPATH `$ORIGIN/lib`), the notices and a README. It starts on an x86_64 Linux machine at or above the printed glibc floor that has none of these libraries installed.
- [ ] One command on the same machine cross-compiles `focus-stacker.exe` and puts it, with every DLL it imports beyond Windows' own, in `focus-stacker-<version>-windows-x86_64.zip`, which runs on Windows 10 22H2 or 11 x64.
- [ ] Every shipped library has a recorded licence compatible with GPL-3.0, and every package carries the notices and states that the package as a whole is distributed under GPL-3.0 terms. The Windows zip comes first: the user needs it to use the app ("só preciso da version de windows para poder usar de verdade"); the Linux package follows in this feature.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| macOS build | User: "MacOS ainda não entra" |
| Installers (MSI, NSIS, Inno Setup), AppImage, Flatpak, .deb, .rpm | User: "Vamos deixar tudo simples"; the formats are a tar.gz and a portable zip ("Já que vamos usar um tar gz e um zip para as coisas") |
| Static linking of the vendor libraries | Replaced by the 2026-12-05 revision: "empacotarmos as libs e linkar dinamicamente" |
| Native Windows builds, Windows VM, Wine | User: "O Windows é compilado dentro do linux"; "Não tenho VM mas tenho um windows, posso ir testando para ti" |
| CI (GitHub Actions or other) | User: "Não por enquanto, não está no github, é só um protótipo" |
| Code signing | User: "Não precisa" |
| Auto-update | Not requested |
| ARM64 (Linux aarch64, Windows on ARM) | Not requested; Windows target is x64 only (user: "Sim, perfeito" to Q4) |
| GPU image processing (wgpu) | AD-006: processing stays on the CPU; user: "no futuro podemos usar wgpu... Ainda não temos aceleração por gpu" |
| Older glibc floor (older build root, zig) | User: "Ok por enquanto" to the build-host floor (Q3) |
| Minimal builds of libvips, libtiff or LibRaw | The user accepts the distributions' builds as they ship: "1. Pode usar 0.22.3", "2. Oxe, somos GPL-3!" (context.md, "Answers to Q1-Q3") |
| libvips loadable modules (`vips-modules-*`: HEIF, JXL, magick, OpenSlide, poppler) | Not in the import closure, so the collectors do not ship them; the app reads JPEG, PNG, TIFF and writes TIFF |
| Source archive per package (`focus-stacker-<version>-<platform>-x86_64-source.tar.gz` with the app source and the source of every shipped library; formerly PKG-34) | Deferred to the first public release. User: "Sem source empacotado ... Eu sei que preciso mas ainda não vou fazer release!" The packages are for the user's own use until then |
| The segmentation models bundle itself | Owned by `segmentation-models` (SHIP-01..06). This feature only leaves room for it beside the executable (A1, A2) |
| File associations, desktop entry, Start-menu shortcut, icon resource | Need an installer or desktop integration, which the formats above exclude |
| `real-data` tests (AD-005) on Windows | They read `/proc/self/status` and create Unix symlinks |

**Precondition of any public release:** a complete source archive per package (GPL-3.0 section 6 Corresponding Source: the app source and the source of every library the package ships) must exist before a package is handed to anyone else. Deferred, not dropped (Q5).

---

## Assumptions & Open Questions

Not legal advice: the licence reasoning below is the author's reading of the licences, recorded so the user can check it.

| # | Assumption / decision | Chosen default | Rationale | Confirmed? |
| - | --------------------- | -------------- | --------- | ---------- |
| A1 | Linux artifact | `dist/focus-stacker-<version>-linux-x86_64.tar.gz`, one folder `focus-stacker-<version>/` with the executable `focus-stacker`, `lib/`, `LICENSES/` and `README.txt`. The segmentation models bundle joins the executable in this folder when that feature ships (its D7, SHIP-01) | User's revision; the same folder shape the segmentation spec needs | y - user: "Já que vamos usar um tar gz e um zip para as coisas, facilita muito empacotarmos as libs e linkar dinamicamente"; segmentation D7: "D7: Um tar, melhor!" |
| A2 | Windows artifact | `dist/focus-stacker-<version>-windows-x86_64.zip`, one folder `focus-stacker-<version>/` with `focus-stacker.exe`, the DLLs it imports beside it, `LICENSES/` and `README.txt`; later the models bundle (SHIP-05) | User's revision | y - user: "Confirma sim" (context.md, revision) |
| A3 | Windows toolchain | Cross-compiled on Linux, Rust target `x86_64-pc-windows-gnu`, Debian's **UCRT** mingw-w64 (`gcc`/`g++-mingw-w64-ucrt64`, triplet `x86_64-w64-mingw32ucrt`, POSIX thread model), which replaces the installed msvcrt `-posix` compilers | MSYS2 builds libvips and OpenCV only for UCRT64 now, and is removing MINGW64 (msvcrt) packages; mixing two C runtimes in one process is avoided (design.md "Toolchain") | y - user: "ming w64 ucrt64 instalado" (Q4) |
| A4 | Link mode | Release package builds link dynamically on both platforms, and the shared libraries ship inside the package | User's revision | y - user: "Confirma sim" to "linkar dinamicamente" (AD-019 superseded, see "Decisions to record on approval") |
| A5 | Where each Windows DLL comes from | Prebuilt MSYS2 UCRT64 packages as they ship: libvips 8.19.0, LibRaw 0.22.3, GLib, libtiff, the codecs, the GCC runtime and their dependencies. Only OpenCV is our own mingw build (4.10.0, six modules), because MSYS2 has only OpenCV 5.0, whose module names the `opencv` crate's features do not bind. Verdicts in design.md "Version check" | User's rule: "Se o MSYS2 bater certinho, beleza, senão vamos ter que ver"; answers to Q1 and Q2 | y - user: "1. Pode usar 0.22.3, não acho que vá dar ruim. 2. Oxe, somos GPL-3!" |
| A6 | App licence | LGPL-3.0-or-later: `COPYING` and `COPYING.LESSER` at the repo root, `license` field in every crate, written by the orchestrator | The source is public; LGPLv3 is compatible with OpenCV's Apache-2.0 (LGPL-2.1-only is not) (AD-018) | y - user: "Cria o licencing LGPL-3 para mim" |
| A7 | LibRaw licence option | LGPL-2.1 (of its "LGPL-2.1 or CDDL-1.0" offer) | Consistent with an LGPL app; CDDL and GPL-family licences do not mix (AD-018) | y - orchestrator decision, changeable |
| A8 | Corresponding source | Deferred: no source archive while the packages stay with the user; a complete source archive per package is a precondition of the first public release (Out of Scope) | GPL-3.0 section 6 applies when a package is conveyed to others | y - user: "Sem source empacotado ... Eu sei que preciso mas ainda não vou fazer release!" (Q5) |
| A9 | glibc floor | The build host's (Debian 13, up to 2.41). The package command prints the highest `GLIBC_`/`GLIBCXX_` version required by the executable **and every file in `lib/`** | User answer; bundled Debian libraries raise the floor too | y - user: "Ok por enquanto" |
| A10 | Windows floor | Windows 10 22H2 and Windows 11, x64. Both ship the Universal CRT, so the UCRT build needs no redistributable | User answer | y - user: "Sim, perfeito" |
| A11 | GPU need | The window (gpui) needs a GPU driver: Vulkan on Linux, Direct3D 11 on Windows. Image processing runs on the CPU (AD-006). Stated in `README.md` and both packages' `README.txt` | User answer | y - user: "É pq no futuro podemos usar wgpu... Ainda não temos aceleração por gpu..." |
| A12 | Windows verification | Automated checks stay at build level: the zip's contents, the recursive DLL import closure, imported symbols, the C runtime and the subsystem via `x86_64-w64-mingw32ucrt-objdump -p`. Every run on Windows is a manual walk the user does on their Windows PC | User answer | y - user: "Não tenho VM mas tenho um windows, posso ir testando para ti" |
| A13 | gpui Windows shaders | Vendor `gpui-pre-windows` 0.3.15 through `[patch.crates-io]`; compile its HLSL at runtime from source embedded in the binary (`D3DCompile`) | Its `build.rs` precompiles only when the build host is Windows, so a release cross-build fails (design.md) | y - user: "9. Aprovado" (AD-021) |
| A14 | Windows cache directory | `%LOCALAPPDATA%\focus-stacker\cache` | `$XDG_CACHE_HOME` and `$HOME` are normally unset on Windows | n |
| A15 | Start folder without an argument | `%USERPROFILE%` on Windows, `$HOME` on Linux | `stacker-ui/src/main.rs:6-12` reads `HOME` only | n |
| A16 | Cache memory behaviour on Windows | Unbuffered writes (`FILE_FLAG_NO_BUFFERING`); read-ahead and page release are no-ops (memmap2's `advise_range` is `cfg(unix)`) | The realmem target stays Linux-only | n |
| A17 | Windows tests | The default test suite compiles for the Windows target (`--no-run`); Linux-only tests are gated to `target_os = "linux"`; nothing runs on Windows automatically | A12 | n |
| A18 | Version report | `focus-stacker --version` prints the app version and the LibRaw, libvips and OpenCV versions loaded at run time, and exits 0 without a window | A headless proof that every library resolves from the package | n |
| A19 | libvips feature set | Whatever Debian's libvips 8.16.1 and MSYS2's libvips 8.19.0 link. Their modules directories are not shipped | The user accepts the distributions' builds | y - user: "2. Oxe, somos GPL-3!" |
| A20 | Dev builds | `cargo build` / `cargo test` stay as today: system pkg-config libraries, no RPATH, no vendor prefix. Only the package scripts set the package-mode environment | User answer | y - user: "em debug pode tudo ser dinâmico..." |
| A21 | GPL libraries in the packages | Accepted. Debian's libvips links libfftw3 (GPL-2.0+), libimagequant (GPL-3.0+) and, through libtiff, libjbig (GPL-2.0+); MSYS2's do the same with fftw and jbigkit. Each package as a whole is distributed under GPL-3.0 terms; the project's own source stays LGPL-3.0-or-later, which may be combined into a GPL-3.0 work. The licence check (PKG-30) now refuses only licences that cannot join a GPL-3.0 work | User answer | y - user: "2. Oxe, somos GPL-3!" |
| A22 | Linux library sources | Every bundled library comes from the build host's Debian 13 packages, copied from the `ldd` closure: LibRaw 0.21.4, libvips 8.16.1, OpenCV 4.10.0, GLib 2.84.4 and their dependencies (today 129 entries, about 110 of them bundled). No own build for Linux | Same versions as the dev build | y - user: "3. Usar do debian" |
| A23 | Linux system allowlist | glibc (`libc`, `libm`, `libdl`, `libpthread`, `librt`, `libresolv`, the loader, `linux-vdso`), `libstdc++`, `libgcc_s`, the GPU drivers and loaders (Vulkan, GL), X11/xcb/xkbcommon, Wayland, fontconfig and freetype stay on the system; everything else in the closure is bundled | User's revision lists glibc, libstdc++, GPU drivers, X11/Wayland and fontconfig; freetype goes with fontconfig, which loads it | y - user: "Confirma sim" (context.md: "The system keeps glibc, libstdc++, GPU drivers, X11/Wayland and fontconfig, per the allowlist"); freetype: n |
| A24 | Clean-environment check | `packaging/clean-run.sh` runs the packaged `focus-stacker --version` inside a `bwrap` sandbox whose library directories hold only the allowlisted host libraries, with an empty environment. No VM | Proves the RPATH and the bundle without a second machine; `bwrap` runs unprivileged on this host | n |
| A25 | Windows runtime DLLs | `libstdc++-6.dll`, `libgcc_s_seh-1.dll` and `libwinpthread-1.dll` come from MSYS2's UCRT64 GCC runtime (GCC 16), not from Debian's GCC 14 runtime | libstdc++ is backward compatible, so the newer runtime serves code built by both compilers; the symbol check (PKG-41) proves it per build | n |

**Closed questions (2026-12-05, context.md):**

- **Q1 - LibRaw on Windows: closed.** MSYS2 UCRT64's LibRaw 0.22.3 as it ships (user: "1. Pode usar 0.22.3, não acho que vá dar ruim."). Linux stays on Debian's 0.21.4; the bindings regenerate from each target's headers.
- **Q2 - GPL in the distributions' libvips and libtiff: closed.** Accepted (user: "2. Oxe, somos GPL-3!"). No minimal builds; the packages are GPL-3.0 as a whole (A21).
- **Q3 - OpenCV on Linux: closed.** Debian's 4.10.0 as it ships (user: "3. Usar do debian").
- **Q4 - UCRT toolchain: closed.** Installed (user: "ming w64 ucrt64 instalado").

- **Q5 - Source for a GPL-3.0 package: closed.** No source archive for now; it is a precondition of any public release (user: "Segue o packing fio. Sem source empacotado, só preciso da version de windows para poder usar de verdade... Eu sei que preciso mas ainda não vou fazer release!"). The same answer puts the Windows zip first.

**Open questions:** none - all resolved or logged above.

---

## User Stories

### P1: Windows source compatibility ⭐ MVP

**User Story**: As the developer, I want the workspace to compile for Windows so that a Windows artifact can exist at all.

**Why P1**: Today it does not compile for Windows: `std::os::unix` (`io/raw.rs:49`, `io/cache.rs:156`), `libc::O_DIRECT` (`io/cache.rs:161`), memmap2 `advise_range`/`unchecked_advise_range` (`io/cache.rs:488-524`, `cfg(unix)` in memmap2).

**Acceptance Criteria**:

1. PKG-01: The workspace, including its test targets, SHALL compile for `x86_64-pc-windows-gnu` with the release profile on the Linux build host.
2. PKG-02: The source SHALL reach `std::os::unix`, `libc::O_DIRECT`, `Mmap::advise_range`, `Mmap::unchecked_advise_range` and `/proc/self` only inside items gated by `cfg(unix)` or `cfg(target_os = "linux")`.
3. PKG-03: WHEN the cache base is resolved for Windows with `LOCALAPPDATA` set THEN it SHALL be `<LOCALAPPDATA>\focus-stacker\cache`.
4. PKG-04: IF the cache base is resolved for Windows with `LOCALAPPDATA` unset or empty THEN it SHALL be `Error::Invalid` whose message names `LOCALAPPDATA`.
5. PKG-05: WHEN the start folder is resolved for Windows with no path argument THEN it SHALL be `USERPROFILE`; for Linux it SHALL be `HOME`; with neither set it SHALL be `.`.
6. PKG-06: WHEN a RAW file at a path with non-ASCII characters (`C:\Fotos\Ação\IMG_0001.CR3`) is opened in the app on Windows THEN its thumbnail and its stack SHALL appear as for an ASCII path (manual walk, A12).
7. PKG-07: WHEN a group of JPEG, PNG or TIFF files in a non-ASCII folder is stacked on Windows THEN the TIFF SHALL be written into that folder's `stacked/` (manual walk, A12).
8. PKG-08: WHEN a stacking run ends (done, failed or cancelled) THEN every frame mapping SHALL be dropped before its run directory is removed, and the run directory SHALL no longer exist.
9. PKG-09: IF the unbuffered open or first write of a cache frame is refused with the platform's invalid-argument code (`EINVAL` on Linux, `ERROR_INVALID_PARAMETER` = 87 on Windows) THEN the frame SHALL be written buffered.
10. PKG-10: The Linux cache base (`$XDG_CACHE_HOME/focus-stacker`, else `~/.cache/focus-stacker`), direct I/O and page advice SHALL stay unchanged, and the existing Linux test suites SHALL pass.

**Independent Test**: The Windows cross-build of the workspace and its tests succeeds; the platform rules (PKG-03, 04, 05, 09) are pure functions taking the OS and the environment, tested on Linux.

---

### P1: Library sources for the packages ⭐ MVP

**User Story**: As the developer, I want each package's shared libraries to come from pinned, checked sources, built or fetched once per target, so that both packages are reproducible.

**Why P1**: The user's revision: dynamic linking with the libraries bundled, Windows DLLs from MSYS2 when the versions match, our own mingw builds when they do not.

**Acceptance Criteria**:

1. PKG-11: WHEN `packaging/vendor.py x86_64-pc-windows-gnu` runs THEN the own-build prefix `~/.cache/focus-stacker-vendor/x86_64-pc-windows-gnu/prefix` SHALL hold shared OpenCV 4.10.0 with exactly the modules core, imgproc, features2d, flann, calib3d and video, with headers and import libraries.
2. PKG-12: WHEN the cache already holds the pinned OpenCV build and every pinned MSYS2 package THEN `vendor.py` and `msys2_fetch.py` SHALL download nothing and compile nothing, and print `cached <name>` for each.
3. PKG-13: IF a downloaded archive's SHA-256 differs from its pin THEN `vendor.py` or `msys2_fetch.py` SHALL delete it, name it and exit non-zero.
4. PKG-14: WHILE `vendor.py`, `msys2_fetch.py` or a package command runs, it SHALL hold the build lock (`flock` on `$FOCUS_STACKER_BUILD_LOCK`) and run every compiler step with at most 2 parallel jobs.
5. PKG-15: WHILE the package-mode environment is not set (debug and dev builds, `cargo build` / `cargo test`) the build SHALL link the system's shared libraries found through pkg-config, as today, with no RPATH entry.
6. PKG-37: WHEN `packaging/msys2_fetch.py` runs THEN `~/.cache/focus-stacker-vendor/x86_64-pc-windows-gnu/msys2` SHALL hold the extracted `ucrt64/` tree of every package pinned in `packaging/msys2.toml`, each from `repo.msys2.org/mingw/ucrt64/` at its pinned version.
7. PKG-38: WHEN a pinned MSYS2 package is extracted THEN every `.pc` file in it SHALL have its `prefix=` rewritten to the extracted `ucrt64` directory, so `pkg-config --cflags` and `--libs` with `PKG_CONFIG_LIBDIR` set to it name only paths inside the cache.
8. PKG-43: WHEN `packaging/msys2_fetch.py lock <package>...` runs THEN `packaging/msys2.toml` SHALL pin the named packages and their transitive runtime dependencies (`%DEPENDS%` in the UCRT64 repository database `ucrt64.db`), each with the version and SHA-256 the database lists, except the names on its `skip` list.

**Independent Test**: Run `vendor.py` and `msys2_fetch.py` twice; the second runs report every entry as cached and make no network request; `pkg-config --modversion glib-2.0` against the MSYS2 tree prints the pinned version.

---

### P1: Linux tar.gz ⭐ MVP

**User Story**: As the developer, I want one command that produces a Linux tar.gz I can hand to someone.

**Why P1**: First half of the request ("possa ser redistribuído no Linux"), in the format of the revision.

**Acceptance Criteria**:

1. PKG-16: WHEN `packaging/package-linux.sh` runs THEN it SHALL produce `dist/focus-stacker-<version>-linux-x86_64.tar.gz` holding one folder `focus-stacker-<version>/` with the executable `focus-stacker`, `lib/`, `LICENSES/` and `README.txt`, with `<version>` the workspace version.
2. PKG-17: The packaged executable SHALL carry `DT_RPATH` `$ORIGIN/lib` and no `DT_RUNPATH`, and every library in its `ldd` closure SHALL either match `packaging/allow-linux.txt` or be a file in `lib/`.
3. PKG-18: IF a library in the closure is neither allowlisted nor found on the build host THEN the package command SHALL name it, exit non-zero and leave no artifact in `dist/`.
4. PKG-19: WHEN the package command finishes THEN it SHALL print the glibc floor: the highest `GLIBC_` and `GLIBCXX_` symbol versions required by the executable and every file in `lib/`.
5. PKG-20: WHEN `focus-stacker --version` runs THEN it SHALL print the app version and the LibRaw, libvips and OpenCV versions, exit 0 and open no window.
6. PKG-21: WHEN the user extracts the tar.gz on another Linux desktop at or above the floor without the vendor libraries and runs `focus-stacker` THEN it SHALL open its window and stack a group (manual walk).
7. PKG-39: `lib/` SHALL hold no library that matches `packaging/allow-linux.txt`, and no file in `lib/` SHALL carry a `DT_RUNPATH`.
8. PKG-40: WHEN the packaged `focus-stacker --version` runs under `packaging/clean-run.sh` (a `bwrap` sandbox whose library directories hold only the allowlisted host libraries, `env -i`, no `LD_LIBRARY_PATH`) THEN it SHALL print the four version lines and exit 0.

**Independent Test**: Extract the tar.gz; `readelf -d` shows `RPATH [$ORIGIN/lib]`; `ldd` resolves every non-allowlisted library inside `lib/`; `clean-run.sh` prints the four versions.

---

### P1: Windows portable zip ⭐ MVP

**User Story**: As the developer, I want one command on my Linux machine that produces the Windows zip.

**Why P1**: Second half of the request ("servir para Windows também, empacotando as DLLs dos vendors junto").

**Acceptance Criteria**:

1. PKG-22: WHEN `packaging/package-windows.sh` runs on the Linux build host THEN it SHALL produce `dist/focus-stacker-<version>-windows-x86_64.zip` holding one folder `focus-stacker-<version>/` with `focus-stacker.exe`, the DLLs of PKG-23 beside it, `README.txt` and `LICENSES/`.
2. PKG-23: Every DLL in the recursive import closure of `focus-stacker.exe` (`objdump -p`) SHALL either match `packaging/allow-windows.txt` (Windows 10 22H2 system DLLs) or be a file beside the `.exe`, and the zip SHALL hold no DLL outside that closure.
3. PKG-24: IF a DLL in the closure is neither allowlisted nor found in the own-build prefix or the MSYS2 tree THEN the package command SHALL name it and the module that imports it, exit non-zero and leave no zip in `dist/`.
4. PKG-25: The PE header of `focus-stacker.exe` SHALL declare the Windows GUI subsystem, so no console opens when it starts from Explorer.
5. PKG-26: WHEN `focus-stacker.exe --version` runs from a Windows console THEN it SHALL print the app version and the LibRaw, libvips and OpenCV versions in that console and exit 0 (manual walk, A12).
6. PKG-27: WHEN the user extracts the zip on Windows 10 22H2 or 11 x64 with no development tools, into a folder whose path has a space and a non-ASCII character, and opens `focus-stacker.exe` THEN the window SHALL draw and a group SHALL stack (manual walk, A12; proves the embedded shaders of A13 and the bundled DLLs).
7. PKG-28: The release cross-build SHALL compile `gpui-pre-windows` from the vendored, patched copy (A13).
8. PKG-41: IF a module in the closure imports a symbol that the DLL shipped under that name does not export THEN the package command SHALL name the module, the DLL and the symbol, exit non-zero and leave no zip.
9. PKG-42: IF the `.exe` or any DLL in the closure imports `msvcrt.dll` THEN the package command SHALL name the module, exit non-zero and leave no zip (one C runtime per process, A3).

**Independent Test**: Unzip; the DLL collector lists every import resolved to an allowlisted name or a file beside the `.exe`, no `msvcrt.dll`, every imported symbol exported, and "Windows GUI"; the user's walk on their Windows PC.

---

### P1: Licence compliance ⭐ MVP

**User Story**: As the developer, I want each artifact to carry what the licences require, so handing it out is lawful.

**Why P1**: LGPL and Apache-2.0 libraries ship inside both packages.

**Acceptance Criteria**:

1. PKG-29: The repo SHALL hold `COPYING` (GPL-3.0 text) and `COPYING.LESSER` (LGPL-3.0 text), and every crate's `Cargo.toml` SHALL declare `license = "LGPL-3.0-or-later"` (added by the orchestrator, no task; checked by C29).
2. PKG-30: IF a shipped library (a file in the Linux `lib/`, a DLL in the zip) has no licence row in `packaging/linux-libs.toml`, `packaging/msys2.toml` or `packaging/vendors.toml`, or its licence is not on the GPL-3.0-compatible list in design.md (for example GPL-2.0-only, CDDL, or a BSD licence with an advertising clause), THEN the package command SHALL name it and its licence and exit non-zero.
3. PKG-31: Each package's notices SHALL include the licence text of every component it ships: the app (LGPL-3.0-or-later), every library in `lib/` or beside the `.exe` (LibRaw LGPL-2.1, libvips, GLib and the other LGPL libraries, fftw, jbig and the other GPL libraries, OpenCV Apache-2.0 with its NOTICE, the codecs, the GCC runtime on Windows), every Rust crate in the release dependency graph, and the bundled fonts and icons.
4. PKG-32: WHEN `focus-stacker --licenses` runs THEN it SHALL print the notices of PKG-31 and exit 0 without a window; both packages SHALL also carry them as files in `LICENSES/`.
5. PKG-33: IF a Rust crate in the release dependency graph has a licence outside the accepted list in design.md THEN the package command SHALL name the crate and exit non-zero.
6. PKG-35: The notices SHALL state, for each shipped library, its version, its licence and the file it ships as; for each LGPL library also that a compatible build can replace that file.
7. PKG-36: `README.md` and both packages' `README.txt` SHALL state the system requirements: Linux x86_64 with glibc at or above the printed floor and a Vulkan driver; Windows 10 22H2 or 11 x64 with Direct3D 11; image processing on the CPU.
8. PKG-44: `THIRD-PARTY-NOTICES.txt`, `README.md` and both packages' `README.txt` SHALL state that each package as a whole is distributed under GPL-3.0 terms and that the project's own source is LGPL-3.0-or-later, and `LICENSES/` SHALL hold the GPL-3.0 text.

**Independent Test**: The component list in the notices matches the files in `lib/` and beside the `.exe`, the pin files and `cargo metadata` for each target.

---

## Edge Cases

- IF the Linux executable runs below its glibc floor THEN the loader's own error appears; accepted (A9), the floor is printed and documented (PKG-19, PKG-36).
- IF two package commands run at once THEN the second SHALL wait on the build lock (PKG-14).
- WHEN stale run directories from a crashed run exist THEN `clean_stale` SHALL remove them at the next start, on both platforms.
- IF a pinned MSYS2 package has left `repo.msys2.org` THEN `msys2_fetch.py` SHALL name the pin and exit non-zero; an archive already in the download cache is reused (PKG-12).
- IF the target Linux host has its own libvips 8.16 with modules in `/usr/lib/x86_64-linux-gnu/vips-modules-8.16` THEN Debian's bundled libvips may load them (its module path is compiled in); accepted, the app uses only the built-in JPEG, PNG and TIFF loaders.
- IF the target Linux host has another copy of a bundled soname THEN the packaged executable SHALL load the copy in `lib/` (`DT_RPATH` is searched before the system and before `LD_LIBRARY_PATH`), proven by PKG-40.

---

## Requirement Traceability

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| PKG-01 | P1: Windows source compatibility | Tasks | Pending |
| PKG-02 | P1: Windows source compatibility | Tasks | Pending |
| PKG-03 | P1: Windows source compatibility | Tasks | Pending |
| PKG-04 | P1: Windows source compatibility | Tasks | Pending |
| PKG-05 | P1: Windows source compatibility | Tasks | Pending |
| PKG-06 | P1: Windows source compatibility | Tasks | Pending |
| PKG-07 | P1: Windows source compatibility | Tasks | Pending |
| PKG-08 | P1: Windows source compatibility | Tasks | Pending |
| PKG-09 | P1: Windows source compatibility | Tasks | Pending |
| PKG-10 | P1: Windows source compatibility | Tasks | Pending |
| PKG-11 | P1: Library sources for the packages | Tasks | Pending |
| PKG-12 | P1: Library sources for the packages | Tasks | Pending |
| PKG-13 | P1: Library sources for the packages | Tasks | Pending |
| PKG-14 | P1: Library sources for the packages | Tasks | Pending |
| PKG-15 | P1: Library sources for the packages | Tasks | Pending |
| PKG-37 | P1: Library sources for the packages | Tasks | Pending |
| PKG-38 | P1: Library sources for the packages | Tasks | Pending |
| PKG-43 | P1: Library sources for the packages | Tasks | Pending |
| PKG-16 | P1: Linux tar.gz | Tasks | Pending |
| PKG-17 | P1: Linux tar.gz | Tasks | Pending |
| PKG-18 | P1: Linux tar.gz | Tasks | Pending |
| PKG-19 | P1: Linux tar.gz | Tasks | Pending |
| PKG-20 | P1: Linux tar.gz | Tasks | Pending |
| PKG-21 | P1: Linux tar.gz | Tasks | Pending |
| PKG-39 | P1: Linux tar.gz | Tasks | Pending |
| PKG-40 | P1: Linux tar.gz | Tasks | Pending |
| PKG-22 | P1: Windows portable zip | Tasks | Pending |
| PKG-23 | P1: Windows portable zip | Tasks | Pending |
| PKG-24 | P1: Windows portable zip | Tasks | Pending |
| PKG-25 | P1: Windows portable zip | Tasks | Pending |
| PKG-26 | P1: Windows portable zip | Tasks | Pending |
| PKG-27 | P1: Windows portable zip | Tasks | Pending |
| PKG-28 | P1: Windows portable zip | Tasks | Pending |
| PKG-41 | P1: Windows portable zip | Tasks | Pending |
| PKG-42 | P1: Windows portable zip | Tasks | Pending |
| PKG-29 | P1: Licence compliance | Tasks | Pending |
| PKG-30 | P1: Licence compliance | Tasks | Pending |
| PKG-31 | P1: Licence compliance | Tasks | Pending |
| PKG-32 | P1: Licence compliance | Tasks | Pending |
| PKG-33 | P1: Licence compliance | Tasks | Pending |
| PKG-35 | P1: Licence compliance | Tasks | Pending |
| PKG-36 | P1: Licence compliance | Tasks | Pending |
| PKG-44 | P1: Licence compliance | Tasks | Pending |

**Coverage:** 43 total, 43 mapped to tasks (PKG-34 deferred to the first public release).

---

## Decisions to record on approval

Not written to `.specs/STATE.md` until the user approves this revision. The numbers assume the segmentation-models spec records AD-023 to AD-025 first; if it does not, the orchestrator takes the next free numbers.

- **AD-026 (supersedes AD-019).** Release package builds link dynamically on Linux and Windows, and every non-system shared library ships inside the package: Linux in `lib/` beside the executable, found through `DT_RPATH` `$ORIGIN/lib`; Windows beside `focus-stacker.exe`. Linux takes every bundled library from the build host's Debian packages as they ship (LibRaw 0.21.4, libvips 8.16.1, OpenCV 4.10.0, ...). Windows takes pinned, SHA-256-checked MSYS2 UCRT64 packages as they ship (libvips 8.19.0, LibRaw 0.22.3, GLib, the codecs, the GCC runtime), and builds only OpenCV 4.10.0 (six modules) itself, because MSYS2 has only OpenCV 5.0. Dev builds are unchanged. Reason: the user, "facilita muito empacotarmos as libs e linkar dinamicamente", "Se o MSYS2 bater certinho, beleza, senão vamos ter que ver", "1. Pode usar 0.22.3 ... 2. Oxe, somos GPL-3! 3. Usar do debian". Trade-off: large packages (the distributions' libvips pulls about a hundred libraries), RAW decoding at LibRaw 0.21.4 on Linux and 0.22.3 on Windows, libvips 8.16 versus 8.19, and a library table to keep current.
- **AD-027 (supersedes AD-020; absorbs the format part of AD-025).** Distribution is `focus-stacker-<version>-linux-x86_64.tar.gz` (one folder: `focus-stacker`, `lib/`, `LICENSES/`, `README.txt`, later the models bundle) and `focus-stacker-<version>-windows-x86_64.zip` (one folder: `focus-stacker.exe`, its DLLs, `LICENSES/`, `README.txt`, later the models bundle). Windows is cross-compiled on the user's Linux with Debian's UCRT mingw-w64 (`x86_64-w64-mingw32ucrt`, POSIX threads) for `x86_64-pc-windows-gnu`. No installer, no macOS build, no CI, no code signing, no auto-update. Windows is checked automatically at build level only (import closure, imported symbols, C runtime, subsystem); every run on Windows is a manual walk on the user's PC.
- **AD-018, amended.** The project's source stays LGPL-3.0-or-later. Each distributed package bundles GPL libraries (fftw, jbig, libimagequant) and is therefore distributed, as a whole, under GPL-3.0 terms; the notices and README say so. Every shipped library must carry a GPL-3.0-compatible licence. Replace "Every release ships `focus-stacker-<version>-source.tar.gz` ... so a static build stays relinkable" with: "A complete source archive per package (the app source and the source of every library it ships) is a precondition of the first public release; until then the packages stay with the user (Q5)." LibRaw stays under its LGPL-2.1 option, because CDDL cannot join a GPL work. Reason: the user, "2. Oxe, somos GPL-3!".
- **AD-022, amended.** The printed glibc floor covers the executable and every library in `lib/`.

---

## Sources

- User request, 2026-12-04: "Preciso que esse app não apenas possa ser redistribuído no Linux mas possa servir para Windows também, empacotando as DLLs dos vendors junto."
- User answers, 2026-12-05: "ming w64 ucrt64 instalado"; "1. Pode usar 0.22.3, não acho que vá dar ruim. 2. Oxe, somos GPL-3! 3. Usar do debian" (`context.md`, "Toolchain installed" and "Answers to Q1-Q3").
- User revision, 2026-12-05: "Já que vamos usar um tar gz e um zip para as coisas, facilita muito empacotarmos as libs e linkar dinamicamente e foda-se. O que acha?"; "Confirma sim. Sobre as libs, depende daaaas versões. Se o MSYS2 bater certinho, beleza, senão vamos ter que ver" (`context.md`).
- `.specs/STATE.md`: AD-003 to AD-007; AD-018 to AD-022 (this feature). `.specs/features/segmentation-models/spec.md`: D1, D7, SHIP-01..06, the proposed AD-025.
- `crates/stacker-core/build.rs` (pkg-config `libraw_r` >= 0.21, `vips` >= 8.6, bindgen over `cpp/wrapper_libraw.h` and `cpp/wrapper_vips.h`); `crates/stacker-core/Cargo.toml` (`opencv` 0.102, `clang-runtime`, `features2d`, `calib3d`, `video`, `imgproc`). libvips operations called: `jpegload`, `pngload`, `tiffload`, `tiffsave`, `jpegsave`, `pngsave`, `thumbnail`, `thumbnail_buffer`, `icc_transform`, `autorot`, `cast`.
- Build host (pkg-config, dpkg, `ldd --version`, 2026-12-05): LibRaw 0.21.4, libvips 8.16.1, OpenCV 4.10.0, GLib 2.84.4, libtiff 4.7.0, libjpeg-turbo 2.1.5, libpng 1.6.48, lcms2 2.16, libexif 0.6.25, expat 2.9.0, glibc 2.41; Debian mingw-w64 12.0.0 with GCC 14.2 (`libmsvcrt.a` is the msvcrt one; `gcc-mingw-w64-ucrt64` 14.2.0 available, "using the POSIX thread model"). `ldd target/release/stacker-ui`: 129 libraries, including `libfftw3.so.3`, `libjbig.so.0`, `librsvg-2.so.2`, `libcfitsio.so.10`, `libopencv_dnn.so.410`.
- packages.msys2.org, 2026-12-05: `mingw-w64-ucrt-x86_64-libvips` 8.19.0-1 (depends on fftw, cfitsio, matio, librsvg, pango, cairo, openexr, libarchive, libraw and more; modules dir `vips-modules-8.19`); `mingw-w64-ucrt-x86_64-opencv` 5.0.0-8 (27 dependencies incl. ffmpeg, tesseract-ocr, hdf5, ogre3d, gst-plugins-base, vulkan-loader; optional qt6-5compat, vtk; DLLs `libopencv_*-500.dll`); `mingw-w64-ucrt-x86_64-libraw` and `mingw-w64-x86_64-libraw` 0.22.3-1 (`libraw_r-25.dll`, depends on omp); `glib2` 2.90.2-1; `libtiff` 4.7.2-2 (depends on jbigkit); `libjpeg-turbo` 3.2.1-1; `libpng` 1.6.59-2; `lcms2` 2.20-1; `libexif` 0.6.26-1; `gettext-runtime` 1.0-1; `gcc-libs` 16.2.0-7; `libwinpthread` 14.0.0.r777. The `mingw-w64-libvips` and `mingw-w64-opencv` base pages list no MINGW64 package.
- libvips ChangeLog 8.17-8.19 and `libvips/include/vips/vips.h` at master (2026-12-05): no entry removes or renames a function the FFI binds; `vips_thread_shutdown` is still declared `VIPS_API` in `vips.h`; 8.19 builds `deprecated` off by default, which drops only `vips7compat.h`; 8.17 renamed `thumbnail`'s profile options (the app passes none). LibRaw Changelog 0.22: additions only to the structures and calls the FFI reads; 64-bit data-callback offsets (unused here).
- msys2.org/news: 2026-03-15 "Deprecating the MINGW64 Environment"; 2026-10-24 "we've recently begun dropping MINGW64 builds from leaf packages".
- Debian `/usr/share/doc/*/copyright`: LibRaw "LGPL-2.1 or CDDL-1.0", libvips "LGPL-2.1", OpenCV "Apache-2.0 AND BSD-3-Clause". Crate metadata: gpui-pre, gpui-component, gpui-kit, gpui-base, gpui-kit-assets "Apache-2.0"; `opencv` crate "MIT"; gpui-kit-assets `LICENSE-LUCIDE`.
- `gpui-pre-windows-0.3.15/build.rs`, `src/directx_renderer.rs:1755-1887`; `memmap2-0.9.12/src/lib.rs:1027-1046`.

---

## Success Criteria

- [ ] A person with a Linux desktop at or above the floor extracts the tar.gz, runs `focus-stacker` and stacks a group without installing anything.
- [ ] A person with Windows 10 22H2 or 11 x64 extracts the zip, runs `focus-stacker.exe` and stacks a group without installing anything.
- [ ] Every shipped library carries a GPL-3.0-compatible licence, and both packages state that they are GPL-3.0 as a whole.
