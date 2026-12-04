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
- **Status**: active (the two-crate layout is superseded by AD-007; the logic/presentation split stands)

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
- **Status**: active (design approved 2026-12-03); amended by AD-021 (patched `gpui-pre-windows` for the Windows target)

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

### AD-007
- **Decision**: Three workspace crates: `ui-kit` (domain-free components and design tokens over `gpui-kit`), `stacker-core` (adds the `api` facade) and `stacker-ui` (screens and app widgets). Supersedes the "two crates" of AD-002; AD-002's split of logic and presentation stands.
- **Reason**: A crate boundary makes "no core types, no domain words" in the component library a compile-time fact and lets a later app reuse it. User: "criar componentes reutilizáveis" (ui-design-system request); Approval of the ui-design-system spec, user: "Instalado o grim, aprovo o design, quebra em tasks por favor".
- **Trade-off**: One more crate to build and version inside the workspace (`publish = false`).
- **Scope**: whole workspace.
- **Date**: 2026-12-04
- **Status**: active - AD-007, approved with the ui-design-system spec

### AD-008
- **Decision**: Every string, count, percentage, enabled flag and tone a screen shows is built by presenters in `stacker_core::api` and asserted by core tests; the UI only lays out view-data. The Claude Design canvas binds the look; content and behaviour come from the product spec.
- **Reason**: The gpui-kit harness cannot read drawn text, so copy must be proven in the core; and the user's rule: "o design é focado apenas em design, nós que determinamos o conteúdo". Approval of the ui-design-system spec, user: "Instalado o grim, aprovo o design, quebra em tasks por favor".
- **Trade-off**: Presenters grow in the core; a copy change touches `stacker-core`.
- **Scope**: `stacker_core::api`, `stacker-ui`.
- **Date**: 2026-12-04
- **Status**: active - AD-008, approved with the ui-design-system spec

### AD-009
- **Decision**: Cross-feature amendments of focus-stacker made by ui-design-system: a `GroupRunState::Checking` run state between Aligning and Fusing with its own pair count (extends Stack AC 10); the Method button reads "Start stacking" (Wizard AC 7 wording); "Focus stacking" is hidden while a batch runs (Stack AC 1 for that state).
- **Reason**: User: "Ok" (Checking phase), "Start Stacking é melhor.", "Sim" (hide during a batch). Approval of the ui-design-system spec, user: "Instalado o grim, aprovo o design, quebra em tasks por favor".
- **Trade-off**: focus-stacker's spec text is not edited; the amendments live in ui-design-system's spec and this decision.
- **Scope**: `stack::batch`, `wizard`, toolbar.
- **Date**: 2026-12-04
- **Status**: active - AD-009, approved with the ui-design-system spec

### AD-010
- **Decision**: In "Frames left out" only excluded frames can be switched on for a re-fuse; suspect frames stay used, their switch shown on and disabled. Departs from the canvas, which lets a suspect frame be switched to "Left out".
- **Reason**: User: "Seguir o que nós determinamos, o design pode errar." Approval of the ui-design-system spec, user: "Instalado o grim, aprovo o design, quebra em tasks por favor".
- **Trade-off**: A user cannot drop a suspect frame after the run; they switch it off in Frames and run again.
- **Scope**: Processing step.
- **Date**: 2026-12-04
- **Status**: active - AD-010, approved with the ui-design-system spec

### AD-011
- **Decision**: Output files keep focus-stacker A4: `stacked/<first-file-stem>_stack.tif`. Departs from the canvas's `stacked/Group <n>.tif`.
- **Reason**: User: "Manter o atual." Approval of the ui-design-system spec, user: "Instalado o grim, aprovo o design, quebra em tasks por favor".
- **Trade-off**: Screens show longer file names than the canvas.
- **Scope**: output path, every screen that names it.
- **Date**: 2026-12-04
- **Status**: active - AD-011, approved with the ui-design-system spec

### AD-012
- **Decision**: Groups are installed when automatic grouping ends; the grouping card reads "Grouping `<n>` photos…" and "Comparing capture times and framing. Keep browsing while the folder is grouped.". Departs from the canvas's groups appearing as they are found ("2 groups found so far").
- **Reason**: User: "Manter como hoje". Approval of the ui-design-system spec, user: "Instalado o grim, aprovo o design, quebra em tasks por favor".
- **Trade-off**: No partial results while grouping runs.
- **Scope**: grouping card, Browser screen.
- **Date**: 2026-12-04
- **Status**: active - AD-012, approved with the ui-design-system spec

### AD-013
- **Decision**: Method parameters keep the core's ranges and defaults (smoothing radius 2-64 default 16; transition width 1.0-4.0 step 0.1 default 1.0; pyramid levels 3-8 default 6; activity window 3/5/7 default 3). Departs from the canvas's values.
- **Reason**: User: "Sim, o design é focado apenas em design, nós que determinamos o conteúdo." Approval of the ui-design-system spec, user: "Instalado o grim, aprovo o design, quebra em tasks por favor".
- **Trade-off**: Slider labels differ from the canvas.
- **Scope**: Method step.
- **Date**: 2026-12-04
- **Status**: active - AD-013, approved with the ui-design-system spec

### AD-014
- **Decision**: Left-out rows show the core's real deciding metrics with short labels and a plain-language reason built from them; the canvas's exposure and new-detail measures are not shown.
- **Reason**: User: "Mesma coisa, nós faremos do nosso jeito." Approval of the ui-design-system spec, user: "Instalado o grim, aprovo o design, quebra em tasks por favor".
- **Trade-off**: Metric lines differ from the canvas.
- **Scope**: Processing step.
- **Date**: 2026-12-04
- **Status**: active - AD-014, approved with the ui-design-system spec

### AD-015
- **Decision**: The phase 2 slots of `Phase2.dc.html` and `Mapping.dc.html` (preview panel, depth map tab, batch queue, GPU tag) are not built; the layout leaves room for them.
- **Reason**: User: "Não, isso fica pra depois." Approval of the ui-design-system spec, user: "Instalado o grim, aprovo o design, quebra em tasks por favor".
- **Trade-off**: None now.
- **Scope**: Browser screen.
- **Date**: 2026-12-04
- **Status**: active - AD-015, approved with the ui-design-system spec

### AD-016
- **Decision**: The toolbar's Preferences button opens an empty Preferences modal (title and Close), kept for later settings such as parallelism. No theme control in it for now; the app starts dark and the light theme is reachable through `Command::SetTheme` (gallery, fixtures).
- **Reason**: User: "Muito util ter o preferences para depois ajustar o nivel de paralelismo, etc... Pode fazer um modal vazio por enquanto mas deixa ele ali." Approval of the ui-design-system spec, user: "Instalado o grim, aprovo o design, quebra em tasks por favor".
- **Trade-off**: The user has no way to pick the light theme in this feature.
- **Scope**: Preferences, theme.
- **Date**: 2026-12-04
- **Status**: active - AD-016, approved with the ui-design-system spec

### AD-017
- **Decision**: Minor visual departures accepted: folder tiles read "`<n>` photos" instead of "3 TIFF"; the wizard uses the Foundations greys; the drag ghost's back images are offset without the 2.5°/5° tilt (gpui rotates only `svg`).
- **Reason**: User: "12 e 13. Aceito, vou instalar o grim." Approval of the ui-design-system spec, user: "Instalado o grim, aprovo o design, quebra em tasks por favor".
- **Trade-off**: Small visible differences from the canvas.
- **Scope**: Browser screen, wizard, drag ghost.
- **Date**: 2026-12-04
- **Status**: active - AD-017, approved with the ui-design-system spec

### AD-018
- **Decision**: Focus Stacker is licensed LGPL-3.0-or-later (`COPYING`, `COPYING.LESSER`, `license = "LGPL-3.0-or-later"` in every crate). LibRaw is used under its LGPL-2.1 option. Every release ships `focus-stacker-<version>-source.tar.gz` with the app source and the source of each LGPL library linked in, so a static build stays relinkable. Not legal advice.
- **Reason**: The user: "O código é público e sem licença ainda. Se eu colocar LGPL, posso linkar tudo estático?" and "Cria o licencing LGPL-3 para mim". LGPLv3 is compatible with OpenCV's Apache-2.0, and LGPL-2.1-only is not. The version choice is the orchestrator's and the user can change it.
- **Trade-off**: Recipients get the relinking rights LGPL grants. The app cannot take GPL-incompatible code, which rules out CDDL for LibRaw.
- **Scope**: whole project, every distributed artifact.
- **Date**: 2026-12-04
- **Status**: active

### AD-019
- **Decision**: Release package builds link every vendor library statically on Linux and Windows: LibRaw, OpenCV (minimal: core, imgproc, features2d, flann, calib3d, video), and libvips (minimal: JPEG, PNG, TIFF, lcms2, EXIF) with GLib/GObject. The vendor libraries are built once per target from pinned, SHA-256-checked sources into `~/.cache/focus-stacker-vendor/<target>/`. Debug and dev builds stay dynamic and use the system's pkg-config libraries, as before. If static libvips for Windows (spike S4) fails, the fallback is a single self-contained libvips DLL, and it goes back to the user before it is used.
- **Reason**: The user: "Ligação estática pode ser uma boa, adoro isso"; "Ou seja, dá pra fazer TUDO estático"; "compilar vai ser uma vez só em release, em debug pode tudo ser dinâmico...".
- **Trade-off**: A one-time vendor build per target (estimate: about 1 to 2 h and 3 to 5 GB of disk for both targets, at 2 jobs). Bigger executables. A vendor version bump means rebuilding the cache.
- **Scope**: `stacker-core` build script, `packaging/`.
- **Date**: 2026-12-04
- **Status**: active

### AD-020
- **Decision**: Distribution is a single Linux executable (`focus-stacker-<version>-linux-x86_64`) and a Windows portable zip (`focus-stacker-<version>-windows-x86_64.zip`, a single `.exe`). Windows is cross-compiled on the user's Linux with mingw-w64 (`x86_64-pc-windows-gnu`). There is no installer, no macOS build, no CI, no code signing and no auto-update. Windows is checked automatically only at build level (`objdump` imports and subsystem). Every run on Windows is a manual walk on the user's PC.
- **Reason**: The user: "Formato no Linux: executável direto. Formato no Windows: Zip portátil. Vamos deixar tudo simples. O Windows é compilado dentro do linux ... MacOS ainda não entra"; "Não tenho VM mas tenho um windows, posso ir testando para ti"; "7. Não precisa 8. Não por enquanto, não está no github, é só um protótipo".
- **Trade-off**: Windows runtime defects show up only in the user's walks. Windows SmartScreen warns on first run.
- **Scope**: `packaging/`, release process.
- **Date**: 2026-12-04
- **Status**: active

### AD-021
- **Decision**: `gpui-pre-windows` 0.3.15 is vendored under `vendor/gpui-pre-windows` and wired in with `[patch.crates-io]`. Its release build compiles the HLSL shaders at runtime from source embedded in the binary (`D3DCompile`), instead of precompiling them with `fxc.exe` when the build host is Windows. This amends AD-004: the UI still depends only on `gpui-kit = "=0.12.0"`, but one transitive crate is patched, and a gpui-kit bump means re-applying the patch.
- **Reason**: Its `build.rs` precompiles shaders only on a Windows host, so a release cross-build from Linux fails on `include!("shaders_bytes.rs")`, and a debug build reads the shaders from the build machine's absolute path. The user: "9. Aprovado".
- **Trade-off**: A small shader compile at window start. A vendored copy to maintain.
- **Scope**: Windows target of `stacker-ui`.
- **Date**: 2026-12-04
- **Status**: active (amends AD-004)

### AD-022
- **Decision**: Platform floors: Linux x86_64 with the build host's glibc floor (printed by the package command) and a Vulkan driver; Windows 10 22H2 or 11 x64 with Direct3D 11. The UI needs a GPU, and image processing stays on the CPU (AD-006).
- **Reason**: The user: "3. Ok por enquanto. 4. Sim, perfeito." and "É pq no futuro podemos usar wgpu... Ainda não temos aceleração por gpu...".
- **Trade-off**: The Linux build runs only on distributions as new as Debian 13 until an older build root is set up.
- **Scope**: README, the release notes of each artifact.
- **Date**: 2026-12-04
- **Status**: active

## Handoff
