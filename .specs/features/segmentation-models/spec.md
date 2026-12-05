# Segmentation Models Specification

**Status**: Draft. The user's answers of 2026-12-04 are folded in (`context.md`, rounds 1 to 3: D1-D10). Q5 is closed: person parsing uses MediaPipe Multiclass + EfficientViT-SAM xl1 prompts + ViTMatte-B guided. Still open, for the user to confirm at spec approval: the author's recommendations Q6, Q8-Q13 and the new Q14-Q17.
**Priority**: low (D9). The whole feature runs after `ui-design-system` and `packaging`, which close the v1 prototype. No task of this feature starts before both are done.
**Feature directory**: `segmentation-models` (chosen over `segmentation`: the feature is the model runtime and its bundle, not a selection screen)

## Problem Statement

The user tested promptable object selection (EfficientViT-SAM, SAM 2.1), matting (ViTMatte, BiRefNet), human parsing (Sapiens2, MediaPipe Selfie Multiclass, MediaPipe Face Landmarker) in Python under `~/Git/models/` and chose a pipeline. The app cannot run any of it: `stacker-core` has no inference runtime (AD-003) and runs on the CPU only (AD-006). The user wants these models inside the core library, run on demand on the CPU or the GPU, with the host app able to hand over its own wgpu context, and with every model packed in one precompiled file that ships with the app and is only opened at runtime. The user also wants the app to find and count the people in a photo, to suggest one mask per person, and then to split a chosen person into editable regions (skin, eyebrows, hair, mouth...).

User request, 2026-12-04: "Ok o outro que segmenta partes de pessoas é útil ter também... Faz assim: eu quero ter esses modelos rodando nele como se fosse uma parte da biblioteca core, onde pode rodar sob demanda com CPU ou GPU. Se for possível passar context wgpu, melhor. Se puder deixar os models em um arquivo bonitão, pré compilado para shippar e só abrir no runtime. Escreve essa feature para mim? Vai até spec"

## Goals

- [ ] Priority low (D9): this feature is built only after `ui-design-system` and `packaging` close the v1 prototype.
- [ ] A host (the future UI, a test, another app) opens one model bundle file, encodes a photo once and gets a full-resolution mask for each point/box prompt, through `stacker_core::api` only.
- [ ] A mask refines into a full-resolution alpha matte (ViTMatte crop at ≤ 1024 px + guided-filter upsampling).
- [ ] The core finds and counts the people in a photo (facing the camera, in profile, from behind, cut by the frame) and gives one mask per person, to suggest masks to the user.
- [ ] A chosen person parses into named regions: hair, body skin, face, clothes, others (MediaPipe Multiclass refined by xl1 prompts) and face oval, face skin, eyes, irises, eyebrows, lips (MediaPipe Face Landmarker), each finished by ViTMatte-B guided.
- [ ] Every model runs on the CPU (the reference) and on a GPU through wgpu, including a `wgpu::Device`/`Queue` the host created; GPU results match the CPU within the tolerances of DEV-08 to DEV-10 and DEV-13.
- [ ] One bundle file (≈ 1.42 GB fp32) holds every model's weights, manifest, checksums and licence text; it is opened by mmap, and each model is loaded only when first used.
- [ ] The release package carries the bundle as a separate fp32 file next to the executable, never inside it (D1, D2); on Linux the package is a tar.gz holding one folder (D7).
- [ ] Memory follows a soft budget (D10): 3.0 GB by default, settable; the least recently used model is unloaded first; a job still over the budget runs with a warning; only a job the system's available memory cannot hold is refused (RUN-05, RUN-07, RUN-11 to RUN-13).

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| Selection, matte, detection or parts screens, overlays, brushes, the Preferences control for the budget, any UI | User: the UI is a separate future feature ("Vai até spec" for the core) |
| Text prompts, automatic "segment everything", video/tracking of SAM 2 | Not requested; the experiments used point and box prompts on stills |
| Iterative refinement with a previous mask as decoder input (`mask_input`) | Not requested; a later addition to SEL |
| Training or fine-tuning | Inference only |
| Downloading models from inside the app (network code) | D1, user: "No pacote mas fora do binário" |
| Embedding the weights in the executable | D1, user: "No pacote mas fora do binário" |
| fp16 or int8 weights | D2, user: "fp32" |
| Sapiens2-seg-0.4B body-part parsing | Q5 closed: the user chose the Multiclass + xl1 pipeline ("multiclass + evit sam xl1 prompts é MUITOOO melhor. Segue essa please"). Sapiens2 would add 1.63 GB to the bundle and costs 23.6 s and 3.4 GB per parse, and its licence brings use restrictions (§1.b.vi), audit and deletion (§1.c) and terms Meta may change (§8) that nothing else in the bundle carries. Removed by the orchestrator under the AFK rule (Q17) |
| HQ-SAM, EfficientViT-SAM l0-xl0, SAM 2.1 tiny/base/large, ViTMatte-small, BiRefNet variants, PyMatting | Not chosen by the user (`selection-model-choice` memory, results summaries); BiRefNet was the alternative; D4 chose ViTMatte-base |
| MediaPipe Face Blendshapes model (inside `face_landmarker.task`) | Expressions are not regions; only the face detector and the landmark model ship |
| Classes beyond the Multiclass five and the landmark regions: beard, moustache, ears, neck, teeth, left/right arms and hands, upper/lower clothing | No chosen model separates them (`person_mediapipe_vitmatte/summary.md` §2-3); the user can still select them with SEL prompts |
| Face regions for a face the Face Landmarker does not find (profile, from behind, very small) | The landmarker found frontal faces only in the test (§3); the coarse regions still cover hair, face and skin (PRS-08) |
| Object classes other than `person` from the detector; face recognition, identity, re-identification, tracking | The detector exists to suggest masks per person (D8); identity is a use the MediaPipe model cards put out of scope |
| Tiling the image for very small people in large photos | "nem precisa ser algo SUPER sofisticado"; recorded as R3 |
| MediaPipe Pose Landmarker as the person detector | Its detector is a face detector used "as a proxy for a person detector" and assumes the head is visible (BlazePose paper), so it misses people from behind and people cropped at the head |
| Ultralytics YOLO detectors | AGPL-3.0, and Ultralytics states trained models are AGPL too |
| Using the models in focus stacking (alignment, outliers, fusion) | AD-003 keeps the stacking pipeline classical |
| Persisting the model choice or the memory budget across app runs | Preferences are session-only today (`api::Command` "Preferences (session only)", AD-016); persistence belongs to the UI feature |
| CUDA, DirectML, Metal, ROCm execution | wgpu covers the user's RTX 4050 and Intel iGPU (AD-006); macOS is out (AD-020) |
| Exporting or converting the source models inside the Rust tool | Export (PyTorch → ONNX) and conversion (TFLite → ONNX) are one-time developer steps with Python scripts (A15); the Rust tool starts from ONNX |

---

## Assumptions & Open Questions

Not legal advice: the licence reasoning is the author's reading, recorded for the user to check.

| # | Assumption / decision | Chosen default | Rationale | Confirmed? |
| - | --------------------- | -------------- | --------- | ---------- |
| D1 | Shipping the bundle | Inside the release package as a separate file next to the executable: the Linux artifact is a tar.gz holding one folder with the executable and the bundle (D7), the Windows zip holds `focus-stacker.exe` + the bundle. Not embedded, not downloaded | User answer | y - user: "No pacote mas fora do binário." |
| D2 | Stored precision | fp32 for every model (≈ 1.42 GB bundle, see Research Notes); CPU reads tensors zero-copy from the mapping (BND-06); GPU computes in fp32. The Face Landmarker's fp16 weights are widened to fp32 when the bundle is built | User answer | y - user: "fp32" |
| D3 | Selector models | Both: EfficientViT-SAM xl1 = `Quality` (default), SAM 2.1 small = `Fast`, chosen by a setting (SEL-06) | User answer | y - user: "Os dois" |
| D4 | Matte model | ViTMatte-base composition-1k. The Composition-1k dataset concern (Adobe, terms understood as research-only, unverified) is known and accepted because the app is never sold and stays LGPL; re-open if that ever changes | User answer | y - user: "ViTMatte por favor." and "Não, de jeito algum, será LGPL sempre." |
| D5 | GPU scope | CPU and GPU both in this feature; the CPU path is the reference the tests compare against, GPU results match within A7 | User answer | y - user: "GPU + CPU nesta feature" |
| D6 | Commercial use | Never; the app stays LGPL-3.0-or-later (AD-018) | User answer to "will the app ever be sold?" | y - user: "Não, de jeito algum, será LGPL sempre." |
| D7 | Amendment of AD-020 / PKG-16 | The Linux release stops being a single executable file: it becomes `dist/focus-stacker-<version>-linux-x86_64.tar.gz` holding one folder `focus-stacker-<version>/` with the executable and the bundle (SHIP-01); the executable itself stays one static file | Consequence of D1; recorded as AD-025 on approval (Q11) | y - user: "D7: Um tar, melhor!" |
| D8 | Person detection and counting (new story) | Detect and count people to suggest masks; must find people facing the camera, in profile, from behind and cut by the frame; a face detector alone is not enough; each person's box becomes an xl1 box prompt (one mask per person); parsing then runs on a chosen person | User answer, round 2 | y - user: "O contador de pessoas é legal para sugerir ao usuário quais máscaras ele vai querer, nem precisa ser algo SUPER sofisticado mas tem que encaixar pessoas de frente, de lado, cortado, etc..." |
| D9 | Priority | Low: the feature runs after `ui-design-system` and `packaging` | User answer, round 2 | y - user: "Prioridade: essa é prioridade baixa... Primeiro UI + packing para fechar o protótipo v1." |
| D10 | Memory limit | Soft budget, replacing the hard refusal: 3.0 GB default, settable in Preferences; unload LRU first; run with a warning when still over; refuse only when available memory cannot hold the job (RUN-05, RUN-07, RUN-11 to RUN-13) | User answer, round 2 | y - user: "Memória: Ok mas não deixaria tão hard assim o limite" |
| D11 | Person parsing pipeline (Q5 closed) | MediaPipe Selfie Multiclass for the coarse classes; each class refined by xl1 prompted with its box + interior points; ViTMatte-B guided finishes each region (PRS-01 to PRS-15) | User answer, round 3, after `person_mediapipe_vitmatte/` | y - user: "multiclass + evit sam xl1 prompts é MUITOOO melhor. Segue essa please." |
| A1 | Where the API lives | A new module `stacker_core::models` (engine, bundle reader, pipelines), exposed through `stacker_core::api` re-exports only | AD-007/AD-008: the UI touches `api` only | n |
| A2 | Image input | The core's existing RGB image buffers (8- or 16-bit, as decoded by `io`), width and height each ≥ 64 px, pixel count ≤ 64 MP | The test photos are 3072x4096 and 6020x3975 (24 MP); the guided filter works at full resolution | n |
| A3 | Prompt limits | 1 to 32 points (positive or negative) and at most one box per decode; coordinates in full-image pixels | The experiments used up to 12 points and one box | n |
| A4 | Mask output | Binary `u8` mask (0/255) at the full image size, from the decoder's low-res logits upsampled bilinearly and thresholded at logit 0 (SAM convention) | Matches what the matte step consumes | n |
| A5 | Matte defaults (selection masks and coarse parsing regions) | Trimap unknown band = erode/dilate of 2.5% of the object size (the mask's longest bounding-box side at the matting size), settable 0.5%-5%; crop = dilated-mask bounding box + 10% margin; ViTMatte input long side = min(crop long side, 1024) rounded to a multiple of 32; guided filter r = 12 px, eps = 1e-4, full-resolution luma guide | Measured pipeline (`person_all_sam_vitmatte_guided/summary.md`: r=12, eps=1e-4, 1024 px peak 2.5 GB; `person_mediapipe_vitmatte/summary.md`: 2.5% band for every class) | n |
| A6 | Parsing input | The parse region is the whole image, or a detected person's box expanded by 10% per side and clipped to the image (DET-07). Multiclass runs on the region resized to 256x256; its six confidence maps are upsampled bilinearly to the region size and smoothed (Gaussian σ = 1.5 px at the region size); each pixel takes the class of highest confidence. xl1 prompts per class: the bounding box of the class's connected components after dropping those under 0.3% of the region's area, plus 4 positive points (the distance-transform maximum and 3 interior points from a sampler seeded with a fixed constant, so results repeat). The Face Landmarker runs on the region with up to 5 faces and keeps the face with the largest box | `person_mediapipe_vitmatte/summary.md` §1 and "Bonus" (box + 4 points, specks < 0.3% dropped) | n |
| A7 | CPU/GPU tolerances | Mask IoU ≥ 0.99; alpha mean absolute difference ≤ 0.005 and max ≤ 0.05; coarse-label agreement ≥ 99.0% of pixels; detection: same count and box IoU ≥ 0.98 | fp32 vs GPU reduction order differences flip only border pixels | n |
| A8 | Conversion tolerance (Rust CPU vs the original PyTorch or MediaPipe output) | Same thresholds as A7, checked by each model's test vector (BND-12) | Proves the export/conversion and the Rust graph, not only CPU-vs-GPU | n |
| A9 | Memory budget (soft, D10) | Default 3.0 GB; settable from 0.5 GB up to the machine's physical memory. The estimate of a job is its working buffers plus the weights of the models it needs that are not loaded yet; on the CPU, mapped weight pages of loaded models count toward the budget. Over the budget after LRU unloading → run with `MemoryWarning`. Refusal (`OutOfMemory`) only when the estimate exceeds the OS's available memory (`MemAvailable` on Linux, `ullAvailPhys` on Windows) read at the job's start | User: "não deixaria tão hard assim o limite"; Rust aborts on allocation failure, so refusing what the system cannot hold before allocating is the only safe OOM path on the CPU | n |
| A10 | Cancellation granularity | Checked between graph blocks, tiles and pipeline stages; a cancel returns within 1 s on the user's CPU | A burn/ONNX kernel cannot be interrupted mid-op; xl1's encoder blocks take about 0.1 s each (3.4 s total) | n |
| A11 | Concurrency | One worker per engine runs operations in FIFO order; results and progress go through the existing `jobs::Inbox` + waker pattern | Matches `jobs.rs` and `api::Stacker::pump`; two encoders at once would break the 3 GB target | n |
| A12 | Performance targets (CPU, user's machine, 6 threads) | First mask on a new image ≤ 6 s (xl1) / ≤ 4 s (SAM 2.1 small); each further mask ≤ 0.5 s; matte ≤ 12 s; person detection ≤ 2 s; parse regions of one person (Multiclass, xl1 decodes on an encoded image, Face Landmarker) ≤ 3 s; each region's alpha ≤ 10 s | PyTorch measured 3.4 s / 1.8 s encoders, 20-80 ms decoders, 6.6 + 0.8 s matte; Multiclass 0.22 s; Face Landmarker 0.02 s; per-class matte 5.3-7.6 s; D-FINE-N speed on the CPU is unmeasured; burn's CPU speed on these graphs is unverified (R1) | n |
| A13 | Bundle file name and extension | `focus-stacker-models-<bundle-version>.fsmodels` | Distinct, versioned, searchable | n |
| A14 | Bundle search order when the host gives no path | 1) `FOCUS_STACKER_MODELS` (a file path); 2) beside the executable (where D1 puts it); 3) `$XDG_DATA_HOME/focus-stacker/models/` (else `~/.local/share/...`) on Linux, `%LOCALAPPDATA%\focus-stacker\models\` on Windows | Q9 recommendation; D1 makes "beside the executable" the normal case; mirrors PKG-03's cache-dir rule | n |
| A15 | Export and conversion to ONNX | Developer-only Python scripts in `tools/models/` (not run by the app or the build): SAM 2.1 small and D-FINE-N are exported with their own code (D-FINE: `tools/deployment/export_onnx.py`); the three MediaPipe graphs (`selfie_multiclass_256x256.tflite`, and `face_detector.tflite` + `face_landmarks_detector.tflite` from `face_landmarker.task`) are converted with `tf2onnx --tflite`, then constant-folded so the fp16 weights become fp32 initializers; EfficientViT xl1 uses the existing ONNX files. The MediaPipe graph steps that are not in the TFLite files (face anchors decoding, non-max suppression, face crop rotation, landmark projection, Multiclass resize) are written in Rust in the core | `~/Git/models/sam/efficientvit-sam/onnx/` exists; SAM 2.1 ships as `.pt`; TFLite op findings in R1 | n |
| A16 | stacker-core build | Building `stacker-core` needs no model file and no network: the Rust graph code generated from ONNX is committed; only the bundle holds weights | Keeps `cargo build`/`cargo test` self-contained (AD-005 spirit) and the static release builds unchanged (AD-019) | n |
| A17 | Tests that need the bundle | Behind a cargo feature `models-data`, finding the bundle through `FOCUS_STACKER_MODELS`; they fail when it is missing, run with `--test-threads=1` under the heavy-job lock | Same rule as AD-005 for `image_tests/` | n |
| A18 | Detection reference set | At least four photos with hand-drawn person boxes, kept with the model test vectors (outside `image_tests/`): one person facing the camera, one in profile, one from behind, one cut by the frame edge; the person photo of `person_all_sam_vitmatte_guided` is the facing one | D8's four cases, each needs a test | n |
| A19 | Matte defaults for landmark regions | Unknown band 1% of the object size; ViTMatte runs on a native-resolution crop around the region (no downscale while the crop's long side ≤ 1024 px); guide = crop luma | Measured (`person_mediapipe_vitmatte/summary.md` §3: eyes 577x338, lips 325x228, face 669x696 crops; 0.5-2.7 s) | n |
| A20 | Detector input and threshold | D-FINE-N (Q14) on the whole image letterboxed to 640x640; score threshold 0.5, settable 0.1-0.9; boxes overlapping another higher-scored box at IoU > 0.7 are dropped | D-FINE is NMS-free, but the drop rule makes DET-03 hold for every detector; 0.5 is the common DETR display threshold | n |
| R1 | Risk: burn's ONNX import coverage and CPU speed for the nine graphs (xl1 encoder/decoder, SAM 2.1 small encoder/decoder, ViTMatte-B, Multiclass, face detector, face landmarks, D-FINE-N), and the TFLite → ONNX conversion of the three MediaPipe graphs | A Design spike, before any task: (1) convert the three TFLite graphs with `tf2onnx --tflite` and compare each ONNX output with MediaPipe's Python output on the person photo (A8); (2) import all nine ONNX graphs with burn-onnx; (3) time xl1's encoder on the CPU. Fallback for the runtime: Q6 option B. Fallback for a MediaPipe graph tf2onnx cannot convert: write its graph by hand in burn (each is under 200 ops of Conv/DepthwiseConv/Add/Mul/PReLU/Resize kinds) and load the TFLite weights in the bundle tool | burn-onnx's model checks list no SAM, Hiera, matting or DETR model. TFLite finding (checked 2026-12-04 by reading the op tables of the local files, no model run): the three graphs use only built-in TFLite ops, no `CUSTOM` op - Multiclass: CONV_2D 67, DEPTHWISE_CONV_2D 18, ADD 25, RESHAPE 20, TRANSPOSE 8, MUL 18, SOFTMAX 6, SUM 6, RESIZE_BILINEAR 3, RESIZE_NEAREST_NEIGHBOR 3, TRANSPOSE_CONV 1; face detector: DEQUANTIZE 74, CONV_2D 21, RELU 17, DEPTHWISE_CONV_2D 16, ADD 16, PAD 11, MAX_POOL_2D 3, RESHAPE 4, CONCATENATION 2; face landmarks: DEQUANTIZE 251, CONV_2D 72, PRELU 69, DEPTHWISE_CONV_2D 34, ADD 34, MAX_POOL_2D 6, PAD 3, LOGISTIC 1, RESHAPE 1. tf2onnx turns an fp16 `DEQUANTIZE` (no scale) into `Cast`; burn-onnx lists Conv, ConvTranspose, Resize, PRelu, ReduceSum, Softmax, MaxPool, Pad, Cast as supported (Resize modes not stated). The known MediaPipe blocker, the custom op `Convolution2DTransposeBias` (tf2onnx issue #2389), is absent from these files. tflite2onnx is not used: its issues report fp16 unsupported or untested. tf2onnx is seeking maintainers and is tested on TF 2.13-2.15, so the dev script pins its environment | n - spike |
| R2 | Risk: the gpui host exposing its wgpu device | The core accepts an external device (DEV-03); whether `stacker-ui` can obtain gpui's is the UI feature's problem. On Windows gpui renders with Direct3D 11, not wgpu (AD-021), so there the core creates its own device | `Cargo.lock`: `gpui-pre-wgpu 0.3.15` → `wgpu 30.0.2`; public access to its device is unverified | n |
| R3 | Risk: small or far people missed at the detector's 640 px input | Accepted for this feature; tiling is out of scope. The user can still prompt SEL by hand. D-FINE-S (48.5 AP) is the in-licence upgrade if recall disappoints | "nem precisa ser algo SUPER sofisticado"; a 24 MP photo downscaled to 640 px makes a 150 px-tall person about 16 px | n |

**Open questions.** The user answered Q1-Q5 and Q7 (rows D1-D11, `context.md`). What remains is the author's recommendations, each to accept or override in a word at spec approval:

- **Q5 - closed.** The user chose MediaPipe Multiclass + xl1 prompts + ViTMatte-B guided (D11). Sapiens2 left the feature (Out of Scope, Q17).
- **Q6 - Runtime (recommendation).** Now that GPU is in scope (D5) and sharing the host's wgpu context is wanted:
  - (a) burn 0.22, recommended. It is the only option that takes the host's `wgpu::Device` and `Queue` (`WgpuSetup` + `init_device`), and it is on wgpu 30, the same major as gpui. It is one runtime for the CPU (`flex`/`ndarray`) and the GPU (`wgpu`). The graph is compiled to Rust code ahead of time, which is the "pré compilado". It is pure Rust, so static and mingw builds are expected to work. The MediaPipe TFLite graphs enter through a one-time `tf2onnx` conversion (A15, R1). Risk R1 needs a spike before the tasks.
  - (b) ort: the best CPU runtime, but its GPU paths (CUDA, DirectML, and WebGPU on Dawn) cannot use a wgpu context, and a static mingw build of ONNX Runtime is an unverified vendor job.
  - (c) burn for the GPU and ort for the CPU: two runtimes, and the parity tests would compare across runtimes. This is the fallback only if R1 shows burn's CPU is too slow.
- **Q8 - Bundle size cap (recommendation).** 2.0 GB. The fp32 set is about 1.42 GB now that Sapiens2 is out (Research Notes). No member reaches zip64's 4 GiB.
- **Q9 - Runtime location (recommendation).** The A14 search order, with "beside the executable" as the shipped case (D1).
- **Q10 - Bundle tool (recommendation).** A separate developer binary in a new workspace crate `model-bundler` (`publish = false`), never shipped. This amends AD-007 from three crates to four. The alternative is a `[[bin]]` of `stacker-core` behind a feature.
- **Q11 - Decision records (recommendation).** On approval, record three decisions:
  - AD-023: a neural runtime and a model bundle in the core, beside AD-003's classical stacking.
  - AD-024: amends AD-006. The GPU is allowed for the model runtime (D5), and stacking stays on the CPU.
  - AD-025: amends AD-020 and PKG-16. The Linux release becomes `focus-stacker-<version>-linux-x86_64.tar.gz`, a tar.gz holding one folder with the executable and the bundle (D7, SHIP-01).
- **Q12 - Licence notices (recommendation).** Every release ships the bundle (D1), so every model's licence text and NOTICE (Apache-2.0 for xl1, SAM 2.1, ViTMatte, MediaPipe Multiclass, MediaPipe Face Landmarker and D-FINE-N) joins PKG-31's notices (SHIP-02). With Sapiens2 out, no model in the bundle carries use restrictions beyond its licence.
- **Q13 - Composition-1k note (recommendation).** Record D4's accepted risk in README's licence section in one sentence. If the app's licensing or commercial status ever changes, the matte model is re-decided.
- **Q14 - Person detector (recommendation, new).** D-FINE-N trained on COCO only (`ustc-community/dfine-nano-coco`):
  - Licence: Apache-2.0 for the code (github.com/Peterande/D-FINE) and for the weights (model card `license: apache-2.0`). The README warns that the Objects365 checkpoints (`*_obj365`, `*_obj2coco`) "may be subject to the Objects365 dataset terms"; the COCO-only checkpoint avoids them. COCO's annotations are CC BY 4.0 and its images keep their Flickr owners' licences; no authority settles what that means for trained weights, and the industry uses COCO weights under the publisher's licence (not legal advice).
  - Fit: 3.8M parameters, 15.3 MB fp32, 42.8 COCO AP, NMS-free; the COCO `person` class covers people in profile, from behind and cut by the frame. Its deformable attention exports as GridSample/TopK/GatherElements, all listed as supported by burn-onnx (unverified on this graph, R1).
  - Alternatives: RT-DETR-R18 / RT-DETRv2-S (Apache-2.0 code and weights, 20M params, ≈ 80 MB, 46.5-48.1 AP: five times larger for little gain); D-FINE-S (same licence, 10.4M, 41.5 MB, 48.5 AP: the upgrade if recall disappoints, R3); MediaPipe Object Detector EfficientDet-Lite0 (Apache-2.0, 13.8 MB fp32, a TFLite graph needing conversion, 320 px input, COCO AP about 25, unverified: the fallback if burn cannot import D-FINE). Rejected: MediaPipe Pose Landmarker (face-anchored detector, misses people from behind) and Ultralytics YOLO (AGPL-3.0).
- **Q15 - SAM vs coarse disagreement (recommendation, new).** When xl1's mask for a class has IoU < 0.80 with the class's coarse mask, the region uses the coarse mask (upsampled and smoothed, A6) instead, and the result marks it `fallback: coarse` (PRS-05). The union was rejected: on face skin, xl1 dropped the beard and leaked onto the neck (IoU 0.65), so the union would keep the neck leak; the coarse mask keeps the class's meaning, and ViTMatte-B guided repairs its edge. 0.80 keeps xl1 for every other class measured (person 0.99, clothes 0.94, hair 0.92, body skin 0.86).
- **Q16 - Region alpha on demand (recommendation, new).** A parse returns every region's binary mask at once (≈ 3 s, A12); the ViTMatte-B guided alpha of a region is computed the first time the host asks for it and kept with the parse result (PRS-10). Computing all fourteen alphas up front would take about 45 s (five coarse regions at 5-7 s each, nine landmark regions at 0.5-2.7 s each) on the CPU before the user picks one.
- **Q17 - Orchestrator decisions to confirm (new).** Made under the AFK rule after the user's round-3 answer: (a) Sapiens2 leaves the bundle, the requirements and the licence notes; (b) the MediaPipe Face Landmarker stays, for eyes, irises, eyebrows and lips, because the user asked for eyebrow and mouth regions and no parsing model separates them.

---

## User Stories

### P1: Model bundle file ⭐ MVP

**User Story**: As the host app, I want to open one precompiled file that holds every model, so that shipping and loading the models is a single file and no conversion happens at runtime.

**Why P1**: Every other story loads its weights from it; the user's "arquivo bonitão, pré compilado para shippar e só abrir no runtime".

**Acceptance Criteria**:

1. BND-01: The bundle SHALL be one file that starts with the 8-byte magic `FSMODEL\0`, then the format version as two little-endian `u16` (major, minor), then the byte length and SHA-256 of a UTF-8 JSON manifest, then the manifest, then the weight data.
2. BND-02: The manifest SHALL list, for each model: id, display name, model version, role (`selector-encoder`, `selector-decoder`, `matte`, `parser`, `face-detector`, `face-landmarker`, `person-detector`), source URL, SPDX licence id or `LicenseRef-<name>`, full licence text, NOTICE text when the source has one, use restrictions text, graph fingerprint, input and output tensor specs (name, dtype, shape), preprocessing constants (input size, mean, std), class names for the parser and the detector, anchor constants for the face detector, and each weight tensor's name, dtype, shape, byte offset and byte length.
3. BND-03: Every weight tensor's byte offset in the file SHALL be a multiple of 4096.
4. BND-04: WHEN the host opens a bundle THEN the core SHALL memory-map the file, read and check only the header and manifest, and load no weight tensor.
5. BND-05: WHEN a model is used for the first time after open THEN the core SHALL check the SHA-256 of that model's weight bytes once, then build its graph from tensors read from the mapping.
6. BND-06: WHILE a model's stored dtype equals the dtype its device computes in, on the CPU, the core SHALL read its tensors from the mapping without copying them.
7. BND-07: IF the magic is wrong, the manifest SHA-256 does not match, the manifest does not parse, or a tensor range lies outside the file THEN open SHALL return `ModelError::CorruptBundle` naming the file and the failed check.
8. BND-08: IF the bundle's format major version differs from the one the core reads THEN open SHALL return `ModelError::IncompatibleBundle` naming both versions; a higher minor version with the same major SHALL open and unknown manifest fields SHALL be ignored.
9. BND-09: WHEN the host asks the open bundle for its licences THEN the core SHALL return, for each model, its id, name, licence id, licence text, NOTICE text and use restrictions as stored in the manifest.
10. BND-10: IF a model's graph fingerprint in the manifest differs from the fingerprint of the graph code compiled into the core THEN using that model SHALL return `ModelError::IncompatibleBundle` naming the model and both fingerprints, and other models SHALL stay usable.
11. BND-11: IF a model's weight SHA-256 does not match at first use THEN that use SHALL return `ModelError::CorruptBundle` naming the model, and the model SHALL not be loaded.
12. BND-12: WHEN the host runs a model's self-test THEN the core SHALL run the reference input stored in the bundle for that model on the chosen device and report pass only if the output matches the stored reference output within A7's tolerances.
13. BND-13: The bundle SHALL be readable on Linux and Windows x86_64 with byte-identical results (little-endian, no platform-dependent fields).

**Independent Test**: Write a small bundle with a tiny test model through the bundle tool, open it, check that no tensor bytes are read before first use, corrupt one byte of a tensor and see `CorruptBundle` for that model only.

---

### P1: Bundle building tool ⭐ MVP

**User Story**: As the developer, I want one command that turns the exported models into the bundle and the matching Rust graph code, so that the bundle and the core never drift apart.

**Why P1**: "Pré compilado" needs a compile step that is repeatable and checked.

**Acceptance Criteria**:

1. TOOL-01: WHEN the tool runs with a bundle recipe (a TOML file listing each model's ONNX source files, id, version, role, licence files and reference vectors) THEN it SHALL write the bundle of BND-01 to BND-03 and print each model's id, stored dtype, size in bytes and SHA-256.
2. TOOL-02: WHEN the tool runs THEN it SHALL also write the Rust graph code generated from each ONNX source into the core's generated-models directory, with the same graph fingerprint it writes into the manifest.
3. TOOL-03: IF a recipe entry lacks a licence text file or a reference vector THEN the tool SHALL name the entry, exit non-zero and write no bundle.
4. TOOL-04: IF a source file's SHA-256 differs from the one pinned in the recipe THEN the tool SHALL name the file, exit non-zero and write no bundle.
5. TOOL-05: The tool SHALL store every floating-point weight tensor as little-endian `f32`, widening `f16` source tensors (the Face Landmarker's) exactly (D2).
6. TOOL-06: WHEN the tool runs twice on the same recipe and sources THEN the two bundles SHALL be byte-identical.
7. TOOL-07: IF the bundle would exceed the recipe's size cap (Q8) THEN the tool SHALL print the size per model, exit non-zero and write no bundle.
8. TOOL-08: WHILE the tool runs it SHALL hold the build lock (`flock` on `$FOCUS_STACKER_BUILD_LOCK`, as PKG-14) and keep its own resident memory under 3.0 GB by streaming tensors to the output.
9. TOOL-09: The release builds of `stacker-core` and `stacker-ui` SHALL compile without the tool, the ONNX sources or the bundle present (A16).

**Independent Test**: Run the tool on a recipe with a tiny ONNX model twice; compare the bundles byte for byte; remove its licence file and see the tool refuse.

---

### P1: Promptable object selection on the CPU ⭐ MVP

**User Story**: As the host app, I want to encode a photo once and then get a mask for each set of points and boxes, so that a user can click objects and see masks almost at once.

**Why P1**: The core use the user tested ("encoder once per image, then each prompt decoded").

**Acceptance Criteria**:

1. SEL-01: WHEN the host asks to encode an image with the selector THEN the core SHALL run the chosen selector's image encoder once and keep the embedding for that image until the image is released or another image is encoded on the same selector.
2. SEL-02: WHEN the host encodes the same image (the same image handle) again on the same selector and model THEN the core SHALL reuse the kept embedding and not run the encoder.
3. SEL-03: WHEN the host decodes a prompt of points (each positive or negative) and an optional box on an encoded image THEN the core SHALL return between 1 and 3 mask candidates sorted by the model's predicted quality score, highest first, each a binary mask at the full image size (A4) with its score.
4. SEL-04: IF a decode is requested before any image is encoded on the selector THEN the core SHALL return `ModelError::NotEncoded`.
5. SEL-05: IF a prompt has no point and no box, more than 32 points, more than one box, a box with zero area, or a coordinate outside the image THEN the core SHALL return `ModelError::InvalidPrompt` naming the rule broken.
6. SEL-06: WHERE the selector model setting is `Quality` the core SHALL use EfficientViT-SAM xl1, and WHERE it is `Fast` the core SHALL use SAM 2.1 small (D3).
7. SEL-07: WHEN the selector model setting changes THEN the core SHALL drop the kept embedding, and the next decode SHALL return `ModelError::NotEncoded` until the image is encoded again.
8. SEL-08: IF the setting names a model the open bundle does not contain THEN encode SHALL return `ModelError::ModelMissing` naming the model id.
9. SEL-09: The default selector model setting SHALL be `Quality`.
10. SEL-10: WHEN SEL-03 runs on the CPU for the reference prompts A, B and C of `person_all_sam_vitmatte_guided/summary.md` THEN each returned best mask SHALL have IoU ≥ 0.98 with the PyTorch mask stored as the model's reference vector.

**Independent Test**: With the bundle, encode the person photo, decode prompts A/B/C, compare with the reference masks; decode again with new points and see no encoder time in the result's timing.

---

### P1: Matte refinement at full resolution ⭐ MVP

**User Story**: As the host app, I want to turn a selection mask into a soft alpha matte at the photo's full resolution, so that hair and soft edges cut out cleanly.

**Why P1**: The user: "o que mais importou foi o matte".

**Acceptance Criteria**:

1. MAT-01: WHEN the host refines a binary mask on an image THEN the core SHALL build a trimap from the mask with the unknown band of A5, run the matte model on the crop of A5 at a long side of at most 1024 px, upsample the alpha to full resolution with the guided filter of A5, and return an `f32` alpha in [0, 1] at the full image size.
2. MAT-02: The returned alpha SHALL be exactly 1.0 on every pixel the trimap marks as known foreground and exactly 0.0 on every pixel it marks as known background.
3. MAT-03: IF the mask is empty or its size differs from the image's THEN refine SHALL return `ModelError::InvalidMask` naming which.
4. MAT-04: WHEN the host sets the unknown band outside 0.5% to 5% THEN the core SHALL clamp it into that range.
5. MAT-05: WHEN MAT-01 runs on the CPU for the reference masks A, B and C THEN the alpha SHALL match the stored reference alpha with mean absolute difference ≤ 0.005 and maximum ≤ 0.05.
6. MAT-06: WHILE a refine runs on the CPU the process's resident memory SHALL rise by at most 3.0 GB over its value before the call.

**Independent Test**: Refine mask A of the person photo; check known regions are 0/1 exactly, the size is 3072x4096, and the reference comparison passes.

---

### P2: Person detection and counting

**User Story**: As the host app, I want to find and count the people in a photo and get one mask per person, so that the app can suggest the masks the user will want.

**Why P2**: The user: "O contador de pessoas é legal para sugerir ao usuário quais máscaras ele vai querer, nem precisa ser algo SUPER sofisticado mas tem que encaixar pessoas de frente, de lado, cortado, etc..." (D8). It builds on selection (P1) and feeds parsing.

**Acceptance Criteria**:

1. DET-01: WHEN the host asks to detect people on an image THEN the core SHALL run the person detector (D-FINE-N, Q14) on the image as in A20 and return the number of people and, for each, an id, a box in full-image pixels clipped to the image, and a score, sorted by score highest first.
2. DET-02: The core SHALL return only detections of the COCO class `person` whose score is at least the detection threshold (default 0.5; values set outside 0.1 to 0.9 are clamped into that range).
3. DET-03: The core SHALL return no two boxes whose IoU exceeds 0.7, keeping the higher-scored one.
4. DET-04: WHEN no detection reaches the threshold THEN the core SHALL return a count of 0 and an empty list, not an error.
5. DET-05: WHEN the host asks for the mask of a detected person THEN the core SHALL encode the image with EfficientViT-SAM xl1 unless it is already encoded with it (SEL-01, SEL-02), decode the person's box alone as a box prompt, and return the best candidate as a binary mask at the full image size.
6. DET-06: WHEN the host asks for the masks of all detected people THEN the core SHALL return one mask per person, in DET-01's order, from a single encode of the image.
7. DET-07: WHEN the host parses a detected person THEN the core SHALL run PRS-01 on that person's box expanded by 10% on each side and clipped to the image, and every region mask SHALL be 0 outside that person's DET-05 mask.
8. DET-08: WHEN DET-01 runs on the CPU on each photo of the detection reference set (A18: facing, profile, from behind, cut by the frame) THEN the count SHALL equal the number of annotated people and each annotated box SHALL be matched by a returned box with IoU ≥ 0.5.
9. DET-09: WHEN DET-01 runs on the CPU on the detector's reference vector THEN the boxes SHALL match the stored PyTorch/ONNX reference with the same count and IoU ≥ 0.98 per box (A8).
10. DET-10: IF the open bundle has no person detector THEN detect SHALL return `ModelError::ModelMissing` naming it.
11. DET-11: IF the host asks for a mask or a parse with a person id that does not come from the latest detection on that image THEN the core SHALL return `ModelError::UnknownPerson` naming the id.

**Independent Test**: Detect on the four reference photos and compare counts and boxes; ask for all masks on a two-person photo and see two masks from one encode.

---

### P2: Person parsing into editable regions

**User Story**: As the host app, I want to split a person into named regions (hair, skin, face, clothes, eyes, eyebrows, lips...), so that a later feature can limit an edit to one region without clicks.

**Why P2**: The user: "Aí no segundo momento, a gnt segmenta a pessoa em regiões para edição, assim consegue selecionar pele, sombrancelha, cabelo, boca, etc... para editar só aquela parte." and "multiclass + evit sam xl1 prompts é MUITOOO melhor. Segue essa please" (D11).

**Acceptance Criteria**:

1. PRS-01: WHEN the host parses an image (whole, or a detected person per DET-07) THEN the core SHALL run MediaPipe Selfie Multiclass on the parse region as in A6 and label each pixel of the region with one of the coarse classes background, hair, body-skin, face, clothes, others (Multiclass classes 0 to 5; Multiclass calls class 3 "face-skin": face, ears and beard).
2. PRS-02: The core SHALL name the regions exactly, in this order: `hair`, `body-skin`, `face`, `clothes`, `others`, `face-oval`, `face-skin`, `left-eye`, `right-eye`, `left-iris`, `right-iris`, `left-eyebrow`, `right-eyebrow`, `lips` (left and right as MediaPipe's `FaceLandmarksConnections` names them).
3. PRS-03: WHEN the coarse step ends THEN, for each coarse class except background that keeps at least one component after A6's speck rule, the core SHALL decode on the image encoded with EfficientViT-SAM xl1 the class's box and 4 positive points of A6, and take the best candidate as the class's refined mask.
4. PRS-04: WHEN a refined mask has IoU ≥ 0.80 with its class's coarse mask THEN the core SHALL use the refined mask as the region's mask.
5. PRS-05: IF a refined mask has IoU < 0.80 with its class's coarse mask THEN the core SHALL use the coarse mask (A6's upsampled and smoothed confidence > 0.5) as the region's mask and mark the region `fallback: coarse` with the IoU (Q15).
6. PRS-06: WHEN the Face Landmarker finds a face in the parse region THEN the core SHALL rasterise at full resolution the filled polygons of `FACE_OVAL`, `LEFT_EYE`, `RIGHT_EYE`, `LEFT_IRIS`, `RIGHT_IRIS`, `LEFT_EYEBROW`, `RIGHT_EYEBROW` (each brow's two polylines joined into one polygon) and the outer ring of `LIPS` (edges 0-19) as the regions `face-oval`, `left-eye`, `right-eye`, `left-iris`, `right-iris`, `left-eyebrow`, `right-eyebrow` and `lips`.
7. PRS-07: The `face-skin` region SHALL be the `face-oval` mask minus the union of the eye, iris, eyebrow and lips masks.
8. PRS-08: IF the Face Landmarker finds no face in the parse region THEN the result SHALL hold no landmark region, SHALL state `no face found`, and SHALL still hold the coarse regions.
9. PRS-09: WHILE the parse region holds more than one face, the core SHALL take the landmark regions from the face with the largest box.
10. PRS-10: WHEN the host asks a parse result for a region's alpha for the first time THEN the core SHALL run MAT-01 on the region's mask with A5's settings for a coarse region or A19's for a landmark region, keep the alpha with the parse result and return it; a later ask for the same region SHALL return the kept alpha without running the matte model (Q16).
11. PRS-11: WHEN the host asks a parse result for a set of region names THEN the core SHALL return a binary mask at the full image size that is 255 exactly where any of those regions' masks is 255.
12. PRS-12: IF a requested region name is not one of PRS-02's names THEN the core SHALL return `ModelError::UnknownClass` naming it.
13. PRS-13: WHEN the host asks a parse result for the regions present THEN the core SHALL return each region with at least one pixel, its pixel share of the parse region, and its `fallback: coarse` mark if any.
14. PRS-14: WHEN PRS-01 to PRS-07 run on the CPU for the reference person photo THEN the coarse labels SHALL agree with the stored MediaPipe Python reference on ≥ 99.0% of pixels, and each region mask SHALL have IoU ≥ 0.98 with its stored reference mask.
15. PRS-15: IF the open bundle lacks Multiclass, the Face Landmarker's models or EfficientViT-SAM xl1 THEN parse SHALL return `ModelError::ModelMissing` naming each missing model.

**Independent Test**: Parse the reference person photo; see `face` marked `fallback: coarse` (its xl1 IoU was 0.65) and the other coarse regions refined; ask for `face-skin` and check it has holes at the eyes, brows and lips; ask the `hair` alpha twice and see the matte model run once.

---

### P1: Jobs, progress, cancel and memory ⭐ MVP

**User Story**: As the host app, I want every model operation to run off my thread, report progress, stop on request and stay inside a soft memory budget, so that the app stays responsive and the 7.8 GB machine never swaps to a halt.

**Why P1**: Encoders take seconds and gigabytes; the user's machine froze under parallel heavy jobs (machine-load memory). The user: "não deixaria tão hard assim o limite" (D10).

**Acceptance Criteria**:

1. RUN-01: WHEN the host starts an encode, decode, refine, detect, parse, region alpha, self-test or model load THEN the call SHALL return at once with a job id, and the result SHALL arrive through the engine's inbox, firing the host's waker.
2. RUN-02: WHILE a job runs the core SHALL post progress events with the stage name (`loading`, `encoding`, `decoding`, `detecting`, `parsing`, `landmarks`, `matting`, `upsampling`) and a fraction that never decreases and ends at 1.0 on success.
3. RUN-03: WHEN the host cancels a running job THEN the job SHALL end with `ModelError::Cancelled` within 1 s on the user's CPU (A10), and the engine SHALL accept the next job.
4. RUN-04: WHEN the host cancels a queued job THEN the job SHALL end with `ModelError::Cancelled` without running.
5. RUN-05: IF a job's estimated peak memory (A9) exceeds the system's available memory read at the job's start, after RUN-07's unloading THEN the core SHALL end the job with `ModelError::OutOfMemory` stating the estimate and the available memory, before allocating its buffers.
6. RUN-06: WHILE jobs are queued on one engine the core SHALL run them one at a time in the order they were started.
7. RUN-07: WHEN a job's estimate plus the memory of the loaded models exceeds the memory budget THEN the core SHALL unload loaded models the job does not need, least recently used first, one at a time, until the total fits the budget or no such model is left.
8. RUN-08: WHEN the host unloads a model THEN the core SHALL free its weights and any embedding computed with it, and the next use SHALL load it again.
9. RUN-09: WHEN a job ends THEN its result SHALL state the device that ran it and its elapsed time in milliseconds.
10. RUN-10: WHEN the engine is dropped THEN running jobs SHALL be cancelled, and the bundle mapping and every model SHALL be released before the drop returns.
11. RUN-11: IF after RUN-07 a job's estimate plus the loaded models' memory still exceeds the memory budget but the estimate fits the available memory THEN the core SHALL run the job and post a `MemoryWarning` event stating the estimate and the budget before the job's first stage.
12. RUN-12: The default memory budget SHALL be 3.0 GB.
13. RUN-13: WHEN the host sets the memory budget (the Preferences value) THEN the core SHALL apply it from the next job started, clamping a value below 0.5 GB or above the machine's physical memory into that range.

**Independent Test**: Start an encode, cancel it at 50%, and see `Cancelled` within 1 s; set the budget to 0.5 GB with two models loaded and see them unloaded, then the job run with a `MemoryWarning`; fake an available memory below the estimate and see `OutOfMemory` before any allocation.

---

### P1: GPU execution through wgpu ⭐ MVP

**User Story**: As the host app, I want to run the same models on the GPU, on a device I already created or one the core creates, so that selection and matting are fast and share the app's GPU context.

**Why P1**: The user: "pode rodar sob demanda com CPU ou GPU. Se for possível passar context wgpu, melhor." and "GPU + CPU nesta feature" (D5). The CPU stays the reference the GPU is compared against.

**Acceptance Criteria**:

1. DEV-01: WHEN the host creates an engine with device `Cpu` THEN every job SHALL run on the CPU.
2. DEV-02: WHEN the host creates an engine with device `Gpu` and no context THEN the core SHALL create its own wgpu instance, adapter, device and queue, preferring a discrete GPU.
3. DEV-03: WHEN the host creates an engine with device `Gpu` and an external wgpu context (instance, adapter, device and queue created by the host, wgpu 30) THEN every job SHALL run on that device and queue, and the core SHALL create no other wgpu device.
4. DEV-04: WHEN the host creates an engine with device `Auto` THEN the core SHALL use DEV-02's GPU if an adapter exists and the CPU otherwise, and SHALL report which it chose.
5. DEV-05: IF device `Gpu` is requested without a context and no wgpu adapter exists THEN engine creation SHALL return `ModelError::GpuUnavailable`.
6. DEV-06: IF an external or created device lacks a feature or limit a model needs THEN engine creation SHALL return `ModelError::GpuUnsupported` naming each missing feature or limit.
7. DEV-07: IF a GPU allocation fails during a job THEN the job SHALL end with `ModelError::OutOfMemory` naming the GPU, the engine SHALL stay usable, and the core SHALL not retry on the CPU by itself.
8. DEV-08: WHEN a selector decode runs on the GPU and on the CPU with the same image and prompt THEN the GPU's best mask SHALL have IoU ≥ 0.99 with the CPU's.
9. DEV-09: WHEN a refine runs on the GPU and on the CPU with the same image and mask THEN the alphas SHALL differ by a mean absolute value ≤ 0.005 and a maximum ≤ 0.05.
10. DEV-10: WHEN a parse runs on the GPU and on the CPU with the same image THEN the coarse labels SHALL agree on ≥ 99.0% of pixels and each region mask SHALL have IoU ≥ 0.99 with the CPU's.
11. DEV-11: IF the wgpu device is lost during a job THEN the job SHALL end with `ModelError::GpuLost`, and every later job on that engine SHALL end with `ModelError::GpuLost` until the host creates a new engine.
12. DEV-12: WHILE a job runs on an external device, the core SHALL submit work only to the host's queue it was given and SHALL not hold the queue between its own submissions.
13. DEV-13: WHEN a detection runs on the GPU and on the CPU with the same image THEN both SHALL return the same number of people and each GPU box SHALL have IoU ≥ 0.98 with the CPU box of the same rank.

**Independent Test**: Create a wgpu device in a test, pass it in, run decode/refine/detect/parse, compare with the CPU results; count adapters' devices requested by the core (zero).

---

### P1: Bundle in the release ⭐ MVP

**User Story**: As the developer, I want the release to produce the bundle as a file beside the app with its licences in the notices, so that users get the models with the app (D1).

**Why P1**: "pré compilado para shippar"; user: "No pacote mas fora do binário." (D1).

**Acceptance Criteria**:

1. SHIP-01: WHEN `packaging/package-linux.sh` runs THEN it SHALL produce `dist/focus-stacker-<version>-linux-x86_64.tar.gz` holding one folder `focus-stacker-<version>` with the executable `focus-stacker` and `focus-stacker-models-<bundle-version>.fsmodels` side by side (D1, D7).
2. SHIP-02: `focus-stacker --licenses` SHALL print each model's licence text, NOTICE and use restrictions from BND-09, and the Windows zip's `LICENSES/` SHALL hold them as files.
3. SHIP-03: WHEN the app starts without a bundle found by A14 THEN the core SHALL report `ModelError::ModelsMissing` listing the paths searched, and every non-model feature SHALL work as before.
4. SHIP-04: IF the bundle file exceeds the size cap of Q8 (2.0 GB recommended) THEN the package command SHALL name its size, exit non-zero and leave no artifact in `dist/`.
5. SHIP-05: WHEN `packaging/package-windows.sh` runs THEN the zip's folder SHALL hold `focus-stacker-models-<bundle-version>.fsmodels` next to `focus-stacker.exe`, stored without compression.
6. SHIP-06: IF the bundle file is moved away from a packaged executable and no other A14 location holds one THEN every model operation SHALL return `ModelError::ModelsMissing`, proving the executable carries no weights.

**Independent Test**: List the Linux tarball and the Windows zip: each holds the executable and the `.fsmodels` file side by side; move the bundle away and see `ModelsMissing` while stacking still works; `--licenses` prints the model licences.

---

## Edge Cases

- IF the bundle file is replaced or truncated while an engine has it open THEN the next first-use SHA-256 check (BND-05) SHALL return `CorruptBundle` for that model (on Linux the old mapping stays valid until close; on Windows the open file cannot be replaced).
- IF the bundle path does not exist or cannot be read THEN open SHALL return `ModelError::ModelsMissing` naming the path and the OS error.
- WHEN an image has a side shorter than 64 px or more than 64 MP THEN encode, refine, detect and parse SHALL return `ModelError::InvalidImage` naming the limit (A2).
- IF a detected person's expanded box (DET-07) is shorter than 64 px on a side THEN parse SHALL return `ModelError::InvalidImage` naming the limit.
- WHEN a 16-bit image is encoded THEN the core SHALL convert it to the model's 8-bit-equivalent normalisation (value / 65535 instead of / 255), and the mask SHALL match the 8-bit encode of the same photo with IoU ≥ 0.99.
- WHEN a prompt point lies exactly on the image border (x = width - 1 or y = height - 1) THEN it SHALL be accepted.
- WHEN a person is cut by the frame edge THEN the detector's box SHALL be clipped to the image before it is used as a box prompt.
- WHEN a coarse class has no component left after A6's speck rule THEN the parse result SHALL hold no region for that class and SHALL run no xl1 decode for it.
- WHEN two engines are created on the same bundle THEN both SHALL work, each counting its own loaded models against its own budget.
- IF a job is cancelled during model load THEN the partly built model SHALL be dropped and the next use SHALL load it from the start.
- IF the system's available memory cannot be read THEN the core SHALL skip RUN-05's refusal and apply RUN-07 and RUN-11 only.
- WHEN the host lowers the memory budget while a job runs THEN the running job SHALL finish under the old budget and the next job SHALL use the new one (RUN-13).
- WHEN the budget is below a single job's own estimate and the system can hold it THEN the job SHALL run with a `MemoryWarning` (RUN-11), not end with `OutOfMemory`.

---

## Implicit-requirement dimensions

| Dimension | Where |
| --------- | ----- |
| Input validation & bounds | SEL-05, MAT-03, MAT-04, DET-02, DET-11, PRS-12, RUN-13, edge cases (A2, A3, expanded box) |
| Failure / partial-failure states | BND-07, BND-10, BND-11, RUN-05, RUN-11, DEV-05..07, DEV-11, DET-10, PRS-05, PRS-08, PRS-15, SHIP-03 |
| Idempotency / retry / duplicate handling | SEL-02, TOOL-06, RUN-08, DET-03, DET-06, PRS-10, edge case "cancelled during load" |
| Auth boundaries & rate limits | N/A because the engine is an in-process library with no users or network |
| Concurrency / ordering | RUN-06, RUN-10, DEV-12, edge case "two engines", edge case "budget lowered while a job runs" |
| Data lifecycle / expiry | SEL-01, SEL-07, RUN-07, RUN-08, RUN-10, PRS-10, DET-11 |
| Observability | RUN-02, RUN-09, RUN-11, TOOL-01, PRS-05, PRS-13 |
| External-dependency failure | DEV-05, DEV-06, DEV-07, DEV-11 (GPU driver); BND-07 (file); edge case "available memory unreadable" (OS) |
| State-transition integrity | SEL-04, SEL-07, DEV-11, DET-11 |

---

## Requirement Traceability

PRS-01 to PRS-08 were redefined on 2026-12-04 for the MediaPipe pipeline (D11); their Sapiens2 meaning is retired. No requirement had reached Design, so no task is affected.

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| BND-01 | P1: Model bundle file | - | Pending |
| BND-02 | P1: Model bundle file | - | Pending |
| BND-03 | P1: Model bundle file | - | Pending |
| BND-04 | P1: Model bundle file | - | Pending |
| BND-05 | P1: Model bundle file | - | Pending |
| BND-06 | P1: Model bundle file | - | Pending |
| BND-07 | P1: Model bundle file | - | Pending |
| BND-08 | P1: Model bundle file | - | Pending |
| BND-09 | P1: Model bundle file | - | Pending |
| BND-10 | P1: Model bundle file | - | Pending |
| BND-11 | P1: Model bundle file | - | Pending |
| BND-12 | P1: Model bundle file | - | Pending |
| BND-13 | P1: Model bundle file | - | Pending |
| TOOL-01 | P1: Bundle building tool | - | Pending |
| TOOL-02 | P1: Bundle building tool | - | Pending |
| TOOL-03 | P1: Bundle building tool | - | Pending |
| TOOL-04 | P1: Bundle building tool | - | Pending |
| TOOL-05 | P1: Bundle building tool | - | Pending |
| TOOL-06 | P1: Bundle building tool | - | Pending |
| TOOL-07 | P1: Bundle building tool | - | Pending |
| TOOL-08 | P1: Bundle building tool | - | Pending |
| TOOL-09 | P1: Bundle building tool | - | Pending |
| SEL-01 | P1: Promptable object selection | - | Pending |
| SEL-02 | P1: Promptable object selection | - | Pending |
| SEL-03 | P1: Promptable object selection | - | Pending |
| SEL-04 | P1: Promptable object selection | - | Pending |
| SEL-05 | P1: Promptable object selection | - | Pending |
| SEL-06 | P1: Promptable object selection | - | Pending |
| SEL-07 | P1: Promptable object selection | - | Pending |
| SEL-08 | P1: Promptable object selection | - | Pending |
| SEL-09 | P1: Promptable object selection | - | Pending |
| SEL-10 | P1: Promptable object selection | - | Pending |
| MAT-01 | P1: Matte refinement | - | Pending |
| MAT-02 | P1: Matte refinement | - | Pending |
| MAT-03 | P1: Matte refinement | - | Pending |
| MAT-04 | P1: Matte refinement | - | Pending |
| MAT-05 | P1: Matte refinement | - | Pending |
| MAT-06 | P1: Matte refinement | - | Pending |
| DET-01 | P2: Person detection and counting | - | Pending |
| DET-02 | P2: Person detection and counting | - | Pending |
| DET-03 | P2: Person detection and counting | - | Pending |
| DET-04 | P2: Person detection and counting | - | Pending |
| DET-05 | P2: Person detection and counting | - | Pending |
| DET-06 | P2: Person detection and counting | - | Pending |
| DET-07 | P2: Person detection and counting | - | Pending |
| DET-08 | P2: Person detection and counting | - | Pending |
| DET-09 | P2: Person detection and counting | - | Pending |
| DET-10 | P2: Person detection and counting | - | Pending |
| DET-11 | P2: Person detection and counting | - | Pending |
| PRS-01 | P2: Person parsing into editable regions | - | Pending |
| PRS-02 | P2: Person parsing into editable regions | - | Pending |
| PRS-03 | P2: Person parsing into editable regions | - | Pending |
| PRS-04 | P2: Person parsing into editable regions | - | Pending |
| PRS-05 | P2: Person parsing into editable regions | - | Pending |
| PRS-06 | P2: Person parsing into editable regions | - | Pending |
| PRS-07 | P2: Person parsing into editable regions | - | Pending |
| PRS-08 | P2: Person parsing into editable regions | - | Pending |
| PRS-09 | P2: Person parsing into editable regions | - | Pending |
| PRS-10 | P2: Person parsing into editable regions | - | Pending |
| PRS-11 | P2: Person parsing into editable regions | - | Pending |
| PRS-12 | P2: Person parsing into editable regions | - | Pending |
| PRS-13 | P2: Person parsing into editable regions | - | Pending |
| PRS-14 | P2: Person parsing into editable regions | - | Pending |
| PRS-15 | P2: Person parsing into editable regions | - | Pending |
| RUN-01 | P1: Jobs, progress, cancel and memory | - | Pending |
| RUN-02 | P1: Jobs, progress, cancel and memory | - | Pending |
| RUN-03 | P1: Jobs, progress, cancel and memory | - | Pending |
| RUN-04 | P1: Jobs, progress, cancel and memory | - | Pending |
| RUN-05 | P1: Jobs, progress, cancel and memory | - | Pending |
| RUN-06 | P1: Jobs, progress, cancel and memory | - | Pending |
| RUN-07 | P1: Jobs, progress, cancel and memory | - | Pending |
| RUN-08 | P1: Jobs, progress, cancel and memory | - | Pending |
| RUN-09 | P1: Jobs, progress, cancel and memory | - | Pending |
| RUN-10 | P1: Jobs, progress, cancel and memory | - | Pending |
| RUN-11 | P1: Jobs, progress, cancel and memory | - | Pending |
| RUN-12 | P1: Jobs, progress, cancel and memory | - | Pending |
| RUN-13 | P1: Jobs, progress, cancel and memory | - | Pending |
| DEV-01 | P1: GPU execution through wgpu | - | Pending |
| DEV-02 | P1: GPU execution through wgpu | - | Pending |
| DEV-03 | P1: GPU execution through wgpu | - | Pending |
| DEV-04 | P1: GPU execution through wgpu | - | Pending |
| DEV-05 | P1: GPU execution through wgpu | - | Pending |
| DEV-06 | P1: GPU execution through wgpu | - | Pending |
| DEV-07 | P1: GPU execution through wgpu | - | Pending |
| DEV-08 | P1: GPU execution through wgpu | - | Pending |
| DEV-09 | P1: GPU execution through wgpu | - | Pending |
| DEV-10 | P1: GPU execution through wgpu | - | Pending |
| DEV-11 | P1: GPU execution through wgpu | - | Pending |
| DEV-12 | P1: GPU execution through wgpu | - | Pending |
| DEV-13 | P1: GPU execution through wgpu | - | Pending |
| SHIP-01 | P1: Bundle in the release | - | Pending |
| SHIP-02 | P1: Bundle in the release | - | Pending |
| SHIP-03 | P1: Bundle in the release | - | Pending |
| SHIP-04 | P1: Bundle in the release | - | Pending |
| SHIP-05 | P1: Bundle in the release | - | Pending |
| SHIP-06 | P1: Bundle in the release | - | Pending |

**Coverage:** 96 total (BND 13, TOOL 9, SEL 10, MAT 6, DET 11, PRS 15, RUN 13, DEV 13, SHIP 6), 0 mapped to tasks (spec phase).

---

## Research Notes

### Runtimes (checked 2026-12-04)

| Runtime | CPU | GPU | Takes the host's `wgpu::Device` | ONNX coverage for these graphs | Static + mingw cross-build | Licence | Maturity |
| ------- | --- | --- | ------------------------------- | ------------------------------ | -------------------------- | ------- | -------- |
| **burn 0.22.1** (+ burn-onnx 0.21) | `flex` (pure Rust) or `ndarray`; `cpu` (CubeCL, needs LLVM) | `wgpu` (Vulkan, DX12, Metal), CUDA, ROCm | **Yes**: `WgpuSetup { instance, adapter, device, queue, backend }` + `init_device(setup, options)`, documented as "useful when you want to share a device between CubeCL and other wgpu-dependent libraries"; burn-wgpu 0.22.1 → cubecl-wgpu 0.11 → wgpu 30, the same major as gpui's `wgpu 30.0.2` in `Cargo.lock` | 160 of 201 ONNX ops; ONNX → Rust code + `.bpk` weights at build time; Attention, GridSample, TopK, GatherElements, ConvTranspose, PRelu, Resize, ReduceSum, Cast supported per its table; model checks include CLIP ViT-B/32, Depth-Anything-v2, Depth-Pro, SDXL, but **no SAM, Hiera, matting or DETR model**: unverified for our nine graphs (R1) | Pure Rust (with `flex`/`ndarray` and `wgpu`): expected to cross-build like the rest of the workspace; not tested here | MIT OR Apache-2.0 | Fast-moving pre-1.0; API changes between minors |
| **ort 2.0.0-rc.12** (ONNX Runtime 1.24) | Yes, fastest and most complete | CUDA, TensorRT, DirectML, CoreML, WebGPU EP | **No**: the WebGPU EP runs on Google Dawn; its options (`preferredLayout`, `dawnProcTable`, `dawnBackendType`, `deviceId`, buffer cache modes, ...) take no external device or queue | Full ONNX; loads ONNX at runtime (from memory or file) | Prebuilt binaries for MSVC, not `x86_64-pc-windows-gnu`; static mingw build of ONNX Runtime would be a new vendor job (unverified, MSYS2 packages exist) | MIT (ONNX Runtime), MIT OR Apache-2.0 (ort) | Production-grade runtime; crate is still a release candidate |
| **candle** | Yes (MKL optional) | CUDA, Metal | No wgpu backend found | No general ONNX import (models are hand-written in Rust) | Pure Rust on CPU | MIT OR Apache-2.0 | Mature for LLMs; burn's candle backend is deprecated |
| **tract** 0.23 | Yes, pure Rust, good ONNX coverage, recent attention kernels | Metal/CUDA work in progress (unverified); no wgpu | No | Strong ONNX/NNEF import; transformer support growing | Pure Rust | MIT OR Apache-2.0 | Mature (Sonos) |
| **wonnx** 0.5.1 | No (GPU only) | wgpu | Would be possible, but last release 2023-09-30 | Limited op set | Pure Rust | MIT OR Apache-2.0 | Unmaintained |

### MediaPipe TFLite graphs under burn (checked 2026-12-04)

- No Rust runtime in the table reads TFLite, and burn has no TFLite import. The three graphs reach burn as ONNX, converted once by a developer script (A15).
- `tf2onnx --tflite` converts a `.tflite` file directly (README: `python -m tf2onnx.convert --opset 16 --tflite tflite-file --output model.onnx`); its TFLite handler turns an fp16 `DEQUANTIZE` with no scale into an ONNX `Cast`, which matches the Face Landmarker's fp16 weights. A constant-folding pass then leaves fp32 initializers (D2).
- `tflite2onnx` is not used: its issue tracker reports `Unsupported TFLite OP` errors for several ops and float16 as unsupported or untested.
- The op tables of the local files (read from the flatbuffers, no model run) hold only built-in ops (counts in R1). The MediaPipe custom op `Convolution2DTransposeBias`, which blocks tf2onnx on other MediaPipe segmenters (issue #2389), is absent. Every op maps to an ONNX op that burn-onnx lists as supported; the Resize modes (bilinear, nearest) are the item the spike checks.
- Community ONNX conversions of the Face Mesh V2 landmark model exist (Hugging Face `fernandotonon/QtMeshEditor-facemesh-onnx`, Apache-2.0, numerical parity against `mediapipe` claimed, numbers not shown), which supports feasibility; the bundle still converts from Google's files with pinned SHA-256 (TOOL-04).
- The steps around the graphs - face detector anchors and score decoding, non-max suppression, the rotated 256x256 face crop, projecting landmarks back, Multiclass input resize and output upsampling - are MediaPipe calculators, not graph ops, and are written in Rust (A15).
- Fallback (R1): each MediaPipe graph is small (under 200 ops of convolution, PReLU, add/mul and resize kinds), so a graph tf2onnx cannot convert is written by hand in burn and fed the TFLite weights.

### Person detectors (checked 2026-12-04)

| Detector | Code licence | Weight licence (source) | Size (fp32) | COCO AP | ONNX | Back / profile / cropped |
| -------- | ------------ | ----------------------- | ----------- | ------- | ---- | ------------------------ |
| **D-FINE-N (COCO)**, recommended (Q14) | Apache-2.0 | Apache-2.0 (HF `ustc-community/dfine-nano-coco` card: "License: apache-2.0", trained on COCO); Objects365 checkpoints excluded per the README | 3.8M params, 15.3 MB | 42.8 | Export script in repo; `onnx-community/dfine_n_coco-ONNX` | Yes (COCO `person` covers all poses and truncated people; not measured here) |
| D-FINE-S (COCO) | Apache-2.0 | Apache-2.0 (HF `ustc-community/dfine-small-coco`) | 10.4M, 41.5 MB | 48.5 | As above | Yes |
| RT-DETR-R18 / RT-DETRv2-S | Apache-2.0 | Apache-2.0 (HF `PekingU/rtdetr_v2_r18vd`) | 20M, ≈ 80 MB (from param count) | 46.5 / 48.1 | Repo export; `onnx-community/rtdetr_r18vd` | Yes |
| MediaPipe Object Detector EfficientDet-Lite0 | Apache-2.0 | Apache-2.0 ("Distributed under Apache License, Version 2.0 alongside the MediaPipe release artifacts", HF `litert-community/MediaPipe-ObjectDetector-EfficientDet-Lite0`) | 13.8 MB | ≈ 25 (unverified) | TFLite only (needs tf2onnx) | Yes, but 320 px input misses small people |
| MediaPipe Pose Landmarker (multi-pose) | Apache-2.0 | Apache-2.0 | - | - | TFLite | **No**: face detector as a person-detector proxy, head must be visible (BlazePose paper); multiple people and hidden heads are out of scope on its card |
| Ultralytics YOLO | AGPL-3.0 | AGPL-3.0 (Ultralytics licence page) | - | - | - | Excluded |

DEIM (Apache-2.0 code) gains 0.2-0.5 AP over D-FINE, but its weights are on Google Drive with no stated licence (unverified), so it is not considered.

### What "precompiled" means per runtime

- burn: `burn-onnx` (from `build.rs` or a CLI) turns each ONNX graph into plain Rust (`model.rs`) plus a Burnpack weight file; "no graph runtime, no protobuf at runtime". The graph is compiled into the binary; only weights are data. Burnpack aligns tensors to 256 bytes and supports zero-copy mmap (`from_file(..).zero_copy(true)`) and `from_static`. Our proposal keeps the generated Rust committed (A16) and stores weights in our own bundle, with a graph fingerprint tying the two (BND-10, TOOL-02).
- ort: nothing is compiled ahead; the bundle would carry ONNX files and ONNX Runtime would parse and optimise them at session creation (it can save an optimised ORT-format model, which is still runtime-interpreted).

### Bundle format proposal (BND-01..13)

`focus-stacker-models-<v>.fsmodels`, little-endian: `FSMODEL\0` | `u16 major` `u16 minor` | `u64 manifest_len` | `[u8;32] manifest_sha256` | manifest JSON | zero padding to 4096 | per model, its tensors back to back, each at a 4096-byte boundary. The manifest holds what BND-02 lists plus a SHA-256 per model's byte range. Compared options:

- safetensors + manifest: a well-known per-model format, but its data alignment is only 8 bytes and it has no place for licences, roles or test vectors; we would still need a container around several of them.
- Burnpack: native to burn and zero-copy, but one file per model and tied to burn's versions; the bundle's own layout keeps the runtime swappable (Q6).
- ONNX files in a container (zip/tar): needed only with ort; no zero-copy for the protobuf weights, and 2 GB protobuf limits push large models to external-data files.

### Bundle size (fp32, D2)

| Model | Source file | fp32 in the bundle |
| ----- | ----------- | ------------------ |
| EfficientViT-SAM xl1 encoder + decoder | ONNX | 797 + 16 MB |
| SAM 2.1 hiera small | `.pt` → ONNX | ≈ 185 MB |
| ViTMatte-base composition-1k | safetensors → ONNX | ≈ 387 MB |
| MediaPipe Selfie Multiclass 256x256 | `selfie_multiclass_256x256.tflite`, float32, 16,371,837 B | ≈ 16.4 MB |
| MediaPipe face detector (BlazeFace short range) | `face_detector.tflite` in `face_landmarker.task`, fp16, 229,746 B | ≈ 0.5 MB (fp16 widened) |
| MediaPipe face landmarks (Face Mesh V2, 478 points with irises) | `face_landmarks_detector.tflite` in `face_landmarker.task`, fp16, 2,553,590 B | ≈ 5.1 MB (fp16 widened) |
| D-FINE-N (COCO) | ONNX, 15.3 MB | ≈ 15.3 MB |
| **Total** | | **≈ 1.42 GB** (was ≈ 3.03 GB with Sapiens2's 1.63 GB) |

The Face Blendshapes model (955,312 B) in the same `.task` is not shipped. fp16 would make it ≈ 0.71 GB; D2 chose fp32. burn-onnx 0.21 adds `QuantizeLinear`/`DequantizeLinear`/`QLinearMatMul`; int8 accuracy for these models is unmeasured.

### Licence findings (not legal advice)

| Model | Licence | What shipping it inside an LGPL-3.0-or-later app requires |
| ----- | ------- | --------------------------------------------------------- |
| EfficientViT-SAM xl1 | Apache-2.0 (model card `license: apache-2.0`, mit-han-lab) | Ship the Apache-2.0 text and any NOTICE of the source repo (presence of a NOTICE file unverified); state that the weights were converted (re-packed as fp32). Apache-2.0 is compatible with LGPL-3.0, and the bundle is a separate data file anyway |
| SAM 2.1 hiera small | Apache-2.0 (model card; `sam2-code/LICENSE`); the repo's `cctorch` connected-components code is BSD-3-Clause and is not needed at inference | As above |
| ViTMatte-base composition-1k | Apache-2.0 on the weights (HF model card) | As above, **plus** the dataset concern: trained on Adobe's Deep Image Matting / Composition-1k, which is obtained from the authors under terms commonly described as non-commercial research only. The exact terms were not found online (unverified). Whether weights trained on it inherit the restriction is unsettled. Known and accepted by the user (D4): the app is never sold and stays LGPL (D6) |
| MediaPipe Selfie Multiclass 256x256 | Apache-2.0 (Google model card: "LICENSED UNDER Apache License, Version 2.0"; `~/Git/models/parsing/mediapipe-multiclass/LICENSE-NOTES.md`) | Ship the Apache-2.0 text; state the conversion (TFLite → ONNX → bundle). The card puts surveillance and identity recognition out of scope as intended uses; region editing is neither |
| MediaPipe Face Landmarker (BlazeFace short range + Face Mesh V2) | Apache-2.0 (all bundled Google model cards; `~/Git/models/parsing/mediapipe-face-landmarker/LICENSE-NOTES.md`) | As Multiclass; state that fp16 weights were widened to fp32 |
| D-FINE-N (COCO) | Apache-2.0 code and weights (HF card `license: apache-2.0`); COCO annotations CC BY 4.0, images under their Flickr owners' licences | Ship the Apache-2.0 text and the repo NOTICE if any; use only the COCO-only checkpoint, not `*_obj365`/`*_obj2coco` |
| BiRefNet (alternative) | MIT | Ship the MIT text |

The app stays LGPL-3.0-or-later (AD-018): the bundle is a separate file read at runtime (aggregation), and the generated Rust graph code contains no weights.

## Sources

- User request (quoted in Problem Statement), 2026-12-04; the user's round-2 and round-3 answers quoted in `context.md`; user choice memory `selection-model-choice.md` (EfficientViT-SAM xl1 + ViTMatte-base guided; matte matters most).
- `~/Git/models/results/person_mediapipe_vitmatte/summary.md` (Multiclass 0.22 s / 0.92 GB, Face Landmarker 0.02 s / 0.25 GB, xl1 prompt rule, IoU per class incl. face-skin 0.65, landmark regions and their matte crops), `person_all_sam_vitmatte_guided/summary.md` (timings, RAM, prompts A/B/C, matte parameters), `IMG_9438/summary.md`, `sapiens2/summary.md` (23.6 s, 3368 MB; reason for removal), `person_hqsam_birefnet/summary.md`, `person_hqsam_vitmatte/summary.md`.
- Local model files and licences: `~/Git/models/sam/efficientvit-sam/{README.md,onnx/}`, `~/Git/models/sam/sam2.1-hiera-small/README.md`, `~/Git/models/sam/sam2-code/{LICENSE,LICENSE_cctorch}`, `~/Git/models/matte/vitmatte-base-composition-1k/README.md`, `~/Git/models/matte/BiRefNet/README.md`, `~/Git/models/parsing/mediapipe-multiclass/{selfie_multiclass_256x256.tflite,LICENSE-NOTES.md}`, `~/Git/models/parsing/mediapipe-face-landmarker/{face_landmarker.task,LICENSE-NOTES.md}` (op tables read from the flatbuffers, 2026-12-04).
- `.specs/STATE.md`: AD-003, AD-005, AD-006, AD-007, AD-008, AD-016, AD-018..AD-022; `.specs/features/packaging/spec.md` (PKG-03, PKG-14, PKG-16, PKG-31, PKG-32); `.specs/features/ui-design-system/design.md` (Core API Facade); `crates/stacker-core/src/{api/mod.rs,jobs.rs,error.rs}`; `Cargo.lock` (`wgpu 30.0.2` via `gpui-pre-wgpu 0.3.15`).
- burn-wgpu `init_device`: https://docs.rs/burn-wgpu/0.21.0/burn_wgpu/fn.init_device.html ; `WgpuSetup` fields (0.22.1, wgpu 30.0.1 types): https://docs.rs/burn-wgpu/latest/burn_wgpu/struct.WgpuSetup.html ; burn-wgpu 0.22.1 deps: https://docs.rs/crate/burn-wgpu/latest ; cubecl-wgpu 0.11.4 requires `wgpu ^30`: https://docs.rs/crate/cubecl-wgpu/latest
- burn 0.22.1 backends (Flex, CubeCL CPU, wgpu, CUDA...), licence: https://docs.rs/crate/burn/latest ; burn-onnx 0.21 release (codegen, `.bpk`, 160/201 ops, model checks): https://tracel.ai/blog/release-burn-onnx-0.21.0 ; burn-onnx op table: https://raw.githubusercontent.com/tracel-ai/burn-onnx/main/SUPPORTED-ONNX-OPS.md ; Burnpack zero-copy: https://docs.rs/crate/burn-store/0.21.0/source/README.md , https://docs.rs/crate/burn-pack/latest
- TFLite → ONNX: tf2onnx README (`--tflite`, opsets, TF 2.13-2.15, seeking maintainers): https://github.com/onnx/tensorflow-onnx ; tf2onnx fp16 `DEQUANTIZE` → `Cast`: https://raw.githubusercontent.com/onnx/tensorflow-onnx/main/tf2onnx/tflite_handlers/tfl_math.py ; `Convolution2DTransposeBias` unresolved: https://github.com/onnx/tensorflow-onnx/issues/2389 ; tflite2onnx issues (unsupported ops, fp16): https://github.com/zhenhuaw-me/tflite2onnx/issues ; Face Mesh V2 community ONNX: https://huggingface.co/fernandotonon/QtMeshEditor-facemesh-onnx
- Person detectors: D-FINE https://github.com/Peterande/D-FINE , https://huggingface.co/ustc-community/dfine-nano-coco , https://huggingface.co/ustc-community/dfine-small-coco , https://huggingface.co/onnx-community/dfine_n_coco-ONNX ; RT-DETR https://github.com/lyuwenyu/RT-DETR , https://huggingface.co/PekingU/rtdetr_v2_r18vd , https://huggingface.co/onnx-community/rtdetr_r18vd ; EfficientDet-Lite0 https://huggingface.co/litert-community/MediaPipe-ObjectDetector-EfficientDet-Lite0 , https://developers.google.com/edge/mediapipe/solutions/vision/object_detector ; Pose Landmarker https://huggingface.co/litert-community/MediaPipe-PoseLandmarker-Full , https://developers.google.com/edge/mediapipe/solutions/vision/pose_landmarker , BlazePose https://arxiv.org/abs/2006.10204 ; DEIM https://github.com/Intellindust-AI-Lab/DEIM ; Ultralytics licence https://www.ultralytics.com/license
- ort WebGPU EP options: https://docs.rs/ort/latest/src/ort/ep/webgpu.rs.html ; ONNX Runtime WebGPU EP uses Dawn natively: https://onnxruntime.ai/docs/execution-providers/WebGPU-ExecutionProvider.html ; ort targets: https://docs.rs/crate/ort-sys/latest ; MSYS2 package: https://packages.msys2.org/packages/mingw-w64-ucrt-x86_64-onnxruntime
- candle backends: https://docs.rs/crate/burn-candle/latest/source/README.md (unverified beyond search summaries); tract changelog: https://raw.githubusercontent.com/sonos/tract/v0.23.10/CHANGELOG.md ; wonnx last release 0.5.1 (2023-09-30): https://crates.io/api/v1/crates/wonnx
- Composition-1k provenance: https://arxiv.org/pdf/1703.03872 , https://mmagic.readthedocs.io/en/stable/dataset_zoo/comp1k.html (licence terms themselves not found - unverified).

---

## Success Criteria

- [ ] On the user's machine (CPU, 6 threads) a host opens the bundle, encodes the person photo with xl1 and gets mask A in ≤ 6 s, each further mask in ≤ 0.5 s, and the refined alpha in ≤ 12 s (A12), with resident memory rising by no more than 3.0 GB at the default budget.
- [ ] The host detects the people in each reference photo (facing, profile, from behind, cut by the frame), gets one mask per person, and parses a chosen person into the fourteen regions of PRS-02 in ≤ 3 s plus ≤ 10 s per region alpha.
- [ ] The same host passes its own wgpu device and gets masks, mattes, detections and regions that match the CPU within A7.
- [ ] One `.fsmodels` file (≈ 1.42 GB), built by one command, carries every model with its licence and checksums, and a corrupted byte is reported by name, never as a wrong mask.
