# UI Design System Specification

**Status**: Approved
**Approved**: 2026-12-04 - user: "Instalado o grim, aprovo o design, quebra em tasks por favor"
**Decisions**: user answers in `context.md`; AD-007 to AD-017 in `.specs/STATE.md`.

## Problem Statement

The stacker's interface works but does not follow the final design that Claude Design drew. Its views are a flat set of files that mix layout, gpui-component calls and reads of core internals. Some rules the user sees are computed in the UI: counts, state words, metric summaries. Nothing in it can be reused by the next feature. This feature rebuilds the UI to the binding design. It does so with three pieces: a reusable, domain-free component library with design tokens; screens composed only from that library; and a facade in the core that the UI consumes like a third-party library, through commands, owned view-data and change notifications.

## Goals

- [ ] Every artboard of the Claude Design canvas that this feature keeps has a screen that matches it, judged by the screens sub-agent with zero `differs` rows after the approved departures.
- [ ] `ui-kit` holds every component the screens use; it has no dependency on `stacker-core` and no focus-stacking word, and each component has a test per state it draws.
- [ ] `stacker-ui` reaches the core only through `stacker_core::api`, proven by a boundary test.
- [ ] Every focus-stacker acceptance criterion still passes, and each of its checks still proves the same outcome.

## Out of Scope

| Feature | Reason |
| ------- | ------ |
| Phase 2 slots drawn in `Phase2.dc.html` and listed on `Mapping.dc.html` ("Room left for phase 2"): preview panel with Before/Split/After, depth map inspector tab, batch queue button, GPU tag | Each needs new core capability (preview render, queue, GPU: AD-006). The layout keeps their slots (AD-015) |
| Preferences content: theme, cache, output folder, parallelism | The modal ships empty, ready for later settings (AD-016) |
| Persisting preferences or groups between app sessions | Focus-stacker A6: session only |
| Incremental groups while grouping runs ("new groups appear here as they are found") | Core installs groups when grouping ends (AD-012) |
| New image-processing behaviour | The pipeline, outlier rules and batch rules stay as the focus-stacker feature defines them |
| Localisation | Copy is English, as the design draws it |
| Publishing `ui-kit` to crates.io | Workspace keeps `publish = false`; the crate is reusable inside the workspace and can be extracted later |

---

## Assumptions & Open Questions

Defaults below are the author's, accepted with the spec's approval. Product decisions are in "Questions for the user", each with the user's answer.

| # | Assumption / decision | Chosen default | Rationale | Confirmed? |
| - | --------------------- | -------------- | --------- | ---------- |
| U1 | Where the reusable library lives | A third workspace crate `crates/ui-kit` (lib `ui_kit`), depending only on `gpui-kit =0.12.0` | A crate boundary makes "no core types, no domain words" a compile-time fact and lets another app depend on it; a module cannot enforce that || y (spec approval) |
| U2 | Where the facade lives | Module `stacker_core::api` inside `stacker-core` | The facade wraps `Session`, which is crate-internal state; a separate crate would need the internals public anyway || y (spec approval) |
| U3 | Copy the design draws | Copied character for character, including `…` (U+2026), `’` (U+2019), `·` and `×`; sample data (file names, counts, paths, decoder messages) is not copied | verify-screens.md: labels bind, sample data does not || y (spec approval) |
| U4 | Where user-visible strings and counts are built | In `stacker_core::api` presenters, asserted by core tests; the UI renders them and maps a semantic `Tone` to a colour | AD-002; the gpui-kit harness cannot read drawn text, so text must be proven in core || y (spec approval) |
| U5 | One palette | The Foundations palette for every surface, including the wizard (the Wizard board uses slightly different dark greys) | One token set; AD-017 || y (spec approval) |
| U6 | Fonts | Inter and JetBrains Mono bundled in `ui-kit` (SIL OFL) and registered at start-up; neither is installed on this machine | Foundations: "bundle Inter or fall back to the system UI face" || y (spec approval) |
| U7 | Wizard size at small windows | 1040 × 720, shrunk to the window minus 24 px on each side when the window is smaller (A12 minimum is 1024 × 700) | `Mapping.dc.html`: "Fixed 1040 × 720, fits 1280 × 800"; the minimum window is smaller than the wizard || y (spec approval) |
| U8 | Thumbnail size | Status bar slider "Thumbnails", 96 to 200 px in steps of 4, default 132; kept for the session | `Main.dc.html` `input#thumb-size` || y (spec approval) |
| U9 | Folder tile meta | "`<n>` photos" (`1 photo`) counting the folder's supported images (A11), not recursive | The design's "3 TIFF" has no rule behind it; AD-017 || y (spec approval) |
| U10 | Batch percentage | Mean of the groups' progress, finished groups counting 1 | Matches the design's numbers (1 + 0.62 + 0) / 3 = 54% || y (spec approval) |
| U11 | Wizard subtitle frame count | Total members of the batch's groups | Matches "3 groups · 60 frames" for 24 + 32 + 4 || y (spec approval) |
| U12 | "Stacked" chip and "Show `<file>`" on a group header | Shown after the group's batch run ends done, until the folder changes or the group's membership changes | The design shows it during the batch; nothing says when it goes || y (spec approval) |
| U13 | Starting a batch and group selection | Starting processing unchecks the batch's groups; locked groups cannot be checked | `Main.dc.html` `minWiz` clears the checks; STK AC 13 locks them || y (spec approval) |
| U14 | Paths shown to the user | Home directory abbreviated to `~` | The design draws `~/Pictures/…` || y (spec approval) |
| U15 | A folder that cannot be opened | An error `Alert` above the content: "Couldn't open `<folder name>`" with the OS message; the previous listing stays | Focus-stacker design.md error table; no artboard draws it || y (spec approval) |
| U16 | Reaching transient states for pictures | `stacker-ui` ships an example that renders any screen from fixture view-data at a given window size and theme | Grouping at 46% or a batch at 62% cannot be held still in the live app || y (spec approval) |
| U17 | Element IDs | Existing test IDs are kept (`focus-stacking`, `group-automatically`, `item-<n>`, `group-<n>`, `wizard-next`, ...); new controls get kebab-case IDs | Ported tests keep their selectors || y (spec approval) |

**Open questions:** none. Q1-Q13 below are answered by the user (`context.md`, 2026-12-04).

### Questions for the user

All answered on 2026-12-04; the user's words are in `context.md`. General rule from the user: "o design é focado apenas em design, nós que determinamos o conteúdo" (AD-008).

| # | Question | Answer (user) | Decision |
| - | -------- | ------------- | -------- |
| Q1 | The design runs a "Checking frames" phase with its own count; the core has no such run state. | "Ok" | Add `GroupRunState::Checking` (AD-009) |
| Q2 | The design lets a suspect frame be switched to "Left out" after the run. | "Seguir o que nós determinamos, o design pode errar." | Only excluded frames can be switched on; suspects stay used (AD-010) |
| Q3 | Output file `stacked/Group <n>.tif` (design) or `<stem>_stack.tif` (A4)? | "Manter o atual." | Keep A4 (AD-011) |
| Q4 | Build the phase 2 slots now? | "Não, isso fica pra depois." | Layout only (AD-015) |
| Q5 | What does the Preferences button open? | "Muito util ter o preferences para depois ajustar o nivel de paralelismo, etc... Pode fazer um modal vazio por enquanto mas deixa ele ali." | Empty Preferences modal (AD-016) |
| Q6 | Method button "Start stacking" (design) or "Start" (Wizard AC 7)? | "Start Stacking é melhor." | "Start stacking" (AD-009) |
| Q7 | Groups appearing while grouping runs? | "Manter como hoje" | Install when grouping ends (AD-012) |
| Q8 | Parameter ranges and defaults: design or core? | "Sim, o design é focado apenas em design, nós que determinamos o conteúdo." | Core values (AD-013) |
| Q9 | Metrics the core does not measure (exposure, new detail)? | "Mesma coisa, nós faremos do nosso jeito." | Core's real metrics with a plain reason (AD-014) |
| Q10 | Hide "Focus stacking" while a batch runs? | "Sim" | Hidden (AD-009) |
| Q11 | No reference picture can be opened (no `support.js`). | "12 e 13. Aceito, vou instalar o grim." | The user provides PNG exports of the artboards before the screens are judged |
| Q12 | No screenshot tool on Wayland. | "Instalado o grim" | `grim` takes the running pictures |
| Q13 | Minor departures: "3 TIFF", wizard greys, drag tilt. | "12 e 13. Aceito" | Accepted (AD-017) |

---

## User Stories

### P1: Design tokens and theme ⭐ MVP

**User Story**: As a developer of this app or another one, I want the design's foundations as code so that every screen uses the same colours, type, spacing, radii, elevation and motion.

**Why P1**: Every component reads them.

**Acceptance Criteria**:

1. The `ui-kit` crate SHALL expose a `Theme` with a dark variant and a light variant whose colour tokens equal the Foundations palette in `captures/claude-design/Foundations.dc.html` and the token sets of `captures/claude-design/Main.dc.html` (`tokens(light)`), hex for hex.
2. WHEN the app starts THEN the system SHALL apply the dark theme.
3. The `Theme` SHALL expose the type scale of `Foundations.dc.html` (17/600 title, 14/600 section, 13/400 body, 12/500 label, 11.5/400 caption, 11/400 mono) with Inter for text and JetBrains Mono for mono.
4. The `Theme` SHALL expose spacing 4, 8, 12, 16, 20, 28, 40 px and radii 5, 6, 8, 10, 12, 14, 16 px as named tokens.
5. The `Theme` SHALL expose the three elevations of `Foundations.dc.html` (flat: 1 px line, no shadow; floating: `0 12px 32px rgba(0,0,0,0.5)`; modal: `0 24px 64px rgba(0,0,0,0.55), 0 2px 8px rgba(0,0,0,0.35)`) and a scrim of 66% in dark.
6. The `Theme` SHALL expose a motion duration of 140 ms ease-out for hover, selection and panel open, and progress bars SHALL update without easing.
7. WHEN `ui_kit::init` runs THEN the system SHALL register the bundled Inter and JetBrains Mono fonts and map the tokens onto gpui-component's `ThemeColor`, so wrapped components draw in the palette.
8. WHEN `Command::SetTheme` changes the theme THEN the system SHALL redraw every open window in the other variant (AD-016: no user-facing theme control yet).

**Independent Test**: A `ui-kit` test reads each token of both variants and compares it with the Foundations table.

---

### P1: Component library ⭐ MVP

**User Story**: As a developer, I want a library of generic components with market-standard names so that new features build screens without writing styling.

**Why P1**: The screens are composed only from it.

**Acceptance Criteria**:

1. The `ui-kit` crate SHALL NOT depend on `stacker-core`, and its public names and doc comments SHALL contain none of the words "stack", "focus", "fusion", "outlier", "align", "bracket", "TIFF" or "RAW".
2. The `ui-kit` crate SHALL provide the components of design.md "Component catalogue", each with the props and states listed there.
3. WHEN a component is disabled THEN it SHALL report `disabled` to the accessibility tree and SHALL NOT call its handler on click.
4. The `Button` SHALL draw the variants of `captures/claude-design/Components.dc.html` "Controls": primary ("Focus stacking"), secondary ("Open folder…"), ghost ("Delete group"), danger ("Regroup") and disabled ("Next"), and `IconButton` SHALL draw the 32 × 32 icon-only button ("Up one folder").
5. The `ImageTile` SHALL draw the seven states of `Components.dc.html` "Thumbnail tile": loading, ready, hover, selected, decode error with its tooltip, being dragged, and locked.
6. The `SectionHeader` SHALL draw the six states of `Components.dc.html` "Group header": default, selected for stacking, drop target while dragging, in the batch waiting ("Queued", lock), in the batch processing ("Checking frames", lock), and stacked ("Stacked", unlocked again).
7. The `ListRow` with its `PhaseTrack` SHALL draw the eight states of `Components.dc.html` "Group row in processing": queued, aligning with frame count, checking frames with count, fusing with percentage and the frame-check summary, done with path and "Frames left out", failed with the Align phase crossed and the reason, cancelled, and re-fusing with "Align · reused".
8. The `MediaCard` SHALL draw the three states of `Components.dc.html` "Frame card with toggle (Frames step)": on (the default for every frame), switched off by hand (thumbnail at 38%), and can't decode (dashed placeholder, "Can't decode", switch off and disabled).
9. The `Disclosure` with its `ReviewRow` list SHALL draw the three states of `Components.dc.html` "\"Frames left out\" panel": normal (collapsed), expanded with one change ("Changes ready.", "Re-fuse group" enabled, the changed label in the accent tone), and re-fusing (switches disabled, "Re-fusing…").
10. The `Checkbox`, `Switch`, `ProgressBar` and `SliderField` SHALL draw the states of `Components.dc.html` "Controls": checkbox off and on, switch on and off, a 4 px progress bar with its percentage, and a slider with its value tag.
11. Every interactive component SHALL take an element ID and an accessibility label, so that a headless test can find, read and click it.
12. WHEN `cargo run -p ui-kit --example gallery` runs THEN the system SHALL show every component in every state of `Components.dc.html`, in both themes.

**Independent Test**: One test file per component renders each state headless and asserts its accessibility state; the gallery shows them side by side.

---

### P1: Core API facade ⭐ MVP

**User Story**: As a developer of the UI, I want the core to offer one documented API of commands, queries and change notifications so that the UI uses the core like a library and never reaches its internals.

**Why P1**: The user asked for a delimited, library-like boundary.

**Acceptance Criteria**:

1. The `stacker-core` crate SHALL expose a module `api` holding the facade `Stacker`, the `Command` enum, the view-data structs, `Confirmation`, `Effect`, `Outcome` and `ApiError` with the signatures of design.md "Core API facade".
2. Every view-data type returned by `api` SHALL own its data, implement `Clone`, `Debug` and `PartialEq`, and contain no type from `session`, `wizard`, `stack`, `outlier`, `jobs`, `align`, `fusion`, `io` or `grouping`.
3. WHEN a worker posts an event THEN the system SHALL call the waker given to `Stacker::new`, and the next `Stacker::pump` SHALL return `true` and apply the event.
4. WHEN a command is refused THEN `Stacker::execute` SHALL return the `ApiError` naming why and leave every view unchanged.
5. WHEN a command needs the user's confirmation THEN `Stacker::execute` SHALL return `Outcome::NeedsConfirmation` and `Stacker::confirmation()` SHALL return that `Confirmation` until `Command::Confirm` or `Command::Dismiss` resolves it.
6. WHEN a command asks for a platform action (reveal a file, open a folder) THEN `Stacker::execute` SHALL return `Outcome::Effect` with the path, and the core SHALL NOT call the platform.
7. The `stacker-ui` crate SHALL use `stacker_core` only through paths that start with `stacker_core::api`, in `src/` and in `tests/` (tests may also use `stacker_core::testkit` for fixtures).
8. Every string, count, percentage, enabled flag and tone a screen shows SHALL come from an `api` view-data field, and a core test SHALL assert each copy line this spec names.
9. WHEN the focus-stacker Phase 10 wizard (post-alignment outliers, re-include, re-fuse) is in place THEN the `api` SHALL expose it through `WizardView.processing` and the commands `SetFrameUsed` and `Refuse`, with no other change to the facade's signatures.

**Independent Test**: Drive `Stacker` through open folder → group → select → wizard → start → finish in a core test and assert each view-data snapshot; a boundary test scans `stacker-ui` sources for `stacker_core::` paths.

---

### P1: Browser screen ⭐ MVP

**User Story**: As a photographer, I want the main window to look and behave as the design draws it so that browsing, grouping and fixing groups is clear and quick.

**Why P1**: It is the screen the user sees first and most.

**Acceptance Criteria**:

1. WHEN a folder with groups, ungrouped photos, a decode error and a selection is shown THEN the system SHALL show the window of `captures/claude-design/Main.dc.html` with `screen=browse` at 1440 × 900: toolbar, subfolder tiles, group sections, Ungrouped section, floating selection bar and status bar.
2. WHEN the user hovers or focuses a tile in the decode-error state THEN the system SHALL show the tooltip of `Main.dc.html` (`showTip`): title "Couldn't decode `<file name>`" and the decoder's message below it.
3. WHEN a folder has just been opened and nothing is grouped THEN the system SHALL show `captures/claude-design/Loading.dc.html` at 1280 × 800: the card "`<n>` photos, nothing grouped yet" with "Group Automatically finds the focus brackets in this folder. You can fix any group by hand afterwards.", "Group Automatically" in the primary style, skeleton tiles for pending previews and "Loading previews `<done>` / `<total>`" with a progress bar on the Ungrouped header.
4. WHILE grouping runs the system SHALL show `captures/claude-design/Grouping.dc.html` at 1280 × 800: the toolbar button reads "Grouping…" with its percentage and a 2 px progress line on its bottom edge, and a card with a progress bar and a "Stop" button sits above the content, reading "Grouping `<n>` photos…" and "Comparing capture times and framing. Keep browsing while the folder is grouped."; groups appear when grouping ends (AD-012).
5. WHEN the user presses "Stop" on the grouping card THEN the system SHALL cancel grouping and leave the groups as they were.
6. WHEN the opened folder has no supported image THEN the system SHALL show `captures/claude-design/Empty.dc.html` at 1280 × 800: the subfolder tiles, the title "No images in this folder", the text "Focus Stacker shows the RAW photos in the folder you open. Open the subfolder above, or choose another folder." and a primary "Open folder…" button.
7. WHILE the user drags selected tiles over a group section THEN the system SHALL show `captures/claude-design/Drag.dc.html` at 1440 × 900: the source tiles dimmed with a dashed outline, a drag ghost of up to three stacked images with a count badge and the caption "Move `<n>` frames to `<group name>`", and the target header dashed with "Drop to add `<n>` frames to `<group name>`".
8. WHEN the user drops the dragged tiles on a group section THEN the system SHALL move them to that group (focus-stacker Edit AC 1).
9. WHEN the user presses "Group Automatically" after editing groups by hand THEN the system SHALL show the dialog of `captures/claude-design/Regroup.dc.html` at 1440 × 900: title "Regroup will replace your manual edits", text "Group Automatically rebuilds every group in this folder from scratch. The frames you moved and the group you made by hand will be lost.", buttons "Keep my groups" and "Regroup" (danger).
10. WHEN the user presses "Keep my groups" THEN the system SHALL close the dialog and change no group; WHEN the user presses "Regroup" THEN the system SHALL close it and start grouping.
11. WHILE a batch runs with the wizard minimized the system SHALL show `captures/claude-design/Locked.dc.html` at 1440 × 900: the batch bar between content and status bar, the bar reading "Focus stacking", "`<group name>` · `<Phase>`…" with its count (e.g. "Checking frames… 14 / 31"), "`<d>` of `<g>` done", "Show" and "Cancel"; group headers with chips "Stacked", "Checking frames" (or "Aligning", "Fusing") and "Queued" (AD-009), "Locked while stacking" with a lock icon on locked groups, their checkbox and "Delete group" disabled, and their tiles at 50% opacity.
12. WHILE a group is locked the system SHALL show on its "Delete group" the tooltip "Locked while this group is in the stacking batch", and SHALL refuse selecting or dragging its tiles.
13. WHEN the user presses "Show" on the batch bar THEN the system SHALL show the wizard on its Processing step; WHEN the user presses "Cancel" on the batch bar THEN the system SHALL cancel the batch (focus-stacker Stack AC 11).
14. WHEN the user opens another folder (Up, a breadcrumb, a folder tile or "Open folder…") while a batch runs THEN the system SHALL show the dialog of `captures/claude-design/NavConfirm.dc.html` at 1280 × 800: title "Cancel the stacking batch?", a text naming the saved groups and the groups that will be cancelled, buttons "Keep stacking" and "Cancel batch and leave" (danger).
15. WHEN the user presses "Keep stacking" THEN the system SHALL keep the batch and the folder; WHEN the user presses "Cancel batch and leave" THEN the system SHALL cancel the batch and open the folder.
16. WHERE the light theme is set (`Command::SetTheme`, AD-016) the system SHALL show `captures/claude-design/Light.dc.html` at 1440 × 900: the browse window of criterion 1 in the light palette.
17. WHEN the user presses "Preferences" THEN the system SHALL open an empty modal titled "Preferences" with a "Close" button, and "Close" or Escape SHALL close it (AD-016).
18. WHEN a group's batch run ended done THEN its header SHALL show the chip "Stacked" and a ghost button "Show `<output file name>`" that reveals the file in the system file manager.
19. The status bar SHALL show "`<n>` photos · `<g>` groups · `<u>` ungrouped" when grouped, "`<n>` photos · not grouped yet" before grouping, "`<n>` photos · grouping…" while grouping, "No images · `<f>` folder(s)" for an empty folder, and "`<k>` frames selected" (or "1 frame selected") while items are selected.
20. WHEN the user moves the "Thumbnails" slider THEN the system SHALL set the tile width between 96 and 200 px and reflow the grids.
21. WHILE at least one item is selected and no dialog or wizard is open the system SHALL show the floating selection bar with "`<k>` frames selected", "New group from selection", "Remove from group" (disabled when no selected item is grouped) and an icon button "Clear selection".
22. WHEN the user presses "Clear selection" THEN the system SHALL deselect every item and hide the selection bar.
23. Each group header SHALL show the checkbox, "Group `<n>`", "`<m>` frames", the first and last file names joined by " – " in mono, and "Delete group" with the tooltip "Delete group (frames go back to Ungrouped)".
24. WHEN the user presses "Up one folder", a breadcrumb or a folder tile THEN the system SHALL open that folder (focus-stacker Browse AC 3), asking first per criterion 14.
25. IF the folder cannot be opened THEN the system SHALL keep the previous listing and show an error alert "Couldn't open `<folder name>`" with the OS message (U15).
26. The window SHALL stay usable at the 1024 × 700 minimum (focus-stacker A12): the toolbar keeps every button visible and the breadcrumb clips first.
27. WHILE a batch runs the toolbar SHALL NOT show "Focus stacking", even with unlocked groups checked (AD-009; amends focus-stacker Stack AC 1 for that state).

**Independent Test**: Open a fixture folder headless, click through group, select, drag, regroup, batch and navigation; assert each element's label and state against the core view-data.

---

### P1: Stacking wizard screens ⭐ MVP

**User Story**: As a photographer, I want the wizard to look and behave as the design draws it so that reviewing frames, choosing the method and following the batch is clear.

**Why P1**: The only entry to stacking.

**Acceptance Criteria**:

1. WHEN the wizard opens THEN the system SHALL show the modal of `captures/claude-design/Wizard.dc.html` (1040 × 720, U7) over a 66% scrim: header with "Focus stacking", the subtitle "`<g>` groups · `<f>` frames · 16-bit TIFF", the stepper "Frames", "Method", "Processing" with the current step highlighted and finished steps checked, a scrolling body and a footer.
2. WHEN the wizard opens THEN the Frames step SHALL show `captures/claude-design/WizFrames.dc.html` at 1440 × 900: the intro "Frames are in focus order, near to far, and all start on. Switch off any you already know are bad; outliers are also checked automatically after alignment.", then per group a panel with "Group `<n>`", "`<m>` frames · `<k>` on", the quick actions "All on", "All off", "Invert" and a horizontal strip of frame cards, each with its thumbnail, `#NN` index, file name in mono and an on/off switch, all on. A frame that cannot be decoded SHALL show a dashed placeholder, "Can't decode" in the danger tone and a disabled switch.
3. WHEN the user presses "All on", "All off" or "Invert" THEN the system SHALL set every decodable frame of that group on, off, or to its opposite.
4. WHILE every group has at least 2 frames on the Frames footer SHALL read "`<k>` frames will be stacked." and "Next" SHALL be enabled.
5. IF a group has fewer than 2 frames on THEN the system SHALL show `captures/claude-design/WizError.dc.html` at 1280 × 800: that group's panel outlined in the danger tone with "`<group name>` needs at least 2 frames" in its header and in the footer, and "Next" disabled.
6. WHEN the user turns a frame's switch off THEN the system SHALL dim its thumbnail to 38% and update the group's "`<k>` on" and the footer count.
7. WHEN the user presses "Next" THEN the system SHALL show the Method step of `captures/claude-design/WizMethod.dc.html` at 1440 × 900: "These settings apply to all `<g>` groups in this batch.", "Reset to defaults", the "Alignment" panel with five option rows (label, description, "Default" on Auto) and the "Fusion" panel with two option cards, the parameters of the selected method, the footer "Output: one 16-bit TIFF per group, saved in the stacked folder.", "Back" and "Start stacking" (AD-009).
8. WHEN the user picks "Pyramid" THEN the system SHALL show `captures/claude-design/WizPyramid.dc.html` at 1280 × 800: the "Levels" slider and the "Activity window" segmented control "3 × 3", "5 × 5", "7 × 7" with their help text, in place of the Depth map sliders.
9. WHEN a parameter differs from its default THEN the system SHALL show an accent dot after its label, and "Reset to defaults" SHALL be enabled; WHILE every setting is at its default "Reset to defaults" SHALL be disabled.
10. WHEN the user presses "Reset to defaults" THEN the system SHALL restore the defaults of the transform, the method and every parameter.
11. WHEN the user presses "Start stacking" THEN the system SHALL show the Processing step of `captures/claude-design/WizProcessing.dc.html` at 1440 × 900: heading "Stacking `<g>` groups", the summary "`<d>` of `<g>` done · `<group name>` `<phase>`" (e.g. "checking frames"), the output folder in mono with a folder icon, and the batch bar; one row per group with thumbnail, name, "`<m>` frames in", a state chip, the phase track "Align" → "Check frames" → "Fuse" (done phases checked, the current one dotted, a failed one crossed) and its detail; footer "Groups in the batch stay locked in the main window until they finish.", "Minimize" and "Cancel" (danger text); the header shows "Minimize to progress bar" in place of "Close" (AD-009).
12. WHILE a group aligns its row SHALL show the chip "Aligning", "Aligning frames" with "`<done>` / `<total>`" and a bar; WHILE it checks frames, the chip "Checking frames", "Checking frames for outliers" with "`<done>` / `<total>`" and a bar; WHILE it fuses, the chip "Fusing", "Fusing with the depth map" (or "with the pyramid") with its percentage and a bar, and "Frame check: `<x>` excluded · `<s>` suspect"; WHILE it waits, the chip "Queued" and "Waiting for `<previous group name>`".
13. WHEN the user presses "Minimize" or "Minimize to progress bar" THEN the system SHALL hide the wizard and show the batch bar of `Locked.dc.html`.
14. WHEN the user presses "Cancel" during processing THEN the system SHALL cancel the batch, and the summary SHALL read "Batch cancelled" with "`<s>` stacked · `<c>` cancelled", and cancelled rows "Cancelled. Nothing was written.".
15. WHEN processing ends with at least one failure THEN the system SHALL show `captures/claude-design/WizDone.dc.html` at 1440 × 900: "Batch finished", "`<s>` stacked · `<f>` failed", every step checked, the bar full in the success tone; done rows with "`<k>` of `<m>` fused", the chip "Done", the output path in mono and "Show in folder"; failed rows with the chip "Failed", the Align phase crossed and the reason in the danger tone; footer "Open output folder" and "Close" (primary).
16. WHEN a done group has excluded or suspect frames THEN its row SHALL show the disclosure "Frames left out" with "`<x>` excluded · `<s>` suspect"; WHEN opened (the first done group opens by itself) it SHALL list each such frame with thumbnail, file name, "Frame #NN", the badge "Excluded" or "Suspect", a plain reason, for suspects "Used in the fusion. Check this area in the result.", the core's deciding metrics in mono (AD-014) and a switch labelled "Used" or "Left out": excluded frames start off and can be switched on; suspect frames are on and their switch is disabled (focus-stacker Wizard AC 9-10; AD-010). A switch that differs from its start SHALL label in the accent tone. Below the list the note "Re-fuse reuses this group’s alignment and only redoes the fusion. It’s quick and overwrites `<output file>`." (prefixed "Changes ready. " once a switch differs) and "Re-fuse group", disabled until a switch differs.
17. WHEN the user presses "Re-fuse group" THEN the system SHALL re-fuse that group with the kept frames, reusing its alignment (focus-stacker Wizard AC 10), and show `captures/claude-design/WizRefuse.dc.html` at 1280 × 800: the summary "`<s>` stacked · `<f>` failed · re-fusing `<group name>`", that row with the chip "Re-fusing", the phases "Align · reused" and "Check frames" checked and "Fuse" current, "Re-fusing with the saved alignment" with its percentage and bar, its switches disabled, the note "Re-fusing with the saved alignment. `<output file>` is replaced when it finishes; the other groups are untouched.", the button "Re-fusing…" disabled, and the footer "Re-fusing `<group name>`. You can close; it keeps running in the main window." with a spinner.
18. WHEN the user presses "Show in folder" THEN the system SHALL reveal that group's output file; WHEN the user presses "Open output folder" THEN the system SHALL open the output folder.
19. WHEN the user presses "Close" in the header or the footer before Processing or after the batch ends THEN the system SHALL close the wizard (focus-stacker Wizard AC 8).
20. WHEN the user presses "Back" on the Method step THEN the system SHALL show the Frames step with every switch and choice kept (focus-stacker Wizard AC 6).

**Independent Test**: Open the wizard headless on two synthetic groups, toggle, go to Method and back, change parameters, start, wait for the end, re-include and re-fuse; assert each label and state.

---

### P1: Migration keeps the product working ⭐ MVP

**User Story**: As the user, I want the app to keep working at every step of the rebuild so that nothing I can do today is lost.

**Why P1**: The rebuild touches every view.

**Acceptance Criteria**:

1. The system SHALL keep every focus-stacker acceptance criterion passing, with its 2026-12-04 amendments. Routine verification proves this through the synthetic core and ui suites. Real-image proofs (`real`, `realspeed`, `realmem`) run only on the user's request (2026-12-04, user: "Eu diria para dar skip em provas com imagens grandes em toda verificação normal").
2. WHEN a focus-stacker UI test is rewritten for the new structure THEN it SHALL assert the same outcome as before for an unchanged criterion, and no test SHALL be deleted or weakened without a criterion change approved by the user.
3. WHILE the migration runs `cargo test --workspace` SHALL pass after every task, and the app SHALL open a folder, group, edit and stack.
4. WHEN the migration ends THEN `stacker-ui` SHALL contain no module of the old `views/` tree and no `CoreBridge` method that reaches `Session`, `Wizard` or `Library` directly.

**Independent Test**: The focus-stacker checks run green at the end, with the same proofs.

---

### P2: Reusable outside this app

**User Story**: As a developer of another feature or app, I want to depend on `ui-kit` alone so that I reuse the look and the components without the stacker.

**Why P2**: The user wants reuse; this app needs it only indirectly.

**Acceptance Criteria**:

1. WHEN a crate depends on `ui-kit` alone THEN it SHALL build a window with the theme and every component, as the gallery example does.
2. The `ui-kit` crate SHALL document every public component with its purpose, props and states.

**Independent Test**: The gallery example builds with only `ui-kit` and `gpui-kit` as dependencies.

---

## Edge Cases

- IF a thumbnail is missing for a tile, frame card or processing row THEN the system SHALL show the skeleton state, never an empty box.
- IF a group name or path is longer than its slot THEN the system SHALL truncate it with an ellipsis and keep the full text in its accessibility label.
- WHEN the window is resized THEN the system SHALL reflow the tile grids to the new width without losing the selection or the scroll position of the first visible section.
- IF a command arrives for a group that no longer exists (folder changed between render and click) THEN `Stacker::execute` SHALL return `ApiError::UnknownGroup` and the screen SHALL change nothing.
- WHEN the user presses Escape on a confirmation dialog THEN the system SHALL act as its cancel button.
- WHEN the wizard is minimized and the batch ends THEN the batch bar SHALL read "Focus stacking" with the final summary and "Show" SHALL open the finished Processing step.

---

## Implicit-requirement sweep

| Dimension | Resolution |
| --- | --- |
| Input validation & bounds | Slider values are clamped by the core to the ranges of design.md; thumbnail size 96-200 (Browser AC 20) |
| Failure / partial-failure states | Folder open failure (Browser AC 25), decode error tile (Browser AC 2), failed and cancelled rows (Wizard AC 14-15) |
| Idempotency / retry / duplicate handling | Repeated commands are refused by the core state machine (`ApiError::WrongStep`, `BatchRunning`); "Re-fuse group" is disabled while that group re-fuses |
| Auth boundaries & rate limits | N/A because this is a single-user desktop app |
| Concurrency / ordering | Workers only post events; `pump` applies them on the UI thread (focus-stacker design); events of a closed wizard or left folder are dropped (API AC 3) |
| Data lifecycle / expiry | Preferences and the "Stacked" chip last for the session or the folder (U12) |
| Observability | N/A because the app has no telemetry; `Command` and `ApiError` are `Debug` so tests and logs can show them |
| External-dependency failure | Fonts are bundled (U6); platform reveal/open is an `Effect` the UI runs, a failure there changes no state |
| State-transition integrity | Wizard steps and minimize/restore are core state (Wizard AC 1-20); commands outside their state return `ApiError` |

---

## Requirement Traceability

| Requirement ID | Story | Phase | Status |
| -------------- | ----- | ----- | ------ |
| DS-01 | P1: Design tokens and theme (AC 1-8) | Tasks (T18, T19, T29, T45) | Planned |
| CMP-01 | P1: Component library (AC 1-3, 11, 12) | Tasks (T17, T20, T21, T22, T25, T26, T27, T28, T31, T32, T38, T39, T40, T41) | Planned |
| CMP-02 | P1: Component library (AC 4-10) states per `Components.dc.html` | Tasks (T22, T23, T24, T29, T30, T33, T34, T35, T36, T37, T67) | Planned |
| API-01 | P1: Core API facade (AC 1-3, 9) | Tasks (T1, T2, T15, T16, T42) | Planned |
| API-02 | P1: Core API facade (AC 4-6) commands, confirmations, effects | Tasks (T1, T3, T15, T43) | Planned |
| API-03 | P1: Core API facade (AC 7, 8) boundary and copy in core | Tasks (T5, T47, T64) | Planned |
| SCRB-01 | P1: Browser screen (AC 1-2, 16-26) browse, light, preferences, status, selection | Tasks (T3, T6, T7, T9, T46, T48, T49, T51, T52, T53, T56, T65, T66, T67) | Planned |
| SCRB-02 | P1: Browser screen (AC 3-8) loading, grouping, empty, drag | Tasks (T4, T6, T46, T50, T51, T56, T66, T67) | Planned |
| SCRB-03 | P1: Browser screen (AC 9-15) dialogs, locked, batch bar | Tasks (T7, T8, T9, T10, T46, T51, T54, T55, T56, T66, T67) | Planned |
| SCRW-01 | P1: Stacking wizard screens (AC 1-6, 19-20) shell and Frames | Tasks (T12, T13, T46, T57, T58, T63, T66, T67) | Planned |
| SCRW-02 | P1: Stacking wizard screens (AC 7-10) Method | Tasks (T13, T46, T59, T63, T66, T67) | Planned |
| SCRW-03 | P1: Stacking wizard screens (AC 11-18) Processing, phases, frames left out, re-fuse | Tasks (T10, T11, T14, T15, T46, T60, T61, T62, T63, T66, T67) | Planned |
| MIG-01 | P1: Migration (AC 1-4) | Tasks (T42, T44, T56, T63, T64) | Planned |
| KIT-01 | P2: Reusable outside this app (AC 1-2) | Tasks (T17, T41) | Planned |

**Coverage:** 14 total, 14 mapped to tasks in `tasks.md`, 0 unmapped.

---

## Differences from the source

The canvas binds the look; content and behaviour come from the product spec (AD-008). Each departure below was decided by the user on 2026-12-04 (`context.md`).

| Source shows | Product shows | Confirmed |
| ------------ | ------------- | --------- |
| A suspect frame in "Frames left out" can be switched to "Left out" (`WizDone.dc.html`, `WizRefuse.dc.html`, `Components.dc.html`) | Suspect frames stay used, switch on and disabled; only excluded frames can be switched on | y - AD-010 |
| Output file `stacked/Group <n>.tif` (`Wizard.dc.html`, `Main.dc.html` "Show Group 1.tif") | `stacked/<first-file-stem>_stack.tif` (focus-stacker A4) | y - AD-011 |
| Grouping card "2 groups found so far", "new groups appear here as they are found" (`Grouping.dc.html`) | "Grouping `<n>` photos…", "Comparing capture times and framing. Keep browsing while the folder is grouped."; groups appear when grouping ends | y - AD-012 |
| Transition width 1-4 default 2, levels 3-10 default 7, activity window default 5 × 5 (`Wizard.dc.html`) | Core ranges and defaults: 1.0-4.0 step 0.1 default 1.0, levels 3-8 default 6, window default 3 × 3 | y - AD-013 |
| Left-out metrics "scene match", "exposure … EV", "new detail …%", "overlap …%" and their reasons (`Wizard.dc.html`, `Components.dc.html`) | The core's real deciding metrics with short labels and a plain reason built from them | y - AD-014 |
| Phase 2 slots: preview panel, depth map tab, Queue button, GPU tag (`Phase2.dc.html`, `Mapping.dc.html`) | Not built; their room in the layout stays empty | y - AD-015 |
| Preferences button with no dialog (`Main.dc.html`); `Mapping.dc.html` lists theme, cache and output folder in it | An empty "Preferences" modal with "Close" | y - AD-016 |
| Folder tile meta "3 TIFF" (`Main.dc.html`) | "`<n>` photos" for every folder | y - AD-017 |
| Wizard dark greys #0F1012, #16171A, #1C1E22, #25282D, #2A2D33, #212428 (`Wizard.dc.html`) | The Foundations greys #0D0E10, #141518, #1B1D21, #23262B, #272A30, #1E2125 | y - AD-017 |
| Drag ghost back images rotated 2.5° and 5° (`Main.dc.html` `isDrag`) | The same offset stack without the tilt | y - AD-017 |

### Cross-feature amendments of focus-stacker (AD-009)

Recorded here; focus-stacker's spec text is not edited.

- **Wizard AC 7**: the button reads "Start stacking" instead of "Start" (user: "Start Stacking é melhor.").
- **Stack AC 10**: the per-group states gain "checking frames" between aligning and fusing, with its own count (user: "Ok").
- **Stack AC 1**: "Focus stacking" is hidden while a batch runs (user: "Sim").

## Sources

- Claude Design canvas, saved under `captures/claude-design/` (from the claude.ai design link the user sent) - binding - the user: "O Claude Design criou o design final então a minha orientação é seguir o design que ele deu".
- `captures/claude-design/canvas.json` - binding - index of the 21 artboards, their pages, titles and sizes.
- `captures/claude-design/Main.dc.html` - binding - main window component and its states (`screen`, `theme`, `wizard`, `panel` props), light and dark tokens, all browser copy.
- `captures/claude-design/Wizard.dc.html` - binding - wizard modal, its three steps and their presets, method copy and parameters.
- `captures/claude-design/Foundations.dc.html` - binding - palette (dark and light), type, spacing, radii, elevation, motion.
- `captures/claude-design/Components.dc.html` - binding - thumbnail tile, group header, frame card with toggle, processing row with its phase track, "Frames left out" panel and controls, each in its states.
- `captures/claude-design/Mapping.dc.html` - binding - mapping of each piece to gpui-component and the phase 2 slots.
- `captures/claude-design/Drag.dc.html`, `Locked.dc.html`, `Loading.dc.html`, `Grouping.dc.html`, `Empty.dc.html`, `Regroup.dc.html`, `NavConfirm.dc.html`, `Light.dc.html` - binding - main window states (`Main` with `screen=drag|locked|loading|grouping|empty|regroup|navconfirm`, `theme=light`).
- `captures/claude-design/WizFrames.dc.html`, `WizError.dc.html`, `WizMethod.dc.html`, `WizPyramid.dc.html`, `WizProcessing.dc.html`, `WizDone.dc.html`, `WizRefuse.dc.html` - binding - wizard states (`Main` with `wizard=frames|error|method|pyramid|running|done|refusing`).
- `captures/claude-design/Phase2.dc.html` - binding - phase 2 slots filled (`panel=preview`); not built (AD-015).
- `.specs/features/focus-stacker/spec.md` - product behaviour this feature keeps, with the 2026-12-04 amendments.
- `.specs/features/focus-stacker/design.md` - core architecture, "Amendment 2026-12-04".
- `.specs/STATE.md` - AD-002 (UI/core split), AD-004 (gpui-kit 0.12.0), AD-006 (CPU first).

The captures are HTML. The user exports a PNG per artboard (Q11) into `captures/claude-design/<artboard>.png` before the screens are judged; until then each criterion names the artboard file and its state. Running pictures are taken with `grim` (Q12).

---

## Success Criteria

- [ ] The screens sub-agent marks every kept artboard `matches` by round 2.
- [ ] A new feature can add a screen using only `ui-kit` components and `stacker_core::api`, with no edit to either.
- [ ] Every focus-stacker check proves green at the end.
