# AGENTS.md

Guidance for coding agents (and humans) working on Focus Stacker. Read this file first, then
**[docs/rust-practices.md](docs/rust-practices.md)**, the code rules every change must follow.

## What the app does

A desktop focus-stacking app. It lists a folder of photos (RAW and ordinary images), groups them
into focus brackets, aligns each bracket, leaves out frames that moved, fuses the rest into one
sharp image and writes a 16-bit TIFF to `<folder>/stacked/`. See `README.md` for the user's view.

## Workspace

| Crate | Purpose | Depends on |
|---|---|---|
| `crates/stacker-core` | Every rule of the app: decoding, grouping, alignment, outlier detection, fusion, export, the session and the wizard state machine. Exposes one facade, `stacker_core::api`. | LibRaw, libvips (C FFI), OpenCV (`opencv` crate) |
| `crates/stacker-core-fixtures` | Test support for `stacker-core`: temporary folders, synthetic brackets and fusion helpers, as methods of the types that own them. Used by integration tests only. | `stacker-core` with `testkit` |
| `crates/ui-kit` | A generic design system for gpui: tokens, theme, icons, components. Knows nothing about focus stacking. | `gpui-kit` only |
| `crates/ui-kit-fixtures` | Test support for `ui-kit`: the headless probe window and colour formatting, as methods of the types that own them. Used by integration tests only. | `gpui-kit` with `test-support` only |
| `crates/stacker-ui-fixtures` | Test support for `stacker-ui`: the headless shell and wizard harnesses, the command recorder and the synthetic folders, as methods of the types that own them. Used by integration tests only; the boundary test scans it too. | `stacker-ui`, `stacker-core` (`api` and `testkit`), `stacker-core-fixtures`, `ui-kit`, `ui-kit-fixtures` |
| `crates/code-rules` | The guards of `docs/rust-practices.md`: tests that scan the workspace source and hold each rule as a ratchet against per-crate allowance files (`crates/<crate>/code-rules/`). Knows nothing about focus stacking. | `syn`, `proc-macro2`, `quote` only |
| `crates/stacker-ui` | The desktop app (`focus-stacker` binary): screens and widgets that draw view-data from `stacker_core::api` and send commands back. **No rules live here.** | `stacker-core` (only `api`), `ui-kit` |

Other folders:
- `cpp/`: C headers for the bindgen wrappers of LibRaw and libvips.
- `vendor/gpui-pre-windows/`: a patched gpui dependency for the Windows build.
- `packaging/`: package scripts and tables for the Windows zip and the Linux tar.gz (see below).
- `.github/`: CI (`check`: format, clippy, the core, UI and guard tests, the packaging tests) and the
  release workflow.
- `docs/`: the code rules (`rust-practices.md`), the glossary the `names` guard reads (`glossary.md`)
  and the facade reference (`api-facade.md`). `ARCHITECTURE.md` at the root shows the path of the
  data across the crates.
- `image_tests/`: the maintainer's real photos. It is git-ignored. **Never read it in routine
  work, never write to it, never commit it.**
- `.specs/`: specs, designs and task plans. Local to the maintainer and git-ignored.

Boundary rules, enforced by tests (`stacker-ui/tests/boundary.rs`, `ui-kit/tests/purity.rs`,
`stacker-core/tests/api/api_surface.rs`):
- `stacker-ui` uses only `stacker_core::api`, never a worker module.
- `ui-kit` never depends on `stacker-core`.
- The api hands out owned view-data. No worker type escapes it.

## The path of the data (stacker-core)

[ARCHITECTURE.md](ARCHITECTURE.md) has the same path across the crates, with the type that owns each stage.

```text
folder
  → library::Listing   lists supported files (RAW extensions + jpg/jpeg/tif/tiff/png; FileKind in io::metadata)
  → io::thumbnail, io::metadata   thumbnails and capture metadata, on worker threads
  → grouping          descriptors per frame → rules → verification → focus brackets
  → library           groups, selection, manual edits (the model the UI shows)
  → wizard            Frames → Method → Processing: toggles and settings, as a state machine
  → stack::batch      groups run one after the other, with states and progress
  → stack::pipeline   per group:
       io::raw / io::raster   decode to Rgb16 (BT.709 curve, sRGB primaries, 16-bit)
       io::cache              decoded frames cached on disk (memory-mapped) for the run
       align                  features → pair → chain → model (auto picks) → refine → crop → resample
       outlier                geometric + photometric + per-tile metrics → included/suspect/excluded
       fusion                 Depth map (`depth_map/`) or Pyramid (`pyramid_maximum.rs`), float32, strip by strip
       io::tiff + io::output_path   16-bit deflate TIFF, never overwriting (_stack-2.tif, …)
  → api               session events become view-data for the UI
```

`session::Session` owns the library model and the workers. All state changes happen in
`Session::pump` on the caller's thread; workers only post events (`jobs` carries cancellation,
events and progress).

## Algorithms, in short

- **Grouping** (`grouping/`): a cascade. Metadata rules (capture time, exposure and so on)
  decide first. A focus-insensitive descriptor (the blurred thumbnail at 32×32 luma and chroma,
  normalised) separates scenes, since defocus changes it little. SIFT verification settles the
  pairs the descriptor cannot. All thresholds live in one table in `grouping/rules.rs`.
- **Alignment** (`align/`): OpenCV SIFT features and RANSAC per neighbouring pair, chained to the
  reference frame (the narrowest field of view). Modes: Reposition, Scale+translation,
  Similarity, Perspective. **Auto** fits Scale+translation, Similarity and Perspective, and keeps
  the lowest-DOF model whose reprojection RMSE is within 10% of Perspective's. ECC refines the
  result. The output is cropped to the area every included frame covers.
- **Outliers** (`outlier/`): after full-resolution alignment, each frame is scored on geometric
  metrics (the aligned pair), photometric metrics that ignore focus (1/8 scale, blurred, compared
  by zero-normalised correlation and gradient orientation) and per-tile residual displacement
  (local motion). It is then classified as included, suspect or excluded. Excluded frames are
  left out of the blend, and the user can override.
- **Fusion** (`fusion/`): works in float32 in horizontal strips, so peak memory stays bounded.
  - **Depth map** (`depth_map/`): a focus measure per block, a depth index accumulated across frames,
    regularised with a guided filter and the fast global smoother (FGS, Min et al. 2014), then rendered by blending around the depth.
  - **Pyramid** (`pyramid.rs`, `pyramid_maximum.rs`): a Laplacian-pyramid merge that keeps the strongest
    detail per band (PMax-style).
- **Decoding** (`io/raw.rs`, `ffi/libraw.rs`): LibRaw with `output_bps=16`, `no_auto_bright=1`
  and `use_camera_wb=1`. Non-RAW frames are converted by libvips to the same working encoding.

## Build and test

```sh
cargo build --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
cargo test -p code-rules
cargo test -p stacker-core
cargo test -p ui-kit
cargo test -p stacker-ui --features fixtures
python3 -m unittest discover -s packaging/tests -v
```

- **Never use `--all-features`.** It enables `real-data`, the heavy tests on real photos in
  `image_tests/`. Run those only when the maintainer asks.
- **The guards** (`cargo test -p code-rules`) hold every rule of `docs/rust-practices.md` as a
  ratchet. A rule's findings over a crate must equal the lines of
  `crates/<crate>/code-rules/<rule>.allow`; the test fails on a new violation and on a line that
  no longer matches. Never add a violation to an allowance file: fix the code. The lines that
  remain are permanent exceptions, each with a reason, and the `closed::*` tests fail on a line
  without one. The same target pins the test names, assertions and constants, checks the
  dependency arrows, the crate headers and `ARCHITECTURE.md` (its stage owners exist, its entry
  points call their stages in order). New words for identifiers go to `docs/glossary.md` or
  `crates/code-rules/vocabulary.txt`.
- Test targets: `stacker-core` has `api`, `decoding`, `library`, `session` and `stacking`
  (directories of modules, one link step each); `ui-kit` has `components`, `gallery`, `purity` and
  `theme`; `stacker-ui` has `boundary`, `browser`, `shell` and `wizard`. Shared helpers live in the
  `*-fixtures` crates. The `real_*` targets of `stacker-core` need `--features real-data`.
- Test fixtures are synthetic (`stacker-core` feature `testkit`, `stacker-ui` feature
  `fixtures`).
- Packages are built by `packaging/package-windows.sh` (cross-compiled with
  `x86_64-w64-mingw32ucrt`, MSYS2 libraries plus our own OpenCV) and
  `packaging/package-linux.sh` (Debian libraries in `lib/`, RPATH `$ORIGIN/lib`). Output goes to
  `dist/`.

## Working rules

- Follow [docs/rust-practices.md](docs/rust-practices.md) and run `cargo test -p code-rules`
  before every commit: it is light.
- Keep `stacker-ui` free of rules. A rule that changes what the user sees (filtering, sorting,
  counting, …) lives in `stacker-core`, where the tests reach it.
- Never weaken or delete a test to make it pass.
- One atomic commit per change, with a conventional message (`feat(core): …`, `fix(ui): …`,
  `build(packaging): …`, `docs: …`).
- `main` is protected: changes go through a pull request that the maintainer approves.
- Licence: the source is LGPL-3.0-or-later; contributions are under the same licence.
