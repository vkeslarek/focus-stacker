# Packaging Specification

**Status**: Draft. Questions Q1-Q9 are answered (`context.md`); waiting for the user's approval of the spec.
**Decisions**: `context.md` (the user's words), AD-018 to AD-022 in `.specs/STATE.md`.

## Problem Statement

Focus Stacker runs only on the developer's Debian 13 machine. It loads the system's LibRaw, libvips and OpenCV as shared libraries found through pkg-config, and its core calls Linux-only APIs: `O_DIRECT`, `madvise`, `std::os::unix` and `$XDG_CACHE_HOME`. Nobody can run it without installing the same packages, and it does not compile for Windows. The user wants one executable per platform that can be handed to anyone, for Linux and for Windows, with every vendor library inside. Both are built on the user's Linux machine while the app is a prototype.

## Goals

- [ ] One command on the developer's Linux machine produces a single Linux executable. LibRaw, libvips with GLib, and OpenCV are linked into it statically, and it runs on an x86_64 Linux machine at or above the printed glibc floor that does not have these libraries installed.
- [ ] One command on the same machine cross-compiles a single Windows executable, with the same libraries linked in statically, and puts it in a portable zip that runs on Windows 10 22H2 or 11 x64.
- [ ] Every artifact carries the licence notices of what it contains and contains no GPL code. The app's source, with the LGPL library sources, is shipped beside the artifacts so anyone can relink.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| macOS build | User: "MacOS ainda não entra" |
| Installers (MSI, NSIS, Inno Setup), AppImage, Flatpak, .deb, .rpm | User: Linux "executável direto", Windows "Zip portátil", "Vamos deixar tudo simples" |
| Native Windows builds, Windows VM, Wine | User: "O Windows é compilado dentro do linux"; "Não tenho VM mas tenho um windows, posso ir testando para ti" |
| CI (GitHub Actions or other) | User: "Não por enquanto, não está no github, é só um protótipo" |
| Code signing | User: "Não precisa" |
| Auto-update | Not requested |
| ARM64 (Linux aarch64, Windows on ARM) | Not requested; Windows target is x64 only (user: "Sim, perfeito" to Q4) |
| GPU image processing (wgpu) | AD-006: processing stays on the CPU; user: "no futuro podemos usar wgpu... Ainda não temos aceleração por gpu" |
| Older glibc floor (older build root, zig) | User: "Ok por enquanto" to the build-host floor (Q3) |
| libvips formats the app does not use (WebP, HEIF/AVIF, SVG, PDF, GIF, JXL, OpenEXR, FITS, ...) | The app reads JPEG, PNG, TIFF and writes TIFF (focus-stacker A11); each extra codec adds build time, size and licence notices |
| File associations, desktop entry, Start-menu shortcut, icon resource | Need an installer or desktop integration, which the formats above exclude |
| `real-data` tests (AD-005) on Windows | They read `/proc/self/status` and create Unix symlinks |

---

## Assumptions & Open Questions

Not legal advice: the licence reasoning below is the author's reading of the licences, recorded so the user can check it.

| # | Assumption / decision | Chosen default | Rationale | Confirmed? |
| - | --------------------- | -------------- | --------- | ---------- |
| A1 | Linux artifact | One executable file `dist/focus-stacker-<version>-linux-x86_64`, run directly | User answer | y - user: "Formato no Linux: executável direto" |
| A2 | Windows artifact | `dist/focus-stacker-<version>-windows-x86_64.zip`: one folder with `focus-stacker.exe`, `LICENSES/` and `README.txt`; no DLL beyond Windows system DLLs | User answer and correction | y - user: "Formato no Windows: Zip portátil"; "Ou seja, dá pra fazer TUDO estático" |
| A3 | Windows toolchain | Cross-compiled on Linux, target `x86_64-pc-windows-gnu`, Debian mingw-w64 (posix threads) from apt | Only apt toolchain; one GNU ABI for app and vendors (design.md "Toolchain") | y (Linux host) - user: "O Windows é compilado dentro do linux"; toolchain: author's choice under that answer |
| A4 | Link mode | Every vendor library static on both platforms: LibRaw, OpenCV (minimal), libvips (minimal) with GLib/GObject and its codecs | User prefers static, and the source is public | y - user: "Ligação estática pode ser uma boa, adoro isso"; "Ou seja, dá pra fazer TUDO estático" (AD-019) |
| A5 | Fallback if static Windows libvips fails (spike S4) | One self-contained `libvips-42.dll` with its dependencies linked into it, shipped in the zip. Used only after the user agrees | Closest thing to static | n - goes back to the user before use |
| A6 | App licence | LGPL-3.0-or-later: `COPYING` and `COPYING.LESSER` at the repo root, `license` field in every crate, written by the orchestrator | Orchestrator decision the user can change: the source is public; LGPLv3 is compatible with OpenCV's Apache-2.0 (LGPL-2.1-only is not); static LGPL libraries stay relinkable because the full source ships beside the artifacts (AD-018) | y - user: "O código é público e sem licença ainda. Se eu colocar LGPL, posso linkar tudo estático?"; "Cria o licencing LGPL-3 para mim" |
| A7 | LibRaw licence option | LGPL-2.1 (of its "LGPL-2.1 or CDDL-1.0" offer) | Consistent with an LGPL app; CDDL and GPL-family licences do not mix (AD-018) | y - orchestrator decision, changeable |
| A8 | Relinking material | `dist/focus-stacker-<version>-source.tar.gz`: the app source at the built commit, the vendor recipes, and the source tarballs of LibRaw, libvips, GLib and every other LGPL library linked in | LGPL lets a static link stand when the user can rebuild with a modified library; shipping the sources removes any dependence on a hosting site (the repo is not published online) | n |
| A9 | glibc floor | The build host's (Debian 13, up to 2.41); the package command prints the measured floor | User answer | y - user: "Ok por enquanto" |
| A10 | Windows floor | Windows 10 22H2 and Windows 11, x64 | User answer | y - user: "Sim, perfeito" |
| A11 | GPU need | The window (gpui) needs a GPU driver: Vulkan on Linux, Direct3D 11 on Windows. Image processing runs on the CPU (AD-006). Stated in `README.md` and the zip's `README.txt`; no software fallback | User answer | y - user: "É pq no futuro podemos usar wgpu... Ainda não temos aceleração por gpu..." |
| A12 | Windows verification | Automated checks stay at build level (the zip's contents, the executable's DLL import list via `x86_64-w64-mingw32-objdump -p`, its subsystem). Every run on Windows is a manual walk the user does on their Windows PC | User answer | y - user: "Não tenho VM mas tenho um windows, posso ir testando para ti" |
| A13 | gpui Windows shaders | Vendor `gpui-pre-windows` 0.3.15 through `[patch.crates-io]`; compile its HLSL at runtime from source embedded in the binary (`D3DCompile`) | Its `build.rs` precompiles only when the build host is Windows, so a release cross-build fails (design.md) | y - user: "9. Aprovado" (AD-021) |
| A14 | Windows cache directory | `%LOCALAPPDATA%\focus-stacker\cache` | `$XDG_CACHE_HOME` and `$HOME` are normally unset on Windows | n |
| A15 | Start folder without an argument | `%USERPROFILE%` on Windows, `$HOME` on Linux | `stacker-ui/src/main.rs:6-12` reads `HOME` only | n |
| A16 | Cache memory behaviour on Windows | Unbuffered writes (`FILE_FLAG_NO_BUFFERING`); read-ahead and page release are no-ops (memmap2's `advise_range` is `cfg(unix)`) | The realmem target stays Linux-only | n |
| A17 | Windows tests | The default test suite compiles for the Windows target (`--no-run`); Linux-only tests are gated to `target_os = "linux"`; nothing runs on Windows automatically | A12 | n |
| A18 | Version report | `focus-stacker --version` prints the app version and the LibRaw, libvips and OpenCV versions linked in, and exits 0 without a window | A headless proof that every library is inside | n |
| A19 | libvips feature set | Minimal: JPEG (libjpeg-turbo), PNG (libpng), TIFF (libtiff), ICC (lcms2), EXIF (libexif), expat, zlib; no modules, no other codecs | Only what focus-stacker reads and writes; a subset of the "web" set | n |
| A20 | Static only in release | Release package builds link every vendor statically from the vendor prefix, built once; debug and dev builds stay dynamic with the system pkg-config libraries | User answer | y - user: "Ok, sem problemas, compilar vai ser uma vez só em release, em debug pode tudo ser dinâmico..." |

**Open questions:** none. Q1-Q9 were answered on 2026-12-04 (`context.md`); rows marked `n` are the author's defaults for the user to correct.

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

### P1: Static vendor libraries ⭐ MVP

**User Story**: As the developer, I want LibRaw, libvips with GLib, and OpenCV built once per target as static archives so that both executables link them in.

**Why P1**: The user's "Ou seja, dá pra fazer TUDO estático"; the system packages are shared libraries with GPL modules (Debian's libvips pulls about 110 libraries and `vips-poppler`).

**Acceptance Criteria**:

1. PKG-11: WHEN `packaging/vendor.py <target>` runs for `x86_64-unknown-linux-gnu` or `x86_64-pc-windows-gnu` THEN the vendor prefix `~/.cache/focus-stacker-vendor/<target>/prefix` SHALL hold static archives (`.a`) and headers for LibRaw, libvips, GLib/GObject, OpenCV (core, imgproc, features2d, flann, calib3d, video) and the A19 codecs, and no shared library.
2. PKG-12: WHEN the vendor prefix of a target already holds every pinned version THEN `vendor.py` SHALL download nothing and compile nothing.
3. PKG-13: IF a downloaded archive's SHA-256 differs from its pin THEN `vendor.py` SHALL delete it, name it and exit non-zero.
4. PKG-14: WHILE `vendor.py` or a package command runs, it SHALL hold the build lock (`flock` on `$FOCUS_STACKER_BUILD_LOCK`) and run every compiler step with at most 2 parallel jobs.
5. PKG-15: WHILE no vendor environment is set (debug and dev builds, `cargo build` / `cargo test`) the build SHALL link the system's shared libraries found through pkg-config, as today; only the release package builds link the vendor prefix statically.

**Independent Test**: Run `vendor.py` twice for a target; the second run reports every vendor as cached and makes no network request; the prefix lists only `.a` files.

---

### P1: Linux single executable ⭐ MVP

**User Story**: As the developer, I want one command that produces a Linux executable I can hand to someone.

**Why P1**: First half of the request ("possa ser redistribuído no Linux").

**Acceptance Criteria**:

1. PKG-16: WHEN `packaging/package-linux.sh` runs THEN it SHALL produce the single file `dist/focus-stacker-<version>-linux-x86_64`, with `<version>` the workspace version.
2. PKG-17: The Linux executable's `NEEDED` entries (`readelf -d`) SHALL all be on `packaging/allow-linux.txt` (glibc, libgcc_s, libstdc++, and the X11/xcb/xkbcommon/fontconfig/freetype libraries gpui links), and none SHALL name LibRaw, libvips, GLib/GObject or OpenCV.
3. PKG-18: IF the executable needs a library not on the allowlist THEN the package command SHALL name it, exit non-zero and leave no artifact in `dist/`.
4. PKG-19: WHEN the package command finishes THEN it SHALL print the glibc floor: the highest `GLIBC_` and `GLIBCXX_` symbol versions the executable requires.
5. PKG-20: WHEN `focus-stacker --version` runs THEN it SHALL print the app version and the LibRaw, libvips and OpenCV versions, exit 0 and open no window.
6. PKG-21: WHEN the user runs the executable on another Linux desktop at or above the floor without the vendor libraries THEN it SHALL open its window and stack a group (manual walk).

**Independent Test**: `readelf -d` and `ldd` of the artifact show no vendor library; `--version` prints the three versions.

---

### P1: Windows portable zip ⭐ MVP

**User Story**: As the developer, I want one command on my Linux machine that produces the Windows zip.

**Why P1**: Second half of the request ("servir para Windows também, empacotando as DLLs dos vendors junto"), made static by the user's correction.

**Acceptance Criteria**:

1. PKG-22: WHEN `packaging/package-windows.sh` runs on the Linux build host THEN it SHALL produce `dist/focus-stacker-<version>-windows-x86_64.zip` holding one folder `focus-stacker-<version>` with `focus-stacker.exe`, `README.txt` and `LICENSES/`.
2. PKG-23: Every DLL that `focus-stacker.exe` imports (`x86_64-w64-mingw32-objdump -p`) SHALL be on `packaging/allow-windows.txt` (Windows 10 22H2 system DLLs), and the zip SHALL hold no `.dll` file.
3. PKG-24: IF `focus-stacker.exe` imports a DLL not on the allowlist THEN the package command SHALL name it, exit non-zero and leave no zip in `dist/`.
4. PKG-25: The PE header of `focus-stacker.exe` SHALL declare the Windows GUI subsystem, so no console opens when it starts from Explorer.
5. PKG-26: WHEN `focus-stacker.exe --version` runs from a Windows console THEN it SHALL print the app version and the LibRaw, libvips and OpenCV versions in that console and exit 0 (manual walk, A12).
6. PKG-27: WHEN the user extracts the zip on Windows 10 22H2 or 11 x64 with no development tools, into a folder whose path has a space and a non-ASCII character, and opens `focus-stacker.exe` THEN the window SHALL draw and a group SHALL stack (manual walk, A12; proves the embedded shaders of A13).
7. PKG-28: The release cross-build SHALL compile `gpui-pre-windows` from the vendored, patched copy (A13).

**Independent Test**: `objdump -p` lists only allowlisted DLLs and "Windows GUI"; the user's walk on their Windows PC.

---

### P1: Licence compliance ⭐ MVP

**User Story**: As the developer, I want each artifact to carry what the licences require, so handing it out is lawful.

**Why P1**: Static LGPL and Apache-2.0 code ships inside the executables.

**Acceptance Criteria**:

1. PKG-29: The repo SHALL hold `COPYING` (GPL-3.0 text) and `COPYING.LESSER` (LGPL-3.0 text), and every crate's `Cargo.toml` SHALL declare `license = "LGPL-3.0-or-later"` (added by the orchestrator, no task; checked by C29).
2. PKG-30: No artifact SHALL contain GPL- or AGPL-licensed code: every vendor recipe declares its licence, and `vendor.py` SHALL exit non-zero on a GPL or AGPL one.
3. PKG-31: Each artifact's notices SHALL include the licence text of every component linked in: the app (LGPL-3.0-or-later), LibRaw (LGPL-2.1), libvips, GLib and the other LGPL libraries, OpenCV (Apache-2.0 with its NOTICE), the codecs, the mingw runtime (Windows), every Rust crate in the release dependency graph, and the bundled fonts and icons.
4. PKG-32: WHEN `focus-stacker --licenses` runs THEN it SHALL print the notices of PKG-31 and exit 0 without a window; the Windows zip SHALL also carry them as files in `LICENSES/`.
5. PKG-33: IF a Rust crate in the release dependency graph has a licence outside the accepted list in design.md THEN the package command SHALL name the crate and exit non-zero.
6. PKG-34: WHEN a package command finishes THEN `dist/focus-stacker-<version>-source.tar.gz` SHALL exist, holding the app source at the built commit, `packaging/`, and the source tarball of every LGPL library linked in (A8).
7. PKG-35: The notices SHALL state, for each LGPL library, its version and that its source and the app's source are in `focus-stacker-<version>-source.tar.gz`, with the commands that rebuild the executable against a modified library.
8. PKG-36: `README.md` and the zip's `README.txt` SHALL state the system requirements: Linux x86_64 with glibc at or above the printed floor and a Vulkan driver; Windows 10 22H2 or 11 x64 with Direct3D 11; image processing on the CPU.

**Independent Test**: The component list in the notices matches the vendor recipes and `cargo metadata` for each target; the source archive rebuilds the vendor prefix offline from its tarballs.

---

## Edge Cases

- IF the Linux executable runs below its glibc floor THEN the loader's own error appears; accepted (A9), the floor is printed and documented (PKG-19, PKG-36).
- IF two package commands run at once THEN the second SHALL wait on the build lock (PKG-14).
- WHEN stale run directories from a crashed run exist THEN `clean_stale` SHALL remove them at the next start, on both platforms.
- IF spike S4 (static libvips for Windows) fails THEN packaging for Windows SHALL stop and the A5 fallback SHALL go to the user before any DLL is shipped.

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
| PKG-11 | P1: Static vendor libraries | Tasks | Pending |
| PKG-12 | P1: Static vendor libraries | Tasks | Pending |
| PKG-13 | P1: Static vendor libraries | Tasks | Pending |
| PKG-14 | P1: Static vendor libraries | Tasks | Pending |
| PKG-15 | P1: Static vendor libraries | Tasks | Pending |
| PKG-16 | P1: Linux single executable | Tasks | Pending |
| PKG-17 | P1: Linux single executable | Tasks | Pending |
| PKG-18 | P1: Linux single executable | Tasks | Pending |
| PKG-19 | P1: Linux single executable | Tasks | Pending |
| PKG-20 | P1: Linux single executable | Tasks | Pending |
| PKG-21 | P1: Linux single executable | Tasks | Pending |
| PKG-22 | P1: Windows portable zip | Tasks | Pending |
| PKG-23 | P1: Windows portable zip | Tasks | Pending |
| PKG-24 | P1: Windows portable zip | Tasks | Pending |
| PKG-25 | P1: Windows portable zip | Tasks | Pending |
| PKG-26 | P1: Windows portable zip | Tasks | Pending |
| PKG-27 | P1: Windows portable zip | Tasks | Pending |
| PKG-28 | P1: Windows portable zip | Tasks | Pending |
| PKG-29 | P1: Licence compliance | Tasks | Pending |
| PKG-30 | P1: Licence compliance | Tasks | Pending |
| PKG-31 | P1: Licence compliance | Tasks | Pending |
| PKG-32 | P1: Licence compliance | Tasks | Pending |
| PKG-33 | P1: Licence compliance | Tasks | Pending |
| PKG-34 | P1: Licence compliance | Tasks | Pending |
| PKG-35 | P1: Licence compliance | Tasks | Pending |
| PKG-36 | P1: Licence compliance | Tasks | Pending |

**Coverage:** 36 total, 36 mapped to tasks.

---

## Sources

- User request, 2026-12-04: "Preciso que esse app não apenas possa ser redistribuído no Linux mas possa servir para Windows também, empacotando as DLLs dos vendors junto."
- User answers and correction, 2026-12-04: `context.md`.
- `.specs/STATE.md`: AD-003, AD-004, AD-005, AD-006, AD-007; AD-018 to AD-022 (this feature).
- `crates/stacker-core/build.rs` (pkg-config `libraw_r` >= 0.21, `vips` >= 8.6, bindgen); `crates/stacker-core/Cargo.toml` (`opencv` 0.102, `clang-runtime`, `features2d`, `calib3d`, `video`, `imgproc`).
- Installed: LibRaw 0.21.4, libvips 8.16.1, OpenCV 4.10.0, glibc 2.41 (pkg-config, `ldd --version`).
- Debian `/usr/share/doc/*/copyright`: LibRaw "LGPL-2.1 or CDDL-1.0", libvips "LGPL-2.1", OpenCV "Apache-2.0 AND BSD-3-Clause". Crate metadata: gpui-pre, gpui-component, gpui-kit, gpui-base, gpui-kit-assets "Apache-2.0"; `opencv` crate "MIT"; gpui-kit-assets `LICENSE-LUCIDE`.
- https://github.com/libvips/build-win64-mxe and its `build.sh`: "web" and "all" dependency sets (the "all" set adds GPL fftw and poppler); targets `x86_64-w64-mingw32.{shared,static}`; a container runtime (Podman or Docker) is required; the static target refuses GPL libraries. Whether the static target leaves reusable `.a` archives: unverified.
- `gpui-pre-windows-0.3.15/build.rs`, `src/directx_renderer.rs:1755-1887`; `memmap2-0.9.12/src/lib.rs:1027-1046`.

---

## Success Criteria

- [ ] A person with a Linux desktop at or above the floor runs the one file and stacks a group without installing anything.
- [ ] A person with Windows 10 22H2 or 11 x64 extracts the zip, runs the one `.exe` and stacks a group without installing anything.
- [ ] Neither artifact contains GPL code, and the source archive rebuilds both.
