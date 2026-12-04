# Packaging Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, the walk, check_proofs, the Verifier and the screens sub-agent).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/packaging/design.md`
**Status**: Approved
**Approved**: 2026-12-04 - user: "O empacotamento está aprovado, já quebrou em tasks"
**Build**: `flock /tmp/claude-1000/s/460880431042/scratchpad/heavy.lock env CARGO_BUILD_JOBS=2 cargo build --workspace --all-targets`; `flock /tmp/claude-1000/s/460880431042/scratchpad/heavy.lock env CARGO_BUILD_JOBS=2 cargo clippy --workspace --all-targets -- -D warnings`; `cargo fmt --all -- --check`
**Run core**: `flock /tmp/claude-1000/s/460880431042/scratchpad/heavy.lock env CARGO_BUILD_JOBS=2 cargo test -p stacker-core -- --test-threads=1`
**Run ui**: `flock /tmp/claude-1000/s/460880431042/scratchpad/heavy.lock env CARGO_BUILD_JOBS=2 cargo test -p stacker-ui -- --test-threads=1`
**Run pkg**: `python3 -m unittest discover -s packaging/tests -v`

How the runs divide, and the machine rules:

- `core` and `ui` are the existing dev-mode suites (dynamic, system pkg-config libraries, AD-019). `pkg` is the standard-library Python suite of the packaging scripts. It needs no build.
- Every cargo, cmake, meson or vendor command holds `flock /tmp/claude-1000/s/460880431042/scratchpad/heavy.lock` with `CARGO_BUILD_JOBS=2` / 2 build jobs. Never run two heavy jobs at once. The package scripts read the same lock through `FOCUS_STACKER_BUILD_LOCK=/tmp/claude-1000/s/460880431042/scratchpad/heavy.lock`.
- No proof uses real images: no `--features real-data`, no `image_tests/`.
- Runs on Windows are manual walks by the user on their Windows PC (AD-020). They are listed in the Checks as `walk` proofs and recorded under `## Handoff` **Walked**.
- Downloads (apt packages, the Rust target, vendor tarballs) happen only during Execute, after the user's go-ahead. The apt set: `mingw-w64`, `meson`, `ninja-build`, `nasm`. The Rust target: `rustup target add x86_64-pc-windows-gnu`.
- `COPYING`, `COPYING.LESSER` and the crates' `license` field are written by the orchestrator, not by a task here (PKG-29).

---

## Test Coverage Matrix

> Generated from the codebase (`crates/*/tests/*.rs`, `#[cfg(test)]` modules in `stacker-core/src/io/cache.rs`), the earlier features' matrices, the spec and the design. Confirm before Execute. Guidelines found: none in the repository (no `AGENTS.md`, `CONTRIBUTING.md` or coverage config). Strong defaults applied.

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| Core platform rules (`platform.rs`) | unit | Every branch, 1:1 with PKG-03, 04, 05, 09, for both OS values | `#[cfg(test)]` in `crates/stacker-core/src/platform.rs` | Run core |
| Core I/O changes (`io/cache.rs`, `io/raw.rs`, `ffi/vips.rs`) | unit, integration | Existing tests keep passing unchanged (PKG-10); each new function has a test | `crates/stacker-core/src/io/*.rs`, `crates/stacker-core/tests/*.rs` | Run core |
| UI CLI (`cli.rs`) | unit | `--version` and `--licenses` output and exit codes; other args fall through | `#[cfg(test)]` in `crates/stacker-ui/src/cli.rs` | Run ui |
| Binary entry (`main.rs`), `build.rs`, cargo config, vendored gpui patch | none | build gate plus the lone build proofs | - | Build, plus cross-build proofs |
| Packaging Python (`vendor.py`, `closure.py`, `notices.py`) | unit | Every rule a criterion names: allowlist match, failure naming, floor, licence expressions, GPL refusal, SHA mismatch, cache hit | `packaging/tests/test_*.py` | Run pkg |
| Vendor recipes, package shell scripts, allowlists, README | none | lone proofs run on the produced prefix and artifacts | `packaging/recipes/*.sh`, `packaging/*.sh` | the lone proofs in Checks |

## Gate Check Commands

> Generated from the codebase. Confirm before Execute.

| Gate Level | When to Use | Command |
| ---------- | ----------- | ------- |
| Quick | A task whose tests live in one place | Run core, or Run ui, or Run pkg |
| Full | A task that changes core code the UI uses | Run core, then Run ui |
| Build | The last task of a phase, and config-only tasks | the `**Build**` line, then Full |
| Cross | Tasks that touch the Windows target | `flock /tmp/claude-1000/s/460880431042/scratchpad/heavy.lock env CARGO_BUILD_JOBS=2 cargo check --release --target x86_64-pc-windows-gnu -p gpui-kit` (from T1), widened to the workspace after T13 |
| Vendor | Recipe tasks | `flock /tmp/claude-1000/s/460880431042/scratchpad/heavy.lock python3 packaging/vendor.py <target> --only <lib>` |

Commands run one at a time.

---

## Execution Plan

Phases run in order. Tasks within a phase run in order.

### Phase 1: Spikes S1 and S3 (cheap, no vendor build)

S1 proves that gpui cross-compiles for `windows-gnu` with the AD-021 patch. S3 seeds the Linux allowlist from the binary that already exists in `target/release`. If S1 fails, stop: approach B (MSVC) goes back to the user.

```
T1 → T2
```

### Phase 2: Vendor machinery

```
T3 → T4
```

### Phase 3: Vendor recipes, spikes S4 and S2

S4 (static libvips + GLib for Windows) comes first because it carries the most risk. If it fails, stop and offer the user the A5 fallback. S2 is LibRaw and OpenCV. Each recipe is built for both targets, once, into the cache.

```
T5 → T6 → T7 → T8 → T9
```

### Phase 4: Core portability

```
T10 → T11 → T12 → T13
```

### Phase 5: Build integration and CLI

```
T14 → T15 → T16
```

### Phase 6: Packaging scripts

```
T17 → T18 → T19 → T20 → T21 → T22
```

### Phase 7: Artifacts and walks

```
T23
```

---

## Task Breakdown

### Phase 1: Spikes S1 and S3

#### T1: Vendor and patch `gpui-pre-windows` for runtime shader compilation (spike S1)

**What**: Copy `gpui-pre-windows` 0.3.15 into `vendor/gpui-pre-windows`. Remove the shader precompilation from its `build.rs`. Make `RawShaderBytes::new` compile from `include_str!("shaders.hlsl")` with `D3DCompile` in every profile. Add `[patch.crates-io]` to the workspace `Cargo.toml`, and `[target.x86_64-pc-windows-gnu]` (linker `x86_64-w64-mingw32-gcc-posix`, `-static`, `-static-libgcc`, `-static-libstdc++`) to `.cargo/config.toml`. Record the S1 result in design.md "Spikes".
**Where**: `vendor/gpui-pre-windows/src/directx_renderer.rs`
**Depends on**: None
**Reuses**: the crate's own `build_shader_blob` (debug path), with `D3DCompileFromFile` swapped for `D3DCompile` over the embedded source
**Requirement**: PKG-28

**Done when**:

- [ ] `flock /tmp/claude-1000/s/460880431042/scratchpad/heavy.lock env CARGO_BUILD_JOBS=2 cargo check --release --target x86_64-pc-windows-gnu -p gpui-kit` exits 0
- [ ] Gate check passes: the `**Build**` line (the host build does not compile the patched crate)
- [ ] Test count: Run core and Run ui counts unchanged; no test deleted

**Tests**: none
**Gate**: build

**Commit**: `build(ui): vendor gpui-pre-windows with runtime shader compilation`

---

#### T2: Seed the Linux allowlist from today's binary (spike S3)

**What**: Run `readelf -d target/release/stacker-ui` (already built, no build needed) and drop the vendor entries (`libraw_r`, `libvips`, `libglib`, `libgobject`, `libopencv_*`). Write the rest to `packaging/allow-linux.txt`, one name or glob per line, each with a `#` reason. Record the GLIBC/GLIBCXX maximum seen in design.md "Spikes".
**Where**: `packaging/allow-linux.txt`
**Depends on**: T1
**Reuses**: design.md seed list
**Requirement**: PKG-17

**Done when**:

- [ ] Every non-vendor `NEEDED` entry of today's binary matches a line, and no line names a vendor library
- [ ] Gate check passes: `cargo fmt --all -- --check` (no code changes)

**Tests**: none
**Gate**: build

**Commit**: `build(packaging): seed the Linux system library allowlist`

---

### Phase 2: Vendor machinery

#### T3: Add the vendor driver and pins

**What**: `packaging/vendor.py <target> [--only <lib>]` plus `packaging/vendors.toml` with the 14 pins from design.md (version, URL, SHA-256, licence id, licence files, recipe, targets). The driver:
- holds `flock` on `FOCUS_STACKER_BUILD_LOCK`;
- refuses `GPL-*`/`AGPL-*` licence ids;
- downloads to `~/.cache/focus-stacker-vendor/downloads/` and checks SHA-256, deleting and naming a mismatch;
- skips a library whose `.done` stamp matches its pin, and prints `cached <lib>`;
- runs `packaging/recipes/<recipe>.sh` with `JOBS=2`, `PREFIX`, `TARGET`, the toolchain files and `SRC`.

The SHA-256 values are filled from the official release pages at Execute time.
**Where**: `packaging/vendor.py`
**Depends on**: T2 (previous phase)
**Reuses**: none (standard-library Python, `tomllib`)
**Requirement**: PKG-11, PKG-12, PKG-13, PKG-14, PKG-30

**Done when**:

- [ ] Tests `test_gpl_recipe_is_refused`, `test_sha_mismatch_deletes_and_names_archive`, `test_stamped_library_is_skipped`, `test_recipe_gets_two_jobs_and_lock` pass (network and recipes stubbed)
- [ ] Gate check passes: `python3 -m unittest discover -s packaging/tests -v`
- [ ] Test count: 4 tests pass

**Tests**: unit
**Gate**: quick

**Commit**: `build(packaging): add the vendor driver with pinned, checked sources`

---

#### T4: Add the mingw toolchain files

**What**: A CMake toolchain file and a meson cross file for `x86_64-w64-mingw32` (posix g++, `windres`, sysroot `/usr/x86_64-w64-mingw32`, `pkg-config` pointed at the target prefix only). `vendor.py` passes them to the recipes.
**Where**: `packaging/toolchains/`
**Depends on**: T3
**Reuses**: Debian `mingw-w64` layout
**Requirement**: PKG-11

**Done when**:

- [ ] `flock /tmp/claude-1000/s/460880431042/scratchpad/heavy.lock python3 packaging/vendor.py x86_64-pc-windows-gnu --only zlib` installs `libz.a` into the Windows prefix
- [ ] Gate check passes: `python3 -m unittest discover -s packaging/tests -v`
- [ ] Test count: 4 tests pass

**Tests**: none
**Gate**: quick

**Commit**: `build(packaging): add the mingw cmake toolchain and meson cross files`

---

### Phase 3: Vendor recipes, spikes S4 and S2

#### T5: Add the codec recipes (zlib, libjpeg-turbo, libpng, libtiff, lcms2, libexif, expat)

**What**: One recipe file with a function per codec, each building static only with the minimal options in design.md. Build them for both targets.
**Where**: `packaging/recipes/codecs.sh`
**Depends on**: T4 (previous phase)
**Reuses**: T3 driver, T4 toolchains
**Requirement**: PKG-11

**Done when**:

- [ ] For both targets, `vendor.py <target> --only codecs` installs `libz.a`, `libjpeg.a`, `libpng16.a`, `libtiff.a`, `liblcms2.a`, `libexif.a` and `libexpat.a`, and no `.so`/`.dll`
- [ ] A second run prints `cached` for each and downloads nothing
- [ ] Gate check passes: Run pkg
- [ ] Test count: 4 tests pass

**Tests**: none
**Gate**: quick

**Commit**: `build(packaging): add static codec recipes`

---

#### T6: Add the GLib recipe (libffi, pcre2, proxy-libintl, GLib)

**What**: Static GLib/GObject with its dependencies: proxy-libintl on Windows only; `-Dtests=false`, `-Dintrospection=disabled`. Build it for both targets.
**Where**: `packaging/recipes/glib.sh`
**Depends on**: T5
**Reuses**: T5 zlib
**Requirement**: PKG-11

**Done when**:

- [ ] For both targets, `libglib-2.0.a` and `libgobject-2.0.a` are installed with their `.pc` files, and no shared library
- [ ] Gate check passes: Run pkg
- [ ] Test count: 4 tests pass

**Tests**: none
**Gate**: quick

**Commit**: `build(packaging): add the static GLib recipe`

---

#### T7: Add the libvips recipe and prove static libvips for Windows (spike S4)

**What**: libvips 8.16.1 built static with meson, `-Dmodules=disabled`, every optional dependency off except jpeg, png, tiff, lcms, exif, expat and zlib. Build it for both targets. Then link a 20-line C test program (`vips_init`, `jpegload` of a generated JPEG, `tiffsave`) for Windows. Its `objdump -p` must list only `allow-windows` system DLLs. Record the S4 result in design.md. **If it fails, stop and give the user the A5 fallback; do not ship a DLL without their answer.**
**Where**: `packaging/recipes/vips.sh`
**Depends on**: T6
**Reuses**: T5, T6
**Requirement**: PKG-11

**Done when**:

- [ ] For both targets, `libvips.a` and `vips.pc` are installed, with no module directory
- [ ] The Windows test program links, and its imports are system DLLs only
- [ ] Gate check passes: Run pkg
- [ ] Test count: 4 tests pass

**Tests**: none
**Gate**: quick

**Commit**: `build(packaging): add the static libvips recipe`

---

#### T8: Add the LibRaw recipe (spike S2, part 1)

**What**: LibRaw 0.21.4 `libraw_r.a` built static with zlib and libjpeg and without OpenMP, plus a `libraw_r.pc` written by the recipe. Build it for both targets. Record in design.md whether mingw's `libraw.h` declares `libraw_open_wfile`.
**Where**: `packaging/recipes/libraw.sh`
**Depends on**: T7
**Reuses**: T5
**Requirement**: PKG-11

**Done when**:

- [ ] For both targets, `libraw_r.a` and `libraw_r.pc` are installed
- [ ] Gate check passes: Run pkg
- [ ] Test count: 4 tests pass

**Tests**: none
**Gate**: quick

**Commit**: `build(packaging): add the static LibRaw recipe`

---

#### T9: Add the minimal OpenCV recipe (spike S2, part 2)

**What**: OpenCV 4.10.0 built static with `BUILD_LIST=core,imgproc,features2d,flann,calib3d,video` and every option in design.md OFF, against the T5 zlib. Build it for both targets. Record the build time and peak disk in design.md "One-time cost".
**Where**: `packaging/recipes/opencv.sh`
**Depends on**: T8
**Reuses**: T5
**Requirement**: PKG-11

**Done when**:

- [ ] For both targets, `libopencv_{core,imgproc,features2d,flann,calib3d,video}.a` are installed, and there is no `opencv_dnn`
- [ ] Gate check passes: Run pkg
- [ ] Test count: 4 tests pass

**Tests**: none
**Gate**: quick

**Commit**: `build(packaging): add the minimal static OpenCV recipe`

---

### Phase 4: Core portability

#### T10: Add `platform.rs` with the OS rules

**What**: `Os { Linux, Windows }`, `Os::current()`, `cache_base_for`, `start_dir_for`, `direct_io_refused`, as in design.md. `cache_base_for(Os::Linux, ..)` equals today's `cache_base_from`.
**Where**: `crates/stacker-core/src/platform.rs`
**Depends on**: T9 (previous phase)
**Reuses**: `io::cache::cache_base_from`
**Requirement**: PKG-03, PKG-04, PKG-05, PKG-09

**Done when**:

- [ ] Tests `windows_cache_base_is_localappdata_focus_stacker_cache`, `windows_cache_base_without_localappdata_names_it`, `start_dir_is_arg_then_userprofile_or_home_then_dot`, `direct_io_refusal_codes_per_os`, `linux_cache_base_matches_xdg_rule` pass
- [ ] Gate check passes: Run core
- [ ] Test count: 5 new tests pass; no test deleted

**Tests**: unit
**Gate**: quick

**Commit**: `feat(core): add platform rules for cache base, start folder and direct I/O`

---

#### T11: Make the frame cache portable

**What**: In `io/cache.rs`:
- `cache_base()` calls `platform::cache_base_for(Os::current(), env)`;
- `open_direct` uses `O_DIRECT` under `cfg(unix)` and `FILE_FLAG_NO_BUFFERING` under `cfg(windows)`;
- `refused` uses `platform::direct_io_refused`;
- the advice calls in `read_ahead`/`release_bytes` go under `cfg(unix)`;
- `rss_file_kb` and the tests using it go under `cfg(target_os = "linux")`.

`Drop for FrameCache` already clears the mappings before `remove_dir_all`. Keep that order and add a comment that Windows needs it.
**Where**: `crates/stacker-core/src/io/cache.rs`
**Depends on**: T10
**Reuses**: T10
**Requirement**: PKG-02, PKG-08, PKG-09, PKG-10

**Done when**:

- [ ] Existing tests `cache_base_follows_xdg_then_home`, `direct_write_falls_back_when_refused`, `direct_written_frame_reads_back_identically`, `cache_directory_is_removed_on_drop_and_cancel` pass unchanged
- [ ] Gate check passes: Run core
- [ ] Test count: core suite count unchanged from T10; no test deleted

**Tests**: unit
**Gate**: quick

**Commit**: `feat(core): gate direct I/O and page advice per platform in the frame cache`

---

#### T12: Open RAW files through a buffer on Windows

**What**: `io/raw.rs`: `cfg(unix)` keeps `libraw_open_file` with the byte path. `cfg(windows)` maps the file with memmap2 and calls `libraw_open_buffer`, and the handle keeps the mapping alive.
**Where**: `crates/stacker-core/src/io/raw.rs`
**Depends on**: T11
**Reuses**: `ffi::libraw` handle, memmap2
**Requirement**: PKG-02, PKG-06

**Done when**:

- [ ] Existing RAW and ffi tests pass unchanged (`libraw_runtime_version_matches_headers` and the `io` tests)
- [ ] Gate check passes: Run core
- [ ] Test count: unchanged; no test deleted

**Tests**: unit
**Gate**: quick

**Commit**: `feat(core): open RAW files from a mapped buffer on Windows`

---

#### T13: Gate the Linux-only real-data tests

**What**: Put `#![cfg(target_os = "linux")]` on `tests/real_speed.rs` and `tests/real_memory.rs` (they use `/proc/self` and `std::os::unix::fs::symlink`), next to their existing `real-data` gate.
**Where**: `crates/stacker-core/tests/`
**Depends on**: T12
**Reuses**: AD-005 gating
**Requirement**: PKG-02

**Done when**:

- [ ] `grep -rn 'std::os::unix\|/proc/self\|O_DIRECT\|advise_range' crates/*/src crates/*/tests` shows only lines inside `cfg(unix)` or `cfg(target_os = "linux")` items
- [ ] Gate check passes: the `**Build**` line, then Run core
- [ ] Test count: unchanged; no test deleted

**Tests**: none
**Gate**: build

**Commit**: `test(core): gate the Linux memory tests to Linux`

---

### Phase 5: Build integration and CLI

#### T14: Add the vendor mode to `build.rs`

**What**: Also add `packaging/package-env.sh <target>`, which prints the `export` lines of package mode (`FOCUS_STACKER_VENDOR`, `OPENCV_LINK_LIBS`, `OPENCV_LINK_PATHS`, `OPENCV_INCLUDE_PATHS`, `CXX_x86_64_pc_windows_gnu`, `FOCUS_STACKER_BUILD_LOCK`) for the target's prefix. With `FOCUS_STACKER_VENDOR` unset, nothing changes. With it set, as design.md describes:
- pkg-config limited to `<prefix>/lib/pkgconfig`, with `ALLOW_CROSS`;
- `.statik(true)` for `libraw_r` and `vips`;
- bindgen `--target` (plus the mingw sysroot and the `GLIB_STATIC_COMPILATION` define for Windows);
- `rerun-if-env-changed`.
**Where**: `crates/stacker-core/build.rs`
**Depends on**: T13 (previous phase)
**Reuses**: existing probes
**Requirement**: PKG-15, PKG-01

**Done when**:

- [ ] Dev mode: Run core passes and `ldd target/debug/stacker-ui` still lists `libraw_r`, `libvips` and `libopencv_core` (dynamic)
- [ ] Package mode: the C1 proof command exits 0 (PKG-01)
- [ ] Gate check passes: the `**Build**` line, then Run core
- [ ] Test count: unchanged; no test deleted

**Tests**: none
**Gate**: build

**Commit**: `build(core): link the static vendor prefix when FOCUS_STACKER_VENDOR is set`

---

#### T15: Add `--version` and `--licenses`

**What**: `vips::version()` (`vips_version_string`) in `ffi/vips.rs`, and `stacker_ui::cli::run(args, out) -> Option<i32>`. It handles `--version` (four lines: app, LibRaw, libvips, OpenCV) and `--licenses` (the notices text embedded from `FOCUS_STACKER_NOTICES`, else a dev placeholder), and returns `None` for anything else.
**Where**: `crates/stacker-ui/src/cli.rs`
**Depends on**: T14
**Reuses**: `libraw::version()`, `opencv::core::get_version_string()`
**Requirement**: PKG-20, PKG-32

**Done when**:

- [ ] Tests `version_prints_app_and_three_library_versions`, `licenses_prints_embedded_notices`, `other_args_fall_through_to_gui` pass
- [ ] Gate check passes: Run core, then Run ui
- [ ] Test count: 3 new tests pass; no test deleted

**Tests**: unit
**Gate**: full

**Commit**: `feat(ui): add --version and --licenses`

---

#### T16: Wire the binary entry for both platforms

**What**: In `main.rs`:
- call `cli::run` first;
- on Windows, call `AttachConsole(ATTACH_PARENT_PROCESS)` before it prints;
- use `platform::start_dir_for`;
- add `#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]`.

In `stacker-ui/Cargo.toml`, add `[[bin]] name = "focus-stacker"`.
**Where**: `crates/stacker-ui/src/main.rs`
**Depends on**: T15
**Reuses**: T10, T15
**Requirement**: PKG-05, PKG-25, PKG-26

**Done when**:

- [ ] `target/debug/focus-stacker --version` prints four lines and exits 0
- [ ] Gate check passes: the `**Build**` line, then Full
- [ ] Test count: unchanged; no test deleted

**Tests**: none
**Gate**: build

**Commit**: `feat(ui): name the binary focus-stacker and set the Windows GUI subsystem`

---

### Phase 6: Packaging scripts

#### T17: Add the import closure checker

**What**: `closure.py <exe> <target> <allowlist>` parses `readelf -d` / `x86_64-w64-mingw32-objdump -p` output and matches names case-insensitively against the globs in the allowlist. It names every import that is not allowed and exits 1, and prints the highest `GLIBC_`/`GLIBCXX_` from `objdump -T` (Linux). It also writes `packaging/allow-windows.txt` (design.md seed). The parsing functions are pure, tested on fixture text.
**Where**: `packaging/closure.py`
**Depends on**: T16 (previous phase)
**Reuses**: T2 allowlist
**Requirement**: PKG-17, PKG-18, PKG-19, PKG-23, PKG-24

**Done when**:

- [ ] Tests `test_linux_needed_parsed`, `test_windows_dll_names_parsed_case_insensitive`, `test_unlisted_import_is_named_and_fails`, `test_glibc_floor_is_highest_version`, `test_glibcxx_floor_reported` pass
- [ ] Gate check passes: Run pkg
- [ ] Test count: 9 tests pass (4 + 5)

**Tests**: unit
**Gate**: quick

**Commit**: `build(packaging): add the import closure and glibc floor checker`

---

#### T18: Add the notices generator

**What**: `notices.py <target> <out-dir>` reads `cargo metadata --filter-platform <target>` for `stacker-ui`'s release graph, without dev-dependencies. It:
- checks licence expressions against the accepted list (`OR` passes if one side is accepted; `AND` only if every side is), and names a crate that fails, exiting 1;
- copies each crate's `LICENSE*`/`COPYING*`/`NOTICE*`;
- adds each vendor's licence files from `vendors.toml`, with the LGPL relinking paragraph (version, `focus-stacker-<ver>-source.tar.gz`, rebuild commands);
- writes `LICENSES/` and `THIRD-PARTY-NOTICES.txt`.
**Where**: `packaging/notices.py`
**Depends on**: T17
**Reuses**: T3 `vendors.toml`
**Requirement**: PKG-31, PKG-33, PKG-35

**Done when**:

- [ ] Tests `test_or_expression_accepts_one_side`, `test_and_expression_needs_both`, `test_unaccepted_crate_is_named_and_fails`, `test_vendor_licences_included`, `test_lgpl_entry_states_version_and_source_archive` pass (fixture metadata JSON)
- [ ] Gate check passes: Run pkg
- [ ] Test count: 14 tests pass

**Tests**: unit
**Gate**: quick

**Commit**: `build(packaging): generate licence notices from cargo metadata and vendor pins`

---

#### T19: Add the source archive script

**What**: `source.sh <version>` writes `dist/focus-stacker-<version>-source.tar.gz` with `git archive HEAD` (app source, `packaging/`, `vendor/`) plus `vendor-sources/<tarball>` for every LGPL pin (libvips, GLib, LibRaw, libexif, proxy-libintl) from the download cache.
**Where**: `packaging/source.sh`
**Depends on**: T18
**Reuses**: the T3 download cache
**Requirement**: PKG-34

**Done when**:

- [ ] `tar -tzf dist/focus-stacker-*-source.tar.gz` lists `Cargo.toml`, `packaging/vendors.toml` and the five LGPL tarballs
- [ ] Gate check passes: Run pkg
- [ ] Test count: 14 tests pass

**Tests**: none
**Gate**: quick

**Commit**: `build(packaging): add the source archive with LGPL library sources`

---

#### T20: Add the system requirements README

**What**: `README.md` with what the app is, how to run each artifact, the system requirements from PKG-36 (glibc floor, Vulkan; Windows 10 22H2/11 x64, Direct3D 11; CPU processing), the licence (LGPL-3.0-or-later), and how to rebuild from the source archive. `package-windows.sh` copies the requirements section as `README.txt`.
**Where**: `README.md`
**Depends on**: T19
**Reuses**: spec A9-A11, AD-022
**Requirement**: PKG-36

**Done when**:

- [ ] `README.md` holds a "System requirements" section naming glibc, Vulkan, Windows 10 22H2, Windows 11, Direct3D 11 and CPU
- [ ] Gate check passes: Run pkg
- [ ] Test count: 14 tests pass

**Tests**: none
**Gate**: quick

**Commit**: `docs: add README with system requirements and rebuild steps`

---

#### T21: Add the Linux package script

**What**: `package-linux.sh`, under the lock:
1. `vendor.py x86_64-unknown-linux-gnu`;
2. a release package-mode build (`CARGO_BUILD_JOBS=2`, `FOCUS_STACKER_VENDOR`, `OPENCV_LINK_*`, `FOCUS_STACKER_NOTICES`);
3. `closure.py` with `allow-linux.txt`;
4. `notices.py`;
5. `source.sh`;
6. copy to `dist/focus-stacker-<ver>-linux-x86_64`, print the floor.

Any failure removes this run's `dist/` output.
**Where**: `packaging/package-linux.sh`
**Depends on**: T20
**Reuses**: T3, T17, T18, T19
**Requirement**: PKG-16, PKG-17, PKG-18, PKG-19

**Done when**:

- [ ] `flock /tmp/claude-1000/s/460880431042/scratchpad/heavy.lock packaging/package-linux.sh` exits 0, prints `glibc floor:`, and `dist/focus-stacker-<ver>-linux-x86_64 --version` prints four lines
- [ ] Gate check passes: Run pkg
- [ ] Test count: 14 tests pass

**Tests**: none
**Gate**: quick

**Commit**: `build(packaging): add the Linux single-executable package script`

---

#### T22: Add the Windows package script

**What**: `package-windows.sh`, under the lock:
1. `vendor.py x86_64-pc-windows-gnu`;
2. a release package-mode build for `x86_64-pc-windows-gnu`;
3. `closure.py` with `allow-windows.txt`;
4. `notices.py` into `LICENSES/`;
5. `README.txt`;
6. `source.sh`;
7. zip `focus-stacker-<ver>/` into `dist/focus-stacker-<ver>-windows-x86_64.zip`.

Any failure removes this run's `dist/` output.
**Where**: `packaging/package-windows.sh`
**Depends on**: T21
**Reuses**: T3, T17, T18, T19, T20
**Requirement**: PKG-22, PKG-23, PKG-24, PKG-25, PKG-28

**Done when**:

- [ ] `flock /tmp/claude-1000/s/460880431042/scratchpad/heavy.lock packaging/package-windows.sh` exits 0, and `unzip -l` shows `focus-stacker.exe`, `README.txt`, `LICENSES/` and no `.dll`
- [ ] Gate check passes: Run pkg, then the `**Build**` line
- [ ] Test count: 14 tests pass

**Tests**: none
**Gate**: build

**Commit**: `build(packaging): add the Windows portable zip package script`

---

### Phase 7: Artifacts and walks

#### T23: Produce both artifacts and hand the walks to the user

**What**: Run both package scripts (one at a time, under the lock). Record the measured glibc floor, the artifact sizes and the vendor build cost in `## Handoff`. Send the user the Windows walk list (C6, C7, C26, C27) and the Linux walk (C21), and record their results under **Walked**. Only `.specs` changes are committed.
**Where**: `.specs/features/packaging/tasks.md`
**Depends on**: T22 (previous phase)
**Reuses**: T21, T22
**Requirement**: PKG-06, PKG-07, PKG-21, PKG-26, PKG-27

**Done when**:

- [ ] Both artifacts and the source archive are in `dist/`, and the floor and sizes are written in `## Handoff`
- [ ] The user's walk results are recorded under **Walked**
- [ ] Gate check passes: the `**Build**` line, then Full, then Run pkg

**Tests**: none
**Gate**: build

**Commit**: `docs(packaging): record artifact sizes, glibc floor and Windows walks`

---

## Checks

**C1** - The workspace and its tests compile for `x86_64-pc-windows-gnu` in release on the Linux host (PKG-01, AC 1)
Proof: `flock /tmp/claude-1000/s/460880431042/scratchpad/heavy.lock sh -c 'eval "$(packaging/package-env.sh x86_64-pc-windows-gnu)" && CARGO_BUILD_JOBS=2 cargo build --release --target x86_64-pc-windows-gnu --workspace --tests'`

**C2** - Unix-only APIs appear only inside `cfg(unix)` / `cfg(target_os = "linux")` items (PKG-02, AC 2)
Proof: `flock /tmp/claude-1000/s/460880431042/scratchpad/heavy.lock env CARGO_BUILD_JOBS=2 cargo check --release --target x86_64-pc-windows-gnu -p stacker-core --tests`

**C3** - The Windows cache base is `<LOCALAPPDATA>\focus-stacker\cache` (PKG-03, AC 3)
Proof: run core | test platform::tests::windows_cache_base_is_localappdata_focus_stacker_cache ... ok

**C4** - Without `LOCALAPPDATA` the Windows cache base is `Error::Invalid` naming it (PKG-04, AC 4)
Proof: run core | test platform::tests::windows_cache_base_without_localappdata_names_it ... ok

**C5** - The start folder is the argument, else `USERPROFILE` (Windows) / `HOME` (Linux), else `.` (PKG-05, AC 5)
Proof: run core | test platform::tests::start_dir_is_arg_then_userprofile_or_home_then_dot ... ok

**C6** - A CR3 in `C:\Fotos\Ação\` shows its thumbnail and stacks on Windows (PKG-06, AC 6)
Proof: walk - the user opens a folder with a non-ASCII name on their Windows PC, sees the CR3 thumbnails, stacks a group, and `stacked\<stem>_stack.tif` opens

**C7** - JPEG/PNG/TIFF in a non-ASCII folder stack into its `stacked\` on Windows (PKG-07, AC 7)
Proof: walk - the user stacks a JPEG group in a non-ASCII folder on Windows and finds the TIFF in its `stacked\`

**C8** - The run directory is gone after a run ends (done or cancelled), with the mappings dropped first (PKG-08, AC 8)
Proof: run core | test io::cache::tests::cache_directory_is_removed_on_drop_and_cancel ... ok

**C9** - An unbuffered write refused with EINVAL (Linux) / 87 (Windows) falls back to buffered (PKG-09, AC 9)
Proof: run core | test platform::tests::direct_io_refusal_codes_per_os ... ok

**C10** - The Linux cache base rule is unchanged (PKG-10, AC 10)
Proof: run core | test io::cache::tests::cache_base_follows_xdg_then_home ... ok

**C11** - Each target's vendor prefix holds static archives for every vendor and no shared library (PKG-11, AC 1)
Proof: `sh -c 'for t in x86_64-unknown-linux-gnu x86_64-pc-windows-gnu; do p=$HOME/.cache/focus-stacker-vendor/$t/prefix/lib; for a in libraw_r libvips libglib-2.0 libgobject-2.0 libopencv_core libopencv_video libjpeg libpng16 libtiff liblcms2 libexif libexpat libz; do test -f $p/$a.a || exit 1; done; ! ls $p | grep -E "\.(so|dll)(\.|$)"; done'`

**C12** - A warm cache downloads and compiles nothing (PKG-12, AC 2)
Proof: run pkg | test_stamped_library_is_skipped ... ok

**C13** - A SHA-256 mismatch deletes and names the archive and fails (PKG-13, AC 3)
Proof: run pkg | test_sha_mismatch_deletes_and_names_archive ... ok

**C14** - Vendor and package steps hold the build lock and use 2 jobs (PKG-14, AC 4)
Proof: run pkg | test_recipe_gets_two_jobs_and_lock ... ok

**C15** - Dev builds stay dynamic on the system pkg-config libraries (PKG-15, AC 5)
Proof: `sh -c 'flock /tmp/claude-1000/s/460880431042/scratchpad/heavy.lock env CARGO_BUILD_JOBS=2 cargo build -p stacker-ui && ldd target/debug/focus-stacker | grep -q libvips && ldd target/debug/focus-stacker | grep -q libraw_r'`

**C16** - The Linux package command produces the single file `dist/focus-stacker-<ver>-linux-x86_64` (PKG-16, AC 1)
Proof: `sh -c 'flock /tmp/claude-1000/s/460880431042/scratchpad/heavy.lock env FOCUS_STACKER_BUILD_LOCK=/dev/null packaging/package-linux.sh && test -x dist/focus-stacker-$(sed -n "s/^version = \"\(.*\)\"/\1/p" Cargo.toml | head -1)-linux-x86_64'`

**C17** - The Linux executable needs only allowlisted libraries and no vendor library (PKG-17, AC 2)
Proof: `sh -c 'f=dist/focus-stacker-$(sed -n "s/^version = \"\(.*\)\"/\1/p" Cargo.toml | head -1)-linux-x86_64; python3 packaging/closure.py $f x86_64-unknown-linux-gnu packaging/allow-linux.txt && ! ldd $f | grep -E "libraw|libvips|libglib|libgobject|libopencv"'`

**C18** - A non-allowlisted library is named, fails, and leaves no artifact (PKG-18, AC 3)
Proof: run pkg | test_unlisted_import_is_named_and_fails ... ok

**C19** - The package command prints the highest GLIBC/GLIBCXX version required (PKG-19, AC 4)
Proof: run pkg | test_glibc_floor_is_highest_version ... ok

**C20** - `--version` prints the app, LibRaw, libvips and OpenCV versions and exits 0 without a window (PKG-20, AC 5)
Proof: run ui | test cli::tests::version_prints_app_and_three_library_versions ... ok

**C21** - On another Linux desktop at or above the floor without vendor libraries, the executable opens and stacks (PKG-21, AC 6)
Proof: walk - the user copies the single file to a second Linux machine (or a fresh user account with the `-dev` and vendor runtime packages absent), runs it, and stacks a group

**C22** - The Windows package command produces the zip with `focus-stacker.exe`, `README.txt` and `LICENSES/` in one folder (PKG-22, AC 1)
Proof: `sh -c 'v=$(sed -n "s/^version = \"\(.*\)\"/\1/p" Cargo.toml | head -1); flock /tmp/claude-1000/s/460880431042/scratchpad/heavy.lock env FOCUS_STACKER_BUILD_LOCK=/dev/null packaging/package-windows.sh && unzip -l dist/focus-stacker-$v-windows-x86_64.zip | grep -q "focus-stacker-$v/focus-stacker.exe" && unzip -l dist/focus-stacker-$v-windows-x86_64.zip | grep -q "focus-stacker-$v/README.txt" && unzip -l dist/focus-stacker-$v-windows-x86_64.zip | grep -q "focus-stacker-$v/LICENSES/"'`

**C23** - The `.exe` imports only allowlisted system DLLs, and the zip holds no DLL (PKG-23, AC 2)
Proof: `sh -c 'v=$(sed -n "s/^version = \"\(.*\)\"/\1/p" Cargo.toml | head -1); d=$(mktemp -d); unzip -q dist/focus-stacker-$v-windows-x86_64.zip -d $d && python3 packaging/closure.py $d/focus-stacker-$v/focus-stacker.exe x86_64-pc-windows-gnu packaging/allow-windows.txt && ! unzip -l dist/focus-stacker-$v-windows-x86_64.zip | grep -i "\.dll"'`

**C24** - A non-allowlisted DLL is named, fails, and leaves no zip (PKG-24, AC 3)
Proof: run pkg | test_windows_dll_names_parsed_case_insensitive ... ok

**C25** - The `.exe` declares the Windows GUI subsystem (PKG-25, AC 4)
Proof: `sh -c 'v=$(sed -n "s/^version = \"\(.*\)\"/\1/p" Cargo.toml | head -1); d=$(mktemp -d); unzip -q dist/focus-stacker-$v-windows-x86_64.zip -d $d && x86_64-w64-mingw32-objdump -p $d/focus-stacker-$v/focus-stacker.exe | grep -q "(Windows GUI)"'`

**C26** - `focus-stacker.exe --version` prints four lines in a Windows console and exits 0 (PKG-26, AC 5)
Proof: walk - the user runs `focus-stacker.exe --version` in `cmd.exe` on their Windows PC and sees the app, LibRaw, libvips and OpenCV versions

**C27** - Extracted to a path with a space and a non-ASCII character on Windows 10 22H2/11, the window draws and a group stacks (PKG-27, AC 6)
Proof: walk - the user extracts the zip to `C:\Users\<user>\Área de Trabalho\fs test\`, opens the `.exe` from Explorer (no console appears), sees the window drawn, and stacks a group

**C28** - The release cross-build compiles the vendored, patched `gpui-pre-windows` (PKG-28, AC 7)
Proof: `sh -c 'flock /tmp/claude-1000/s/460880431042/scratchpad/heavy.lock env CARGO_BUILD_JOBS=2 cargo tree --target x86_64-pc-windows-gnu -p stacker-ui -i gpui-pre-windows | grep -q "vendor/gpui-pre-windows"'`

**C29** - The repo holds `COPYING` and `COPYING.LESSER`, and every crate declares `LGPL-3.0-or-later` (PKG-29, AC 1)
Proof: `sh -c 'test -f COPYING && test -f COPYING.LESSER && for c in crates/*/Cargo.toml; do grep -q "license = \"LGPL-3.0-or-later\"" $c || grep -q "license.workspace = true" $c || exit 1; done'`

**C30** - A GPL or AGPL vendor recipe is refused (PKG-30, AC 2)
Proof: run pkg | test_gpl_recipe_is_refused ... ok

**C31** - The notices include every vendor licence and every crate in the release graph (PKG-31, AC 3)
Proof: run pkg | test_vendor_licences_included ... ok

**C32** - `--licenses` prints the embedded notices and exits 0 without a window (PKG-32, AC 4)
Proof: run ui | test cli::tests::licenses_prints_embedded_notices ... ok

**C33** - A crate outside the accepted licence list is named and fails (PKG-33, AC 5)
Proof: run pkg | test_unaccepted_crate_is_named_and_fails ... ok

**C34** - The source archive holds the app source and every LGPL library's tarball (PKG-34, AC 6)
Proof: `sh -c 'tar -tzf dist/focus-stacker-$(sed -n "s/^version = \"\(.*\)\"/\1/p" Cargo.toml | head -1)-source.tar.gz > /tmp/claude-1000/s/460880431042/scratchpad/src.lst && for n in Cargo.toml packaging/vendors.toml vendor-sources/vips- vendor-sources/glib- vendor-sources/LibRaw- vendor-sources/libexif- vendor-sources/proxy-libintl-; do grep -q "$n" /tmp/claude-1000/s/460880431042/scratchpad/src.lst || exit 1; done'`

**C35** - Each LGPL entry states its version and the source archive with the rebuild commands (PKG-35, AC 7)
Proof: run pkg | test_lgpl_entry_states_version_and_source_archive ... ok

**C36** - README states the Linux, Windows and GPU requirements and CPU processing (PKG-36, AC 8)
Proof: `sh -c 'for w in glibc Vulkan "Windows 10 22H2" "Windows 11" "Direct3D 11" CPU; do grep -q "$w" README.md || exit 1; done'`

---

## Handoff

The feature's live state, written as it happens - a compaction gives no warning.

**Settled mid-build:** 2026-12-04, the toolchain is installed by the user ("comandos executados"): mingw-w64 GCC 14, meson 1.7.0, ninja 1.12.1, NASM 2.16.03, and the rustup target x86_64-pc-windows-gnu. The default `x86_64-w64-mingw32-gcc` uses the win32 thread model; the C++ vendors (OpenCV, LibRaw) and the Rust linker must use the `-posix` variants (`x86_64-w64-mingw32-gcc-posix`, `x86_64-w64-mingw32-g++-posix`), so the toolchain files name those explicitly.
**Dispatched:** none
**Walked:** none

---

## Phase Execution Map

```
Phase 1 → Phase 2 → Phase 3 → Phase 4 → Phase 5 → Phase 6 → Phase 7

Phase 1:  T1 ------→ T2
Phase 2:  T3 ------→ T4
Phase 3:  T5 ------→ T6 ------→ T7 ------→ T8 ------→ T9
Phase 4:  T10 -----→ T11 -----→ T12 -----→ T13
Phase 5:  T14 -----→ T15 -----→ T16
Phase 6:  T17 -----→ T18 -----→ T19 -----→ T20 -----→ T21 -----→ T22
Phase 7:  T23
```

Execution is strictly sequential. 23 tasks pack into about 4 batches: Phases 1-3 (T1-T9), Phases 4-5 (T10-T16), Phase 6 (T17-T22), Phase 7 (T23).

---

## Task Granularity Check

| Task | Scope | Status |
| ---- | ----- | ------ |
| T1 | one vendored crate patch + its wiring | ✅ cohesive |
| T2 | one allowlist file | ✅ |
| T3 | one driver + its pins | ✅ cohesive |
| T4 | toolchain files for one target | ✅ cohesive |
| T5 | one recipe file (7 small codec functions) | ⚠️ cohesive, one file |
| T6-T9 | one recipe each | ✅ |
| T10-T12 | one source file each | ✅ |
| T13 | cfg gates in two test files | ✅ cohesive |
| T14-T16 | one file each | ✅ |
| T17-T22 | one script each | ✅ |
| T23 | artifacts + handoff | ✅ |

## Diagram-Definition Cross-Check

| Task | Depends On (task body) | Diagram Shows | Status |
| ---- | ---------------------- | ------------- | ------ |
| T1 | None | start of Phase 1 | ✅ |
| T2 | T1 | T1 → T2 | ✅ |
| T3 | T2 | Phase 1 → Phase 2 | ✅ |
| T4 | T3 | T3 → T4 | ✅ |
| T5 | T4 | Phase 2 → Phase 3 | ✅ |
| T6 | T5 | T5 → T6 | ✅ |
| T7 | T6 | T6 → T7 | ✅ |
| T8 | T7 | T7 → T8 | ✅ |
| T9 | T8 | T8 → T9 | ✅ |
| T10 | T9 | Phase 3 → Phase 4 | ✅ |
| T11 | T10 | T10 → T11 | ✅ |
| T12 | T11 | T11 → T12 | ✅ |
| T13 | T12 | T12 → T13 | ✅ |
| T14 | T13 | Phase 4 → Phase 5 | ✅ |
| T15 | T14 | T14 → T15 | ✅ |
| T16 | T15 | T15 → T16 | ✅ |
| T17 | T16 | Phase 5 → Phase 6 | ✅ |
| T18 | T17 | T17 → T18 | ✅ |
| T19 | T18 | T18 → T19 | ✅ |
| T20 | T19 | T19 → T20 | ✅ |
| T21 | T20 | T20 → T21 | ✅ |
| T22 | T21 | T21 → T22 | ✅ |
| T23 | T22 | Phase 6 → Phase 7 | ✅ |

## Test Co-location Validation

| Task | Code Layer Created/Modified | Matrix Requires | Task Says | Status |
| ---- | --------------------------- | --------------- | --------- | ------ |
| T1 | vendored gpui patch, cargo config | none | none | ✅ OK |
| T2 | allowlist | none | none | ✅ OK |
| T3 | packaging Python | unit | unit | ✅ OK |
| T4 | toolchain files | none | none | ✅ OK |
| T5-T9 | vendor recipes | none | none | ✅ OK |
| T10 | core platform rules | unit | unit | ✅ OK |
| T11 | core I/O | unit, integration | unit | ✅ OK (existing tests cover every changed path; no new behaviour on Linux) |
| T12 | core I/O | unit, integration | unit | ✅ OK |
| T13 | test gating | none | none | ✅ OK |
| T14 | `build.rs` | none | none | ✅ OK |
| T15 | UI CLI | unit | unit | ✅ OK |
| T16 | binary entry | none | none | ✅ OK |
| T17 | packaging Python | unit | unit | ✅ OK |
| T18 | packaging Python | unit | unit | ✅ OK |
| T19-T22 | package shell scripts | none | none | ✅ OK |
| T23 | artifacts, handoff | none | none | ✅ OK |
