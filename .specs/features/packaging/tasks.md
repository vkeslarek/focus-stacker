# Packaging Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, the walk, check_proofs, the Verifier and the screens sub-agent).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/packaging/design.md`
**Status**: Approved
**Approved**: 2026-12-05 - user: "Claro que aprovo o empacotamento revisado, windows primeiro! Fui eu que pedi kkk"
**Build**: `/tmp/claude-1000/s/460880431042/scratchpad/light.sh env CARGO_BUILD_JOBS=1 cargo build --workspace --all-targets`; `/tmp/claude-1000/s/460880431042/scratchpad/light.sh env CARGO_BUILD_JOBS=1 cargo clippy --workspace --all-targets -- -D warnings`; `cargo fmt --all -- --check`
**Run core**: `/tmp/claude-1000/s/460880431042/scratchpad/light.sh env CARGO_BUILD_JOBS=1 cargo test -p stacker-core -- --test-threads=1`
**Run ui**: `/tmp/claude-1000/s/460880431042/scratchpad/light.sh env CARGO_BUILD_JOBS=1 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
**Run pkg**: `python3 -m unittest discover -s packaging/tests -v`

How the runs divide, and the machine rules:

- `core` and `ui` are the existing dev-mode suites (dynamic, system pkg-config libraries, no RPATH). `pkg` is the standard-library Python suite of the packaging scripts. It needs no build.
- Every cargo, cmake, vendor or package command holds `flock /tmp/claude-1000/s/460880431042/scratchpad/heavy.lock` with `CARGO_BUILD_JOBS=1` / 2 build jobs. Never run two heavy jobs at once. The package scripts read the same lock through `FOCUS_STACKER_BUILD_/tmp/claude-1000/s/460880431042/scratchpad/heavy.lock=/tmp/claude-1000/s/460880431042/scratchpad/heavy.lock`.
- No proof uses real images: no `--features real-data`, no `image_tests/`.
- Runs on Windows are manual walks by the user on their Windows PC (AD-027 proposed, formerly AD-020). They are listed in the Checks as `walk` proofs and recorded under `## Handoff` **Walked**.
- Downloads (MSYS2 packages and their database, the OpenCV tarball) happen only during Execute, after the user's go-ahead. Installed: `mingw-w64`, the UCRT compilers `g++-mingw-w64-ucrt64` (2026-12-05), `meson`, `ninja-build`, `nasm`, the Rust target `x86_64-pc-windows-gnu`, `bwrap`, `zstd`, GNU tar 1.35.
- `COPYING`, `COPYING.LESSER` and the crates' `license` field are written by the orchestrator, not by a task here (PKG-29).
- No source archive is built: PKG-34 is deferred to the first public release (Q5). A complete source archive per package is a precondition of any public release.

---

## Test Coverage Matrix

> Generated from the codebase (`crates/*/tests/*.rs`, `#[cfg(test)]` modules in `stacker-core/src/io/cache.rs`), the earlier features' matrices, the spec and the design. Confirm before Execute. Guidelines found: none in the repository (no `AGENTS.md`, `CONTRIBUTING.md` or coverage config). Strong defaults applied.

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| Core platform rules (`platform.rs`) | unit | Every branch, 1:1 with PKG-03, 04, 05, 09, for both OS values | `#[cfg(test)]` in `crates/stacker-core/src/platform.rs` | Run core |
| Core I/O changes (`io/cache.rs`, `io/raw.rs`, `ffi/vips.rs`) | unit, integration | Existing tests keep passing unchanged (PKG-10); each new function has a test | `crates/stacker-core/src/io/*.rs`, `crates/stacker-core/tests/*.rs` | Run core |
| UI CLI (`cli.rs`) | unit | `--version` and `--licenses` output and exit codes; other args fall through | `#[cfg(test)]` in `crates/stacker-ui/src/cli.rs` | Run ui |
| Binary entry (`main.rs`), `build.rs`, cargo config, vendored gpui patch | none | build gate plus the lone build proofs | - | Build, plus cross-build proofs |
| Packaging Python (`msys2_fetch.py`, `vendor.py`, `so_collect.py`, `dll_collect.py`, `notices.py`) | unit | Every rule a criterion names: lock from `ucrt64.db`, SHA mismatch, cache hit, missing pin, `.pc` rewrite, lock and jobs, closure parsing, allowlist, `not found`, RUNPATH, floor, unresolved DLL, missing symbol, msvcrt, licence rows, GPL-3.0 compatibility, crate expressions | `packaging/tests/test_*.py` | Run pkg |
| Toolchain files, the OpenCV recipe, pin tables, package shell scripts, allowlists, README | none | lone proofs run on the produced prefix, tree and artifacts | `packaging/toolchains/*`, `packaging/recipes/*.sh`, `packaging/*.toml`, `packaging/*.sh` | the lone proofs in Checks |

## Gate Check Commands

> Generated from the codebase. Confirm before Execute.

| Gate Level | When to Use | Command |
| ---------- | ----------- | ------- |
| Quick | A task whose tests live in one place | Run core, or Run ui, or Run pkg |
| Full | A task that changes core code the UI uses | Run core, then Run ui |
| Build | The last task of a phase, and config-only tasks | the `**Build**` line, then Full |
| Cross | Tasks that touch the Windows target | `/tmp/claude-1000/s/460880431042/scratchpad/light.sh env CARGO_BUILD_JOBS=1 cargo check --release --target x86_64-pc-windows-gnu -p gpui-kit` (from T1), widened to the workspace after T9 |
| Vendor | The OpenCV recipe | `flock /tmp/claude-1000/s/460880431042/scratchpad/heavy.lock python3 packaging/vendor.py x86_64-pc-windows-gnu --only opencv` |

Commands run one at a time.

---

## Execution Plan

Phases run in order. Tasks within a phase run in order. The Windows zip is reachable at the end of Phase 6; the Linux package follows in Phase 7.

### Phase 1: Spike S1 (gpui on windows-gnu with UCRT)

S1 proves that gpui cross-compiles for `windows-gnu` with the AD-021 patch and that a Rust binary linked by the UCRT toolchain imports the UCRT, not `msvcrt.dll`. If S1 fails, stop: the toolchain question goes back to the user.

```
T1
```

### Phase 2: MSYS2 tree and the OpenCV build

```
T2 → T3 → T4 → T5
```

### Phase 3: Core portability

```
T6 → T7 → T8 → T9
```

### Phase 4: Build integration and CLI

```
T10 → T11 → T12
```

### Phase 5: DLL collector, notices, README

```
T13 → T14 → T15
```

### Phase 6: Windows zip and walk

The Windows zip is usable at the end of this phase; the user needs it first (Q5 answer).

```
T16 → T17
```

### Phase 7: Linux package

S3 seeds the Linux allowlist, then the `.so` collector, the Linux package script, the clean-run check and the Linux walk.

```
T18 → T19 → T20 → T21 → T22
```

---

## Task Breakdown

### Phase 1: Spike S1 (gpui on windows-gnu with UCRT)

#### T1: Vendor and patch `gpui-pre-windows`, set the UCRT linker (spike S1)

**What**: Copy `gpui-pre-windows` 0.3.15 into `vendor/gpui-pre-windows`. Remove the shader precompilation from its `build.rs`. Make `RawShaderBytes::new` compile from `include_str!("shaders.hlsl")` with `D3DCompile` in every profile. Add `[patch.crates-io]` to the workspace `Cargo.toml`, and `[target.x86_64-pc-windows-gnu] linker = "x86_64-w64-mingw32ucrt-gcc"` (no `-static` flags) to `.cargo/config.toml`. Link a scratch hello-world (outside the repo, same config) and check its imports. Record the S1 result in design.md "Spikes".
**Where**: `vendor/gpui-pre-windows/src/directx_renderer.rs`
**Depends on**: None
**Reuses**: the crate's own `build_shader_blob` (debug path), with `D3DCompileFromFile` swapped for `D3DCompile` over the embedded source
**Requirement**: PKG-28, PKG-42

**Done when**:

- [x] `/tmp/claude-1000/s/460880431042/scratchpad/light.sh env CARGO_BUILD_JOBS=1 cargo check --release --target x86_64-pc-windows-gnu -p gpui-kit` exits 0
- [x] `x86_64-w64-mingw32ucrt-objdump -p` of the scratch hello-world `.exe` lists `api-ms-win-crt-` or `ucrtbase` DLLs and no `msvcrt.dll`
- [x] Gate check passes: the `**Build**` line (the host build does not compile the patched crate)
- [x] Test count: Run core and Run ui counts unchanged; no test deleted

**Tests**: none
**Gate**: build

**Commit**: `build(ui): vendor gpui-pre-windows with runtime shader compilation and link with UCRT mingw`

---

### Phase 2: MSYS2 tree and the OpenCV build

#### T2: Add the MSYS2 fetcher and its pins

**What**: `packaging/msys2_fetch.py` plus `packaging/msys2.toml`. The fetcher:
- `lock <package>...`: downloads `ucrt64.db`, walks `%DEPENDS%` from the roots of design.md minus the `skip` list, and writes each package's file name, version and SHA-256 into `msys2.toml`, keeping the hand-written `dll` licence rows and `source` pins;
- fetch: holds `flock` on `FOCUS_STACKER_BUILD_/tmp/claude-1000/s/460880431042/scratchpad/heavy.lock`; downloads to `~/.cache/focus-stacker-vendor/downloads/msys2/`, checks SHA-256, deletes and names a mismatch; names a pin that answers 404 and exits 1; skips a package whose `.done` stamp matches its pin, printing `cached <name>`; extracts with `tar --zstd -xf` into `~/.cache/focus-stacker-vendor/x86_64-pc-windows-gnu/msys2/`;
- rewrites `prefix=` in every extracted `.pc` file to the absolute `ucrt64` path.
**Where**: `packaging/msys2_fetch.py`
**Depends on**: T1 (previous phase)
**Reuses**: none (standard-library Python, `tomllib`, `subprocess` for `tar`)
**Requirement**: PKG-12, PKG-13, PKG-14, PKG-37, PKG-38, PKG-43

**Done when**:

- [x] Tests `test_lock_walks_depends_and_skips`, `test_msys2_sha_mismatch_deletes_and_names_archive`, `test_msys2_cached_package_is_skipped`, `test_missing_msys2_pin_is_named`, `test_pc_prefix_is_rewritten_to_cache`, `test_msys2_fetch_holds_lock` pass (network and `tar` stubbed, a fixture `desc` set)
- [x] `flock /tmp/claude-1000/s/460880431042/scratchpad/heavy.lock python3 packaging/msys2_fetch.py` fills the tree, and `PKG_CONFIG_LIBDIR=<tree>/ucrt64/lib/pkgconfig pkg-config --modversion vips` prints the pinned libvips version
- [x] Gate check passes: `python3 -m unittest discover -s packaging/tests -v`
- [x] Test count: 6 tests pass

**Tests**: unit
**Gate**: quick

**Commit**: `build(packaging): fetch pinned MSYS2 UCRT64 packages for the Windows target`

---

#### T3: Add the vendor driver and the OpenCV pin

**What**: `packaging/vendor.py <target> [--only <lib>]` plus `packaging/vendors.toml` with the OpenCV 4.10.0 pin (version, URL, SHA-256, licence id, licence files, recipe, targets). The driver:
- holds `flock` on `FOCUS_STACKER_BUILD_/tmp/claude-1000/s/460880431042/scratchpad/heavy.lock`;
- downloads to `~/.cache/focus-stacker-vendor/downloads/` and checks SHA-256, deleting and naming a mismatch;
- skips a library whose `.done` stamp matches its pin, and prints `cached <lib>`;
- runs `packaging/recipes/<recipe>.sh` with `JOBS=2`, `PREFIX`, `TARGET`, `SRC`, the toolchain files and the MSYS2 tree.

The SHA-256 is filled from the official release page at Execute time.
**Where**: `packaging/vendor.py`
**Depends on**: T2
**Reuses**: the T2 download, stamp and lock helpers
**Requirement**: PKG-11, PKG-12, PKG-13, PKG-14

**Done when**:

- [x] Tests `test_sha_mismatch_deletes_and_names_archive`, `test_stamped_library_is_skipped`, `test_recipe_gets_two_jobs_and_lock` pass (network and recipe stubbed)
- [x] Gate check passes: `python3 -m unittest discover -s packaging/tests -v`
- [x] Test count: 9 tests pass (6 + 3)

**Tests**: unit
**Gate**: quick

**Commit**: `build(packaging): add the vendor driver for the OpenCV build`

---

#### T4: Add the UCRT mingw toolchain files

**What**: A CMake toolchain file and a meson cross file for `x86_64-w64-mingw32ucrt` (UCRT gcc/g++, `windres`, sysroot `/usr/x86_64-w64-mingw32ucrt`, `pkg-config` pointed at the MSYS2 tree only). `vendor.py` passes them to the recipe.
**Where**: `packaging/toolchains/`
**Depends on**: T3
**Reuses**: Debian `mingw-w64-ucrt64` layout, the T2 tree
**Requirement**: PKG-11

**Done when**:

- [x] A two-line probe project in the scratch directory configures with `cmake -DCMAKE_TOOLCHAIN_FILE=packaging/toolchains/mingw-ucrt.cmake` and with `meson setup --cross-file packaging/toolchains/mingw-ucrt.ini`, and both find zlib from the MSYS2 tree
- [x] Gate check passes: Run pkg
- [x] Test count: 9 tests pass

**Tests**: none
**Gate**: quick

**Commit**: `build(packaging): add the UCRT mingw cmake toolchain and meson cross files`

---

### Phase 3: Core portability

```
T6 → T7 → T8 → T9
```

### Phase 4: Build integration and CLI

```
T10 → T11 → T12
```

### Phase 5: DLL collector, notices, README

```
T13 → T14 → T15
```

### Phase 6: Windows zip and walk

The Windows zip is usable at the end of this phase; the user needs it first (Q5 answer).

```
T16 → T17
```

### Phase 7: Linux package

S3 seeds the Linux allowlist, then the `.so` collector, the Linux package script, the clean-run check and the Linux walk.

```
T18 → T19 → T20 → T21 → T22
```

---

## Task Breakdown

### Phase 1: Spike S1 (gpui on windows-gnu with UCRT)

#### T1: Vendor and patch `gpui-pre-windows`, set the UCRT linker (spike S1)

**What**: Copy `gpui-pre-windows` 0.3.15 into `vendor/gpui-pre-windows`. Remove the shader precompilation from its `build.rs`. Make `RawShaderBytes::new` compile from `include_str!("shaders.hlsl")` with `D3DCompile` in every profile. Add `[patch.crates-io]` to the workspace `Cargo.toml`, and `[target.x86_64-pc-windows-gnu] linker = "x86_64-w64-mingw32ucrt-gcc"` (no `-static` flags) to `.cargo/config.toml`. Link a scratch hello-world (outside the repo, same config) and check its imports. Record the S1 result in design.md "Spikes".
**Where**: `vendor/gpui-pre-windows/src/directx_renderer.rs`
**Depends on**: None
**Reuses**: the crate's own `build_shader_blob` (debug path), with `D3DCompileFromFile` swapped for `D3DCompile` over the embedded source
**Requirement**: PKG-28, PKG-42

**Done when**:

- [x] `/tmp/claude-1000/s/460880431042/scratchpad/light.sh env CARGO_BUILD_JOBS=1 cargo check --release --target x86_64-pc-windows-gnu -p gpui-kit` exits 0
- [x] `x86_64-w64-mingw32ucrt-objdump -p` of the scratch hello-world `.exe` lists `api-ms-win-crt-` or `ucrtbase` DLLs and no `msvcrt.dll`
- [x] Gate check passes: the `**Build**` line (the host build does not compile the patched crate)
- [x] Test count: Run core and Run ui counts unchanged; no test deleted

**Tests**: none
**Gate**: build

**Commit**: `build(ui): vendor gpui-pre-windows with runtime shader compilation and link with UCRT mingw`

---

### Phase 2: MSYS2 tree and the OpenCV build

#### T2: Add the MSYS2 fetcher and its pins

**What**: `packaging/msys2_fetch.py` plus `packaging/msys2.toml`. The fetcher:
- `lock <package>...`: downloads `ucrt64.db`, walks `%DEPENDS%` from the roots of design.md minus the `skip` list, and writes each package's file name, version and SHA-256 into `msys2.toml`, keeping the hand-written `dll` licence rows and `source` pins;
- fetch: holds `flock` on `FOCUS_STACKER_BUILD_/tmp/claude-1000/s/460880431042/scratchpad/heavy.lock`; downloads to `~/.cache/focus-stacker-vendor/downloads/msys2/`, checks SHA-256, deletes and names a mismatch; names a pin that answers 404 and exits 1; skips a package whose `.done` stamp matches its pin, printing `cached <name>`; extracts with `tar --zstd -xf` into `~/.cache/focus-stacker-vendor/x86_64-pc-windows-gnu/msys2/`;
- rewrites `prefix=` in every extracted `.pc` file to the absolute `ucrt64` path.
**Where**: `packaging/msys2_fetch.py`
**Depends on**: T1 (previous phase)
**Reuses**: none (standard-library Python, `tomllib`, `subprocess` for `tar`)
**Requirement**: PKG-12, PKG-13, PKG-14, PKG-37, PKG-38, PKG-43

**Done when**:

- [x] Tests `test_lock_walks_depends_and_skips`, `test_msys2_sha_mismatch_deletes_and_names_archive`, `test_msys2_cached_package_is_skipped`, `test_missing_msys2_pin_is_named`, `test_pc_prefix_is_rewritten_to_cache`, `test_msys2_fetch_holds_lock` pass (network and `tar` stubbed, a fixture `desc` set)
- [x] `flock /tmp/claude-1000/s/460880431042/scratchpad/heavy.lock python3 packaging/msys2_fetch.py` fills the tree, and `PKG_CONFIG_LIBDIR=<tree>/ucrt64/lib/pkgconfig pkg-config --modversion vips` prints the pinned libvips version
- [x] Gate check passes: `python3 -m unittest discover -s packaging/tests -v`
- [x] Test count: 6 tests pass

**Tests**: unit
**Gate**: quick

**Commit**: `build(packaging): fetch pinned MSYS2 UCRT64 packages for the Windows target`

---

#### T3: Add the vendor driver and the OpenCV pin

**What**: `packaging/vendor.py <target> [--only <lib>]` plus `packaging/vendors.toml` with the OpenCV 4.10.0 pin (version, URL, SHA-256, licence id, licence files, recipe, targets). The driver:
- holds `flock` on `FOCUS_STACKER_BUILD_/tmp/claude-1000/s/460880431042/scratchpad/heavy.lock`;
- downloads to `~/.cache/focus-stacker-vendor/downloads/` and checks SHA-256, deleting and naming a mismatch;
- skips a library whose `.done` stamp matches its pin, and prints `cached <lib>`;
- runs `packaging/recipes/<recipe>.sh` with `JOBS=2`, `PREFIX`, `TARGET`, `SRC`, the toolchain files and the MSYS2 tree.

The SHA-256 is filled from the official release page at Execute time.
**Where**: `packaging/vendor.py`
**Depends on**: T2
**Reuses**: the T2 download, stamp and lock helpers
**Requirement**: PKG-11, PKG-12, PKG-13, PKG-14

**Done when**:

- [x] Tests `test_sha_mismatch_deletes_and_names_archive`, `test_stamped_library_is_skipped`, `test_recipe_gets_two_jobs_and_lock` pass (network and recipe stubbed)
- [x] Gate check passes: `python3 -m unittest discover -s packaging/tests -v`
- [x] Test count: 9 tests pass (6 + 3)

**Tests**: unit
**Gate**: quick

**Commit**: `build(packaging): add the vendor driver for the OpenCV build`

---

#### T4: Add the UCRT mingw toolchain files

**What**: A CMake toolchain file and a meson cross file for `x86_64-w64-mingw32ucrt` (UCRT gcc/g++, `windres`, sysroot `/usr/x86_64-w64-mingw32ucrt`, `pkg-config` pointed at the MSYS2 tree only). `vendor.py` passes them to the recipe.
**Where**: `packaging/toolchains/`
**Depends on**: T3
**Reuses**: Debian `mingw-w64-ucrt64` layout, the T2 tree
**Requirement**: PKG-11

**Done when**:

- [x] A two-line probe project in the scratch directory configures with `cmake -DCMAKE_TOOLCHAIN_FILE=packaging/toolchains/mingw-ucrt.cmake` and with `meson setup --cross-file packaging/toolchains/mingw-ucrt.ini`, and both find zlib from the MSYS2 tree
- [x] Gate check passes: Run pkg
- [x] Test count: 9 tests pass

**Tests**: none
**Gate**: quick

**Commit**: `build(packaging): add the UCRT mingw cmake toolchain and meson cross files`

---

#### T5: Add the minimal OpenCV recipe for Windows

**What**: OpenCV 4.10.0 built shared for `x86_64-pc-windows-gnu` with `BUILD_LIST=core,imgproc,features2d,flann,calib3d,video` and every option in design.md OFF, against MSYS2 zlib. Record in design.md the DLL names (for `OPENCV_LINK_LIBS`), whether `video` needed `dnn`, the build time and the peak disk.
**Where**: `packaging/recipes/opencv.sh`
**Depends on**: T4
**Reuses**: T3, T4
**Requirement**: PKG-11

**Done when**:

- [x] Windows prefix holds `bin/libopencv_{core,imgproc,features2d,flann,calib3d,video}*.dll` and their import libraries, and no `opencv_videoio`, `opencv_highgui` or `opencv_imgcodecs`
- [x] A second run prints `cached opencv` and builds nothing
- [x] Gate check passes: Run pkg
- [x] Test count: 9 tests pass

**Tests**: none
**Gate**: quick

**Commit**: `build(packaging): add the minimal shared OpenCV recipe for Windows`

---

### Phase 3: Core portability

#### T6: Add `platform.rs` with the OS rules

**What**: `Os { Linux, Windows }`, `Os::current()`, `cache_base_for`, `start_dir_for`, `direct_io_refused`, as in design.md. `cache_base_for(Os::Linux, ..)` equals today's `cache_base_from`.
**Where**: `crates/stacker-core/src/platform.rs`
**Depends on**: T5 (previous phase)
**Reuses**: `io::cache::cache_base_from`
**Requirement**: PKG-03, PKG-04, PKG-05, PKG-09

**Done when**:

- [x] Tests `windows_cache_base_is_localappdata_focus_stacker_cache`, `windows_cache_base_without_localappdata_names_it`, `start_dir_is_arg_then_userprofile_or_home_then_dot`, `direct_io_refusal_codes_per_os`, `linux_cache_base_matches_xdg_rule` pass
- [x] Gate check passes: Run core
- [x] Test count: 5 new tests pass; no test deleted

**Tests**: unit
**Gate**: quick

**Commit**: `feat(core): add platform rules for cache base, start folder and direct I/O`

---

#### T7: Make the frame cache portable

**What**: In `io/cache.rs`:
- `cache_base()` calls `platform::cache_base_for(Os::current(), env)`;
- `open_direct` uses `O_DIRECT` under `cfg(unix)` and `FILE_FLAG_NO_BUFFERING` under `cfg(windows)`;
- `refused` uses `platform::direct_io_refused`;
- the advice calls in `read_ahead`/`release_bytes` go under `cfg(unix)`;
- `rss_file_kb` and the tests using it go under `cfg(target_os = "linux")`.

`Drop for FrameCache` already clears the mappings before `remove_dir_all`. Keep that order and add a comment that Windows needs it.
**Where**: `crates/stacker-core/src/io/cache.rs`
**Depends on**: T6
**Reuses**: T6
**Requirement**: PKG-02, PKG-08, PKG-09, PKG-10

**Done when**:

- [x] Existing tests `cache_base_follows_xdg_then_home`, `direct_write_falls_back_when_refused`, `direct_written_frame_reads_back_identically`, `cache_directory_is_removed_on_drop_and_cancel` pass unchanged
- [x] Gate check passes: Run core
- [x] Test count: core suite count unchanged from T6; no test deleted

**Tests**: unit
**Gate**: quick

**Commit**: `feat(core): gate direct I/O and page advice per platform in the frame cache`

---

#### T8: Open RAW files through a buffer on Windows

**What**: `io/raw.rs`: `cfg(unix)` keeps `libraw_open_file` with the byte path. `cfg(windows)` maps the file with memmap2 and calls `libraw_open_buffer`, and the handle keeps the mapping alive.
**Where**: `crates/stacker-core/src/io/raw.rs`
**Depends on**: T7
**Reuses**: `ffi::libraw` handle, memmap2
**Requirement**: PKG-02, PKG-06

**Done when**:

- [x] Existing RAW and ffi tests pass unchanged (`libraw_runtime_version_matches_headers` and the `io` tests)
- [x] Gate check passes: Run core
- [x] Test count: unchanged; no test deleted

**Tests**: unit
**Gate**: quick

**Commit**: `feat(core): open RAW files from a mapped buffer on Windows`

---

#### T9: Gate the Linux-only real-data tests

**What**: Put `#![cfg(target_os = "linux")]` on `tests/real_speed.rs` and `tests/real_memory.rs` (they use `/proc/self` and `std::os::unix::fs::symlink`), next to their existing `real-data` gate.
**Where**: `crates/stacker-core/tests/`
**Depends on**: T8
**Reuses**: AD-005 gating
**Requirement**: PKG-02

**Done when**:

- [x] `grep -rn 'std::os::unix\|/proc/self\|O_DIRECT\|advise_range' crates/*/src crates/*/tests` shows only lines inside `cfg(unix)` or `cfg(target_os = "linux")` items
- [x] Gate check passes: the `**Build**` line, then Run core
- [x] Test count: unchanged; no test deleted

**Tests**: none
**Gate**: build

**Commit**: `test(core): gate the Linux memory tests to Linux`

---

### Phase 4: Build integration and CLI

#### T10: Add the package mode to `build.rs`

**What**: Also add `packaging/package-env.sh <target>`, which prints the `export` lines of package mode for the target: `FOCUS_STACKER_PACKAGE`, `FOCUS_STACKER_BUILD_/tmp/claude-1000/s/460880431042/scratchpad/heavy.lock`; on Linux the RPATH `RUSTFLAGS` of design.md; on Windows the pkg-config variables for the MSYS2 tree, `OPENCV_LINK_LIBS`, `OPENCV_LINK_PATHS`, `OPENCV_INCLUDE_PATHS` and `CXX_x86_64_pc_windows_gnu`. With `FOCUS_STACKER_PACKAGE` unset, `build.rs` changes nothing. With it set, as design.md describes:
- Linux: the probes stay as today;
- Windows: pkg-config sees the MSYS2 tree only, with `ALLOW_CROSS`; bindgen gets `--target` and the UCRT sysroot;
- `rerun-if-env-changed`.
**Where**: `crates/stacker-core/build.rs`
**Depends on**: T9 (previous phase)
**Reuses**: existing probes
**Requirement**: PKG-15, PKG-01

**Done when**:

- [x] Dev mode: Run core passes, and `readelf -d target/debug/stacker-ui` shows no `RPATH` or `RUNPATH`
- [x] Package mode: the C1 proof command exits 0 (PKG-01), with the bindings generated from the MSYS2 libvips 8.19 and LibRaw 0.22.3 headers
- [x] Gate check passes: the `**Build**` line, then Run core
- [x] Test count: unchanged; no test deleted

**Tests**: none
**Gate**: build

**Commit**: `build(core): link the MSYS2 tree and set the RPATH in package mode`

---

#### T11: Add `--version` and `--licenses`

**What**: `vips::version()` (`vips_version_string`) in `ffi/vips.rs`, and `stacker_ui::cli::run(args, out) -> Option<i32>`. It handles `--version` (four lines: app, LibRaw, libvips, OpenCV, read from the loaded libraries) and `--licenses` (the notices text embedded from `FOCUS_STACKER_NOTICES`, else a dev placeholder), and returns `None` for anything else.
**Where**: `crates/stacker-ui/src/cli.rs`
**Depends on**: T10
**Reuses**: `libraw::version()`, `opencv::core::get_version_string()`
**Requirement**: PKG-20, PKG-32

**Done when**:

- [x] Tests `version_prints_app_and_three_library_versions`, `licenses_prints_embedded_notices`, `other_args_fall_through_to_gui` pass
- [x] Gate check passes: Run core, then Run ui
- [x] Test count: 3 new tests pass; no test deleted

**Tests**: unit
**Gate**: full

**Commit**: `feat(ui): add --version and --licenses`

---

#### T12: Wire the binary entry for both platforms

**What**: In `main.rs`:
- call `cli::run` first;
- on Windows, call `AttachConsole(ATTACH_PARENT_PROCESS)` before it prints;
- use `platform::start_dir_for`;
- add `#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]`.

In `stacker-ui/Cargo.toml`, add `[[bin]] name = "focus-stacker"`.
**Where**: `crates/stacker-ui/src/main.rs`
**Depends on**: T11
**Reuses**: T6, T11
**Requirement**: PKG-05, PKG-25, PKG-26

**Done when**:

- [x] `target/debug/focus-stacker --version` prints four lines and exits 0
- [x] Gate check passes: the `**Build**` line, then Full
- [x] Test count: unchanged; no test deleted

**Tests**: none
**Gate**: build

**Commit**: `feat(ui): name the binary focus-stacker and set the Windows GUI subsystem`

---

### Phase 5: DLL collector, notices, README

#### T13: Add the Windows DLL collector

**What**: `dll_collect.py collect <exe> <out-folder> <allowlist> --search <dir>...` walks the import closure breadth-first with `x86_64-w64-mingw32ucrt-objdump -p`, resolving DLL names case-insensitively in the search dirs (own prefix `bin/`, then MSYS2 `ucrt64/bin/`). It:
- keeps allowlisted names on the system;
- fails on an unresolved DLL, naming it and its importer;
- fails on an imported symbol that the resolved DLL does not export, naming module, DLL and symbol;
- fails on any `msvcrt.dll` import, naming the module;
- copies the closure beside the `.exe` and writes the shipped list.

`dll_collect.py check <folder> <allowlist>` re-walks the folder and fails on a missing DLL or on a DLL outside the closure. It also writes `packaging/allow-windows.txt` (design.md seed). The parsing functions are pure, tested on fixture text.
**Where**: `packaging/dll_collect.py`
**Depends on**: T12 (previous phase)
**Reuses**: none (owns the allowlist matching that T19 reuses)
**Requirement**: PKG-23, PKG-24, PKG-41, PKG-42

**Done when**:

- [x] Tests `test_import_closure_is_recursive_and_case_insensitive`, `test_unresolved_dll_names_importer_and_fails`, `test_missing_exported_symbol_is_named_and_fails`, `test_msvcrt_import_is_named_and_fails`, `test_allowlisted_dll_is_not_copied` pass
- [x] Gate check passes: Run pkg
- [x] Test count: 14 tests pass (9 + 5)

**Tests**: unit
**Gate**: quick

**Commit**: `build(packaging): add the Windows DLL import closure collector`

---

#### T14: Add the notices generator

**What**: `notices.py <target> <shipped-list> <out-dir>` reads `cargo metadata --filter-platform <target>` for `stacker-ui`'s release graph, without dev-dependencies. It:
- checks crate licence expressions against the accepted list (`OR` passes if one side is accepted; `AND` only if every side is), and names a crate that fails, exiting 1;
- looks up every shipped library in `linux-libs.toml`, `msys2.toml` (per DLL) or `vendors.toml`, and exits 1 naming a library with no row, or whose licence is outside the GPL-3.0-compatible list of design.md;
- copies each crate's `LICENSE*`/`COPYING*`/`NOTICE*`, each library's licence files, and the GPL-3.0 text;
- opens `THIRD-PARTY-NOTICES.txt` with the statement that the package as a whole is distributed under GPL-3.0 terms and the project source is LGPL-3.0-or-later, then writes per library its version, licence, the file it ships as, and for LGPL libraries that a compatible build can replace that file;
- writes `LICENSES/`.
**Where**: `packaging/notices.py`
**Depends on**: T13
**Reuses**: T2 `msys2.toml`, T3 `vendors.toml`, the T13 shipped list (T19's list later; `linux-libs.toml` rows are read when present)
**Requirement**: PKG-30, PKG-31, PKG-33, PKG-35, PKG-44

**Done when**:

- [x] Tests `test_or_expression_accepts_one_side`, `test_and_expression_needs_both`, `test_unaccepted_crate_is_named_and_fails`, `test_shipped_library_without_row_or_incompatible_licence_fails`, `test_gpl2_or_later_and_gcc_runtime_exception_are_accepted`, `test_every_shipped_library_licence_included`, `test_entry_states_version_licence_and_file`, `test_notices_state_package_is_gpl3_as_a_whole` pass (fixture metadata JSON and pin tables)
- [x] Gate check passes: Run pkg
- [x] Test count: 22 tests pass (14 + 8)

**Tests**: unit
**Gate**: quick

**Commit**: `build(packaging): generate GPL-3.0 package notices for crates and shipped libraries`

---

#### T15: Add the README

**What**: `README.md` with what the app is, how to run each package, the system requirements from PKG-36 (glibc floor, Vulkan; Windows 10 22H2/11 x64, Direct3D 11; CPU processing), the licence statement of PKG-44 (project source LGPL-3.0-or-later, each package GPL-3.0 as a whole), and how to replace a bundled library. Both package scripts copy the requirements and licence sections as `README.txt`.
**Where**: `README.md`
**Depends on**: T14
**Reuses**: spec A9-A11, A21, AD-022
**Requirement**: PKG-36, PKG-44

**Done when**:

- [x] `README.md` holds a "System requirements" section naming glibc, Vulkan, Windows 10 22H2, Windows 11, Direct3D 11 and CPU, and a "Licence" section naming `GPL-3.0` and `LGPL-3.0-or-later`
- [x] Gate check passes: Run pkg
- [x] Test count: 22 tests pass

**Tests**: none
**Gate**: quick

**Commit**: `docs: add README with system requirements and the licence of the packages`

---

### Phase 6: Windows zip and walk

#### T16: Add the Windows package script

**What**: `package-windows.sh`, under the lock:
1. `msys2_fetch.py`, then `vendor.py x86_64-pc-windows-gnu`;
2. a release package-mode build for `x86_64-pc-windows-gnu`;
3. stage `focus-stacker-<ver>/` with `focus-stacker.exe`, then `dll_collect.py collect` (search: own prefix `bin/`, MSYS2 `ucrt64/bin/`);
4. `notices.py` into `LICENSES/`;
5. `README.txt`;
6. zip `focus-stacker-<ver>/` into `dist/focus-stacker-<ver>-windows-x86_64.zip`.

Any failure removes this run's `dist/` output. Fill the `dll` licence rows of `msys2.toml` for every DLL the first run collects.
**Where**: `packaging/package-windows.sh`
**Depends on**: T15 (previous phase)
**Reuses**: T2, T3, T10, T13, T14, T15
**Requirement**: PKG-22, PKG-23, PKG-24, PKG-25, PKG-28, PKG-41, PKG-42

**Done when**:

- [x] `flock /tmp/claude-1000/s/460880431042/scratchpad/heavy.lock packaging/package-windows.sh` exits 0, and `unzip -l` shows `focus-stacker.exe`, `libvips-42.dll`, `libraw_r-25.dll`, `libglib-2.0-0.dll`, `libopencv_core*.dll`, `README.txt` and `LICENSES/`
- [x] Gate check passes: Run pkg, then the `**Build**` line
- [x] Test count: 22 tests pass

**Tests**: none
**Gate**: build

**Commit**: `build(packaging): add the Windows portable zip package script`

---

#### T17: Produce the Windows zip and hand its walk to the user

**What**: Run `package-windows.sh` under the lock. Record in `## Handoff` the zip size, the DLL count and the OpenCV build cost. Send the user the Windows walk list (C6, C7, C26, C27) and record their results under **Walked**. Only `.specs` changes are committed.
**Where**: `.specs/features/packaging/tasks.md`
**Depends on**: T16
**Reuses**: T16
**Requirement**: PKG-06, PKG-07, PKG-26, PKG-27

**Done when**:

- [x] The zip is in `dist/`, and its size and DLL count are written in `## Handoff`
- [x] The user's Windows walk results are recorded under **Walked**
- [x] Gate check passes: the `**Build**` line, then Full, then Run pkg

**Tests**: none
**Gate**: build

**Commit**: `docs(packaging): record the Windows zip and the user's Windows walks`

---

### Phase 7: Linux package

#### T18: Seed the Linux allowlist from today's binary (spike S3)

**What**: Run `ldd target/release/stacker-ui` (already built, no build needed). Write the system libraries of A23 found there, plus the design.md seed, to `packaging/allow-linux.txt`, one name or glob per line, each with a `#` reason. Every other entry of the closure is bundled. Record in design.md "Spikes" the count of bundled versus system libraries and the GLIBC/GLIBCXX maximum seen.
**Where**: `packaging/allow-linux.txt`
**Depends on**: T17 (previous phase)
**Reuses**: design.md seed list
**Requirement**: PKG-17

**Done when**:

- [x] Every allowlist line has a reason, and no line names LibRaw, libvips, GLib, GObject, OpenCV, libtiff or any codec
- [x] Gate check passes: `cargo fmt --all -- --check` (no code changes)

**Tests**: none
**Gate**: build

**Commit**: `build(packaging): seed the Linux system library allowlist`

---

#### T19: Add the Linux `.so` collector

**What**: `so_collect.py collect <exe> <out-folder> <allowlist>` runs `ldd` on the executable, drops allowlisted names, copies every other library into `<out-folder>/lib/` under its soname, fails on `not found` naming the library, fails on a copied file with `DT_RUNPATH`, and prints `glibc floor: GLIBC_x GLIBCXX_y` from `objdump -T` over the executable and `lib/*`. It writes the shipped list for `notices.py`. `so_collect.py check <folder> <allowlist>` re-runs `ldd` under `env -i` and fails if any non-allowlisted library resolves outside `<folder>/lib`. The parsing functions are pure, tested on fixture text.
**Where**: `packaging/so_collect.py`
**Depends on**: T18
**Reuses**: T18 allowlist, T13 allowlist matching
**Requirement**: PKG-17, PKG-18, PKG-19, PKG-39

**Done when**:

- [x] Tests `test_ldd_closure_parsed`, `test_lib_dir_gets_no_allowlisted_lib_and_no_runpath`, `test_not_found_is_named_and_fails`, `test_glibc_floor_is_highest_over_exe_and_libs`, `test_glibcxx_floor_reported`, `test_check_mode_flags_lib_resolved_outside_folder` pass
- [x] Gate check passes: Run pkg
- [x] Test count: 28 tests pass (22 + 6)

**Tests**: unit
**Gate**: quick

**Commit**: `build(packaging): add the Linux shared library collector and glibc floor`

---

#### T20: Add the Linux package script

**What**: `package-linux.sh`, under the lock:
1. a release package-mode build (`eval "$(package-env.sh x86_64-unknown-linux-gnu)"`, `CARGO_BUILD_JOBS=1`, `FOCUS_STACKER_NOTICES`);
2. stage `focus-stacker-<ver>/` with the executable, then `so_collect.py collect`;
3. `notices.py` into `LICENSES/`;
4. `README.txt`;
5. `clean-run.sh` on the staged folder (from T21, skipped until it exists);
6. `tar -czf dist/focus-stacker-<ver>-linux-x86_64.tar.gz`, print the floor.

Any failure removes this run's `dist/` output. Also write `packaging/linux-libs.toml`, one row per library the first run collects (Debian package and version from `dpkg -S`/`dpkg-query`, SPDX licence from its copyright file, licence path). Classify `libsasl2` and `libldap` (design.md, GPL-3.0 compatibility) and record the result in design.md.
**Where**: `packaging/package-linux.sh`
**Depends on**: T19
**Reuses**: T10, T19, T14, T15
**Requirement**: PKG-16, PKG-17, PKG-18, PKG-19, PKG-39

**Done when**:

- [x] `flock /tmp/claude-1000/s/460880431042/scratchpad/heavy.lock packaging/package-linux.sh` exits 0, prints `glibc floor:`, and the extracted `focus-stacker --version` prints four lines
- [x] Gate check passes: Run pkg
- [x] Test count: 28 tests pass

**Tests**: none
**Gate**: quick

**Commit**: `build(packaging): add the Linux tar.gz package script and library table`

---

#### T21: Add the clean-environment run

**What**: `clean-run.sh <folder>` builds a `bwrap` sandbox: `--ro-bind / /`, `--tmpfs` over `/usr/lib/x86_64-linux-gnu` and `/usr/local/lib`, then `--ro-bind` back each host library matching `allow-linux.txt` (with its symlink chain), and `--dev /dev --proc /proc`. Inside it runs `env -i <folder>/focus-stacker --version`, and exits 0 only when that prints four lines and exits 0. `package-linux.sh` calls it on the staged folder before it writes the tar.gz.
**Where**: `packaging/clean-run.sh`
**Depends on**: T20
**Reuses**: T18 allowlist, T20 staging
**Requirement**: PKG-40

**Done when**:

- [x] The C40 proof command exits 0
- [x] Run against a copy of the folder with `lib/libvips.so.42` removed, it exits non-zero and the loader names `libvips.so.42`
- [x] Gate check passes: Run pkg
- [x] Test count: 28 tests pass

**Tests**: none
**Gate**: quick

**Commit**: `build(packaging): check the Linux package in a sandbox without host libraries`

---

#### T22: Produce the Linux tar.gz and hand its walk to the user

**What**: Run `package-linux.sh` under the lock. Record in `## Handoff` the measured glibc floor, the tar.gz size and the count of bundled libraries. Send the user the Linux walk (C21) and record the result under **Walked**. Only `.specs` changes are committed.
**Where**: `.specs/features/packaging/tasks.md`
**Depends on**: T21
**Reuses**: T20, T21
**Requirement**: PKG-21

**Done when**:

- [x] The tar.gz is in `dist/`, and the floor, size and count are written in `## Handoff`
- [x] The user's Linux walk result is recorded under **Walked**
- [x] Gate check passes: the `**Build**` line, then Full, then Run pkg

**Tests**: none
**Gate**: build

**Commit**: `docs(packaging): record the Linux tar.gz, its glibc floor and the Linux walk`

---

## Checks

**C1** - The workspace and its tests compile for `x86_64-pc-windows-gnu` in release on the Linux host (PKG-01, AC 1)
Proof: `flock /tmp/claude-1000/s/460880431042/scratchpad/heavy.lock sh -c 'eval "$(packaging/package-env.sh x86_64-pc-windows-gnu)" && CARGO_BUILD_JOBS=1 cargo build --release --target x86_64-pc-windows-gnu --workspace --tests'`

**C2** - Unix-only APIs appear only inside `cfg(unix)` / `cfg(target_os = "linux")` items (PKG-02, AC 2)
Proof: `flock /tmp/claude-1000/s/460880431042/scratchpad/heavy.lock sh -c 'eval "$(packaging/package-env.sh x86_64-pc-windows-gnu)" && CARGO_BUILD_JOBS=1 cargo check --release --target x86_64-pc-windows-gnu -p stacker-core --tests'`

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

**C11** - The own-build prefix holds shared OpenCV 4.10.0 with the six modules for Windows, without `opencv_videoio`/`highgui`/`imgcodecs` (PKG-11, AC 1)
Proof: `sh -c 'w=$HOME/.cache/focus-stacker-vendor/x86_64-pc-windows-gnu/prefix/bin; for m in core imgproc features2d flann calib3d video; do ls $w/libopencv_$m*.dll >/dev/null || exit 1; done && ! ls $w | grep -E "opencv_(videoio|highgui|imgcodecs)"'`

**C12** - A warm vendor cache downloads and compiles nothing (PKG-12, AC 2)
Proof: run pkg | test_stamped_library_is_skipped ... ok

**C13** - A SHA-256 mismatch in an own-build tarball deletes and names it and fails (PKG-13, AC 3)
Proof: run pkg | test_sha_mismatch_deletes_and_names_archive ... ok

**C14** - Vendor recipes hold the build lock and use 2 jobs (PKG-14, AC 4)
Proof: run pkg | test_recipe_gets_two_jobs_and_lock ... ok

**C15** - Dev builds stay dynamic on the system pkg-config libraries, with no RPATH (PKG-15, AC 5)
Proof: `sh -c '/tmp/claude-1000/s/460880431042/scratchpad/light.sh env CARGO_BUILD_JOBS=1 cargo build -p stacker-ui && ldd target/debug/focus-stacker | grep -q "libvips.so.42 => /usr/lib" && ! readelf -d target/debug/focus-stacker | grep -qE "RPATH|RUNPATH"'`

**C16** - The Linux package command produces the tar.gz with one folder holding `focus-stacker`, `lib/`, `LICENSES/` and `README.txt` (PKG-16, AC 1)
Proof: `sh -c 'v=$(sed -n "s/^version = \"\(.*\)\"/\1/p" Cargo.toml | head -1); /tmp/claude-1000/s/460880431042/scratchpad/light.sh env FOCUS_STACKER_BUILD_LOCK=/dev/null packaging/package-linux.sh && t=dist/focus-stacker-$v-linux-x86_64.tar.gz && for e in focus-stacker lib/ LICENSES/ README.txt; do tar -tzf $t | grep -q "^focus-stacker-$v/$e" || exit 1; done'`

**C17** - The packaged executable has `RPATH` `$ORIGIN/lib`, no `RUNPATH`, and every non-allowlisted library resolves inside `lib/` (PKG-17, AC 2)
Proof: `sh -c 'v=$(sed -n "s/^version = \"\(.*\)\"/\1/p" Cargo.toml | head -1); d=$(mktemp -d); tar -xzf dist/focus-stacker-$v-linux-x86_64.tar.gz -C $d && f=$d/focus-stacker-$v; readelf -d $f/focus-stacker | grep -q "(RPATH).*\[\$ORIGIN/lib\]" && ! readelf -d $f/focus-stacker | grep -q RUNPATH && python3 packaging/so_collect.py check $f packaging/allow-linux.txt'`

**C18** - A library that is neither allowlisted nor found is named, fails, and leaves no artifact (PKG-18, AC 3)
Proof: run pkg | test_not_found_is_named_and_fails ... ok

**C19** - The package command prints the highest GLIBC version over the executable and `lib/` (PKG-19, AC 4)
Proof: run pkg | test_glibc_floor_is_highest_over_exe_and_libs ... ok

**C20** - `--version` prints the app, LibRaw, libvips and OpenCV versions and exits 0 without a window (PKG-20, AC 5)
Proof: run ui | test cli::tests::version_prints_app_and_three_library_versions ... ok

**C21** - On another Linux desktop at or above the floor without vendor libraries, the extracted package opens and stacks (PKG-21, AC 6)
Proof: walk - the user extracts the tar.gz on a second Linux machine (or a fresh user account with the `-dev` and vendor runtime packages absent), runs `focus-stacker`, and stacks a group

**C22** - The Windows package command produces the zip with `focus-stacker.exe`, its DLLs, `README.txt` and `LICENSES/` in one folder (PKG-22, AC 1)
Proof: `sh -c 'v=$(sed -n "s/^version = \"\(.*\)\"/\1/p" Cargo.toml | head -1); /tmp/claude-1000/s/460880431042/scratchpad/light.sh env FOCUS_STACKER_BUILD_LOCK=/dev/null packaging/package-windows.sh && z=dist/focus-stacker-$v-windows-x86_64.zip && for e in focus-stacker.exe libvips-42.dll README.txt LICENSES/; do unzip -l $z | grep -q "focus-stacker-$v/$e" || exit 1; done'`

**C23** - Every DLL in the `.exe`'s import closure is allowlisted or beside it, and the zip holds no other DLL (PKG-23, AC 2)
Proof: `sh -c 'v=$(sed -n "s/^version = \"\(.*\)\"/\1/p" Cargo.toml | head -1); d=$(mktemp -d); unzip -q dist/focus-stacker-$v-windows-x86_64.zip -d $d && python3 packaging/dll_collect.py check $d/focus-stacker-$v packaging/allow-windows.txt'`

**C24** - A DLL that is neither allowlisted nor found is named with its importer, fails, and leaves no zip (PKG-24, AC 3)
Proof: run pkg | test_unresolved_dll_names_importer_and_fails ... ok

**C25** - The `.exe` declares the Windows GUI subsystem (PKG-25, AC 4)
Proof: `sh -c 'v=$(sed -n "s/^version = \"\(.*\)\"/\1/p" Cargo.toml | head -1); d=$(mktemp -d); unzip -q dist/focus-stacker-$v-windows-x86_64.zip -d $d && x86_64-w64-mingw32ucrt-objdump -p $d/focus-stacker-$v/focus-stacker.exe | grep -q "(Windows GUI)"'`

**C26** - `focus-stacker.exe --version` prints four lines in a Windows console and exits 0 (PKG-26, AC 5)
Proof: walk - the user runs `focus-stacker.exe --version` in `cmd.exe` on their Windows PC and sees the app, LibRaw, libvips and OpenCV versions

**C27** - Extracted to a path with a space and a non-ASCII character on Windows 10 22H2/11, the window draws and a group stacks (PKG-27, AC 6)
Proof: walk - the user extracts the zip to `C:\Users\<user>\Área de Trabalho\fs test\`, opens the `.exe` from Explorer (no console appears, no missing-DLL dialog), sees the window drawn, and stacks a group

**C28** - The release cross-build compiles the vendored, patched `gpui-pre-windows` (PKG-28, AC 7)
Proof: `sh -c '/tmp/claude-1000/s/460880431042/scratchpad/light.sh env CARGO_BUILD_JOBS=1 cargo tree --target x86_64-pc-windows-gnu -p stacker-ui -i gpui-pre-windows | grep -q "vendor/gpui-pre-windows"'`

**C29** - The repo holds `COPYING` and `COPYING.LESSER`, and every crate declares `LGPL-3.0-or-later` (PKG-29, AC 1)
Proof: `sh -c 'test -f COPYING && test -f COPYING.LESSER && for c in crates/*/Cargo.toml; do grep -q "license = \"LGPL-3.0-or-later\"" $c || grep -q "license.workspace = true" $c || exit 1; done'`

**C30** - A shipped library with no licence row, or with a licence that cannot join a GPL-3.0 work, is named and fails (PKG-30, AC 2)
Proof: run pkg | test_shipped_library_without_row_or_incompatible_licence_fails ... ok

**C31** - The notices include the licence of every shipped library and every crate in the release graph (PKG-31, AC 3)
Proof: run pkg | test_every_shipped_library_licence_included ... ok

**C32** - `--licenses` prints the embedded notices and exits 0 without a window (PKG-32, AC 4)
Proof: run ui | test cli::tests::licenses_prints_embedded_notices ... ok

**C33** - A crate outside the accepted licence list is named and fails (PKG-33, AC 5)
Proof: run pkg | test_unaccepted_crate_is_named_and_fails ... ok

**C35** - Each library entry states its version, licence and file, and LGPL entries the replacement note (PKG-35, AC 6)
Proof: run pkg | test_entry_states_version_licence_and_file ... ok

**C36** - README states the Linux, Windows and GPU requirements and CPU processing (PKG-36, AC 7)
Proof: `sh -c 'for w in glibc Vulkan "Windows 10 22H2" "Windows 11" "Direct3D 11" CPU; do grep -q "$w" README.md || exit 1; done'`

**C37** - The MSYS2 tree holds the pinned UCRT64 packages, and GLib resolves from it (PKG-37, AC 6)
Proof: `sh -c 'm=$HOME/.cache/focus-stacker-vendor/x86_64-pc-windows-gnu/msys2/ucrt64; test -f $m/bin/libglib-2.0-0.dll && test -f $m/bin/libjpeg-8.dll && test -f $m/bin/libstdc++-6.dll && PKG_CONFIG_LIBDIR=$m/lib/pkgconfig pkg-config --exists glib-2.0'`

**C38** - Every extracted `.pc` file's prefix points into the cache (PKG-38, AC 7)
Proof: run pkg | test_pc_prefix_is_rewritten_to_cache ... ok

**C39** - `lib/` gets no allowlisted library and no library with `DT_RUNPATH` (PKG-39, AC 7)
Proof: run pkg | test_lib_dir_gets_no_allowlisted_lib_and_no_runpath ... ok

**C40** - The packaged `--version` prints four lines in a sandbox with only allowlisted host libraries and an empty environment (PKG-40, AC 8)
Proof: `sh -c 'v=$(sed -n "s/^version = \"\(.*\)\"/\1/p" Cargo.toml | head -1); d=$(mktemp -d); tar -xzf dist/focus-stacker-$v-linux-x86_64.tar.gz -C $d && packaging/clean-run.sh $d/focus-stacker-$v'`

**C41** - An imported symbol missing from the shipped DLL is named with module and DLL, and fails (PKG-41, AC 8)
Proof: run pkg | test_missing_exported_symbol_is_named_and_fails ... ok

**C42** - An `msvcrt.dll` import anywhere in the closure is named and fails (PKG-42, AC 9)
Proof: run pkg | test_msvcrt_import_is_named_and_fails ... ok

**C43** - A warm MSYS2 cache downloads nothing (PKG-12, AC 2)
Proof: run pkg | test_msys2_cached_package_is_skipped ... ok

**C44** - A SHA-256 mismatch in an MSYS2 package deletes and names it and fails (PKG-13, AC 3)
Proof: run pkg | test_msys2_sha_mismatch_deletes_and_names_archive ... ok

**C45** - The MSYS2 fetcher holds the build lock (PKG-14, AC 4)
Proof: run pkg | test_msys2_fetch_holds_lock ... ok

**C46** - A pinned MSYS2 package missing from the repo is named and fails (PKG-37, AC 6)
Proof: run pkg | test_missing_msys2_pin_is_named ... ok

**C47** - `msys2_fetch.py lock` pins the roots and their transitive `%DEPENDS%` from `ucrt64.db` with its versions and SHA-256, minus the skip list (PKG-43, AC 8)
Proof: run pkg | test_lock_walks_depends_and_skips ... ok

**C48** - The notices, README and both packages state that each package is GPL-3.0 as a whole and the project source LGPL-3.0-or-later, and `LICENSES/` holds the GPL-3.0 text (PKG-44, AC 8)
Proof: `sh -c 'v=$(sed -n "s/^version = \"\(.*\)\"/\1/p" Cargo.toml | head -1); grep -q "GPL-3.0" README.md && grep -q "LGPL-3.0-or-later" README.md && d=$(mktemp -d) && tar -xzf dist/focus-stacker-$v-linux-x86_64.tar.gz -C $d && grep -q "GPL-3.0" $d/focus-stacker-$v/README.txt && grep -q "GPL-3.0" $d/focus-stacker-$v/LICENSES/THIRD-PARTY-NOTICES.txt && ls $d/focus-stacker-$v/LICENSES | grep -qi "gpl-3" && unzip -l dist/focus-stacker-$v-windows-x86_64.zip | grep -qi "LICENSES/.*gpl-3"'`

---


## Handoff

The feature's live state, written as it happens - a compaction gives no warning.

**Settled mid-build:** 2026-12-04, the toolchain is installed by the user ("comandos executados"): mingw-w64 GCC 14, meson 1.7.0, ninja 1.12.1, NASM 2.16.03, and the rustup target x86_64-pc-windows-gnu. The default `x86_64-w64-mingw32-gcc` uses the win32 thread model and the msvcrt CRT. 2026-12-05: the user installed the UCRT compilers ("ming w64 ucrt64 instalado"); the Windows target uses `x86_64-w64-mingw32ucrt-gcc`/`-g++` (POSIX threads). Answers to Q1-Q3: "1. Pode usar 0.22.3, não acho que vá dar ruim. 2. Oxe, somos GPL-3! 3. Usar do debian". Q5: "Segue o packing fio. Sem source empacotado, só preciso da version de windows para poder usar de verdade... Eu sei que preciso mas ainda não vou fazer release!"
**Settled mid-build (batch 2):** SPEC_DEVIATION T10: `package-env.sh` does not export the build-lock variable (it would deadlock with light.sh and the package scripts, which take their own flock); the pkg-config variables are the target-suffixed `PKG_CONFIG_LIBDIR_x86_64_pc_windows_gnu`, so host build scripts are unaffected. C1 proof (cargo build --release --target x86_64-pc-windows-gnu --workspace --tests with package-env) exits 0 in 10m23s at 1 job; bindgen needs only `--target=x86_64-w64-windows-gnu --sysroot=/usr/x86_64-w64-mingw32ucrt`, and the opencv crate needed nothing beyond the OPENCV_* variables.
**Settled mid-build (batch 2, T11-T12):** SPEC_DEVIATION T11/T12: `stacker-ui` may use `stacker_core` only through `api` (tests/boundary.rs), so `platform::{Os, start_dir_for}` and a new `api::library_versions()` are re-exported there, and `stacker-ui/build.rs` (new) embeds `FOCUS_STACKER_NOTICES` (path to the notices file) as `OUT_DIR/notices.txt`, or a dev placeholder. The Windows `AttachConsole` call uses a local `extern "system"` declaration (no new crate); it attaches only when no stdout handle is inherited, then writes to `CONOUT$`. Batch-3 facts: the release exe (77 MB, unstripped) imports `icuuc.dll` (symbol `u_strlen`, a Windows 10 system DLL) which the T13 allowlist seed lacks: add it with that reason; Wine 10 has no `icuuc.dll`, so the wine run used a throwaway stub. Under wine, with the exe, the six OpenCV DLLs and the whole MSYS2 `ucrt64/bin` beside it plus that stub, `focus-stacker.exe --version` printed `focus-stacker 0.1.0`, `LibRaw 0.22.3-Release`, `libvips 8.19.0`, `OpenCV 4.10.0`, exit 0 (needs `WINEPREFIX` set once: the first wine start creates the prefix and prints a harmless rundll32 error). One linker run for a stacker-ui test binary died once under the 3 GB cap during the host test run (no exit 137 seen, plain `linking with cc failed`); the same command succeeded on a single re-run.
**Settled mid-build (batch 3):** SPEC_DEVIATION T16: `packaging/package-windows.sh` takes its own lock only when `FOCUS_STACKER_PACKAGE_LOCK` names a lock file, because `light.sh` already holds `heavy.lock` (a nested flock on the same file deadlocks); the T16 done-when line was run as `light.sh packaging/package-windows.sh`. `msys2_fetch.py` and `vendor.py` keep their own `cache/build.lock` (a different file, no deadlock).
**Settled mid-build (batch 3, decisions the tasks did not settle):** (1) `objdump` output is localised (this machine prints `Nome DLL`), so `dll_collect.py` runs it with `LC_ALL=C`. (2) `allow-windows.txt` grew beyond the design seed, each line with a reason: `icuuc` (Windows 10 system ICU; Wine lacks it), `combase`, `rpcrt4`, `ktmw32`, `gdiplus`, `uiautomationcore`, `api-ms-win-shcore-*`, plus `CFGMGR32`, `d3d9`, `XmlLite` (imported by the shipped `libGLESv2.dll`/`libarchive-13.dll`). (3) The shipped list is written by `dll_collect.py collect --list <file>` and holds DLL file names; `notices.py` reads it. (4) `msys2.toml` `[dll."<name>"]` rows: `package`, `license` (SPDX; the pin's `.PKGINFO` value, hand-classified where it was not SPDX: libb2 CC0-1.0, bzip2 bzip2-1.0.6, fontconfig HPND, libjpeg BSD-3-Clause AND IJG AND Zlib, libpng libpng-2.0, LibRaw `LGPL-2.1-only OR CDDL-1.0` (the LGPL option, as the context says), libtiff `libtiff`, jbigkit GPL-2.0-or-later, libexif LGPL-2.1-only, pango LGPL-2.1-only), `license_files` (paths under the MSYS2 `ucrt64/` tree; libvips has no file in its package, so it points at glib2's LGPL-2.1 text and libfftw3 at jbigkit's GPL-2 text; libidn2 and liblz4 ship none and the notices say so). 83 rows. (5) `vendors.toml` opencv got `dlls = ["libopencv_*.dll"]` and `license_files` relative to the install prefix (the source tree is deleted after the build). (6) `notices.py` accepts, beyond the design lists: `0BSD` for crates (enum-iterator), and for libraries `FTL`, `NCSA`, `HPND`, `ICU`, `Libpng`, `BSD-1-Clause`, `0BSD`, `MIT-0`, `Python-2.0`, `CFITSIO`, `GFDL-1.2/1.3-or-later` (the GCC runtime packages carry `AND GFDL-1.3-or-later`); all are GPL-3.0-compatible. `Apache-2.0 / MIT` (spaced slash) is read as OR. The crate graph is normal dependencies only (build and dev edges are not shipped). (7) The exe is stripped (`x86_64-w64-mingw32ucrt-strip --strip-all`, 77 MB to 52 MB) in the staging copy only. (8) `--licenses` embeds the notices at build time, and the notices need the exe's import closure: the script builds, collects, writes the notices, and rebuilds once when the notices file differs from the one embedded (`target/package-windows/embedded-notices.txt`); steady state is one build. (9) No `zip` tool on this machine: the script zips with `python3 -m zipfile -c`; files are copied with `shutil.copy` because MSYS2 files carry pre-1980 mtimes that the zip format rejects. (10) `/dist/` is in `.gitignore`.
**Settled mid-build (batch 3, gate):** the Full gate found `tests/api_surface.rs` failing since batch 2 (the facade gained `LibraryVersions` and the `Os`/`start_dir_for` re-export without the design.md the test reads); fixed in `.specs/features/ui-design-system/design.md` "Core API Facade" (code block only, no behaviour change). Gate results: `cargo build --workspace --all-targets` and `cargo clippy --workspace --all-targets -- -D warnings` exit 0, `cargo fmt --check` clean, Run core exit 0, Run ui exit 0, Run pkg 22 tests OK.
**Windows zip (T16/T17):** `dist/focus-stacker-0.1.0-windows-x86_64.zip`, 64,847,690 bytes (62 MiB), 1562 entries, 168 MB unpacked; 89 DLLs beside `focus-stacker.exe` (6 own OpenCV 4.10.0, 83 MSYS2 UCRT64), 479 crates and 89 libraries in the notices. OpenCV build cost (T5, own build, 2 jobs under light.sh): 330 ninja steps, 6 min 12 s wall, largest process 479 MB, prefix 47 MB (DLLs 27 MB); built once and cached. The package run after the build cache was warm took about 5 min including the notices rebuild. Wine 10 (scratch copy of the unzipped folder plus a throwaway `icuuc.dll` stub, never in the zip): `focus-stacker.exe --version` prints `focus-stacker 0.1.0`, `LibRaw 0.22.3-Release`, `libvips 8.19.0`, `OpenCV 4.10.0`, exit 0; `--licenses` exits 0 and prints the 2004-line notices file, identical to `THIRD-PARTY-NOTICES.txt`; launching the GUI for 20 s exits 101: `failed to open window: Creating DirectX renderer ... Nao implementado (0x80004001)` (Wine does not implement the D3D11/DirectComposition path gpui needs; this says nothing about the package, so C27 stays a real-Windows walk). Subsystem is `Windows GUI` (C25).
**Windows walk list for the user (C6, C7, C26, C27):** unzip `dist/focus-stacker-0.1.0-windows-x86_64.zip` to `C:\Users\<user>\Área de Trabalho\fs test\` (a space and a non-ASCII character). (C26) In `cmd.exe` run `focus-stacker.exe --version`: four lines (app, LibRaw, libvips, OpenCV), exit 0; also `--licenses`. (C27) Double-click `focus-stacker.exe` in Explorer: no console window, no missing-DLL dialog, the window draws; stack a group. (C6) Open `C:\Fotos\Ação\` holding CR3 files: thumbnails show; stack a group; `stacked\<stem>_stack.tif` opens. (C7) In a non-ASCII folder stack a JPEG (also PNG, TIFF) group; the TIFF lands in its `stacked\`. Needs Windows 10 22H2 or 11 x64 with Direct3D 11.
**Settled mid-build (batch 4):** (1) T18: no release host binary existed (`target/release/stacker-ui` was stale), so the seed used `ldd` of `target/debug/focus-stacker`; the allowlist needed no additions. (2) `so_collect.py` has its own case-sensitive allowlist matching (not `dll_collect`'s case-insensitive one): `libGL*.so.*` otherwise swallowed `libglib`, `libgio`, `libgobject` and `libgmodule`, which the first package run shipped without; the sandbox run (T21) caught it, and `test_allowlist_globs_are_case_sensitive` was added (pkg suite is 29 tests, one above the 28 the tasks name). (3) `so_collect.py` writes the shipped list as sonames; `check` needs the executable at `<folder>/focus-stacker`. glibc floor counts undefined versioned symbols (`*UND*`) only. (4) `package-linux.sh` builds with `--target x86_64-unknown-linux-gnu` (so the RPATH flags of `package-env.sh` apply only to the target, not to build scripts), strips the staged executable with the host `strip`, and follows the Windows script's two-pass notices embed and optional `FOCUS_STACKER_PACKAGE_LOCK`. Under `light.sh` the T20 done-when line is `light.sh packaging/package-linux.sh`. (5) `linux-libs.toml` (107 rows) was generated once by a throwaway script from `dpkg -S`/`dpkg-query` and the package copyright files with a hand-written package-to-SPDX map (the licence of the library itself); each row's `license_files` are the Debian copyright file plus the matching `/usr/share/common-licenses` text. `libsasl2` and `libldap` classified in design.md (T20 result): both accepted, `BSD-3-Clause-Attribution` added to the accepted list. (6) `clean-run.sh` binds back by the allowlist's glob over `/usr/lib/x86_64-linux-gnu` and `/usr/local/lib`, each name to its real file; it prints the program output, then `clean-run: ok`. Negative check: with `lib/libvips.so.42` removed it exits 1 and the loader names `libvips.so.42`. C40 proof exits 0. bwrap is installed and runs unprivileged here.
**Linux tar.gz (T20-T22):** `dist/focus-stacker-0.1.0-linux-x86_64.tar.gz`, 57,803,823 bytes (55 MiB), 107 bundled libraries in `lib/` (22 system libraries stay on the host per `allow-linux.txt`), 602 crates and 107 libraries in the notices. glibc floor: `GLIBC_2.39 GLIBCXX_3.4.32` (the package needs a distribution with glibc 2.39 or newer and libstdc++ with GLIBCXX 3.4.32, e.g. Debian 13, Ubuntu 24.04+). RPATH `$ORIGIN/lib`, executable stripped. Extracted `focus-stacker --version` prints `focus-stacker 0.1.0`, `LibRaw 0.21.4-Release`, `libvips 8.16.1`, `OpenCV 4.10.0`, exit 0; `--licenses` prints the 2478-line notices. The bwrap clean run (C40) passes; with `lib/libvips.so.42` removed it fails naming `libvips.so.42`. The libraries are Debian 13's as shipped (LibRaw 0.21.4, libvips 8.16.1), so the package behaves like the build host's stack.
**Linux walk list for the user (C21):** copy `dist/focus-stacker-0.1.0-linux-x86_64.tar.gz` to a second Linux machine (glibc 2.39 or newer, no `-dev` packages, no libvips/LibRaw/OpenCV installed), or a fresh user account on this one; `tar -xzf` it into a folder with a space in its name. Run `./focus-stacker --version` (four lines, exit 0) and `--licenses`. Start `./focus-stacker` from a file manager and from a terminal: the window draws (Wayland and X11 if both are available). Open a folder of CR3 or JPEG files, see thumbnails, stack a group; `stacked/<stem>_stack.tif` opens. Report the distribution and glibc version of the machine.
**T22 gate (2026-12-05):** `cargo build --workspace --all-targets` and `cargo clippy --workspace --all-targets -- -D warnings` exit 0, `cargo fmt --check` clean, Run core and Run ui exit 0 (348 tests passed in total, 0 failed), Run pkg 29 tests OK.
**Dispatched:** batch 1 (T1-T5), Sonnet, from 050e7ac; it returned with T1-T5 done (3863dfe), spike S1 PASS (UCRT, no msvcrt.dll). Dispatched: batch 2 (T6-T12), Sonnet, from 4094380; it returned with T6-T12 done (835340b): the Windows exe builds and `--version` exits 0 under Wine (needed an `icuuc.dll` stub, so `icuuc.dll` joins the Windows allowlist in T13). Dispatched: batch 3 (T13-T17), Sonnet, from b41147c; it returned with T13-T17 done (4b7dd3f): `dist/focus-stacker-0.1.0-windows-x86_64.zip`, 62 MiB, 89 DLLs; `--version`/`--licenses` exit 0 under Wine, the GUI cannot open under Wine (no D3D11/DirectComposition), so C27 waits for the user's real-Windows walk. Decided under AFK delegation: batch 4 proceeds without waiting for that walk; **Walked** stays pending. Dispatched: batch 4 (T18-T22), Sonnet, from 4aed58f; it returned with T18-T22 done (1d93395, 89470c6, f1a82c3, 8f53c1a, then the T22 record): `dist/focus-stacker-0.1.0-linux-x86_64.tar.gz`, 55 MiB, 107 libraries, glibc floor 2.39, clean run passes, Linux walk pending; the gate `validate_tasks.py packaging --execute` passed on 2026-12-05. Plan (whole phases, about 7 tasks each): batch 1 = Phases 1-2 (T1-T5); batch 2 = Phases 3-4 (T6-T12); batch 3 = Phases 5-6 (T13-T17, ends with the Windows zip and the user's Windows walk); batch 4 = Phase 7 (T18-T22, Linux). Each dispatch is written here, with its `HEAD`, before it is sent.
**Walked:** 2026-12-05, the user walked the Windows zip on their Windows PC (C6, C7, C26, C27): pass - user: "Cara, rodou liso e perfeito nos dois OSs!"
**Walked (Linux):** 2026-12-05, the user walked the Linux tar.gz (C21): pass - user: "Cara, rodou liso e perfeito nos dois OSs!"

---

## Phase Execution Map

```
Phase 1 → Phase 2 → Phase 3 → Phase 4 → Phase 5 → Phase 6 → Phase 7

Phase 1:  T1
Phase 2:  T2 ------→ T3 ------→ T4 ------→ T5
Phase 3:  T6 ------→ T7 ------→ T8 ------→ T9
Phase 4:  T10 -----→ T11 -----→ T12
Phase 5:  T13 -----→ T14 -----→ T15
Phase 6:  T16 -----→ T17
Phase 7:  T18 -----→ T19 -----→ T20 -----→ T21 -----→ T22
```

Execution is strictly sequential. 22 tasks pack into 4 batches (see **Dispatched:**).

---

## Task Granularity Check

| Task | Scope | Status |
| ---- | ----- | ------ |
| T1 | one vendored crate patch + its wiring | ✅ cohesive |
| T2 | one fetcher + its pins | ✅ cohesive |
| T3 | one driver + its pin | ✅ cohesive |
| T4 | toolchain files for one target | ✅ cohesive |
| T5 | one recipe | ✅ |
| T6-T8 | one source file each | ✅ |
| T9 | cfg gates in two test files | ✅ cohesive |
| T10 | `build.rs` + the env script it reads | ⚠️ cohesive, one mode |
| T11-T12 | one file each | ✅ |
| T13-T15 | one script or file each | ✅ |
| T16 | one script | ✅ |
| T17 | Windows artifact + walk record | ✅ |
| T18 | one allowlist file | ✅ |
| T19 | one script | ✅ |
| T20 | one script + the library table its first run fills | ⚠️ cohesive |
| T21 | one script | ✅ |
| T22 | Linux artifact + walk record | ✅ |

## Diagram-Definition Cross-Check

| Task | Depends On (task body) | Diagram Shows | Status |
| ---- | ---------------------- | ------------- | ------ |
| T1 | None | start of Phase 1 | ✅ |
| T2 | T1 | Phase 1 → Phase 2 | ✅ |
| T3 | T2 | T2 → T3 | ✅ |
| T4 | T3 | T3 → T4 | ✅ |
| T5 | T4 | T4 → T5 | ✅ |
| T6 | T5 | Phase 2 → Phase 3 | ✅ |
| T7 | T6 | T6 → T7 | ✅ |
| T8 | T7 | T7 → T8 | ✅ |
| T9 | T8 | T8 → T9 | ✅ |
| T10 | T9 | Phase 3 → Phase 4 | ✅ |
| T11 | T10 | T10 → T11 | ✅ |
| T12 | T11 | T11 → T12 | ✅ |
| T13 | T12 | Phase 4 → Phase 5 | ✅ |
| T14 | T13 | T13 → T14 | ✅ |
| T15 | T14 | T14 → T15 | ✅ |
| T16 | T15 | Phase 5 → Phase 6 | ✅ |
| T17 | T16 | T16 → T17 | ✅ |
| T18 | T17 | Phase 6 → Phase 7 | ✅ |
| T19 | T18 | T18 → T19 | ✅ |
| T20 | T19 | T19 → T20 | ✅ |
| T21 | T20 | T20 → T21 | ✅ |
| T22 | T21 | T21 → T22 | ✅ |

## Test Co-location Validation

| Task | Code Layer Created/Modified | Matrix Requires | Task Says | Status |
| ---- | --------------------------- | --------------- | --------- | ------ |
| T1 | vendored gpui patch, cargo config | none | none | ✅ OK |
| T2 | packaging Python | unit | unit | ✅ OK |
| T3 | packaging Python | unit | unit | ✅ OK |
| T4 | toolchain files | none | none | ✅ OK |
| T5 | recipe | none | none | ✅ OK |
| T6 | core platform rules | unit | unit | ✅ OK |
| T7 | core I/O | unit, integration | unit | ✅ OK (existing tests cover every changed path; no new behaviour on Linux) |
| T8 | core I/O | unit, integration | unit | ✅ OK |
| T9 | test gating | none | none | ✅ OK |
| T10 | `build.rs`, env script | none | none | ✅ OK |
| T11 | UI CLI | unit | unit | ✅ OK |
| T12 | binary entry | none | none | ✅ OK |
| T13 | packaging Python | unit | unit | ✅ OK |
| T14 | packaging Python | unit | unit | ✅ OK |
| T15 | README | none | none | ✅ OK |
| T16 | package shell script | none | none | ✅ OK |
| T17 | artifact, handoff | none | none | ✅ OK |
| T18 | allowlist | none | none | ✅ OK |
| T19 | packaging Python | unit | unit | ✅ OK |
| T20-T21 | package shell scripts, pin table | none | none | ✅ OK |
| T22 | artifact, handoff | none | none | ✅ OK |
