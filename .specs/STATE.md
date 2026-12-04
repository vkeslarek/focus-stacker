# STATE

## Decisions

### AD-001
- **Decision**: RAW decoding uses LibRaw `dcraw_process` defaults except three overrides: `output_bps=16`, `no_auto_bright=1`, `use_camera_wb=1`.
- **Reason**: Literal defaults produce 8-bit output and per-frame auto-bright that clips ~1% of highlights and causes brightness flicker between frames; the user wants camera white balance always. User: "Aceito a questão do libraw" / "Usa o WB da câmera sempre".
- **Trade-off**: Output is no longer byte-identical to `dcraw_process` with untouched defaults; gamma stays BT.709 (0.45/4.5) and primaries stay sRGB as LibRaw delivers.
- **Scope**: every RAW decode in `stacker-core` (thumbnails excluded: they use the embedded JPEG).
- **Date**: 2026-12-03
- **Status**: active

### AD-002
- **Decision**: Cargo workspace with two crates: `stacker-core` (FFI to libvips/LibRaw via bindgen, grouping, alignment, outlier detection, fusion, export, and the browser/group-editing state model) and `stacker-ui` (gpui + gpui-component, presentation only).
- **Reason**: User requirement to separate UI from core; keeping every user-visible rule (grouping, editing, batch state) in the core makes it reachable by tests without a window.
- **Trade-off**: The UI holds thin view-models that mirror core state instead of owning logic.
- **Scope**: whole project.
- **Date**: 2026-12-03
- **Status**: active

### AD-003
- **Decision**: v1 is classical only: OpenCV 4 (crate `opencv`) for feature matching, robust estimation, ECC and phase correlation; fusion and depth-map regularisation in Rust; no neural model or inference runtime.
- **Reason**: SOTA review (`.specs/research/sota-addendum.md`) found no neural method with a clear gain on real 20-100 frame, high-resolution 16-bit stacks; OpenCV removes the unvalidated-SIFT and hand-written-ECC risks. User: "Aprovo, opencv instalado!" / "deixaremos para pós clássico v1".
- **Trade-off**: Heavy native dependency (OpenCV 4.10 + libclang at build); learned matching/fusion postponed.
- **Scope**: `stacker-core` alignment, outlier and fusion stages.
- **Date**: 2026-12-03
- **Status**: active

### AD-004
- **Decision**: The UI depends on `gpui-kit = "=0.12.0"` (longbridge), the facade that re-exports `gpui-pre` 0.3.15, `gpui-base` and `gpui-component` 0.12.0. Views import gpui through `gpui_kit`; no crate depends on `gpui` 0.2.2 directly.
- **Reason**: The published `gpui-component` 0.12.0 pins `gpui-pre =0.3.15` and does not build against the `gpui` crate; the facade pins the matching set and ships the headless UI test harness (`#[gpui_kit::test]`, `gpui_kit::test`). Verified by a compile-and-run spike on 2026-12-03.
- **Trade-off**: gpui comes from a third-party snapshot of Zed's source. Because the UI holds no logic (AD-002), replacing it later touches views only.
- **Scope**: `stacker-ui`.
- **Date**: 2026-12-03
- **Status**: active (design approved 2026-12-03)

### AD-005
- **Decision**: Tests that need `image_tests/` live in `crates/stacker-core/tests/real_*.rs`, compile only with the cargo feature `real-data`, find the files through `FOCUS_STACKER_IMAGE_TESTS` or `<workspace>/image_tests`, run with `--test-threads=1`, and fail when the files are missing. `#[ignore]` is not used. No test writes inside `image_tests/`; fabricated outliers exist in memory only and end-to-end outputs go to a symlink directory under `CARGO_TARGET_TMPDIR`.
- **Reason**: The 133 CR3 files are git-ignored and must never be committed or modified (A14, A18); a visible feature flag keeps the default `cargo test` self-contained while making a missing data set a failure instead of a silent skip.
- **Trade-off**: A clean clone cannot run the `real` and `realmem` proofs without the user's files.
- **Scope**: every test in the workspace.
- **Date**: 2026-12-03
- **Status**: active (design approved 2026-12-03)

### AD-006
- **Decision**: v1 runs entirely on the CPU (LibRaw, OpenCV, Rust with rayon). GPU acceleration is planned after v1, preferably through wgpu compute shaders (already in the dependency tree through gpui; runs on the NVIDIA RTX 4050 and the Intel iGPU without CUDA), with the CPU path kept as the reference the tests compare against.
- **Reason**: The 5-minute target for IMG1 (Stack AC 16) is reachable on the CPU, as config t4 already shows at the reference quality. Moving ECC and fusion to shaders now would delay the wizard and the delivery. User: "Nós depois vamos avançar a implementação para usar GPU, assumir mais features, etc... já funcionando de cara é ótimo".
- **Trade-off**: Alignment stays at minutes per group instead of seconds until the GPU work lands.
- **Scope**: `stacker-core` alignment and fusion.
- **Date**: 2026-12-04
- **Status**: active

## Handoff
