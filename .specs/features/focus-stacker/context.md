# Focus Stacker Context

**Gathered:** 2026-12-03
**Spec:** `.specs/features/focus-stacker/spec.md`
**Research:** `.specs/research/focus-stacking-research.md`
**Status:** Ready for design (after spec approval)

---

## Feature Boundary

Desktop app (gpui) that browses a directory of images, groups them automatically into focus brackets on demand, lets the user edit the groups by hand, and runs one batch action - focus stacking - on the selected groups, producing one 16-bit TIFF per group with automatic exclusion of misaligned/dissimilar frames.

---

## Implementation Decisions

### RAW decoding
- LibRaw defaults + `output_bps=16` + `no_auto_bright=1` (AD-001). User: "Aceito a questão do libraw."
- Camera white balance always (`use_camera_wb=1`). User: "Usa o WB da câmera sempre."

### Alignment transform modes
- Exposed: Auto, Reposition (translation), Scale+translation, Similarity, Perspective. Cylindrical/Spherical omitted. Default Similarity-capable Auto. User: "Concordo".

### Fusion methods
- Both in v1: guided depth map (default) and PMax-style pyramid. User: "Fusão na V1 sim, vou precisar de tudo infelizmente."

### Group editing and the action
- Groups are editable by hand in v1; the stacking action applies to all members of each selected group; per-frame toggles live in the wizard. User: "Na v1 acho que editar o grupo seria legal mas a ação é para todos os membros do grupo."

### Grouping flow
- Only the group view exists. By default every item is shown ungrouped; the action "Group Automatically" groups them; then the user moves items between groups, removes them from groups, etc. User: "O group view é a única disponível. Por padrão todos os ítens são exibidos sem grupo, clicando na AÇÃO Group Automatically (faz mais sentido pro flow do user) aí ele agrupa e tu move manual, deleta dos grupos, faz o que precisar."

### Stacking wizard
- The frame review is a modern wizard: step 1 frame selection (toggles pre-set by similarity/outliers, user may untoggle), step 2 stacking method and parameters, step 3 processing/loading. User: "O popup de revisão pode ser que nem um tipo \"wizard\" só que moderno. Primeira tela de seleção, depois uma próxima de método de stacking e parâmetros depois um loading"
- Manual frame toggles: user delegated - "eu aceito que o user também possa tirar ... deixo para tu decidir"; agent included them.

### Libraries
- Any processing library may be used; agent decides. User: "eu tiro a restrição para ti de usar o libraw ou vips para as coisas ok? Tu decide se tem algo melhor ou não."

### Output
- `<dir>/stacked/<first-file-stem>_stack.tif`, deflate compression. User: "Ok!"

### Blending
- Seamless transitions are mandatory. User: "Quanto a blending, tem que parecer seamless né! Se tiver alguma diferença, fica ruim..." Spec Stack AC 15 measures it.

### Design answers (2026-12-03)
- Q1 accepted ("Isso, legal!"); Q2 `Group N` ("Pode ser nesse primeiro momento, ou o nome do primeiro arquivo, tanto faz"); Q3, Q4, Q6, Q7, Q8, Q9 accepted ("Ok"); Q5 full-resolution fine alignment ("O ajuste fino precisa ser feito no full res").

### Memory and libraries
- v1 must run on this 7.8 GB machine with strip processing. User: "Ok!"
- OpenCV adopted for alignment. User: "Aprovo, opencv instalado!"

### Mixed formats
- RAW and non-RAW may share a group, no restriction. User: "Por enquanto permite, sem restrição."

### Agent's Discretion
- Feature-detection library (kornia-imgproc behind a trait, opencv as plan B), thresholds, fusion parameters.

### Declined / Undiscussed Gray Areas → Assumptions
- See spec `## Assumptions & Open Questions` rows marked `n`.

---

## Specific References

- Photoshop Auto-Align Layers projection options (transform-mode naming).
- Zerene Stacker DMap / PMax, Helicon Focus methods (fusion behaviour).

---

## Deferred Ideas

- Neural models after the classical v1 - analysis kept in `.specs/research/sota-addendum.md` (DINOv2 grouping, DISK/ALIKED + LightGlue, DIS-based motion masks, StackMFF V3, automatic DMap+PMax hybrid). User: "Eu até acho ok englobar algum modelo mas deixaremos para pós clássico v1 então. Deixa registrado essa análise pois ela vai ser interessante"

- Per-tile motion masks instead of whole-frame exclusion (research §3.3, phase 2).
- Other batch actions (HDR, panorama).
- Other grouping modes.
