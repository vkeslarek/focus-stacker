# Focus Stacker Specification

**Approved**: 2026-12-03 - user: "Aprovado a spec, pode lançar o design"

## Problem Statement

Focus brackets shot in the field end up mixed with every other photo in one directory, and stacking them means sorting them by hand, then aligning and blending in a separate tool, one stack at a time. Frames where the subject moved or the camera shifted get blended anyway and leave detached object fragments. The app finds the brackets, lets the user fix the grouping, and stacks every selected group in one batch into a 16-bit TIFF, excluding frames that would corrupt the blend.

## Goals

- [ ] A directory of mixed photos becomes correct focus-bracket groups with one action plus manual fixes.
- [ ] One batch action produces one seamless 16-bit TIFF per selected group, without detached fragments from moved or misaligned frames.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| Batch actions other than focus stacking | User: one action for now |
| Grouping modes other than the group view with "Group Automatically" | User: "O group view é a única disponível" |
| Per-tile motion masks (partial use of a moved frame) | Deferred to phase 2; v1 excludes whole frames |
| Cylindrical / Spherical projection modes | No use in focus stacking; user agreed |
| Retouching / brush to paint from a source frame | Not requested |
| Output formats other than 16-bit TIFF | User: only format requirement |
| Recursive listing of subdirectories' images | Not requested; the browser shows one directory at a time |
| Vignetting correction | Research recommends off; not requested |
| Persisting groups between app sessions | See assumption A6 |
| Neural models (learned grouping embeddings, LightGlue matching, neural flow, StackMFF fusion) | Deferred to after the classical v1; analysis kept in `.specs/research/sota-addendum.md`. User: "deixaremos para pós clássico v1 então. Deixa registrado essa análise" |

---

## Assumptions & Open Questions

| # | Assumption / decision | Chosen default | Rationale | Confirmed? |
| - | --------------------- | -------------- | --------- | ---------- |
| A1 | RAW decode parameters | LibRaw defaults + `output_bps=16`, `no_auto_bright=1`, `use_camera_wb=1` (AD-001) | 8-bit and per-frame auto-bright break the 16-bit / dynamic-range goal | y - user: "Aceito a questão do libraw" / "Usa o WB da câmera sempre" |
| A2 | Transform modes | Auto, Reposition, Scale+translation, Similarity, Perspective; default Auto | Photoshop-like set minus panorama projections | y - user: "Concordo" |
| A3 | Fusion methods in v1 | Depth map (default) and Pyramid (PMax-style), chosen per batch | User needs both | y - user: "vou precisar de tudo" |
| A4 | Output path and compression | `<dir>/stacked/<first-file-stem>_stack.tif`, deflate + predictor | Proposed and accepted | y - user: "Ok!" |
| A5 | Mixed RAW / non-RAW groups | Allowed; non-RAW frames are converted by libvips to the same encoding as LibRaw output (sRGB primaries, BT.709 curve, 16-bit) before alignment | User: "Por enquanto permite, sem restrição"; one working encoding keeps blending consistent | y (allowance) / n (conversion detail) |
| A6 | Group persistence | Groups live only for the app session; closing the app or changing directory discards them | Smallest v1; persistence adds a sidecar format | n |
| A7 | Automatic outlier exclusion and manual override | Amended 2026-12-04: the "Frames" step only offers manual toggles (all on); during processing each group is aligned at full resolution, classified from that alignment, and `excluded` frames are left out of the blend automatically; at the end the wizard lists per group the excluded and suspect frames with their deciding metrics, and the user may re-include excluded frames, which re-fuses that group reusing its alignment | User 2026-12-04: "Eu estava pensando em deixar a detecção de outliers para pós etapa de align, aí remove outliers e avisa apenas no final com opção no wizard de desmarcar os outliers" / "Faz ammend nessa feature o que decidimos antes do verifier final" | y - user |
| A8 | "Auto" transform mode | Fits Scale+translation, Similarity and Perspective; keeps the lowest-DOF model whose reprojection RMSE is within 10% of Perspective's | Avoids fitting parallax with a homography unless it clearly explains the data | n |
| A9 | Reference frame and borders | Reference = frame with the narrowest field of view; output cropped to the region covered by every included frame | Research §2 recommendation | n |
| A10 | Existing output file | Never overwritten: a numeric suffix is added (`_stack-2.tif`, `_stack-3.tif`, ...) | Re-running must not destroy previous results | n |
| A11 | Supported inputs | Extensions LibRaw decodes (cr2, cr3, nef, arw, raf, orf, rw2, dng, pef, srw) plus jpg, jpeg, tif, tiff, png; case-insensitive | Common camera RAWs + libvips formats | n |
| A12 | Minimum window size | 1024 × 700 logical px | Desktop photo tool | n |
| A13 | Re-running "Group Automatically" after manual edits | Asks for confirmation, then replaces all groups | Manual work must not vanish silently | n |
| A14 | Test fixtures | Synthetic stacks generated in tests for alignment/outlier/fusion criteria; real stacks in `image_tests/` (133 Canon CR3, 1.9 GB, git-ignored, never committed) for grouping and end-to-end checks; `image_tests/groups.json` (5 brackets, IMG_9712-IMG_9844, no singles, labelled by the user) is the grouping ground truth (2026-12-04: `image_tests/groups.json` was found missing at the final proof run, so the same user labels, reproduced from the ranges quoted here, are committed as `crates/stacker-core/tests/data/groups.json` and the real-data tests read that) | Real brackets are needed to calibrate grouping | y - user: "deixei em image_tests no root do projeto" / "Não comite elas" / "IMG1 -> 9844 a 9816, IMG2 -> 9815 a 9792, IMG3 -> 9791 a 9770, IMG4 -> 9769 a 9743 e IMG5 -> 9742 a 9712" |
| A16 | No analysis in the "Frames" step | Amended 2026-12-04: classification runs on the processing alignment (chosen transform mode, full resolution), not on a separate reduced-resolution pass before "Method" | User 2026-12-04: "Eu estava pensando em deixar a detecção de outliers para pós etapa de align, aí remove outliers e avisa apenas no final com opção no wizard de desmarcar os outliers" / "Faz ammend nessa feature o que decidimos antes do verifier final" | y - user |
| A17 | Parameters on the "Method" step | Transform mode, fusion method, and per method: Depth map - smoothing radius and transition width; Pyramid - pyramid levels and activity window; each with a "Reset to defaults" | Enough control without exposing internals; final set fixed in Design | n |
| A18 | Real-data outliers | `image_tests` has no known outliers; tests fabricate them from real frames at run time (a frame from another group inserted mid-stack; a real frame with a displaced region), never written into `image_tests/` | User: "Creio que não tem outliers mas pode fabricar algum" | y |
| A19 | Memory target | v1 SHALL stack on this machine (7.8 GB RAM total): fusion processes images in horizontal strips so peak memory stays bounded regardless of megapixels | User: "Ok!" to running on this machine with strip processing | y |
| A20 | Alignment library | OpenCV 4 (crate `opencv`) for SIFT, RANSAC, ECC, phase correlation; fusion stays in Rust | SOTA addendum D2; user: "Aprovo, opencv instalado!" | y |
| A15 | Processing libraries | Any library may be used where it is better; RAW decoding stays LibRaw with AD-001 parameters | User lifted the LibRaw/libvips-only restriction: "eu tiro a restrição para ti de usar o libraw ou vips para as coisas ... Tu decide" | y - user delegated |

**Open questions:** none blocking; rows marked `n` are defaults for the user to correct.

---

## User Stories

### P1: Browse a directory ⭐ MVP

**User Story**: As a photographer, I want to open a directory and see its images as thumbnails so that I can find my focus brackets.

**Why P1**: Everything starts from the directory view.

**Acceptance Criteria**:

1. WHEN the user opens a directory THEN the system SHALL list every file in it whose extension is in A11, as ungrouped items sorted by capture time (file modification time when the file has no capture time).
2. The system SHALL show for each listed item a thumbnail and its file name.
3. WHEN the user navigates to a subdirectory or the parent directory THEN the system SHALL replace the listing with that directory's images and discard the current groups.
4. IF a listed file cannot be decoded THEN the system SHALL keep it in the listing with an error badge and the decoder's message, and SHALL never place it in a group.
5. WHEN the opened directory contains no supported image THEN the system SHALL show the message "No images in this folder".
6. WHILE thumbnails are still being produced the system SHALL show a placeholder per pending item and keep the window responsive to input.

**Independent Test**: Open a fixture directory with RAW, JPEG, a corrupt file and a .txt; see 3 items (one with error badge), no .txt.

---

### P1: Group automatically ⭐ MVP

**User Story**: As a photographer, I want one action that groups my images into focus brackets so that I don't sort them by hand.

**Why P1**: Grouping is the input of the batch action.

**Acceptance Criteria**:

1. WHEN the user runs "Group Automatically" THEN the system SHALL partition the listed decodable items into groups where consecutive frames of one focus bracket share a group and frames of different scenes or compositions are in different groups.
2. The system SHALL leave an item ungrouped when no other item matches it.
3. The grouping decision SHALL be insensitive to focus: two frames of the same scene whose only difference is focus distance (including a 5% magnification change from focus breathing) SHALL land in the same group.
4. IF two adjacent frames differ in camera model, lens, focal length or pixel dimensions THEN the system SHALL place them in different groups.
5. WHEN groups already contain manual edits and the user runs "Group Automatically" THEN the system SHALL ask for confirmation and replace all groups only after the user confirms (A13).
6. WHILE grouping runs the system SHALL show progress and keep the window responsive.

**Independent Test**: On the user's sample directory with N known brackets and singles, the produced groups equal the hand-labelled groups.

---

### P1: Edit groups by hand ⭐ MVP

**User Story**: As a photographer, I want to move images between groups, remove them and create groups so that I can fix what the automatic grouping got wrong.

**Why P1**: Automatic grouping will make mistakes; the user asked for manual editing in v1.

**Acceptance Criteria**:

1. WHEN the user moves one or more selected items onto a group THEN the system SHALL remove them from their previous group and add them to that group, ordered by capture time.
2. WHEN the user removes selected items from their group THEN the system SHALL show them as ungrouped items.
3. WHEN the user creates a new group from selected items THEN the system SHALL create a group containing exactly those items.
4. WHEN the user deletes a group THEN the system SHALL show its members as ungrouped items and SHALL NOT delete any file.
5. WHEN an edit leaves a group with zero members THEN the system SHALL remove that group.
6. The system SHALL never delete, move or modify a source image file.

**Independent Test**: In the core model, apply move/remove/create/delete to a fixture listing and assert the resulting membership.

---

### P1: Focus-stack selected groups ⭐ MVP

**User Story**: As a photographer, I want to select groups and run focus stacking on all of them so that each bracket becomes one sharp image.

**Why P1**: The product's purpose.

**Acceptance Criteria**:

1. WHEN at least one group is selected THEN the system SHALL show the "Focus stacking" action; WHEN no group is selected THEN the system SHALL hide it.
2. WHEN the user runs "Focus stacking" THEN the system SHALL open the stacking wizard (story "Stacking wizard") for the selected groups.
3. WHEN the user starts processing in the wizard THEN the system SHALL fuse the groups one at a time and write one TIFF per successful group at the path in A4, applying A10 when the file exists.
4. The output TIFF SHALL be 3-channel, 16 bits per channel, deflate-compressed, carry an ICC profile matching sRGB primaries with the BT.709 curve, and have the pixel dimensions of the crop in A9.
5. The system SHALL process pixels in float32 from decode to the final conversion to 16-bit.
6. WHEN a group is aligned THEN the system SHALL estimate per frame the chosen transform against the reference frame (A9) and resample each frame exactly once.
7. On a synthetic stack with known similarity transforms (scale 1.00-1.05, rotation up to 1°, shift up to 50 px at 2000 px width), the recovered transform SHALL map the reference frame's corners to within 0.5 px of the true positions at that resolution.
8. On a synthetic stack built from a sharp ground-truth image split into depth bands, each frame sharp in one band and defocused elsewhere, the output of each fusion method SHALL reach PSNR ≥ 35 dB against the ground truth.
9. Every output pixel of the Depth map method SHALL lie within the per-channel minimum and maximum of the aligned included frames at that pixel.
10. WHILE the batch runs the system SHALL show per group its state (queued, aligning, fusing, done, failed, cancelled) and the progress within the group.
11. WHEN the user cancels the batch THEN the system SHALL stop after the current frame operation, write no partial TIFF for the interrupted group, and mark remaining groups cancelled.
12. IF a group fails THEN the system SHALL mark it failed with the reason and continue with the next group.
13. WHILE a group is queued or processing the system SHALL refuse edits to that group's membership.
14. WHILE fusing a group the system SHALL keep the process's peak resident memory under 5 GB for any group of `image_tests` (A19).
15. On the synthetic stack of criterion 8, for each fusion method, the mean absolute error against the ground truth within 16 px of every depth-band boundary SHALL be at most 0.5% of full scale (no visible seam at transitions). Amended 2026-12-04, user: "Sim, ok, recomendo" (the ratio form was ill-posed on a noise-free fixture, where the error away from boundaries is near zero).
16. On this machine (12 CPUs, 7.8 GB), stacking group IMG1 of `image_tests/groups.json` (29 frames, 6024×4020) with default settings SHALL finish in at most 90 seconds wall time (tightened from 5 minutes 2026-12-04, user: "Performance dele não tá legal de verdade!"), with the final alignment refinement at full resolution and the memory bound of criterion 14 held. Added 2026-12-04 after a measured 15.6 min (alignment 13.4 min); user: "Ok, eu topo os seus ajustes".
17. The alignment's tuning values (ECC iterations and rounds per pyramid level, convergence threshold, pyramid depth, links aligned in parallel, pyramid level at which skip links stop refining) SHALL live in one settings structure with documented defaults, carried by the stack settings, so that changing a default is a one-line change. Added 2026-12-04; user: "Vamos deixar isso configurável, pode ser? Facilmente modificável no futuro".

**Independent Test**: Select two synthetic groups, run the batch, find two 16-bit TIFFs with the expected size and PSNR.

---

### P1: Exclude misaligned and dissimilar frames ⭐ MVP

**User Story**: As a photographer, I want frames where the subject moved or that don't belong to be left out automatically so that the stack has no detached fragments.

**Why P1**: Explicit requirement; without it the output is unusable for live subjects or wind.

**Acceptance Criteria**:

1. WHEN a group is aligned THEN the system SHALL classify every frame as `included`, `suspect` or `excluded` from geometric, focus-insensitive photometric and per-tile residual-displacement metrics.
2. WHEN a group's frames are classified during processing THEN the system SHALL blend its `included` and `suspect` frames and leave its `excluded` frames out, and SHALL let the user re-include excluded frames at the end of processing (A7, amended 2026-12-04).
3. On a synthetic stack where one frame has a region of at least 10% of the image area displaced by 40 px relative to its neighbours, the system SHALL classify that frame `excluded`.
4. On a synthetic stack where one frame is from a different scene, the system SHALL classify that frame `excluded`.
5. On a clean synthetic stack (only focus and the transforms of criterion 4.7) the system SHALL classify every frame `included`.
6. On every real group of `image_tests/groups.json` without injected frames, the system SHALL classify IMG_9769.CR3 `excluded` (the locket moved in that capture) and every other frame `included` or `suspect`. Amended 2026-12-04, user: "Sim, ok".
7. On a real group with fabricated outliers injected by the test (A18) - one frame taken from another group, and one of the group's own frames with a region of at least 10% of its area displaced by 40 px - the system SHALL classify both injected frames `excluded`.

**Independent Test**: Run the three synthetic stacks of criteria 3-5 through the core and assert the classifications.

---

### P1: Stacking wizard ⭐ MVP

**User Story**: As a photographer, I want a step-by-step wizard - pick frames, pick method and parameters, watch it run - so that I review what goes into each stack before spending minutes on fusion.

**Why P1**: The user asked for the review as a modern wizard; it is the only entry point to the batch action.

**Acceptance Criteria**:

1. WHEN the wizard opens THEN the system SHALL show three steps in this order - "Frames", "Method", "Processing" - with the current step highlighted.
2. WHEN the wizard opens THEN the "Frames" step SHALL be usable at once, with no alignment or classification run before "Method" (A16, amended 2026-12-04).
3. The "Frames" step SHALL list each selected group's frames with thumbnail, file name and an include toggle, all toggled on (A7, amended 2026-12-04).
4. IF fewer than 2 frames of any group are toggled on THEN the system SHALL disable "Next" and show "<group name> needs at least 2 frames" (for example "Group 2 needs at least 2 frames"; group names already read "Group N", amended 2026-12-04 under the AFK delegation).
5. WHEN the user presses "Next" on "Frames" THEN the "Method" step SHALL show transform mode (A2, default Auto), fusion method (A3, default Depth map) and the parameters of the selected fusion method with their defaults (A17), applied to the whole batch.
6. WHEN the user presses "Back" THEN the system SHALL show the previous step with every toggle and choice kept.
7. WHEN the user presses "Start" on "Method" THEN the system SHALL move to "Processing" and, per group, align exactly the frames toggled on and blend those of them not classified `excluded`.
8. WHEN the user closes the wizard before "Processing" THEN the system SHALL write no TIFF and leave the groups unchanged.
9. WHEN processing ends THEN the "Processing" step SHALL show each group's final state (done with its output path, failed with its reason, or cancelled), for each done group its `excluded` and `suspect` frames with their deciding metrics, and a "Close" button.
10. WHEN the user re-includes excluded frames of a done group and confirms THEN the system SHALL re-fuse that group with them, reusing its alignment, and overwrite its output TIFF. Added 2026-12-04 (A7).

**Independent Test**: Drive the core wizard state machine through Frames → Method → Back → Method → Start with one toggle changed and assert the blend receives exactly the toggled-on frames.

---

## Edge Cases

- IF a frame of a group fails to decode during the batch THEN the system SHALL classify it `excluded` with the decoder's message and continue the group.
- IF the `stacked/` directory cannot be created or written THEN the system SHALL mark the group failed with the OS error.
- WHEN a group has frames of different pixel dimensions (manual edit or mixed formats) THEN the system SHALL align them like any other frames.
- IF the directory is changed while a batch runs THEN the system SHALL ask whether to cancel the batch before navigating.

---

## Requirement Traceability

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| BROW-01 | P1: Browse (AC 1, 2) | Tasks | In Tasks |
| BROW-02 | P1: Browse (AC 3) | Tasks | In Tasks |
| BROW-03 | P1: Browse (AC 4, 5, 6) | Tasks | In Tasks |
| GRP-01 | P1: Group automatically (AC 1, 2, 3, 4) | Tasks | In Tasks |
| GRP-02 | P1: Group automatically (AC 5, 6) | Tasks | In Tasks |
| EDIT-01 | P1: Edit groups (AC 1-6) | Tasks | In Tasks |
| STK-01 | P1: Focus-stack (AC 1, 2, 10, 11, 12, 13) | Tasks | In Tasks |
| STK-02 | P1: Focus-stack (AC 6, 7, 16, 17) alignment | Tasks | In Tasks |
| STK-03 | P1: Focus-stack (AC 5, 8, 9, 14, 15) fusion | Tasks | In Tasks |
| STK-04 | P1: Focus-stack (AC 3, 4) export | Tasks | In Tasks |
| RAW-01 | A1 / AD-001 decode parameters, A5 non-RAW encoding | Tasks | In Tasks |
| OUT-01 | P1: Exclude frames (AC 1-7) | Tasks | In Tasks |
| WIZ-01 | P1: Stacking wizard (AC 1-10) | Tasks | In Tasks |

**Coverage:** 13 total, 13 mapped to tasks, 0 unmapped (task and check IDs per requirement: `tasks.md` "Requirement Coverage")

---

## Sources

- `.specs/research/focus-stacking-research.md` - algorithms, LibRaw default facts, library choices, thresholds.
- `.specs/features/focus-stacker/context.md` - the user's answers to the gray areas.
- https://github.com/vkeslarek/chromors - the user's project; FFI bindings to copy (bindgen + pkg-config for libvips and LibRaw).

---

## Success Criteria

- [ ] On the user's sample directory, "Group Automatically" plus at most a few manual moves yields the correct brackets.
- [ ] Every group of `image_tests` stacks on this 7.8 GB machine without running out of memory.
- [ ] Output TIFFs open in common editors as 16-bit RGB with correct colours.
