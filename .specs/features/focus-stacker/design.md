# Focus Stacker Design

**Spec**: `.specs/features/focus-stacker/spec.md`
**Status**: Draft

Conforms to AD-001 (LibRaw parameters), AD-002 (core/UI split), AD-003 (classical v1 with OpenCV). Adds AD-004 (UI dependency) and AD-005 (real-data test policy) to `.specs/STATE.md`.

Legend for facts: **[verified]** = read in the crate source or header on this machine on 2026-12-03; **[unverified]** = taken from documentation memory, the task that first uses it must confirm it.

---

## Architecture Overview

Two crates. `stacker-core` owns every rule a user sees and every pixel operation. `stacker-ui` renders core state and forwards gestures. Core never depends on gpui; the UI never computes a list, a count, an enabled flag or a message.

Core is synchronous. Long work runs on core-owned worker threads that post events into an inbox. The owner of a `Session` (the UI, or a test) calls `Session::pump()` on its own thread; `pump` applies the queued events to the state machines. All state transitions therefore run on one thread and are reachable by plain `cargo test` without a window.

```mermaid
flowchart TD
    subgraph UI["stacker-ui (gpui-kit)"]
        V[Views: browser, toolbar, wizard] -->|commands| B[CoreBridge entity]
        B -->|"read-only view state"| V
    end
    subgraph CORE["stacker-core"]
        S[Session] --> L[Library: listing, groups, selection, locks]
        S --> W[Wizard: Frames / Method / Processing]
        S --> BA[Batch: per-group states]
        S -->|spawn| J[Workers: thumbnails, grouping, analysis, batch]
        J -->|events via inbox| S
        J --> G[grouping]
        J --> A[align + outlier]
        J --> F[fusion: DepthMap, Pyramid]
        J --> IO[io: raw, raster, thumb, tiff, icc]
    end
    B -->|"methods + pump()"| S
    J -.->|"waker()"| B
    IO --> LR[(LibRaw 0.21 libraw_r)]
    IO --> VI[(libvips 8.16)]
    A --> CV[(OpenCV 4.10)]
```

### Approaches considered

All three deliver the same scope.

| Approach | Trade-off | Verdict |
| --- | --- | --- |
| **A. Synchronous core + inbox + `pump()`** (chosen) | UI holds no logic; tests drive `Session` directly; one thread mutates state. Costs a waker callback and a channel. | Recommended |
| B. Core exposes `async fn` and runs on the gpui executor | Fewer threads to manage, but core tests need a runtime and core gains an executor dependency; cancellation of CPU-bound FFI work is no easier. | Rejected |
| C. Whole pipeline as a libvips demand-driven graph (custom ops like `chromors-backend-vips/src/custom.rs`) | Elegant for per-frame ops; the reduction over the stack needs random access to every decoded RAW, which LibRaw cannot give. Research §5.5 rejects it. | Rejected |

### Data flow: browse → thumbnails → group → wizard

```mermaid
sequenceDiagram
    participant U as UI
    participant S as Session (core)
    participant T as thumb workers
    participant G as grouping worker
    participant A as analysis worker
    participant P as batch worker
    U->>S: open_dir(path)
    S->>S: scan, filter A11, sort by capture time, items ungrouped
    S->>T: spawn thumbnails (rayon, libraw_r + vips)
    T-->>S: ThumbReady / ThumbFailed(msg), one per item
    U->>S: group_automatically()
    S->>G: spawn (metadata, descriptors, SIFT on ambiguous pairs)
    G-->>S: GroupingProgress, GroupingDone(groups)
    U->>S: edit ops, select groups
    U->>S: open_wizard()
    S->>A: analyse selected groups (Similarity, long side 2000 px)
    A-->>S: AnalysisProgress, GroupAnalysed(frames, classes, metrics)
    U->>S: toggle frames, Next, choose method, Start
    S->>P: run batch (exactly the toggled-on frames per group)
    P-->>S: GroupState(aligning / fusing / done(path) / failed(reason) / cancelled), progress
```

### Where the rules run

| Rule the user sees | Core location | Reached by |
| --- | --- | --- |
| Which files are listed, their order, "No images in this folder", error badge + message | `library` | `tests/library.rs` |
| Group membership after every edit, empty-group removal, ordering by capture time | `library::groups` | `tests/library.rs` |
| "Focus stacking" visible or hidden, edit refusal on locked groups | `library` | `tests/library.rs` |
| Regroup confirmation, navigation confirmation during a batch | `session` | `tests/session.rs` |
| Wizard step order, toggle presets, "Next" disabled + message, Back keeps state | `wizard` | `tests/wizard.rs` |
| Per-group batch state and progress, cancel, failure continues | `stack::batch` | `tests/batch.rs` |
| Classification and deciding metrics | `outlier` | `tests/outlier.rs` |

The UI tests (`crates/stacker-ui/tests/`) only prove that the views bind to those values: an element exists, carries the label core produced, is disabled when core says so, and a click reaches the core command.

---

## Code Reuse Analysis

### Existing Components to Leverage

`chromors` is the user's project, read from `/tmp/claude-1000/s/460880431042/scratchpad/chromors`. Code is copied and trimmed, not linked.

| Component | Location | How to Use |
| --- | --- | --- |
| LibRaw bindgen build | `chromors-backend-raw/build.rs`, `cpp/wrapper_libraw.h` | Copy. Probe `libraw_r` (thread-safe build, present in `/usr/lib/x86_64-linux-gnu`) instead of `libraw` because thumbnails decode in parallel |
| LibRaw open / unpack / process / mem-image / thumb | `chromors-backend-raw/src/decode.rs` (`open_ptr`, `configure_and_process`, `extract_thumb`), `handle.rs` (`RawPixels` drop with `libraw_dcraw_clear_mem`) | Adapt to two free functions and one RAII handle. Drop the `Arc`-shared handle, GPS, XMP and EXIF blobs |
| LibRaw parameter writing | `chromors-backend-raw/src/params.rs`, `decode.rs::configure_params` | Reduce to the three AD-001 overrides plus `half_size` |
| libvips bindgen build | `chromors-backend-vips/build.rs`, `cpp/wrapper.h` | Copy with a narrower allowlist |
| Generic vips operation call by name | `chromors-backend-vips/src/gobject.rs` (`vips_operation_new` + GObject properties + `vips_cache_operation_buildp`) | Copy the call helper; gives `thumbnail`, `thumbnail_buffer`, `tiffsave`, `icc_transform`, `gaussblur`, `resize` without variadic bindings |
| vips init / error string | `chromors-backend-vips/src/lib.rs` | Copy |

Not reused: `custom.rs`, `region.rs`, the backend traits, `chromors-core` types, `chromors-ai` (no model in v1).

### Integration Points

| System | Integration Method |
| --- | --- |
| LibRaw 0.21.4 | `bindgen` 0.71 + `pkg-config` on `libraw_r`; module `stacker_core::ffi::libraw` |
| libvips 8.16.1 | `bindgen` 0.71 + `pkg-config` on `vips`; module `stacker_core::ffi::vips` |
| OpenCV 4.10.0 | crate `opencv` 0.102.0, `default-features = false`, features `features2d`, `calib3d`, `video`, `imgproc` (feature names **[verified]** in the crate manifest; needs libclang 19 at build) |
| gpui | crate `gpui-kit` 0.12.0 (facade re-exporting `gpui-pre` 0.3.15, `gpui-base`, `gpui-component` 0.12.0) **[verified]**. `gpui-component` 0.12.0 no longer builds against the `gpui` 0.2.2 crate; it pins `gpui-pre =0.3.15`. See AD-004 |
| Filesystem | Read-only on source images. Writes only under `<dir>/stacked/` |

FFI lives in modules of `stacker-core`, not in `-sys` crates: two small bindings with one consumer do not justify three more crates. One `build.rs` generates both.

---

## Workspace Layout

```
Cargo.toml                      workspace, profiles (opt-level 3 for stacker-core in dev/test)
cpp/wrapper_libraw.h            #include <libraw/libraw.h>
cpp/wrapper_vips.h              #include <vips/vips.h>, <glib-object.h>
crates/stacker-core/
  build.rs                      bindgen: libraw_r, vips
  src/lib.rs
  src/error.rs                  Error, Result
  src/ffi/{libraw.rs,vips.rs}   generated bindings + thin safe helpers
  src/cv.rs                     Mat <-> slice helpers
  src/image.rs                  Rgb16, Rgba8, Plane, StripF32, luma
  src/io/{raw,raster,meta,thumb,icc,tiff,output_path,source}.rs
  src/jobs.rs                   CancelToken, EventSink, Progress
  src/filter.rs                 separable Gaussian, box sum, 2x2 downsample on planes
  src/library/{mod,groups,selection}.rs   listing, groups, selection, locks
  src/grouping/{descriptor,rules,verify,mod}.rs
  src/align/{model,resample,crop,features,refine,pair,auto,chain,mod}.rs
  src/outlier/{geometric,photometric,tiles,classify,mod}.rs
  src/fusion/{strips,focus,pyramid,pmax,mod}.rs
  src/fusion/dmap/{accum,regularise,fgs,guided,render,mod}.rs
  src/stack/{settings,pipeline,batch}.rs
  src/wizard.rs
  src/session.rs
  src/testkit/{files,scene,synth,fabricate,tiffcheck}.rs   feature "testkit"
  tests/*.rs                    synthetic tests (default)
  tests/real_*.rs               feature "real-data"
  examples/ab_regulariser.rs    A/B tool, feature "real-data"
crates/stacker-ui/
  src/main.rs, src/lib.rs, src/bridge.rs, src/thumb_image.rs
  src/views/{app,browser,toolbar,groups}.rs
  src/views/wizard/{mod,frames,method,processing}.rs
  tests/*.rs                    headless gpui-kit tests
```

---

## Components

### ffi

- **Purpose**: Generated bindings for LibRaw and libvips plus the minimum safe wrappers.
- **Location**: `crates/stacker-core/src/ffi/`, `crates/stacker-core/build.rs`, `cpp/`
- **Interfaces**:
  - `libraw::version() -> String`
  - `vips::init() -> Result<()>` (idempotent, `std::sync::Once`)
  - `vips::call(op: &str, args: &[(&str, Arg)]) -> Result<Outputs>` - operation by name
  - `vips::last_error() -> String`
- **Dependencies**: `bindgen`, `pkg-config` (build), `libc`
- **Reuses**: chromors `build.rs` files, `gobject.rs`

### image

- **Purpose**: The only pixel containers in core.
- **Location**: `crates/stacker-core/src/image.rs`
- **Interfaces**:
  - `struct Rgb16 { width: u32, height: u32, data: Vec<u16> }` - interleaved RGB, BT.709-encoded, sRGB primaries (the working encoding)
  - `struct Rgba8 { width, height, data: Vec<u8> }` - thumbnails
  - `struct Plane { width, height, data: Vec<f32> }`
  - `struct StripF32 { y0: u32, rows: u32, width: u32, channels: u8, data: Vec<f32> }`
  - `fn luma(rgb: [f32; 3]) -> f32` - 0.2126 R + 0.7152 G + 0.0722 B on encoded values
- **Dependencies**: none
- **Reuses**: none

### io::raw (RAW-01)

- **Purpose**: Decode a RAW file with the AD-001 parameters; read RAW metadata; extract the embedded JPEG preview.
- **Location**: `crates/stacker-core/src/io/raw.rs`
- **Interfaces**:
  - `fn decode_raw(path: &Path, half_size: bool) -> Result<Rgb16>` - `libraw_open_file`, `libraw_unpack`, set `output_bps=16`, `no_auto_bright=1`, `use_camera_wb=1` (+ `half_size`), `libraw_dcraw_process`, `libraw_dcraw_make_mem_image`, copy out, `libraw_dcraw_clear_mem`, `libraw_close`
  - `fn applied_params(path: &Path) -> Result<AppliedParams>` - opens, configures and reads the fields back from `libraw_data_t.params` (`output_bps`, `no_auto_bright`, `use_camera_wb`, `gamm[0..2]`, `output_color`, `user_qual`); the RAW-01 test asserts on what LibRaw holds, not on our own struct
  - `fn raw_meta(path: &Path) -> Result<FrameMeta>` - `open_file` only, no unpack
  - `fn embedded_preview(path: &Path) -> Result<Vec<u8>>` - `libraw_unpack_thumb` + `libraw_dcraw_make_mem_thumb`, JPEG bytes
- **Dependencies**: `ffi::libraw`
- **Reuses**: chromors `decode.rs`, `handle.rs`, `params.rs`

Parameters go through the C setters where LibRaw has them (`libraw_set_output_bps`, `libraw_set_no_auto_bright`) and through `params` field writes for `use_camera_wb` and `half_size`. Field access depends on header and library matching; `build.rs` requires `libraw_r >= 0.21` and a unit test compares `libraw_version()` with the header's `LIBRAW_VERSION_STR`.

### io::raster (RAW-01, A5)

- **Purpose**: Load JPEG, TIFF, PNG into the working encoding.
- **Location**: `crates/stacker-core/src/io/raster.rs`
- **Interfaces**:
  - `fn decode_raster(path: &Path) -> Result<Rgb16>`
- **Dependencies**: `ffi::vips`
- **Reuses**: chromors `gobject.rs` call helper

Conversion (A5): load with libvips; if the file carries an ICC profile, `icc_transform` to libvips' built-in `srgb`; drop alpha; grey becomes R=G=B; scale to float [0,1] (u8 / 255, u16 / 65535); decode the sRGB curve to linear; encode with the BT.709 curve (4.5 L below 0.018, else 1.099 L^0.45 − 0.099); round to u16. The result is byte-compatible with what LibRaw delivers for the same linear light.

### io::meta

- **Purpose**: One metadata record per listed file, and the supported-extension table (A11).
- **Location**: `crates/stacker-core/src/io/meta.rs`
- **Interfaces**:
  - `fn kind_of(path: &Path) -> Option<FileKind>` - `Raw` or `Raster`, case-insensitive on cr2, cr3, nef, arw, raf, orf, rw2, dng, pef, srw, jpg, jpeg, tif, tiff, png
  - `fn read_meta(path: &Path) -> Result<FrameMeta>`
- **Dependencies**: `io::raw`, `ffi::vips`
- **Reuses**: none

Capture time: RAW from `imgdata.other.timestamp`; raster from the EXIF `DateTimeOriginal` string libvips exposes (field name `exif-ifd2-DateTimeOriginal` **[unverified]**, the task confirms it with `vipsheader -a`); otherwise the file modification time. `FrameMeta.capture_time_source` records which one was used.

### io::thumb (BROW-01, BROW-03)

- **Purpose**: A thumbnail for any listed file without a full RAW decode.
- **Location**: `crates/stacker-core/src/io/thumb.rs`
- **Interfaces**:
  - `fn load_thumbnail(path: &Path, max_px: u32) -> Result<Rgba8>` - RAW: `embedded_preview` then vips `thumbnail_buffer`; raster: vips `thumbnail`; both auto-rotate
- **Dependencies**: `io::raw`, `ffi::vips`
- **Reuses**: none

The error string is the decoder's own message (`libraw_strerror` or `vips_error_buffer`), which the browser shows on the badge.

### io::icc, io::tiff, io::output_path (STK-04)

- **Purpose**: Write the 16-bit TIFF with the right profile at the right path.
- **Location**: `crates/stacker-core/src/io/icc.rs`, `tiff.rs`, `output_path.rs`
- **Interfaces**:
  - `fn srgb_primaries_bt709_curve() -> Vec<u8>` - ICC profile bytes, built in Rust
  - `fn write_tiff16(path: &Path, image: &Rgb16, icc: &[u8]) -> Result<()>` - wraps the buffer with `vips_image_new_from_memory` (`VIPS_FORMAT_USHORT`, 3 bands), sets `icc-profile-data`, calls `tiffsave` with `compression=deflate`, `predictor=horizontal`
  - `fn output_path(dir: &Path, first_file: &Path) -> PathBuf` - `<dir>/stacked/<stem>_stack.tif`, then `_stack-2.tif`, `_stack-3.tif`, ... while the name exists (A4, A10)
- **Dependencies**: `ffi::vips`
- **Reuses**: none

ICC decision: the profile is generated, not shipped as a file and not taken from the system (`/usr/share/color/icc` has no such profile). It is an ICC v2.4 display matrix/TRC profile: `desc` "sRGB primaries, BT.709 curve", `wtpt` D50, `rXYZ`/`gXYZ`/`bXYZ` = the D50-adapted sRGB colorants, and one shared `curv` tag with 4096 16-bit entries sampling the inverse BT.709 curve (V / 4.5 below 0.081, else ((V + 0.099) / 1.099)^(1/0.45)). A v2 table profile is read by every editor; a v4 parametric curve is smaller but older viewers mishandle v4. The test passes a BT.709-encoded ramp through libvips `icc_transform` (lcms2) to standard sRGB and compares with the analytic value, so the profile is checked by an independent CMM.

`write_tiff16` writes to `<final>.partial` and renames on success; a cancelled or failed group leaves no file (STK-01 AC 11).

### io::source

- **Purpose**: Abstract where a frame's pixels come from, so tests can fabricate frames (A18) without writing into `image_tests/`.
- **Location**: `crates/stacker-core/src/io/source.rs`
- **Interfaces**:
  - `trait FrameSource: Send + Sync { fn name(&self) -> &str; fn meta(&self) -> Result<FrameMeta>; fn decode(&self, half_size: bool) -> Result<Rgb16>; }`
  - `struct FileSource(PathBuf)` - dispatches to `decode_raw` or `decode_raster`
  - `struct MemorySource { name, meta, image: Arc<Rgb16> }` (feature `testkit`)
  - `struct MappedSource<S, F>` - applies `F: Fn(Rgb16) -> Rgb16` after decode (feature `testkit`)
- **Dependencies**: `io::raw`, `io::raster`
- **Reuses**: none

### jobs

- **Purpose**: Cancellation and progress shared by every worker.
- **Location**: `crates/stacker-core/src/jobs.rs`
- **Interfaces**:
  - `struct CancelToken(Arc<AtomicBool>)` - `cancel()`, `is_cancelled()`, `check() -> Result<()>` (returns `Error::Cancelled`)
  - `trait EventSink<E>: Send + Sync { fn send(&self, e: E); }` - implemented for closures and for `Inbox<E>`
  - `struct Inbox<E>` - `std::sync::mpsc` sender + `Arc<dyn Fn() + Send + Sync>` waker called after each send
- **Dependencies**: std
- **Reuses**: none

### library (BROW-01, BROW-02, BROW-03, EDIT-01, STK-01)

- **Purpose**: The browser and group-editing model.
- **Location**: `crates/stacker-core/src/library/`
- **Interfaces**:
  - `fn scan_dir(dir: &Path) -> Result<Listing>` - files with a supported extension and subdirectory names; never recursive
  - `Library::open(listing: Listing) -> Library` - items sorted by (capture time, natural file name), all ungrouped, thumbnails `Pending`
  - `fn items(&self) -> &[Item]`, `fn ungrouped(&self) -> Vec<ItemId>`, `fn groups(&self) -> &[Group]`, `fn subdirs(&self) -> &[String]`
  - `fn empty_message(&self) -> Option<&'static str>` - `Some("No images in this folder")` when the listing has no supported image
  - `fn set_thumb(&mut self, id: ItemId, r: Result<Rgba8, String>)` - a failure marks the item `ItemState::Error(msg)` and removes it from any group
  - `fn apply(&mut self, op: EditOp) -> Result<(), EditError>` - `MoveToGroup { items, group }`, `RemoveFromGroup { items }`, `CreateGroup { items }`, `DeleteGroup { group }`
  - `fn replace_groups(&mut self, groups: Vec<Vec<ItemId>>)` - result of automatic grouping; clears `manually_edited`
  - `fn manually_edited(&self) -> bool`
  - `fn select_group(&mut self, g: GroupId, on: bool)`, `fn select_item(&mut self, i: ItemId, mode: SelectMode)`, `fn selected_groups(&self) -> Vec<GroupId>`
  - `fn stack_action_visible(&self) -> bool` - at least one group selected
  - `fn lock_groups(&mut self, ids: &[GroupId])`, `fn unlock_group(&mut self, id: GroupId)`
- **Dependencies**: `io::meta`
- **Reuses**: none

Rules: every edit re-sorts the touched group by capture time; a group left with zero members is removed; an `Error` item is rejected by `MoveToGroup` and `CreateGroup` (`EditError::ItemNotDecodable`); any edit that touches a locked group returns `EditError::GroupLocked` and changes nothing; no operation touches the filesystem. Group names are `Group 1`, `Group 2`, ... assigned in creation order and never reused inside a session (open question Q2).

### grouping (GRP-01, GRP-02)

- **Purpose**: Partition the listing into focus brackets.
- **Location**: `crates/stacker-core/src/grouping/`
- **Interfaces**:
  - `fn descriptor(thumb: &Rgba8) -> Descriptor` - 32 × 32 luma + two chroma planes after a Gaussian blur of 4% of the side, zero-mean unit-variance per plane
  - `fn zncc(a: &Descriptor, b: &Descriptor) -> f32`
  - `fn hard_cut(a: &FrameMeta, b: &FrameMeta) -> Option<CutReason>` - camera model, lens, focal length (> 1%), pixel dimensions
  - `trait PairVerifier { fn same_scene(&self, a: &GroupingItem, b: &GroupingItem) -> Result<PairVerdict>; }`
  - `struct SiftVerifier` - OpenCV SIFT on the preview at long side 1024 px, ratio test 0.75, `estimateAffinePartial2D` with RANSAC 3 px
  - `fn group_automatically(items: &[GroupingItem], verifier: &dyn PairVerifier, sink: &dyn EventSink<Progress>, cancel: &CancelToken) -> Result<Vec<Vec<ItemId>>>`
- **Dependencies**: `opencv`, `io::thumb`, `jobs`
- **Reuses**: none

Decision per adjacent pair in capture order (starting values from research §1.4, calibrated in the real-data task against `image_tests/groups.json`):

| Step | Rule | Starting value |
| --- | --- | --- |
| 1 | Hard cut on camera model, lens, focal length, pixel dimensions | focal length differs by > 1% |
| 2 | Time gap cut | Δt > max(20 s, 6 × median Δt of the current group) |
| 3 | ZNCC of descriptors | ≥ 0.92 same group; ≤ 0.55 different; otherwise step 4 |
| 4 | SIFT similarity verification | inliers ≥ 12, inlier ratio ≥ 0.25, scale in [0.90, 1.11], rotation ≤ 3°, translation ≤ 10% of the diagonal, inliers in ≥ 3 cells of a 4 × 4 grid |
| 5 | Look-back | a frame that fails against i−1 but passes against i−2 or i−3 stays in the group |
| 6 | Singles | a run of one frame stays ungrouped |

The step-3 threshold of 0.92 tolerates a 5% magnification change on the blurred 32 × 32 descriptor in expectation only; the synthetic test for GRP-01 AC 3 decides. If ZNCC alone fails it, the pair falls to SIFT (scale range [0.90, 1.11] covers 5%).

### align (STK-02)

- **Purpose**: Estimate one transform per frame against the reference and resample each frame once.
- **Location**: `crates/stacker-core/src/align/`
- **Interfaces**:
  - `enum TransformMode { Auto, Reposition, ScaleTranslation, Similarity, Perspective }`
  - `struct Transform(pub [[f64; 3]; 3])` - maps reference pixel coordinates to frame pixel coordinates; `compose`, `inverse`, `apply(Point) -> Point`, `scaled(sx, sy)` for a change of working resolution
  - `fn fit(model: Model, pairs: &[(Point, Point)]) -> Transform` - least squares for translation, scale+translation, similarity (Umeyama)
  - `fn resample_strip(src: &Rgb16, t: &Transform, crop: Rect, y0: u32, rows: u32) -> StripF32` - Catmull-Rom bicubic, u16 source read directly, f32 out, rayon over rows
  - `fn match_features(a: &Plane, b: &Plane) -> Result<Matches>` - OpenCV SIFT + ratio test
  - `fn estimate(model: Model, m: &Matches) -> Result<Estimate>` - `estimateAffinePartial2D` (similarity), own 1-point/2-point RANSAC + `fit` for the 2- and 3-DOF models, `findHomography` (perspective); returns transform, inliers, inlier ratio, RMSE, coverage
  - `fn refine(a: &Plane, b: &Plane, init: &Transform, model: Model) -> Result<Transform>` - ECC, see below
  - `fn align_pair(a: &Plane, b: &Plane, model: Model) -> Result<PairResult>`
  - `fn choose_auto(m: &Matches) -> (Model, Estimate)` - A8
  - `fn solve_chain(links: &[Link], n: usize) -> ChainSolution` - per-frame transforms, reference index, least-squares adjustment with skip links
  - `fn common_crop(frames: &[(Size, Transform)], reference: Size) -> Result<Rect>` - A9
  - `fn align_stack(sources: &[&dyn FrameSource], mode: TransformMode, res: WorkRes, sink, cancel) -> Result<Alignment>` - `Alignment { reference: usize, transforms: Vec<Transform>, crop: Rect, pairs: Vec<PairResult> }`
- **Dependencies**: `opencv` (`features2d`, `calib3d`, `video`), `rayon`, `image`
- **Reuses**: none

**Pair estimation.** Luminance plane, light blur (σ 1.5 px). SIFT matches give the initial model. ECC refines it. With fewer than 12 inliers, ECC starts from the identity scaled by the previous pair's result.

**ECC and the missing similarity mode.** `cv::findTransformECC` offers `MOTION_TRANSLATION`, `MOTION_EUCLIDEAN`, `MOTION_AFFINE`, `MOTION_HOMOGRAPHY` **[verified]** in `/usr/include/opencv4/opencv2/video/tracking.hpp`: no 4-DOF similarity and no 3-DOF scale+translation. Workaround, per model:

| Model | ECC motion | Constraint |
| --- | --- | --- |
| Reposition | `MOTION_TRANSLATION` | none needed |
| Scale+translation, Similarity | `MOTION_AFFINE` | projected alternation, below |
| Perspective | `MOTION_HOMOGRAPHY` | none needed |

Projected alternation: run affine ECC from the current estimate for a few iterations; map a 5 × 5 grid of points spanning the frame through the affine result; least-squares fit the constrained model to those correspondences (`fit`); restart ECC from the fitted model. Stop when the four corners move less than 0.05 px between rounds, at most 4 rounds; the answer is the last fitted model, never the raw affine. The grid fit is the projection that minimises displacement over the image area, which is what the 0.5 px corner criterion measures. Fallback if the synthetic test of STK-02 AC 7 misses 0.5 px: a Gauss-Newton refinement parametrised directly in the 3 or 4 parameters, in Rust, behind the same `refine` signature (risk R3).

**Auto (A8).** Fit scale+translation, similarity and perspective on the same matches. Keep the lowest-DOF model whose inlier reprojection RMSE is at most 1.10 × the perspective RMSE. Reposition is never chosen by Auto.

**Chain and reference (A9).** Links between neighbours (k, k+1) and skip links (k, k+2). For the similarity family the solver works in (log scale, angle, tx, ty) and solves the over-determined linear system by least squares, which removes √N drift. Perspective composes neighbour links without adjustment. The reference is the frame with the narrowest field of view: the one into which every other frame maps with scale ≥ 1. The crop is the axis-aligned rectangle inside every included frame's warped bounds: for each frame's quad in reference coordinates, left = max of the two left corners' x, and likewise for the other three sides; then intersect over frames and with the reference bounds, rounded inwards.

**Resolution.** Analysis (A16): `half_size` decode, long side reduced to 2000 px, Similarity. Processing: chosen mode, features at long side 2000 px, ECC pyramid whose finest level is the full-resolution luminance (A16 read literally; cost in risk R5).

**One resample (STK-02 AC 6).** Each output pixel comes from decoded source pixels through one bicubic interpolation with the composed transform. No resampled image is ever resampled again. The Depth map method warps a frame in pass A and again in pass B; both warps read the decoded frame, so the pixels that reach the output have been interpolated once.

### outlier (OUT-01)

- **Purpose**: Classify every frame `included`, `suspect` or `excluded` and report the deciding metrics.
- **Location**: `crates/stacker-core/src/outlier/`
- **Interfaces**:
  - `enum FrameClass { Included, Suspect, Excluded }`
  - `struct MetricValue { metric: Metric, value: f32, level: Level }` - `Level::{Ok, Suspect, Exclude}`
  - `fn geometric(p: &PairResult) -> Vec<MetricValue>`
  - `fn photometric(a: &Plane, b_aligned: &Plane) -> Vec<MetricValue>`
  - `fn tile_residuals(a: &Plane, b_aligned: &Plane) -> Vec<MetricValue>` - `cv::phaseCorrelate` per tile
  - `fn classify(links: &[LinkMetrics], n: usize) -> Vec<FrameVerdict>`
  - `fn analyze_group(sources: &[&dyn FrameSource], sink: &dyn EventSink<AnalysisEvent>, cancel: &CancelToken) -> Result<GroupAnalysis>` - `GroupAnalysis { frames: Vec<FrameAnalysis { class, deciding: Vec<MetricValue>, decode_error: Option<String> }> }`
- **Dependencies**: `align`, `opencv` (`imgproc`), `jobs`
- **Reuses**: none

Metrics are computed per link (neighbour and skip links up to span 3) at the analysis resolution. Starting thresholds (research §3, pixels at the 2000 px working width unless noted):

| Family | Metric | Suspect | Exclude |
| --- | --- | --- | --- |
| Geometric | inliers | < 20 | < 8 and ECC did not converge |
| Geometric | inlier ratio | < 0.30 | - |
| Geometric | inlier reprojection RMSE | > 1.0 px | > 2.0 px |
| Geometric | inlier coverage (4 × 4 grid) | < 4 cells | - |
| Geometric | relative scale | outside [0.97, 1.03] | outside [0.90, 1.11] |
| Geometric | rotation | > 0.5° | > 5° |
| Geometric | translation | > 3% of the diagonal | > 10% |
| Geometric | deviation from similarity: perspective RMSE gain | > 30% lower than similarity | - |
| Photometric | ZNCC of low-pass luma at 1/8 scale, both blurred σ 2.5 px | < 0.97 | < 0.90 |
| Photometric | gradient-orientation correlation | < 0.85 | < 0.60 |
| Tile | median residual over valid tiles (16 × 12 grid, 50% overlap) | > 0.33 px | > 1.0 px |
| Tile | fraction of valid tiles with residual > 0.67 px | > 5% | > 20% |

Tile thresholds are the research values (1 / 3 / 2 px at full resolution) scaled to the working width of a 6000 px frame. A tile is valid when both frames have gradient energy above the noise floor.

**Attribution.** A link is `bad` when any of its metrics reaches Exclude, `weak` when two or more reach Suspect. Frames are nodes; non-bad links of span ≤ 3 are edges. The longest path through the frames in order (dynamic programming, ties broken towards fewer weak links) is the consistent chain. Frames off the chain are `excluded`, with the metrics of their best failing link as the deciding values. Frames on the chain are `suspect` when a chain link touching them is weak, else `included`. A frame that fails to decode is `excluded` with the decoder's message (spec edge case 1). This is what separates "frame k is bad" from "its neighbour is bad": the pair (k−1, k+1) still matches.

### fusion (STK-03)

- **Purpose**: Fuse aligned frames in float32 with memory bounded by the strip.
- **Location**: `crates/stacker-core/src/fusion/`
- **Interfaces**:
  - `struct StripPlan { strip_rows: u32, halo: u32 }` - `fn strips(&self, height: u32) -> impl Iterator<Item = StripSpan>`
  - `trait AlignedFrames { fn len(&self) -> usize; fn open(&self, k: usize) -> Result<Box<dyn AlignedFrame>>; }`
  - `trait AlignedFrame { fn strip(&self, span: StripSpan) -> StripF32; }` - one decoded frame; `strip` resamples from it
  - `trait FusionMethod { fn fuse(&self, frames: &dyn AlignedFrames, size: Size, sink: &dyn EventSink<Progress>, cancel: &CancelToken) -> Result<Rgb16>; }`
  - `struct DepthMap { params: DepthMapParams, regulariser: Box<dyn DepthRegulariser> }`
  - `struct Pyramid { params: PyramidParams }`
  - `fn focus_measure(luma: &StripF32) -> StripF32` - max over σ ∈ {1.0, 2.0} of a σ_w 2.5 px aggregation of (LoG_σ Y)²
  - `trait DepthRegulariser: Send + Sync { fn regularise(&self, depth: &Plane, confidence: &Plane, guide: &Plane, radius_px: f32) -> Plane; }`
  - `struct FgsRegulariser`, `struct GuidedRegulariser`
- **Dependencies**: `rayon`, `image`, `jobs`
- **Reuses**: none

**Depth map (default).** Two passes over the frames, one frame decoded at a time.

- Pass A, per frame, per strip: resample, luma, focus measure, 2 × 2 sum to half resolution. Half-resolution accumulators: best value M1, best index K, values at K−1 and K+1, sum S, previous frame's value, guide G (luma of the winning frame).
- Between passes, at half resolution: sub-frame index by a parabola through (K−1, K, K+1); confidence C = clamp((M1 − τ) / M1) · clamp(M1 / (S / N) / 3) with τ = 3 × the noise floor (MAD of the focus measure); 5 × 5 confidence-weighted median; then the regulariser as a normalised filter, d = R(C·d) / R(C).
- Regulariser, behind `DepthRegulariser`: `FgsRegulariser` (default) is the fast global smoother of Min et al. 2014: weighted least squares solved as alternating horizontal and vertical tridiagonal systems (Thomas algorithm), 3 iterations, edge weights exp(−|ΔG| / σ_c), λ from the smoothing radius; rows and columns in parallel with rayon. `GuidedRegulariser` is He et al.'s guided filter with box filters (r = radius, ε = 1e-3) after a pull-push fill of zero-confidence holes. `examples/ab_regulariser.rs` stacks a real group with each and writes both TIFFs for the user to compare; the default changes only on the user's word (Q7).
- Pass B, per frame, per strip: weight w_k(x) = max(0, 1 − |d(x) − k| / T), T = transition width in frames; the output accumulates Σ w_k · I_k and Σ w_k and divides at the end. Strips where the frame's weight is zero everywhere are not resampled; a frame with zero weight everywhere is not decoded.

The output is a per-pixel convex combination of the aligned frames, so STK-03 AC 9 holds by construction. Seamlessness is a hard user requirement (Stack AC 15: error near band boundaries ≤ 1.5 × elsewhere). If the tent blend fails AC 15, the fallback is a Laplacian-pyramid blend of the same weights followed by a clamp to the per-pixel input range, which keeps AC 9. This drops the Laplacian blend of the weights that research §5.2 step 13 proposed: a pyramid blend can overshoot the per-pixel range and would need a clamp to meet AC 9. The regularised depth map is already smooth where the guide is smooth.

**Pyramid (PMax-style).** One pass. Per frame, per strip: Laplacian pyramid of the RGB strip (5-tap binomial, `levels` levels) and of its luma; activity A = `activity_window` × `activity_window` box sum of |L_Y|. Whole-image accumulators per level: fused RGB coefficients and maximum activity. Where A_k exceeds the stored maximum the three channels are replaced together; within 10% of it they are blended linearly. The base level is an activity-weighted mean. After collapse each pixel is clamped to the per-channel [min, max] of the aligned inputs, kept in two u16 accumulators (floor for min, ceil for max).

**Strip equivalence.** `strip_rows` is a multiple of 2^levels and the halo is 2^(levels+2) rows, so pyramid levels of a strip sample the same grid as the whole image. A property test asserts that strip-wise fusion equals whole-image fusion on a small stack.

**Parameters on the Method step (A17, fixed here).**

| Method | Parameter | Default | Range |
| --- | --- | --- | --- |
| Depth map | Smoothing radius (px, full resolution) | 16 | 2 - 64 |
| Depth map | Transition width (frames) | 1.0 | 1.0 - 4.0 |
| Pyramid | Pyramid levels | 6 | 3 - 8 |
| Pyramid | Activity window (px) | 3 | 3, 5, 7 |

`StackSettings::default()` and `reset_method_params()` are the single source of these numbers.

### Memory plan (A19, STK-03 AC 14)

The frames in `image_tests` are Canon EOS R100, about 24 MP (6000 × 4000 nominal; the decode task records the exact size). LibRaw decodes a frame as one block, so the decoded u16 frame (6 bytes/px) is the one whole-frame buffer per input. Every float32 intermediate of a frame is strip-sized. Accumulators are whole-image but few.

| Stage | Held at peak (24 MP) | Estimate |
| --- | --- | --- |
| Analysis (Frames step) | `half_size` decode + three 2000 px luma planes; at most 3 frames decoding in parallel | < 1.0 GB |
| Processing: alignment | full decode transient (~0.4 GB) + two luma planes (0.2 GB) + ECC internals (~0.6 GB) | ~1.3 GB |
| Depth map pass A | frame u16 0.14 + strip temporaries 0.15 + half-res accumulators 0.16 + decode transient 0.4 | ~0.9 GB |
| Depth map pass B | frame u16 0.14 + output f32 RGB 0.29 + weight sum 0.10 + depth 0.02 + strip 0.1 + decode transient 0.4 | ~1.1 GB |
| Pyramid | fused pyramid 0.38 + activity 0.13 + min/max u16 0.29 + frame 0.14 + strip 0.2 + decode transient 0.4 | ~1.6 GB |
| Export | output f32 0.29 + `Rgb16` 0.14, converted strip by strip; `tiffsave` streams | ~0.5 GB |

At 61 MP the worst row scales to about 4.0 GB. Rules that keep it there: one full-size decode at a time during processing; groups fused one at a time; rayon parallelism inside a strip only; strips of 512 rows. The real-data test reads `VmHWM` from `/proc/self/status` after stacking every `image_tests` group with each method in its own test binary and asserts < 5 GB.

Decodes per frame during processing: one for alignment, two for Depth map (one for Pyramid). No disk cache of aligned frames in v1 (risk R5).

### stack (STK-01, STK-03, STK-04)

- **Purpose**: Turn a wizard plan into TIFFs, one group at a time, and track batch state.
- **Location**: `crates/stacker-core/src/stack/`
- **Interfaces**:
  - `struct StackSettings { transform: TransformMode, method: MethodChoice, depth_map: DepthMapParams, pyramid: PyramidParams }` - `Default`, `reset_method_params()`
  - `struct GroupJob { group: GroupId, name: String, dir: PathBuf, frames: Vec<Arc<dyn FrameSource>> }`
  - `fn process_group(job: &GroupJob, settings: &StackSettings, sink: &dyn EventSink<GroupEvent>, cancel: &CancelToken) -> Result<PathBuf>` - decode → `align_stack` → fuse → `write_tiff16`
  - `enum GroupRunState { Queued, Aligning, Fusing, Done { output: PathBuf }, Failed { reason: String }, Cancelled }`
  - `struct BatchState { groups: Vec<GroupRun { group, state, progress: f32 }> }` - `fn apply(&mut self, e: BatchEvent)`, `fn finished(&self) -> bool`
  - `fn run_batch(jobs: Vec<GroupJob>, settings: StackSettings, sink: Arc<dyn EventSink<BatchEvent>>, cancel: CancelToken)` - sequential over groups
- **Dependencies**: `align`, `fusion`, `io`, `jobs`
- **Reuses**: none

Batch rules: groups run in list order; a failure records the reason and the runner continues; `cancel` is checked between strips and between frames, the interrupted group becomes `Cancelled`, its `.partial` file is removed, every later group becomes `Cancelled`; a frame that fails to decode during processing is dropped from that group with its message and the group continues if at least 2 frames remain; a frame that cannot be aligned fails the group with a reason naming the frame (Q4); `create_dir_all(stacked)` or write errors fail the group with the OS error text.

### wizard (WIZ-01)

- **Purpose**: The three-step state machine.
- **Location**: `crates/stacker-core/src/wizard.rs`
- **Interfaces**:
  - `enum Step { Frames, Method, Processing }` - `Step::ALL` in display order, `fn title(&self) -> &'static str`
  - `Wizard::open(groups: Vec<WizardGroupInput>) -> Wizard`
  - `fn step(&self) -> Step`
  - `fn groups(&self) -> &[WizardGroup]` - `WizardGroup { id, name, analysis: AnalysisState, frames: Vec<WizardFrame { item, class, deciding, included: bool }> }`; `AnalysisState::{Pending, Running(f32), Done, Failed(String)}`
  - `fn apply_analysis(&mut self, e: AnalysisEvent)` - on `Done`, toggles are preset on for `Included` and `Suspect`, off for `Excluded`
  - `fn toggle(&mut self, group: GroupId, item: ItemId, on: bool)`
  - `fn next_blocked(&self) -> Option<String>` - `"Group <name> needs at least 2 frames"` for the first offending group; also blocked while any analysis is not `Done`
  - `fn next(&mut self) -> Result<(), WizardError>`, `fn back(&mut self) -> Result<(), WizardError>`
  - `fn settings(&self) -> &StackSettings`, `fn set_settings(&mut self, s: StackSettings)`
  - `fn start(&mut self) -> Result<Vec<PlannedGroup>, WizardError>` - only on `Method`; returns per group exactly the toggled-on items, moves to `Processing`
  - `fn batch(&self) -> Option<&BatchState>`, `fn apply_batch(&mut self, e: BatchEvent)`
  - `fn can_close(&self) -> bool` - true on `Frames` and `Method`, and on `Processing` once the batch has finished
- **Dependencies**: `outlier`, `stack`
- **Reuses**: none

```mermaid
stateDiagram-v2
    [*] --> Frames: open (analysis starts)
    Frames --> Method: next [all analysed, every group has >= 2 frames on]
    Method --> Frames: back (toggles and settings kept)
    Method --> Processing: start (plan = toggled-on frames)
    Frames --> [*]: close (nothing written, groups unchanged)
    Method --> [*]: close (nothing written, groups unchanged)
    Processing --> [*]: close [batch finished]
```

### session

- **Purpose**: The one object the UI talks to; owns the models and the workers.
- **Location**: `crates/stacker-core/src/session.rs`
- **Interfaces**:
  - `Session::new(waker: Arc<dyn Fn() + Send + Sync>) -> Session`
  - `fn pump(&mut self) -> bool` - drains the inbox into the models; true when something changed
  - `fn open_dir(&mut self, dir: &Path) -> NavOutcome` - `Opened`, `Failed(String)`, or `ConfirmCancelBatch` when a batch is running (spec edge case 4)
  - `fn resolve_navigation(&mut self, cancel_batch: bool)`
  - `fn library(&self) -> &Library`, `fn edit(&mut self, op: EditOp) -> Result<(), EditError>`, selection methods
  - `fn group_automatically(&mut self) -> GroupOutcome` - `Started` or `NeedsConfirmation` when `manually_edited()` (A13); `fn confirm_regroup(&mut self)`
  - `fn grouping_progress(&self) -> Option<f32>`
  - `fn open_wizard(&mut self) -> Result<(), SessionError>` - requires `stack_action_visible()`
  - `fn wizard(&self) -> Option<&Wizard>`, `fn wizard_mut(&mut self) -> Option<&mut Wizard>`, `fn start_processing(&mut self)`, `fn cancel_batch(&mut self)`, `fn close_wizard(&mut self) -> Result<(), SessionError>`
- **Dependencies**: every core module
- **Reuses**: none

Opening a directory cancels thumbnail and grouping workers of the previous one and discards its groups (BROW-02). Starting processing locks the planned groups in the library; each group unlocks when it leaves `Queued`/`Aligning`/`Fusing` (STK-01 AC 13). Paths are never canonicalised: the output directory derives from the path the user opened, so a directory of symlinks to `image_tests/` writes next to the symlinks.

### Threading and cancellation

| Work | Thread | Parallelism | Cancel point |
| --- | --- | --- | --- |
| State mutation, `pump()` | caller (UI main thread or test) | none | - |
| Thumbnails | one worker + rayon pool | per file | per file; the token is dropped on navigation |
| Automatic grouping | one worker | descriptors per file, SIFT per pair | per pair |
| Wizard analysis | one worker | up to 3 frames decoding | per frame |
| Batch | one worker | inside a strip | per strip and per frame |

A cancelled worker returns `Error::Cancelled` and posts its terminal event; no worker is killed. FFI calls that cannot be interrupted (one LibRaw decode, one `tiffsave`) run to the end, which is the "current frame operation" of STK-01 AC 11.

### testkit (A14, A18)

- **Purpose**: Deterministic synthetic stacks and fabricated outliers for the acceptance criteria.
- **Location**: `crates/stacker-core/src/testkit/`, feature `testkit` (enabled for the crate's own tests through a self dev-dependency, and by `stacker-ui` dev-dependencies)
- **Interfaces**:
  - `struct Scene { seed: u64 }` - `fn sample(&self, x: f64, y: f64) -> [f32; 3]`: an analytic function (sum of Gaussian blobs of varied scale and contrast, soft-edged discs, low-amplitude band-limited texture), so a frame under any transform is evaluated exactly, without interpolation
  - `fn render(scene: &Scene, size: Size, t: &Transform) -> Rgb16`
  - `struct StackSpec { size, frames: usize, bands: BandLayout, blur_sigma_per_step: f32, transforms: Vec<Transform>, seed }`
  - `fn build_stack(spec: &StackSpec) -> SynthStack { frames: Vec<MemorySource>, ground_truth: Rgb16, true_transforms: Vec<Transform> }` - frame k is sharp in band k and Gaussian-blurred by `blur_sigma_per_step × |band − k|` elsewhere
  - `fn random_similarities(n, seed, scale: 1.00..=1.05, rot_deg: ..=1.0, shift_px: ..=50.0) -> Vec<Transform>`
  - `fn displace_region(img: &Rgb16, area_fraction: f32, dx: i32, dy: i32) -> Rgb16`
  - `fn psnr(a: &Rgb16, b: &Rgb16) -> f64`, `fn corner_error(est: &Transform, truth: &Transform, size: Size) -> f64`
  - `fn write_stack_as_tiffs(stack: &SynthStack, dir: &Path)` - 16-bit TIFF inputs for end-to-end tests through `FileSource`
  - `tiffcheck::read_tags(path) -> TiffTags` - a 60-line IFD reader (BitsPerSample, SamplesPerPixel, Compression, Predictor, ImageWidth/Length, ICC tag 34675) so the export test does not ask libvips to grade its own output
- **Dependencies**: `image`, `align::model`, `io::source`
- **Reuses**: none

Fixtures per criterion:

| Criterion | Fixture |
| --- | --- |
| STK-02 AC 7 | 2000 × 1333, 8 frames, `random_similarities`, mild band defocus; assert `corner_error ≤ 0.5` per frame |
| STK-03 AC 8, 9 | 1200 × 800, 6 diagonal depth bands, identity geometry (the criterion names no transform; resampling twice would measure the interpolator, not the fusion); PSNR ≥ 35 dB per method; per-pixel min/max bound for Depth map |
| OUT-01 AC 3 | clean stack, one frame passed through `displace_region(0.10, 40, 0)` |
| OUT-01 AC 4 | clean stack, one frame rendered from another seed |
| OUT-01 AC 5 | clean stack with `random_similarities` |
| OUT-01 AC 6, 7 | real groups through `FileSource`; injected frames through `MappedSource` and a `FileSource` from another group, in memory only |
| GRP-01 AC 1-4 | scenes of different seeds, focus sweeps with 5% magnification, metadata variations, written as small JPEG/TIFF files in a temp dir |

Real-data tests (AD-005): files `tests/real_*.rs`, compiled only with `--features real-data`, located through `FOCUS_STACKER_IMAGE_TESTS` or `<workspace>/image_tests`. A missing directory fails the test with a message; it never passes silently and `#[ignore]` is not used. They run with `--test-threads=1`. End-to-end tests build a directory of symlinks under `CARGO_TARGET_TMPDIR` (on disk; `/tmp` here is a 3.8 GB tmpfs) so outputs never land in `image_tests/`.

### stacker-ui

- **Purpose**: Present core state; forward gestures.
- **Location**: `crates/stacker-ui/src/`
- **Interfaces**:
  - `bridge::CoreBridge` - a gpui entity holding `Session`. The session's waker pushes onto an async channel; a foreground task awaits it, calls `session.pump()` and `cx.notify()` when it returns true
  - `thumb_image::to_render_image(t: &Rgba8) -> Arc<RenderImage>` - RGBA to BGRA swap, `RenderImage::new(vec![image::Frame::new(buf)])`, displayed with `img(Arc<RenderImage>)`
  - `views::app::AppView`, `views::browser::BrowserView`, `views::toolbar::Toolbar`, `views::groups::GroupSection`, `views::wizard::{WizardDialog, FramesStep, MethodStep, ProcessingStep}`
- **Dependencies**: `gpui-kit` 0.12.0 (`test-support` in dev), `stacker-core`, `image` (for `Frame`), `async-channel`
- **Reuses**: gpui-component `Stepper`, `Switch`, `Progress`, `Skeleton`, `Dialog` / `WindowExt::open_dialog`, `Button`, `Slider`, `Select`, `Breadcrumb`, `Root` **[verified present in gpui-component 0.12.0 `src/`]**

gpui facts used **[verified in gpui-pre 0.3.15 source]**: `RenderImage` is "a cached and processed image, in BGRA format", built with `RenderImage::new(impl Into<SmallVec<[image::Frame; 1]>>)`; `ImageSource` implements `From<Arc<RenderImage>>`; `img(source)` creates the element; `WindowOptions.window_min_size: Option<Size<Pixels>>` (A12: 1024 × 700); `InteractiveElement::on_drag` / `on_drop` exist for drag and drop; `uniform_list` exists.

Testing **[verified in gpui-kit 0.12.0 `TESTING.md` and `tests/ui.rs`]**: `#[gpui_kit::test] fn name(cx: &mut TestAppContext)` opens headless windows; `gpui_kit::test::TestWindowExt` gives `render_frame`, `find(id)`, `try_find(id)`, `click(id)`, `drag_to(from, to)`, `press(key)`; `ElementSnapshot` exposes `label()`, `disabled`, `checked`, `visible`, `bounds`; elements register with `.id(..).test_support()` and report text through `.aria_label(..)`. The harness does not read rendered text or pixels. Consequence: every string a criterion names is produced by core and asserted there; UI tests assert the accessibility label bound to the same core value.

Layout (no capture binds it; Q3): toolbar on top (path breadcrumb, "Up", "Open folder...", "Group Automatically" with progress, "Focus stacking" when visible); below it one scroll area: subfolder tiles, the "Ungrouped" section, then one section per group with a selection checkbox, name, frame count, and "Delete group". Items are thumbnail tiles with the file name; pending tiles show `Skeleton`; error tiles show a badge whose tooltip is the decoder message. Multi-select with click, Ctrl-click, Shift-click; drag selected tiles onto a group section; buttons "New group from selection" and "Remove from group". The wizard is a modal `Dialog` with a `Stepper`.

---

## Requirement Mapping

| Requirement | Components |
| --- | --- |
| BROW-01 | `io::meta`, `io::thumb`, `library`, `session`, `views::browser`, `thumb_image` |
| BROW-02 | `library`, `session` (navigation, group discard), `views::toolbar`, `views::browser` |
| BROW-03 | `io::thumb` (decoder message), `library` (error state, empty message), `session` (thumbnail worker), `views::browser` |
| GRP-01 | `grouping`, `io::meta`, `io::thumb` |
| GRP-02 | `session` (confirmation, progress), `library::manually_edited`, `views::toolbar` |
| EDIT-01 | `library::groups`, `session::edit`, `views::groups` |
| STK-01 | `library` (action visibility, locks), `stack::batch`, `session`, `views::toolbar`, `views::wizard::processing` |
| STK-02 | `align`, `testkit` |
| STK-03 | `fusion`, `align::resample`, `stack::pipeline`, `testkit` |
| STK-04 | `io::tiff`, `io::icc`, `io::output_path`, `stack::pipeline` |
| RAW-01 | `io::raw`, `io::raster`, `ffi` |
| OUT-01 | `outlier`, `align`, `io::source`, `testkit` |
| WIZ-01 | `wizard`, `session`, `views::wizard` |

---

## Data Models

```rust
pub struct ItemId(pub u32);
pub struct GroupId(pub u32);

pub enum FileKind { Raw, Raster }
pub enum TimeSource { Exif, FileModified }

pub struct FrameMeta {
    pub kind: FileKind,
    pub capture_time: i64,          // seconds since the epoch
    pub time_source: TimeSource,
    pub camera: String,
    pub lens: String,
    pub focal_length_mm: f32,
    pub width: u32,
    pub height: u32,
}

pub enum ItemState { Pending, Ready(Arc<Rgba8>), Error(String) }

pub struct Item {
    pub id: ItemId,
    pub path: PathBuf,
    pub file_name: String,
    pub meta: Option<FrameMeta>,    // None until read; Error state when it cannot be read
    pub state: ItemState,
    pub group: Option<GroupId>,
}

pub struct Group {
    pub id: GroupId,
    pub name: String,               // "Group N"
    pub members: Vec<ItemId>,       // always sorted by capture time
    pub selected: bool,
    pub locked: bool,               // queued or processing in a batch
}

pub struct PairResult {
    pub transform: Transform,
    pub model: Model,
    pub inliers: u32,
    pub inlier_ratio: f32,
    pub rmse_px: f32,
    pub coverage_cells: u8,
    pub ecc_converged: bool,
    pub perspective_rmse_px: f32,
}
```

**Relationships**: `Library` owns `Item`s and `Group`s; an item is in at most one group. `Wizard` copies group ids, names and member ids at open time and never mutates the library. `BatchState` is owned by the wizard. Nothing is persisted (A6).

---

## Error Handling Strategy

| Error Scenario | Handling | User Impact |
| --- | --- | --- |
| Listed file cannot be decoded (thumbnail or metadata) | `ItemState::Error(msg)`; refused by grouping and by group edits | Tile with error badge and the decoder's message |
| Directory unreadable | `NavOutcome::Failed(msg)`; the previous listing stays | Message with the OS error |
| Frame fails to decode during analysis | `FrameClass::Excluded` with `decode_error` | Frame listed as excluded with the message, toggle off |
| Frame fails to decode during processing | Dropped from the group; the group continues with ≥ 2 frames | Group ends `done`; the message is in the group's notes |
| Fewer than 2 usable frames, or a frame cannot be aligned | Group `Failed { reason }`; the batch continues | "failed" with the reason |
| `stacked/` cannot be created or written | Group `Failed` with the OS error text | "failed" with the reason |
| Cancel | `Error::Cancelled` unwinds; `.partial` removed; later groups `Cancelled` | Groups show "cancelled"; no partial TIFF |
| FFI error (LibRaw code, vips error buffer, `opencv::Error`) | Converted to `Error::{Raw, Vips, Cv}(String)` at the FFI boundary; no panic crosses it | Shown as the reason |
| Edit on a locked group | `EditError::GroupLocked`, state unchanged | The gesture has no effect; controls are disabled |

---

## Risks & Concerns

| # | Concern | Location | Impact | Mitigation |
| --- | --- | --- | --- | --- |
| R1 | `gpui-component` 0.12.0 pins `gpui-pre =0.3.15`, a third-party republish of Zed's gpui, not the `gpui` 0.2.2 crate | `gpui-component-0.12.0/Cargo.toml` | The UI depends on a snapshot the Zed team does not publish | AD-004 pins `gpui-kit = "=0.12.0"`; the UI holds no logic, so a later swap touches views only. Phase 1 builds a window and a headless test before anything else depends on it |
| R2 | Build weight: OpenCV bindings + gpui need libclang and several GB of `target/` | workspace | A debug `target/` passed 3.3 GB before finishing in the design spike; `/tmp` is a 3.8 GB tmpfs | `target/` stays in the project directory on disk; tests use `CARGO_TARGET_TMPDIR`; never point `CARGO_TARGET_DIR` at `/tmp` |
| R3 | ECC has no similarity or scale+translation mode | `opencv2/video/tracking.hpp:262` | Affine ECC can absorb defocus differences as shear | Projected alternation; the STK-02 AC 7 test decides; Gauss-Newton fallback behind `refine` |
| R4 | Every threshold is a starting value | `grouping`, `outlier` | False cuts or false exclusions on real brackets | Thresholds live in two `const` tables; dedicated real-data calibration tasks against `groups.json` and the five real groups; OUT-01 AC 6 forbids `excluded` on real clean groups |
| R5 | Time: 3 full decodes per frame with Depth map, plus full-resolution ECC (A16) | `stack::pipeline`, `align::refine` | A 30-frame group may take minutes; the real-data suite decodes ~130 frames several times | Measure in the first real end-to-end task and record it in tasks.md Handoff; a half-resolution finest ECC level needs the user's word (Q5); disk cache deferred |
| R6 | Depth-edge halos are physical: near a foreground edge the background is sharp in no frame | `fusion::dmap` | Visible halo on some subjects | Two regularisers with an A/B tool; Pyramid as the alternative method |
| R7 | Depth map assumes capture order is focus order | `fusion::dmap` | A manually reordered or mixed group blends non-adjacent focus planes | Groups are always sorted by capture time; sub-frame interpolation only between neighbours |
| R8 | No exposure-gain normalisation between frames | `stack::pipeline` | Flicker under changing light shows as banding along depth | `no_auto_bright=1` removes LibRaw's per-frame gain; outlier metrics are gain-invariant; normalisation is a follow-up if real stacks need it (Q6) |
| R9 | LibRaw struct field access through bindgen breaks if headers and library differ | `ffi::libraw` | Wrong parameters silently | Version equality test; `applied_params` reads the fields back |
| R10 | The gpui-kit test harness cannot read rendered text or pixels | `stacker-ui/tests` | A view could draw a different string than its accessibility label | Views build both from the same core value in one expression; criteria that name text are proven in core |
| R11 | `exif-ifd2-DateTimeOriginal` field name is unverified | `io::meta` | Raster files would sort by modification time | The meta task confirms with `vipsheader -a` on a JPEG with EXIF; fallback is already specified |
| R12 | Machine has 7.8 GB with ~2.5 GB free while other apps run | environment | Swapping during real-data tests even under the 5 GB bound | `--test-threads=1` for real-data runs; one group at a time |
| R13 | Greenfield repository: no `Cargo.toml` and no git history yet | project root | `validate_tasks.py --execute` runs the `**Build**:` line before T1 and finds it red; `check_commit.py` needs a repository | Raised in tasks.md `## Handoff`: the user decides how to bootstrap before Execute |

Verification spike done for this design (scratch crate, not in the repo): see tasks.md `## Handoff` for its result.

---

## Open Product Questions

Defaults below are what the tasks implement unless the user answers otherwise. None of them is settled by the spec.

| # | Question | Proposed default |
| --- | --- | --- |
| Q1 | How does a session start and how is a directory opened? | Start in the directory given as the first CLI argument, else the home directory; "Open folder..." opens the system folder picker; subfolders are tiles; "Up" goes to the parent |
| Q2 | How are groups named? | `Group 1`, `Group 2`, ... in creation order |
| Q3 | Which gestures edit groups, and is the proposed layout acceptable? | Click / Ctrl-click / Shift-click selection, drag onto a group, buttons "New group from selection", "Remove from group", "Delete group" |
| Q4 | A frame the user forced on cannot be aligned during processing | The group fails with a reason naming the frame (WIZ-01 AC 7 says the blend uses exactly the toggled-on frames) |
| Q5 | May the finest alignment level be half resolution if full resolution is too slow? | No: A16 as written (full resolution) |
| Q6 | Exposure flicker normalisation in v1? | Not in v1 |
| Q7 | Default Depth map regulariser | FGS/WLS until the user compares both on real stacks with the A/B tool |
| Q8 | Closing the wizard while processing runs | Not possible; "Cancel" stops the batch, then "Close" appears |
| Q9 | Parameter names, units, defaults and ranges of the Method step (A17) | The table in the fusion section |

---

## Tech Decisions (only non-obvious ones)

| Decision | Choice | Rationale |
| --- | --- | --- |
| UI dependency | `gpui-kit = "=0.12.0"` (AD-004) | The published `gpui-component` only builds against `gpui-pre`; the facade pins the matching set and ships the headless test harness |
| FFI packaging | Modules inside `stacker-core`, one `build.rs` | One consumer; `-sys` crates add build graph for nothing |
| LibRaw library | `libraw_r` | Thread-safe build; thumbnails decode in parallel |
| Warp | Own bicubic resampler in Rust | Reads u16, writes f32 strips, handles every model, one interpolation; `cv::warpAffine` keeps the source type and libvips needs a full float source |
| Depth map blend | Per-pixel convex tent blend, no Laplacian blend of weights | STK-03 AC 9 holds by construction; less memory |
| Regulariser | FGS/WLS default, guided filter alternative, both in Rust behind `DepthRegulariser` | Sota addendum §4.3; Rust keeps rayon and f32 planes; `ximgproc` not required |
| ECC for 3/4 DOF | Affine ECC with projected alternation | OpenCV has no such motion type |
| ICC profile | Generated in Rust, v2 matrix/TRC with a 4096-entry `curv` | No such profile on the system; v2 tables are read everywhere; checked through lcms2 |
| TIFF writer | `vips_tiffsave` | Sota addendum D8 |
| Concurrency model | Sync core, worker threads, inbox, `pump()` | Tests need no window and no executor |
| Real-data tests | Cargo feature `real-data` (AD-005) | Visible in the command line; a missing directory fails instead of skipping |
| Synthetic scenes | Analytic scene function | Ground truth under any transform without interpolation error |
| Test speed | `opt-level = 3` for `stacker-core` in dev and test profiles | Float loops in debug are 20× slower; one profile keeps one command |
| Tile thresholds | Expressed at the 2000 px working width | Analysis never has full-resolution pixels (A16) |
| Outlier attribution | Longest consistent chain over neighbour and skip links | Decides which frame of a bad pair is the outlier |

---

## Amendment 2026-12-04: one decode, sparse ECC, outliers after alignment

Measured on IMG1 (29 frames): alignment ~180 s (OpenCV ECC at full resolution, ~0.55 s per iteration, single-threaded, memory-bound), fusion ~95 s, 83 full decodes (3 per frame), plus a separate reduced-resolution alignment in the wizard's analysis. Stack AC 16 now asks for 90 s. User decisions: outlier detection moves after the processing alignment, excluded frames are left out automatically and reported at the end with a re-include option (A7, A16 amended); GPU stays out of v1 (AD-006).

### Frame cache (`io::cache`)
- `FrameCache::build(sources, threads, cancel)` decodes each frame **once**, `decode_threads` at a time (default 3; LibRaw is single-threaded per image), and writes two raw files per frame into a per-group directory under `$XDG_CACHE_HOME/focus-stacker/` (fallback `~/.cache`): interleaved RGB u16 and luminance u16, native endian, with a small header (width, height). Never under the source directory.
- Reads go through `mmap` (`memmap2`): `rgb_rows(k, y0, rows)`, `luma(k)` (borrowed u16 view), `luma_reduced(k, long_side)` (area-resampled f32 for the analysis scale). Page cache pages are reclaimable, so the process RSS stays near the working set.
- The directory is removed when the group ends (done, failed or cancelled) and when a re-fuse finishes; at start-up, leftover directories older than one day are removed.
- `CachedFrames` implements `AlignedFrames` (fusion input) and `FrameSource`-like access for alignment, so fusion and alignment never decode.

### Sparse direct refinement (`align::sparse`)
- Replaces OpenCV ECC at the finest pyramid levels (from `AlignParams::sparse_from_level`, default: every level whose long side exceeds 1000 px). Coarse levels keep OpenCV ECC on small images.
- Sample selection on the reference plane: split into a `sparse_grid` × `sparse_grid` grid (default 16 × 16) and keep, per cell, the `sparse_fraction` (default 5%) of pixels with the largest gradient magnitude, so samples cover the whole frame (scale and rotation need the borders; a central window failed with 0.8-3.5 px error).
- Objective: the ECC criterion (zero-mean normalised correlation) over the samples, maximised by Gauss-Newton on the model's parameters (Reposition 2, Scale+translation 3, Similarity 4, Perspective 8; affine is not offered), bilinear sampling of the moving plane, analytic Jacobians, per-iteration reductions with `rayon` across samples. Stops when the corner displacement of an update is below `convergence_px` or after `full_res_iterations`.
- The model is solved natively, so the affine-then-project rounds disappear for Similarity and Scale+translation.
- Links run in parallel (`parallel_links`, default 4 now that planes are mmap views and samples are small).
- Accuracy: every existing synthetic alignment test unchanged, plus `sparse_refinement_matches_dense_ecc_on_synthetic` (≤ 0.05 px corner difference to the dense OpenCV result) and the real neighbour-registration guard (C86).

### Pipeline order per group (`stack::pipeline`)
1. Build the frame cache (parallel decode).
2. Align at full resolution from the cache: SIFT on the reduced plane, coarse ECC, sparse refinement; skip links only on failure.
3. Classify from that alignment: `outlier::classify_aligned(cache, alignment, links)` computes the same metric families as today at the analysis scale (2000 px long side) from `luma_reduced` and each link's transform rescaled. Thresholds stay calibrated at that scale, so OUT-01 AC 3-7 keep their meaning. Bridging links (span 2-3) where a neighbour link is bad are measured at the analysis scale, as today.
4. Exclude `excluded` frames; if an excluded frame was an inner chain node, add its full-resolution bridging link and re-solve the chain without it.
5. Fuse from the cache with one-frame prefetch (the next frame's strips are resampled on a worker while the current one is folded).
6. Write the TIFF; keep the group's `Alignment` and classification in the session for a re-fuse until the wizard closes. Remove the cache directory after the write; a re-fuse rebuilds it (decode only, no alignment).
- New `GroupEvent::Classified(GroupAnalysis)` reaches the wizard; `Wizard` drops the pre-"Method" analysis (`AnalysisState` goes), `Frames` is plain toggles, `Processing` end lists each done group's excluded and suspect frames with deciding metrics, and `reinclude(group, items)` + `refuse(group)` re-run fusion only.

### Memory
Peak = cache-backed mmap working set + sparse samples (tens of MB per link) + fusion accumulators (as today, ~3.3 GB at full resolution). The 5 GB bound (Stack AC 14) is checked by C84/C85 runs.
