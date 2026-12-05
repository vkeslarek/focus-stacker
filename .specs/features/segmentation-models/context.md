# Segmentation Models Context

**Gathered:** 2026-12-04
**Spec:** `.specs/features/segmentation-models/spec.md`
**Status:** Q5 closed (round 3: MediaPipe Multiclass + xl1 prompts + ViTMatte-B guided); D7-D11 confirmed and folded into the spec. The author's recommendations Q6, Q8-Q13 and the new Q14-Q17 wait for the user's confirmation at spec approval.

---

## Feature Boundary

This feature puts the chosen segmentation models into `stacker-core` as a library. They run on demand on the CPU or the GPU, which can be the host's own wgpu context, and the core reaches them through `stacker_core::api`. It delivers:

- promptable selection, with EfficientViT-SAM xl1 or SAM 2.1 small;
- matte refinement at full resolution, with ViTMatte-base plus a guided filter;
- person detection and counting, with D-FINE-N (COCO), giving one xl1 mask per person (recommended, Q14);
- person parsing into editable regions, with MediaPipe Selfie Multiclass refined by xl1 prompts and the MediaPipe Face Landmarker (Sapiens2 was dropped in round 3);
- one precompiled model bundle file, and the developer tool that builds it;
- shipping that bundle inside the release package.

No UI is part of it.

Original request: "Ok o outro que segmenta partes de pessoas é útil ter também... Faz assim: eu quero ter esses modelos rodando nele como se fosse uma parte da biblioteca core, onde pode rodar sob demanda com CPU ou GPU. Se for possível passar context wgpu, melhor. Se puder deixar os models em um arquivo bonitão, pré compilado para shippar e só abrir no runtime. Escreve essa feature para mim? Vai até spec"

---

## Implementation Decisions

The orchestrator numbered the questions it relayed; the user answered by those numbers.

### Shipping the bundle (spec D1, D7)

- User: "1. No pacote mas fora do binário."
- The bundle ships inside the release package as a separate file next to the executable. It is not embedded in the binary and not downloaded.
- What follows for Linux is recorded as D7, and it is the author's reading, to be confirmed. The Linux release stops being a single file (AD-020, PKG-16) and becomes a folder or tarball holding the executable and the bundle. The Windows zip gains the bundle beside `focus-stacker.exe`.

### Precision (spec D2)

- User: "2. fp32"
- Every model is stored as fp32. The bundle was about 3.0 GB with Sapiens2; without it, and with the MediaPipe models and D-FINE-N, it is about 1.42 GB. On the CPU the weights are read zero-copy from the mapping.

### Selector models (spec D3)

- User: "3. Os dois"
- Both selectors ship, and a setting chooses between them:
  - EfficientViT-SAM xl1 is `Quality`, the default;
  - SAM 2.1 small is `Fast`.

### Matte model (spec D4)

- User: "4. ViTMatte por favor."
- The matte model is ViTMatte-base composition-1k.
- The Composition-1k dataset concern is known and accepted. Adobe's terms for the dataset are understood to be research-only, which is unverified. The user accepts the risk because the app is never sold and stays LGPL (D6).
- The matte model is re-decided if the app's licensing or commercial status ever changes.

### GPU (spec D5)

- User: "6. GPU + CPU nesta feature"
- The CPU and GPU paths are both in this feature.
- The CPU path is the reference that the tests compare against.
- GPU results must match the CPU results within the spec's A7 tolerances.

### Commercial use (spec D6)

- The orchestrator asked whether the app will ever be sold. User: "7. Não, de jeito algum, será LGPL sempre."
- The app is never commercial and stays LGPL-3.0-or-later (AD-018).

### Sapiens2 restrictions (spec Q5) - superseded by round 3

- User: "5. Quais são as restrições do sapiens2?"
- The orchestrator is explaining the restrictions now. The spec's Q5 quotes the full §1.b.vi list and the other obligations from `~/Git/models/parsing/sapiens2-seg-0.4b/LICENSE.md`.
- The author recommends accepting it. Sapiens2 would ship with its Agreement in the bundle and in `--licenses`, and the README would state the restrictions.

### Agent's Discretion

None was delegated. The runtime (Q6), bundle size cap (Q8), runtime location (Q9), bundle tool (Q10), decision records (Q11), licence notices (Q12) and the Composition-1k README note (Q13) are the author's recommendations, written in the spec for the user to confirm.

### Declined / Undiscussed Gray Areas → Assumptions

None was declined. Rows A1-A17 of the spec are the author's defaults for the user to correct.

### Second round of answers (2026-12-04)

The user's words: "D7: Um tar, melhor! Q5. Vamos esperar o resultado dos testes para decidir. Q-novo: O contador de pessoas é legal para sugerir ao usuário quais máscaras ele vai querer, nem precisa ser algo SUPER sofisticado mas tem que encaixar pessoas de frente, de lado, cortado, etc... Aí no segundo momento, a gnt segmenta a pessoa em regiões para edição, assim consegue selecionar pele, sombrancelha, cabelo, boca, etc... para editar só aquela parte. Sacou a ideia de futuro? Prioridade: essa é prioridade baixa... Primeiro UI + packing para fechar o protótipo v1. Memória: Ok mas não deixaria tão hard assim o limite"

- **D7, confirmed.** Linux ships as a tar.gz: one folder holding the executable and the bundle.
- **Q5, waiting on the test.** The choice between Sapiens2, MediaPipe Multiclass plus Face Landmarker, or both waits for the MediaPipe test result.
- **Person detection, new requirement.**
  - Purpose: detect and count people, to suggest the masks the user will want.
  - It need not be sophisticated, but it must find people facing the camera, in profile, and cropped by the frame. A face detector alone does not meet this; a person or body detector is needed.
  - Each detected person feeds a box prompt to SAM, giving one mask per person.
  - A second step parses a chosen person into editable regions (skin, eyebrows, hair, mouth and so on), so an edit can be limited to that region.
- **Priority: low.** The whole feature runs after the UI and packaging features, which close the v1 prototype.
- **Memory budget: soft.**
  - 3 GB is the default target, adjustable in Preferences.
  - Unloading the least recently used model is the first response.
  - A job that would still exceed the target runs with a warning rather than being refused.
  - Refusal is kept only for an allocation the system's available memory cannot hold.

### Third round: the parsing choice (2026-12-04)

The user's words, after seeing `~/Git/models/results/person_mediapipe_vitmatte/`: "multiclass + evit sam xl1 prompts é MUITOOO melhor. Segue essa please. Pode continuar a spec e em seguida resume o desenvolvimento do ui + pack"

- **Q5 is settled.** Person parsing uses MediaPipe Selfie Multiclass (Apache-2.0) for the coarse classes: hair, body skin, face skin, clothes and others. Each class mask is then refined by prompting EfficientViT-SAM xl1 with the box around the mask and points sampled inside it, and finished by ViTMatte-B guided.
- **Orchestrator decisions,** made under the AFK rule; the user can revisit them at spec approval:
  - Sapiens2 leaves the bundle. Its licence restrictions are not needed once the user prefers the multiclass pipeline.
  - MediaPipe Face Landmarker (Apache-2.0) stays, for eyes, irises, eyebrows and lips. The user asked for eyebrow and mouth regions, and no parsing model separates them.
- **Test measurements:**
  - face-skin through SAM xl1 left the beard out (IoU 0.65 against the coarse mask). The spec needs a rule for that class, such as using the coarse mask, or the union of the coarse mask and the SAM mask, when they disagree;
  - Multiclass takes 0.2 s and 0.9 GB;
  - Face Landmarker takes 0.02 s and 0.25 GB.

---

## Specific References

- The chosen pipeline is in `~/Git/models/results/person_all_sam_vitmatte_guided/summary.md`:
  - a trimap from the SAM mask;
  - ViTMatte-B at ≤ 1024 px;
  - guided upsampling, with r=12 and eps=1e-4.
- Sapiens2's run and its 29 classes are in `~/Git/models/results/sapiens2/summary.md`.
- The user's earlier comments, from the `selection-model-choice` memory:
  - "o que mais importou foi o matte";
  - "vejo que ele não usa um absurdo de ram".

---

## Deferred Ideas

These came up but are separate features:

- a downloader for the models;
- the selection, matte and parts UI;
- iterative mask refinement;
- int8 or fp16 bundles.

---

## Folded into the spec (2026-12-04, author)

- D7-D11 written as confirmed rows; AD-025's wording in Q11 now says tar.gz holding one folder, matching SHIP-01.
- New P2 story "Person detection and counting" (DET-01..11); PRS-01..15 redefined for the MediaPipe pipeline; RUN-05/07 rewritten and RUN-11..13 added for the soft budget; DEV-10 rewritten and DEV-13 added.
- New recommendations for the user: Q14 detector (D-FINE-N COCO, Apache-2.0 code and weights), Q15 SAM-vs-coarse rule (IoU < 0.80 → coarse mask), Q16 region alpha on demand, Q17 the orchestrator's Sapiens2/Face Landmarker decisions.
- TFLite under burn: one-time `tf2onnx --tflite` conversion; the three local graphs use built-in ops only (R1).
