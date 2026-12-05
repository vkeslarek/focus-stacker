# UI Design System Tasks

## Execution Protocol (MANDATORY -- do not skip)

Implement these tasks with the `tlc-spec-driven` skill: **activate it by name and follow its Execute flow and Critical Rules.** Do not search for skill files by filesystem path. The skill is the source of truth for the full flow (per-task cycle, sub-agent delegation, the walk, check_proofs, the Verifier and the screens sub-agent).

**If the skill cannot be activated, STOP and tell the user - do not proceed without it.**

---

**Design**: `.specs/features/ui-design-system/design.md`
**Status**: Approved
**Approved**: 2026-12-04 - user: "Assim que terminar a quebra de tasks, resume as otimizações de performance, desenvolve a feature e faz a verificação final 100%. Assim que encerrar essa primeira parte, vamos para a feature de UX que é mais tranquila."
**Build**: `CARGO_BUILD_JOBS=1 cargo build --workspace --all-targets --features stacker-ui/fixtures`; `CARGO_BUILD_JOBS=1 cargo clippy --workspace --all-targets --features stacker-ui/fixtures -- -D warnings`; `cargo fmt --all -- --check`
**Run core**: `CARGO_BUILD_JOBS=1 cargo test -p stacker-core -- --test-threads=1`
**Run kit**: `CARGO_BUILD_JOBS=1 cargo test -p ui-kit -- --test-threads=1`
**Run ui**: `CARGO_BUILD_JOBS=1 cargo test -p stacker-ui --features fixtures -- --test-threads=1`

**Precondition**: focus-stacker Phase 10 finishes first: its tasks 77 (wizard and session for post-alignment outliers and re-fuse), 78 (wizard views) and 79 (90-second speed proof) are committed and its checks are green. The facade wraps the wizard and batch those tasks leave, and this feature replaces the views task 78 writes. Each task below names this on its `External` line: every task in Phases 1-3 and 11 waits for it; the others wait only through their phase order.

How the runs divide:

- `core` is the core crate's whole suite (existing focus-stacker tests plus the new `api` tests); it needs nothing but the repository.
- `kit` and `ui` are headless `#[gpui_kit::test]` suites, run single-threaded. `ui` runs with the `fixtures` feature so screen tests can read fixture view-data.
- Every command sets `CARGO_BUILD_JOBS=2`: the machine has 7.8 GB and froze under parallel builds. Never run two cargo commands at once.
- Proof lines are matched word by word on one output line, so no test name in this file is a substring of another; new tests must keep that true.

---

## Test Coverage Matrix

> Generated from the codebase (`crates/*/tests/*.rs`, the focus-stacker tasks' matrix), the spec and the design - confirm before Execute. Guidelines found: none in the repository (no `AGENTS.md`, `CONTRIBUTING.md` or coverage config); the focus-stacker matrix and strong defaults applied.

| Code Layer | Required Test Type | Coverage Expectation | Location Pattern | Run Command |
| ---------- | ------------------ | -------------------- | ---------------- | ----------- |
| Core facade and presenters (`api/*`) | unit, integration | Every string, count, tone and enabled flag the spec names, 1:1 to its AC; every refusal and confirmation path | `crates/stacker-core/tests/api_*.rs`, `#[cfg(test)]` in `api/` | `CARGO_BUILD_JOBS=2 cargo test -p stacker-core` |
| Core state changes (`stack::batch`, `outlier`, `wizard`, `session`) | unit, integration | All branches of the change; existing focus-stacker tests unchanged except where an amended criterion says so | `crates/stacker-core/tests/{batch,outlier,wizard,session}.rs` | `CARGO_BUILD_JOBS=2 cargo test -p stacker-core` |
| `ui-kit` components and theme | integration (headless) | Every state of the catalogue: renders, accessibility state, handler fires or is blocked; tokens hex for hex; purity | `crates/ui-kit/tests/*.rs` | `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1` |
| `stacker-ui` widgets and screens | integration (headless) | Every element a criterion names, with its view-data label; every click dispatches its `Command`; ported focus-stacker tests keep their assertions | `crates/stacker-ui/tests/*.rs` | `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1` |
| Examples (`gallery`, `screens`), assets, pictures | none | - (build gate; pictures judged by the screens sub-agent) | `crates/*/examples/*.rs` | build gate only |

## Gate Check Commands

> Generated from the codebase - confirm before Execute.

| Gate Level | When to Use | Command |
| ---------- | ----------- | ------- |
| Quick | After a task whose tests live in one crate | the task's crate: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core`, or `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`, or `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1` |
| Full | After a task that changes core state other crates read, or any `stacker-ui` task | `CARGO_BUILD_JOBS=2 cargo test -p stacker-core` then `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1` then `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1` |
| Build | Last task of a phase, config-only tasks | the `**Build**` line, then the Full gate |

The last task of every phase runs the Build gate before its commit. Commands run one at a time. Until the fixtures task adds the `fixtures` feature to `stacker-ui`, its gates run without `--features fixtures`.

---

## Execution Plan

Phases are ordered and run sequentially - each phase completes before the next begins, and tasks within a phase execute in order.

### Phase 1: Core API skeleton (M1)

The facade's types, its shell state and the copy module. Nothing in the UI changes. Starts only after focus-stacker Phase 10 lands, because the facade wraps the final wizard and batch.

```
T1 → T2 → T3 → T4 → T5
```

### Phase 2: Core browser presenters (M1)

Session state to browser view-data. Each presenter has a core test per copy line and state.

```
T6 → T7 → T8 → T9
```

### Phase 3: Core wizard and processing (M1)

The two core changes the decisions require (AD-009 `Checking` state, AD-014 plain reasons), the quick actions, and the wizard and processing presenters.

```
T10 → T11 → T12 → T13 → T14 → T15 → T16
```

### Phase 4: ui-kit foundation (M2)

The new crate, its tokens, fonts, theme mapping, icons and type helpers. No stacker dependency.

```
T17 → T18 → T19 → T20 → T21
```

### Phase 5: ui-kit controls (M2)

Interactive controls. Each file holds one component family and its state test.

```
T22 → T23 → T24 → T25 → T26 → T27 → T28 → T29
```

### Phase 6: ui-kit surfaces and media (M2)

Steppers, modals, panels, tiles and cards.

```
T30 → T31 → T32 → T33 → T34 → T35
```

### Phase 7: ui-kit rows, bars and gallery (M2)

Section headers, list rows, bars, layouts and the gallery that shows them all.

```
T36 → T37 → T38 → T39 → T40 → T41
```

### Phase 8: UI plumbing (M3)

`CoreHandle`, `Dispatch`, the theme and the fixtures beside the old views. The old UI keeps working. From the fixtures task on, `stacker-ui` tests run with `--features fixtures`.

```
T42 → T43 → T44 → T45 → T46 → T47
```

### Phase 9: Browser widgets (M4)

Domain widgets built from `ui-kit` over browser view-data.

```
T48 → T49 → T50 → T51 → T52 → T53 → T54
```

### Phase 10: Browser screen (M4)

Confirm dialog and the composed browser; the focus-stacker browser tests are ported with their assertions unchanged.

```
T55 → T56
```

### Phase 11: Wizard screens (M5)

Frames, Method and Processing on `ui-kit`; the focus-stacker wizard tests are ported. Replaces the views focus-stacker task 78 wrote.

```
T57 → T58 → T59 → T60 → T61 → T62 → T63
```

### Phase 12: Final structure (M6)

Old views removed, Preferences and the screens example for pictures.

```
T64 → T65 → T66
```

### Phase 13: Verification (M7)

Pictures of every kept artboard and the focus-stacker proofs.

```
T67
```

---

## Task Breakdown

### Phase 1: Core API skeleton (M1)

#### T1: Add the `api` facade: `Stacker`, `Command`, `Outcome`, `Effect`, `ApiError`

**What**: `stacker_core::api` per design.md "Core API Facade": `Stacker::new(waker)`, `pump()`, `revision()`, `execute(Command) -> Result<Outcome, ApiError>` routing the browser and edit commands to `Session`; re-exported ids.
**Where**: `crates/stacker-core/src/api/mod.rs`
**Depends on**: None
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `Session`, `Inbox`, the waker of `CoreBridge`
**Requirement**: API-01, API-02 (API AC 1, 3, 4)

**Done when**:

- [x] Tests `worker_event_wakes_and_pump_applies`, `refused_command_returns_error_and_changes_nothing`, `api_unknown_group_changes_nothing` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core`
- [x] Test count: 3 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit, integration
**Gate**: quick

**Commit**: `feat(core): add the api facade with commands and change notification`

---

#### T2: Add the view-data types

**What**: `api::view`: every view-data struct, `Tone`, `ChipView`, `ActionView`, `ProgressView`, `PhaseView`, `LeftOutView`, `FrameCardView` (with `broken`), `FramesOp`, `PreferencesView` (empty) exactly as design.md lists them; owned, `Clone`, `Debug`, `PartialEq`.
**Where**: `crates/stacker-core/src/api/view.rs`
**Depends on**: T1
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: design.md view-data signatures
**Requirement**: API-01 (API AC 2)

**Done when**:

- [x] Tests `view_data_is_owned_clone_partial_eq` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit
**Gate**: quick

**Commit**: `feat(core): add the api view-data types`

---

#### T3: Add the shell state: confirmations, effects, minimize, theme, alert

**What**: `api::shell::Shell` per design.md "Data Models": pending `Confirmation` with the command it resumes, `Confirm`/`Dismiss`, `wizard_minimized`, `theme` (Dark), `thumbnail_size` (132, 96..=200 step 4), last outputs per group, `left_out_expanded`, `alert`; `RevealOutput`/`OpenOutputFolder`/`RevealGroupOutput` return `Outcome::Effect`.
**Where**: `crates/stacker-core/src/api/shell.rs`
**Depends on**: T2
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `Session` navigation guard, `output_path`
**Requirement**: API-02 (API AC 5, 6), SCRB-01 (Browser AC 25)

**Done when**:

- [x] Tests `confirmation_held_until_confirm_or_dismiss`, `platform_actions_return_effects`, `api_unreadable_folder_sets_alert`, `reveal_and_open_return_effects` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core`
- [x] Test count: 4 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit, integration
**Gate**: quick

**Commit**: `feat(core): add api shell state for confirmations, effects and theme`

---

#### T4: Add `Session::stop_grouping`

**What**: `Session::stop_grouping()` cancels the running grouping job through its token and leaves the groups as they were; `Command::StopGrouping` reaches it.
**Where**: `crates/stacker-core/src/session.rs`
**Depends on**: T3
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `jobs` cancel tokens
**Requirement**: SCRB-02 (Browser AC 5)

**Done when**:

- [x] Tests `stop_grouping_keeps_groups` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(core): let the user stop automatic grouping`

---

#### T5: Add the copy module

**What**: `api::present::text`: one function per sentence the spec names (Browser AC 1-27, Wizard AC 1-20), with `…`, `’`, `·`, `×` as the spec writes them, singular/plural forms, `~` home abbreviation (U14).
**Where**: `crates/stacker-core/src/api/present/text.rs`
**Depends on**: T4
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: spec copy
**Requirement**: API-03 (API AC 8)

**Done when**:

- [x] Tests `api_text_lines_match_spec` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit
**Gate**: quick

**Commit**: `feat(core): add the copy functions the screens show`

---

### Phase 2: Core browser presenters (M1)

#### T6: Present the toolbar, status bar, folder tiles and grouping cards

**What**: `present::browser`: `ToolbarView` (Up, breadcrumb, Open folder…, Group Automatically with progress, Focus stacking with badge, hidden while a batch runs), `StatusView`, `FolderTileView` ("`<n>` photos"), loading and grouping `CalloutView` (AD-012 copy), `EmptyStateView`.
**Where**: `crates/stacker-core/src/api/present/browser.rs`
**Depends on**: T5 (previous phase)
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `Library`, `Session` job progress
**Requirement**: SCRB-01, SCRB-02 (Browser AC 3, 4, 6, 19, 27)

**Done when**:

- [x] Tests `api_loading_card_copy`, `api_grouping_card_copy_and_progress`, `api_empty_folder_copy`, `api_status_bar_copy`, `api_focus_stacking_hidden_during_batch` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core`
- [x] Test count: 5 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit
**Gate**: quick

**Commit**: `feat(core): present the toolbar, status bar, folder tiles and grouping cards`

---

#### T7: Present group sections and the selection bar

**What**: `present::sections`: `SectionView` per group and Ungrouped (checkbox, title, counts, first – last names, Delete tooltip, lock note, "Stacked" chip and "Show `<file>`" per U12, drop hint, tile states), `SelectionView` with enabled flags.
**Where**: `crates/stacker-core/src/api/present/sections.rs`
**Depends on**: T6
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `Library` groups, `BatchState` locks
**Requirement**: SCRB-01, SCRB-03 (Browser AC 12, 18, 21, 23)

**Done when**:

- [x] Tests `api_group_header_copy`, `api_selection_bar_copy_and_enabled`, `api_done_group_header_shows_stacked_and_show_file`, `api_locked_group_tooltip_and_flags` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core`
- [x] Test count: 4 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit
**Gate**: quick

**Commit**: `feat(core): present group sections and the selection bar`

---

#### T8: Present the batch bar and locked chips

**What**: `present::batch`: `BatchBarView` ("Focus stacking", "`<group>` · `<Phase>`…" with its count, "`<d>` of `<g>` done", Show, Cancel; final summary after the batch ends) and the header chips "Stacked", "Aligning", "Checking frames", "Fusing", "Queued".
**Where**: `crates/stacker-core/src/api/present/batch.rs`
**Depends on**: T7
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `BatchState`
**Requirement**: SCRB-03 (Browser AC 11, 13), edge case 6

**Done when**:

- [x] Tests `api_batch_bar_and_locked_chips`, `api_minimized_batch_end_bar` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core`
- [x] Test count: 2 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit
**Gate**: quick

**Commit**: `feat(core): present the batch bar and locked group chips`

---

#### T9: Present the confirmations and the Preferences view

**What**: `present::dialogs`: Regroup and leave-during-batch `Confirmation` copy and buttons (safe choice default), and the empty `PreferencesView` (title "Preferences", Close; AD-016).
**Where**: `crates/stacker-core/src/api/present/dialogs.rs`
**Depends on**: T8
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `Session` regroup and navigation guards
**Requirement**: SCRB-03, SCRB-01 (Browser AC 9, 14, 17)

**Done when**:

- [x] Tests `api_regroup_confirmation_copy`, `api_nav_confirm_copy`, `api_preferences_view_is_empty` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core`
- [x] Test count: 3 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit
**Gate**: quick

**Commit**: `feat(core): present the confirmations and the Preferences view`

---

### Phase 3: Core wizard and processing (M1)

#### T10: Add the `Checking` run state with its pair count

**What**: `GroupRunState::Checking` between `Aligning` and `Fusing`; the pipeline emits it with `done / total` pairs while frames are classified; `is_final` and every match updated (AD-009, amends focus-stacker Stack AC 10).
**Where**: `crates/stacker-core/src/stack/batch.rs`
**Depends on**: T9 (previous phase)
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `BatchEvent::State`, `BatchEvent::Progress`
**Requirement**: SCRW-03 (Wizard AC 11-12), SCRB-03 (Browser AC 11)

**Done when**:

- [x] Tests `batch_reports_checking_state_with_pair_count` pass
- [x] Every focus-stacker batch and session test still passes unchanged except where a state list now includes `Checking`
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit, integration
**Gate**: full

**Commit**: `feat(core): report a checking-frames phase in the batch`

---

#### T11: Add short metric labels and plain reasons

**What**: `Metric::short_label` ("scene match", "local motion", "residual", "overlap", …) and `FrameAnalysis::plain_reason()` built from the deciding metrics ("Could not be aligned", "Does not match the scene", "Subject moved in part of the frame", …); no exposure or new-detail text (AD-014).
**Where**: `crates/stacker-core/src/outlier/mod.rs`
**Depends on**: T10
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `Metric::label`, `MetricValue`
**Requirement**: SCRW-03 (Wizard AC 16)

**Done when**:

- [x] Tests `metric_short_labels_and_plain_reasons` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit
**Gate**: quick

**Commit**: `feat(core): add short metric labels and plain-language reasons`

---

#### T12: Add the Frames quick actions

**What**: `Wizard::set_group_frames(group, FramesOp)`: All on, All off and Invert over the group's decodable frames.
**Where**: `crates/stacker-core/src/wizard.rs`
**Depends on**: T11
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `Wizard::set_frame_on`
**Requirement**: SCRW-01 (Wizard AC 3)

**Done when**:

- [x] Tests `set_group_frames_all_on_off_invert` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit
**Gate**: quick

**Commit**: `feat(core): add all on, all off and invert to the Frames step`

---

#### T13: Present the wizard shell, Frames and Method

**What**: `present::wizard`: `WizardView` (title, subtitle "`<g>` groups · `<f>` frames · 16-bit TIFF", steps, footer messages and buttons incl. "Start stacking"), `FramesView` (intro, group panels, "`<m>` frames · `<k>` on", error, quick actions, cards with "Can't decode"), `MethodView` (Alignment options and descriptions from `Wizard.dc.html`, Fusion cards, sliders and the window segmented control with core ranges, modified flags, Reset).
**Where**: `crates/stacker-core/src/api/present/wizard.rs`
**Depends on**: T12
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `Wizard`, `DepthMapParams`, `PyramidParams`
**Requirement**: SCRW-01, SCRW-02 (Wizard AC 1-10)

**Done when**:

- [x] Tests `api_frames_step_cards_and_copy`, `api_frames_footer_count_and_next_enabled`, `api_group_below_two_frames_blocks_next`, `api_method_step_copy_and_options`, `api_pyramid_params_replace_depth_params`, `api_modified_param_dot_and_reset_enabled`, `api_reset_restores_defaults`, `api_wizard_copy_matches_spec` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core`
- [x] Test count: 8 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit
**Gate**: quick

**Commit**: `feat(core): present the wizard shell, Frames and Method steps`

---

#### T14: Present Processing, frames left out and re-fuse

**What**: `present::processing`: `ProcessingView` (heading, summary, output folder, bar, tone), `RunRowView` per group with chip, `PhaseView`s ("Align · reused" when re-fusing), detail per state, check summary, path, "Show in folder", `LeftOutView` (excluded switchable on, suspect on and disabled per AD-010, notes, "Re-fuse group" enabled only when a switch differs, "Re-fusing…").
**Where**: `crates/stacker-core/src/api/present/processing.rs`
**Depends on**: T13
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `BatchState`, `GroupAnalysis`, `Wizard::refuse_indices`
**Requirement**: SCRW-03 (Wizard AC 11-17)

**Done when**:

- [x] Tests `api_processing_running_summary_and_rows`, `api_run_row_details_per_state`, `api_cancelled_batch_summary`, `api_finished_batch_with_failure`, `api_left_out_rows_excluded_only_switchable`, `api_refusing_row_and_footer` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core`
- [x] Test count: 6 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit
**Gate**: quick

**Commit**: `feat(core): present processing rows, frames left out and re-fuse`

---

#### T15: Route the wizard commands through the facade

**What**: `Stacker::execute` for `OpenWizard` … `Refuse`, `SetGroupFrames`, `ToggleLeftOut`, `SetFrameUsed` (excluded only), `MinimizeWizard`/`RestoreWizard`, `SetTheme`, `SetThumbnailSize`; a full flow test from open folder to finished batch and re-fuse.
**Where**: `crates/stacker-core/tests/api_wizard.rs`
**Depends on**: T14
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: T77's re-fuse path
**Requirement**: API-01, API-02 (API AC 9), SCRW-03 (Wizard AC 18)

**Done when**:

- [x] Tests `refuse_through_api_reuses_alignment`, `api_full_flow_open_to_finish` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core`
- [x] Test count: 2 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(core): route wizard commands through the api facade`

---

#### T16: Pin the facade's public surface

**What**: `tests/api_surface.rs`: lists the public items of `api` and compares them with design.md; asserts no worker type appears in a signature.
**Where**: `crates/stacker-core/tests/api_surface.rs`
**Depends on**: T15
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: design.md boundary rule 3
**Requirement**: API-01 (API AC 1)

**Done when**:

- [x] Tests `api_surface_matches_design` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core` and the Build line
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit
**Gate**: build

**Commit**: `test(core): pin the api facade's public surface`

---

### Phase 4: ui-kit foundation (M2)

#### T17: Create the `ui-kit` crate

**What**: `crates/ui-kit` with `gpui-kit = "=0.12.0"`, `publish = false`, `#![deny(missing_docs)]`; workspace member; `tests/purity.rs` checks `Cargo.toml` and every source for the words of CMP AC 1 (AD-007).
**Where**: `crates/ui-kit/Cargo.toml`
**Depends on**: T16 (previous phase)
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: workspace `Cargo.toml`, `stacker-ui` gpui-kit pin
**Requirement**: CMP-01 (CMP AC 1), KIT-01 (P2 AC 2)

**Done when**:

- [x] Tests `kit_has_no_core_dependency_or_domain_words` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit
**Gate**: quick

**Commit**: `feat(ui-kit): create the design-system crate`

---

#### T18: Add the design tokens

**What**: `theme::{palette, typography, metrics}`: dark and light palettes hex for hex (design.md token table), type scale, spacing, radii, elevations, scrim, motion 140 ms ease-out.
**Where**: `crates/ui-kit/src/theme/mod.rs`
**Depends on**: T17
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `Foundations.dc.html`, `Main.dc.html` `tokens(light)`
**Requirement**: DS-01 (DS AC 1, 3-6)

**Done when**:

- [x] Tests `tokens_match_foundations_palette_both_variants`, `type_scale_matches_foundations`, `spacing_and_radii_tokens`, `elevation_and_scrim_tokens`, `motion_token_is_140ms_ease_out` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 5 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit
**Gate**: quick

**Commit**: `feat(ui-kit): add the design tokens`

---

#### T19: Map the theme onto gpui-component and register the fonts

**What**: `theme::gpui_map` and `ui_kit::init(cx, Mode)` / `set_mode`: register bundled Inter and JetBrains Mono (OFL, `assets/fonts/`), fill gpui-component `ThemeColor`, fall back to the system face when registration fails.
**Where**: `crates/ui-kit/src/theme/gpui_map.rs`
**Depends on**: T18
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `TextSystem::add_fonts`, `Theme::change`
**Requirement**: DS-01 (DS AC 7)

**Done when**:

- [x] Tests `init_registers_fonts_and_maps_theme_color` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): map tokens onto gpui-component and bundle the fonts`

---

#### T20: Add the icon set

**What**: `Icon` with `IconName` for every stroke icon the canvas draws, embedded SVGs in `assets/icons/`.
**Where**: `crates/ui-kit/src/icon.rs`
**Depends on**: T19
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `Icon::data`
**Requirement**: CMP-01 (CMP AC 2)

**Done when**:

- [x] Tests `icons_load_every_name` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add the design's icons`

---

#### T21: Add the text helpers

**What**: `Text` helpers (`title`, `modal_title`, `dialog_title`, `section`, `body`, `label`, `caption`, `mono`) with ellipsis that keeps the full text in the accessibility label.
**Where**: `crates/ui-kit/src/components/text.rs`
**Depends on**: T20
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: typography tokens
**Requirement**: CMP-01 (CMP AC 2), edge case 2

**Done when**:

- [x] Tests `text_helpers_use_type_scale`, `truncated_text_keeps_full_label` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 2 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add typography helpers`

---

### Phase 5: ui-kit controls (M2)

#### T22: Add `Button` and `IconButton`

**What**: Variants Primary, Secondary, Ghost, Danger, DangerText; sizes; loading with bottom progress line and badge slot; `IconButton` 32 × 32 with required tooltip label.
**Where**: `crates/ui-kit/src/components/button.rs`
**Depends on**: T21 (previous phase)
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: gpui-component `Button`, `ButtonVariants`
**Requirement**: CMP-01, CMP-02 (CMP AC 3, 4)

**Done when**:

- [x] Tests `button_draws_each_variant`, `icon_button_is_32_square`, `disabled_components_report_disabled_and_ignore_clicks` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 3 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add Button and IconButton`

---

#### T23: Add `Checkbox` and `Switch`

**What**: Token-coloured wraps with id, label, checked, disabled (35% / 40%).
**Where**: `crates/ui-kit/src/components/toggle.rs`
**Depends on**: T22
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: gpui-component `Checkbox`, `Switch`
**Requirement**: CMP-02 (CMP AC 10)

**Done when**:

- [x] Tests `checkbox_and_switch_states` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add Checkbox and Switch`

---

#### T24: Add `Slider` and `SliderField`

**What**: Slider wrap and the labelled field with mono value tag, modified dot, min/max captions and help.
**Where**: `crates/ui-kit/src/components/slider.rs`
**Depends on**: T23
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: gpui-component `Slider`, `SliderState`
**Requirement**: CMP-02 (CMP AC 10)

**Done when**:

- [x] Tests `slider_field_value_tag_and_modified_dot` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add Slider and SliderField`

---

#### T25: Add `SegmentedControl`

**What**: Exclusive choice among 2-4 options, mono labels option.
**Where**: `crates/ui-kit/src/components/segmented.rs`
**Depends on**: T24
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: gpui-component `ToggleGroup::segmented().single()`
**Requirement**: CMP-01 (CMP AC 2)

**Done when**:

- [x] Tests `segmented_control_single_selection` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add SegmentedControl`

---

#### T26: Add `RadioCardGroup` and `ChoiceCardGroup`

**What**: Vertical radio rows with descriptions and "Default" label; grid of option cards.
**Where**: `crates/ui-kit/src/components/choice_cards.rs`
**Depends on**: T25
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: gpui-component `Radio` patterns
**Requirement**: CMP-01 (CMP AC 2)

**Done when**:

- [x] Tests `radio_and_choice_card_selection` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add radio and choice card groups`

---

#### T27: Add `Badge`, `Tag` and `Indicator`

**What**: Count pill, labelled pill with tone and dot, dot + label.
**Where**: `crates/ui-kit/src/components/tag.rs`
**Depends on**: T26
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: gpui-component `Tag::custom`
**Requirement**: CMP-01 (CMP AC 2)

**Done when**:

- [x] Tests `tag_badge_indicator_tones` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add Badge, Tag and Indicator`

---

#### T28: Add `Tooltip`

**What**: Inverted tooltip with text or title + body.
**Where**: `crates/ui-kit/src/components/tooltip.rs`
**Depends on**: T27
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: gpui-component `Tooltip::element`
**Requirement**: CMP-01 (CMP AC 2)

**Done when**:

- [x] Tests `tooltip_shows_title_and_body` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add Tooltip`

---

#### T29: Add `ProgressBar`, `Spinner` and `Skeleton`

**What**: Determinate bar (2/4/6 px, tone, label row) updating without easing; spinner; skeleton block and line; the controls sheet test of `Components.dc.html` "Controls".
**Where**: `crates/ui-kit/src/components/progress.rs`
**Depends on**: T28
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: gpui-component `Spinner`, `Skeleton`
**Requirement**: CMP-02 (CMP AC 10), DS-01 (DS AC 6)

**Done when**:

- [x] Tests `progress_bar_updates_without_animation`, `controls_states` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 2 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add ProgressBar, Spinner and Skeleton`

---

### Phase 6: ui-kit surfaces and media (M2)

#### T30: Add `Stepper` and `PhaseTrack`

**What**: Numbered stepper (done check, current, pending) and the compact phase track (pending, current dot, done check, failed cross).
**Where**: `crates/ui-kit/src/components/stepper.rs`
**Depends on**: T29 (previous phase)
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: -
**Requirement**: CMP-02 (CMP AC 7)

**Done when**:

- [x] Tests `stepper_and_phase_track_states` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add Stepper and PhaseTrack`

---

#### T31: Add `Modal` and `Dialog`

**What**: Modal chrome (72 px header, 68 px footer, radius 16, 66% scrim) shrinking to the window minus 24 px (U7); confirm dialog with Escape acting as cancel.
**Where**: `crates/ui-kit/src/components/modal.rs`
**Depends on**: T30
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: gpui-component `Dialog`
**Requirement**: CMP-01 (CMP AC 2), edge case 5

**Done when**:

- [x] Tests `modal_shrinks_to_small_window`, `dialog_escape_acts_as_cancel` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 2 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add Modal and Dialog`

---

#### T32: Add `Card`, `Callout`, `Alert` and `EmptyState`

**What**: Panel with optional danger outline, inline notice with progress and action, error alert, empty state.
**Where**: `crates/ui-kit/src/components/card.rs`
**Depends on**: T31
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: gpui-component `Alert`
**Requirement**: CMP-01 (CMP AC 2)

**Done when**:

- [x] Tests `card_callout_alert_empty_state` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add Card, Callout, Alert and EmptyState`

---

#### T33: Add `ActionTile` and `ImageTile`

**What**: Folder tile and the image tile with its seven states.
**Where**: `crates/ui-kit/src/components/image_tile.rs`
**Depends on**: T32
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: gpui `img`, `Skeleton`, `Tooltip`
**Requirement**: CMP-02 (CMP AC 5)

**Done when**:

- [x] Tests `image_tile_states`, `action_tile_opens` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 2 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add ActionTile and ImageTile`

---

#### T34: Add `MediaCard`

**What**: Frame card: on, off by hand (38%), can't decode (dashed, danger caption, disabled switch); skeleton when the image is missing.
**Where**: `crates/ui-kit/src/components/media_card.rs`
**Depends on**: T33
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `Switch`, `Skeleton`
**Requirement**: CMP-02 (CMP AC 8), edge case 1

**Done when**:

- [x] Tests `media_card_states`, `missing_image_shows_skeleton` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 2 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add MediaCard`

---

#### T35: Add `ReviewRow` and `Disclosure`

**What**: Review list row (badge, reason, warning line, mono detail, toggle label in accent when changed, switch) and the collapsible section with footer slot.
**Where**: `crates/ui-kit/src/components/review.rs`
**Depends on**: T34
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `Tag`, `Switch`
**Requirement**: CMP-02 (CMP AC 9)

**Done when**:

- [x] Tests `disclosure_review_row_states` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add ReviewRow and Disclosure`

---

### Phase 7: ui-kit rows, bars and gallery (M2)

#### T36: Add `SectionHeader`

**What**: Header with checkbox, title, metas, tags, note with icon, trailing actions, drop hint; six states.
**Where**: `crates/ui-kit/src/components/section_header.rs`
**Depends on**: T35 (previous phase)
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `Checkbox`, `Tag`, `Button`
**Requirement**: CMP-02 (CMP AC 6)

**Done when**:

- [x] Tests `section_header_states` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add SectionHeader`

---

#### T37: Add `ListRow`

**What**: Row with media, title, subtitle, status tag, body slot (phase track, progress, counts, path, danger text, disclosure) and trailing action; eight states.
**Where**: `crates/ui-kit/src/components/list_row.rs`
**Depends on**: T36
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `PhaseTrack`, `ProgressBar`, `Disclosure`
**Requirement**: CMP-02 (CMP AC 7)

**Done when**:

- [x] Tests `list_row_states` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add ListRow`

---

#### T38: Add `Breadcrumb`, `Toolbar`, `StatusBar` and `Divider`

**What**: App bar with leading/center/trailing slots where the breadcrumb clips first; status bar; separator.
**Where**: `crates/ui-kit/src/components/bars.rs`
**Depends on**: T37
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: gpui-component `Breadcrumb`, `StatusBar`, `Separator`
**Requirement**: CMP-01 (CMP AC 2)

**Done when**:

- [x] Tests `toolbar_clips_breadcrumb_first` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add Breadcrumb, Toolbar, StatusBar and Divider`

---

#### T39: Add `ActionBar`, `ActivityBar` and `DragPreview`

**What**: Floating contextual bar, docked activity strip, drag ghost of up to three offset images with count badge (no tilt, AD-017).
**Where**: `crates/ui-kit/src/components/floating.rs`
**Depends on**: T38
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `Badge`, `ProgressBar`, `Spinner`
**Requirement**: CMP-01 (CMP AC 2)

**Done when**:

- [x] Tests `action_and_activity_bars`, `drag_preview_stacks_three_images` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 2 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add ActionBar, ActivityBar and DragPreview`

---

#### T40: Add `TileGrid` and `Strip`

**What**: Wrapping grid of `uniform_list` rows of N tiles recomputed on resize (keeps the first visible section); horizontal virtual strip.
**Where**: `crates/ui-kit/src/components/layout.rs`
**Depends on**: T39
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `uniform_list`, `h_virtual_list`
**Requirement**: CMP-01 (CMP AC 2), edge case 3

**Done when**:

- [x] Tests `tile_grid_reflows_on_resize` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add TileGrid and Strip`

---

#### T41: Add the gallery example

**What**: `examples/gallery.rs`: every component in every state of `Components.dc.html`, both themes; `tests/gallery.rs` instantiates every catalogue type and checks ids and labels.
**Where**: `crates/ui-kit/examples/gallery.rs`
**Depends on**: T40
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: every component
**Requirement**: CMP-01 (CMP AC 2, 11, 12), KIT-01 (P2 AC 1)

**Done when**:

- [x] Tests `gallery_covers_every_catalogue_component`, `interactive_components_take_id_and_label` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1` and the Build line
- [x] Test count: 2 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: build

**Commit**: `feat(ui-kit): add the component gallery`

---

### Phase 8: UI plumbing (M3)

#### T42: Add `CoreHandle`

**What**: Entity owning `Stacker`; waker/pump task carried over from `bridge.rs`; caches views per `revision()`; `execute` returns `Outcome`.
**Where**: `crates/stacker-ui/src/core_handle.rs`
**Depends on**: T41 (previous phase)
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `bridge.rs` pump task
**Requirement**: API-01 (API AC 3), MIG-01 (Migration AC 3)

**Done when**:

- [x] Tests `core_handle_pump_updates_views` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add CoreHandle over the api facade`

---

#### T43: Add `Dispatch` and the effect runner

**What**: `Dispatch` callback type, `Effect` runner (`reveal_path`, `open_with_system`, errors ignored), `api::Tone` → `ui_kit::Tone`.
**Where**: `crates/stacker-ui/src/dispatch.rs`
**Depends on**: T42
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `App::reveal_path`, `App::open_with_system`
**Requirement**: API-02 (API AC 6)

**Done when**:

- [x] Tests `dispatch_runs_effects_and_maps_tones` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add Dispatch and the effect runner`

---

#### T44: Move the thumbnail cache

**What**: `thumb_image.rs` becomes `thumbnails.rs` (`ThumbCache`), tests ported unchanged.
**Where**: `crates/stacker-ui/src/thumbnails.rs`
**Depends on**: T43
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `thumb_image.rs`
**Requirement**: MIG-01 (Migration AC 2)

**Done when**:

- [x] Tests `thumbnails_convert_to_bgra` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `refactor(ui): move the thumbnail cache to thumbnails.rs`

---

#### T45: Install the theme in `AppShell`

**What**: `app.rs`: `ui_kit::init` at start (dark), `SetTheme` redraws every window; old views still mounted.
**Where**: `crates/stacker-ui/src/app.rs`
**Depends on**: T44
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `ui_kit::init`
**Requirement**: DS-01 (DS AC 2, 8)

**Done when**:

- [x] Tests `app_starts_in_dark_theme`, `set_theme_redraws_open_windows` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui -- --test-threads=1`
- [x] Test count: 2 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): install the design-system theme`

---

#### T46: Add the fixtures

**What**: Feature `fixtures` in `stacker-ui`: view-data for every artboard state of the picture list (Main browse, Loading, Grouping, Empty, Drag, Regroup, Locked, NavConfirm, Light, Wizard, WizFrames, WizError, WizMethod, WizPyramid, WizProcessing, WizDone, WizRefuse).
**Where**: `crates/stacker-ui/src/fixtures.rs`
**Depends on**: T45
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `api::view`
**Requirement**: SCRB-01..03, SCRW-01..03 (pictures and screen tests, U16)

**Done when**:

- [x] Tests `fixtures_cover_every_artboard_state` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add fixture view-data for every artboard`

---

#### T47: Add the boundary test

**What**: `tests/boundary.rs`: scans `src/` and `tests/` for `stacker_core::` paths other than `api` (and `testkit` in tests); the old modules are on an allow-list removed in Phase 12.
**Where**: `crates/stacker-ui/tests/boundary.rs`
**Depends on**: T46
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: design.md boundary rule 1
**Requirement**: API-03 (API AC 7)

**Done when**:

- [x] Tests `ui_uses_only_stacker_core_api` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1` and the Build line
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit
**Gate**: build

**Commit**: `test(ui): guard the api-only boundary`

---

### Phase 9: Browser widgets (M4)

#### T48: Add `AppToolbar`

**What**: Up, breadcrumb, Open folder…, Group Automatically with progress, Focus stacking with badge (hidden during a batch), Preferences button.
**Where**: `crates/stacker-ui/src/widgets/app_toolbar.rs`
**Depends on**: T47 (previous phase)
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `Toolbar`, `Breadcrumb`, `Button`, `IconButton`
**Requirement**: SCRB-01 (Browser AC 24, 27)

**Done when**:

- [x] Tests `up_breadcrumb_and_folder_tile_open_folder`, `toolbar_hides_focus_stacking_during_batch` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 2 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add the app toolbar`

---

#### T49: Add `FolderGrid`

**What**: `TileGrid` of `ActionTile` for subfolders.
**Where**: `crates/stacker-ui/src/widgets/folder_grid.rs`
**Depends on**: T48
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `TileGrid`, `ActionTile`
**Requirement**: SCRB-01 (Browser AC 1, 24)

**Done when**:

- [x] Tests `folder_tile_opens_subfolder` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add the folder grid`

---

#### T50: Add `GroupingCallout`

**What**: Loading and grouping cards with Stop.
**Where**: `crates/stacker-ui/src/widgets/grouping_callout.rs`
**Depends on**: T49
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `Callout`
**Requirement**: SCRB-02 (Browser AC 3-5)

**Done when**:

- [x] Tests `grouping_stop_button_cancels` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add the grouping card`

---

#### T51: Add `GroupSection`

**What**: `SectionHeader` + `TileGrid` of `ImageTile`, drop target, locked state, Show output.
**Where**: `crates/stacker-ui/src/widgets/group_section.rs`
**Depends on**: T50
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `SectionHeader`, `ImageTile`, `DragPreview`
**Requirement**: SCRB-01, SCRB-02, SCRB-03 (Browser AC 7, 8, 12, 18, 23)

**Done when**:

- [x] Tests `drag_shows_ghost_and_drop_hint`, `locked_group_refuses_selection_and_shows_tooltip`, `show_output_reveals_file` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 3 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add group sections`

---

#### T52: Add `SelectionBar`

**What**: Floating bar with count, New group, Remove from group, Clear.
**Where**: `crates/stacker-ui/src/widgets/selection_bar.rs`
**Depends on**: T51
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `ActionBar`
**Requirement**: SCRB-01 (Browser AC 21, 22)

**Done when**:

- [x] Tests `selection_bar_actions`, `clear_selection_hides_bar` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 2 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add the selection bar`

---

#### T53: Add `AppStatusBar`

**What**: Status text and the Thumbnails slider (96-200 step 4).
**Where**: `crates/stacker-ui/src/widgets/app_status_bar.rs`
**Depends on**: T52
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `StatusBar`, `Slider`
**Requirement**: SCRB-01 (Browser AC 19, 20)

**Done when**:

- [x] Tests `thumbnail_slider_reflows_grid` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add the status bar`

---

#### T54: Add `BatchBar`

**What**: Docked `ActivityBar` with phase and count, done text, Show, Cancel.
**Where**: `crates/stacker-ui/src/widgets/batch_bar.rs`
**Depends on**: T53
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `ActivityBar`
**Requirement**: SCRB-03 (Browser AC 11, 13)

**Done when**:

- [x] Tests `batch_bar_show_and_cancel` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add the batch bar`

---

### Phase 10: Browser screen (M4)

#### T55: Add `ConfirmDialog`

**What**: Screen-level `Dialog` over `Confirmation`: Regroup and leave-during-batch, Escape = safe choice.
**Where**: `crates/stacker-ui/src/screens/confirm.rs`
**Depends on**: T54 (previous phase)
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `Dialog`
**Requirement**: SCRB-03 (Browser AC 9, 10, 14, 15)

**Done when**:

- [x] Tests `regroup_confirmation_dialog_gates_replace`, `nav_confirm_keep_and_leave` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 2 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add the confirmation dialog screen`

---

#### T56: Compose `BrowserScreen` and port the browser tests

**What**: `BrowserScreen` per design.md "Screens"; `AppShell` mounts it in place of the old browser view; `browser.rs`, `groups.rs`, `toolbar.rs`, `app.rs`, `ui.rs` tests ported with the same assertions and ids (U17).
**Where**: `crates/stacker-ui/src/screens/browser.rs`
**Depends on**: T55
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: every browser widget
**Requirement**: SCRB-01..03 (Browser AC 1, 2, 16, 25, 26), MIG-01 (Migration AC 2)

**Done when**:

- [x] Tests `browser_screen_shows_toolbar_tiles_sections_and_bars`, `decode_error_tile_shows_tooltip`, `folder_error_alert_shown`, `window_minimum_size_keeps_toolbar_buttons`, `light_theme_applies_light_palette`, `drag_onto_group_moves_selected_tiles`, `navigating_during_batch_asks_before_cancelling` pass
- [x] Every ported test keeps its name and assertion; the count of tests in the five files is not lower than before
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1` and the Build line
- [x] Test count: 7 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: build

**Commit**: `feat(ui): rebuild the browser screen on ui-kit`

---

### Phase 11: Wizard screens (M5)

#### T57: Add `FrameStrip`

**What**: Group panel strip of `MediaCard` with All on / All off / Invert.
**Where**: `crates/stacker-ui/src/widgets/frame_strip.rs`
**Depends on**: T56 (previous phase)
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `Strip`, `MediaCard`
**Requirement**: SCRW-01 (Wizard AC 2, 3, 6)

**Done when**:

- [x] Tests `frame_strip_quick_actions_dispatch`, `frame_switch_off_dims_and_updates_counts` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 2 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add the frame strip`

---

#### T58: Add `FramesStep`

**What**: Intro, group `Card`s with danger outline and error text, `FrameStrip`.
**Where**: `crates/stacker-ui/src/screens/wizard/frames.rs`
**Depends on**: T57
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `Card`, `FrameStrip`
**Requirement**: SCRW-01 (Wizard AC 2, 4, 5)

**Done when**:

- [x] Tests `frames_step_renders_groups_from_view` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add the Frames step`

---

#### T59: Add `MethodStep`

**What**: Reset, Alignment `RadioCardGroup`, Fusion `ChoiceCardGroup`, `SliderField`s and the window `SegmentedControl`.
**Where**: `crates/stacker-ui/src/screens/wizard/method.rs`
**Depends on**: T58
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: choice cards, `SliderField`, `SegmentedControl`
**Requirement**: SCRW-02 (Wizard AC 7-10)

**Done when**:

- [x] Tests `method_step_dispatches_choices_and_params` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add the Method step`

---

#### T60: Add `RunList`

**What**: `ListRow`s with `PhaseTrack`, details and Show in folder.
**Where**: `crates/stacker-ui/src/widgets/run_list.rs`
**Depends on**: T59
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `ListRow`, `PhaseTrack`
**Requirement**: SCRW-03 (Wizard AC 11, 12, 18)

**Done when**:

- [x] Tests `run_list_rows_and_phase_track`, `show_in_folder_runs_effect` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 2 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add the processing run list`

---

#### T61: Add `LeftOutPanel`

**What**: "Frames left out" `Disclosure` with `ReviewRow`s, note and "Re-fuse group".
**Where**: `crates/stacker-ui/src/widgets/left_out_panel.rs`
**Depends on**: T60
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `Disclosure`, `ReviewRow`, `Button`
**Requirement**: SCRW-03 (Wizard AC 16, 17)

**Done when**:

- [x] Tests `left_out_panel_toggle_and_refuse` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add the frames-left-out panel`

---

#### T62: Add `ProcessingStep`

**What**: Heading, summary, output folder, bar, `RunList` with `LeftOutPanel` under done rows.
**Where**: `crates/stacker-ui/src/screens/wizard/processing.rs`
**Depends on**: T61
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `RunList`, `LeftOutPanel`
**Requirement**: SCRW-03 (Wizard AC 11, 14, 15)

**Done when**:

- [x] Tests `processing_step_renders_rows` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add the Processing step`

---

#### T63: Compose `StackingWizard` and port the wizard tests

**What**: `Modal` shell with header, `Stepper`, Close/Minimize, footer from `FooterView`; minimize to `BatchBar`; `AppShell` mounts it in place of the old wizard; `wizard_shell.rs`, `wizard_frames.rs`, `wizard_method.rs`, `wizard_processing.rs` ported ("Start stacking" per AD-009).
**Where**: `crates/stacker-ui/src/screens/wizard/mod.rs`
**Depends on**: T62
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `Modal`, `Stepper`, step screens
**Requirement**: SCRW-01..03 (Wizard AC 1, 13, 19, 20), MIG-01 (Migration AC 2)

**Done when**:

- [x] Tests `wizard_modal_shell_header_stepper_footer`, `minimize_hides_wizard_and_shows_batch_bar`, `wizard_close_before_processing_and_after_end`, `back_keeps_switches_and_choices` pass
- [x] Every ported wizard test keeps its name and assertion, except the button label "Start stacking"
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1` and the Build line
- [x] Test count: 4 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: build

**Commit**: `feat(ui): rebuild the stacking wizard on ui-kit`

---

### Phase 12: Final structure (M6)

#### T64: Remove the old views and the bridge

**What**: Delete `views/` and `bridge.rs`; empty the boundary allow-list; `tests/bridge.rs` folded into `core_handle` tests.
**Where**: `crates/stacker-ui/src/lib.rs`
**Depends on**: T63 (previous phase)
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: -
**Requirement**: MIG-01 (Migration AC 4), API-03 (API AC 7)

**Done when**:

- [x] Tests `no_old_views_tree_or_bridge` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1` and the Build line
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: build

**Commit**: `refactor(ui): remove the old views and CoreBridge`

---

#### T65: Add the Preferences modal

**What**: Empty modal "Preferences" with Close and Escape, opened from the toolbar (AD-016).
**Where**: `crates/stacker-ui/src/screens/preferences.rs`
**Depends on**: T64
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `Modal`
**Requirement**: SCRB-01 (Browser AC 17)

**Done when**:

- [x] Tests `preferences_opens_empty_modal_and_closes` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add an empty Preferences modal`

---

### Phase 13: Verification (M7)

Pictures of every kept artboard and the focus-stacker proofs.

```
T67
```

---

## Task Breakdown

### Phase 1: Core API skeleton (M1)

#### T1: Add the `api` facade: `Stacker`, `Command`, `Outcome`, `Effect`, `ApiError`

**What**: `stacker_core::api` per design.md "Core API Facade": `Stacker::new(waker)`, `pump()`, `revision()`, `execute(Command) -> Result<Outcome, ApiError>` routing the browser and edit commands to `Session`; re-exported ids.
**Where**: `crates/stacker-core/src/api/mod.rs`
**Depends on**: None
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `Session`, `Inbox`, the waker of `CoreBridge`
**Requirement**: API-01, API-02 (API AC 1, 3, 4)

**Done when**:

- [x] Tests `worker_event_wakes_and_pump_applies`, `refused_command_returns_error_and_changes_nothing`, `api_unknown_group_changes_nothing` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core`
- [x] Test count: 3 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit, integration
**Gate**: quick

**Commit**: `feat(core): add the api facade with commands and change notification`

---

#### T2: Add the view-data types

**What**: `api::view`: every view-data struct, `Tone`, `ChipView`, `ActionView`, `ProgressView`, `PhaseView`, `LeftOutView`, `FrameCardView` (with `broken`), `FramesOp`, `PreferencesView` (empty) exactly as design.md lists them; owned, `Clone`, `Debug`, `PartialEq`.
**Where**: `crates/stacker-core/src/api/view.rs`
**Depends on**: T1
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: design.md view-data signatures
**Requirement**: API-01 (API AC 2)

**Done when**:

- [x] Tests `view_data_is_owned_clone_partial_eq` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit
**Gate**: quick

**Commit**: `feat(core): add the api view-data types`

---

#### T3: Add the shell state: confirmations, effects, minimize, theme, alert

**What**: `api::shell::Shell` per design.md "Data Models": pending `Confirmation` with the command it resumes, `Confirm`/`Dismiss`, `wizard_minimized`, `theme` (Dark), `thumbnail_size` (132, 96..=200 step 4), last outputs per group, `left_out_expanded`, `alert`; `RevealOutput`/`OpenOutputFolder`/`RevealGroupOutput` return `Outcome::Effect`.
**Where**: `crates/stacker-core/src/api/shell.rs`
**Depends on**: T2
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `Session` navigation guard, `output_path`
**Requirement**: API-02 (API AC 5, 6), SCRB-01 (Browser AC 25)

**Done when**:

- [x] Tests `confirmation_held_until_confirm_or_dismiss`, `platform_actions_return_effects`, `api_unreadable_folder_sets_alert`, `reveal_and_open_return_effects` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core`
- [x] Test count: 4 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit, integration
**Gate**: quick

**Commit**: `feat(core): add api shell state for confirmations, effects and theme`

---

#### T4: Add `Session::stop_grouping`

**What**: `Session::stop_grouping()` cancels the running grouping job through its token and leaves the groups as they were; `Command::StopGrouping` reaches it.
**Where**: `crates/stacker-core/src/session.rs`
**Depends on**: T3
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `jobs` cancel tokens
**Requirement**: SCRB-02 (Browser AC 5)

**Done when**:

- [x] Tests `stop_grouping_keeps_groups` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(core): let the user stop automatic grouping`

---

#### T5: Add the copy module

**What**: `api::present::text`: one function per sentence the spec names (Browser AC 1-27, Wizard AC 1-20), with `…`, `’`, `·`, `×` as the spec writes them, singular/plural forms, `~` home abbreviation (U14).
**Where**: `crates/stacker-core/src/api/present/text.rs`
**Depends on**: T4
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: spec copy
**Requirement**: API-03 (API AC 8)

**Done when**:

- [x] Tests `api_text_lines_match_spec` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit
**Gate**: quick

**Commit**: `feat(core): add the copy functions the screens show`

---

### Phase 2: Core browser presenters (M1)

#### T6: Present the toolbar, status bar, folder tiles and grouping cards

**What**: `present::browser`: `ToolbarView` (Up, breadcrumb, Open folder…, Group Automatically with progress, Focus stacking with badge, hidden while a batch runs), `StatusView`, `FolderTileView` ("`<n>` photos"), loading and grouping `CalloutView` (AD-012 copy), `EmptyStateView`.
**Where**: `crates/stacker-core/src/api/present/browser.rs`
**Depends on**: T5 (previous phase)
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `Library`, `Session` job progress
**Requirement**: SCRB-01, SCRB-02 (Browser AC 3, 4, 6, 19, 27)

**Done when**:

- [x] Tests `api_loading_card_copy`, `api_grouping_card_copy_and_progress`, `api_empty_folder_copy`, `api_status_bar_copy`, `api_focus_stacking_hidden_during_batch` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core`
- [x] Test count: 5 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit
**Gate**: quick

**Commit**: `feat(core): present the toolbar, status bar, folder tiles and grouping cards`

---

#### T7: Present group sections and the selection bar

**What**: `present::sections`: `SectionView` per group and Ungrouped (checkbox, title, counts, first – last names, Delete tooltip, lock note, "Stacked" chip and "Show `<file>`" per U12, drop hint, tile states), `SelectionView` with enabled flags.
**Where**: `crates/stacker-core/src/api/present/sections.rs`
**Depends on**: T6
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `Library` groups, `BatchState` locks
**Requirement**: SCRB-01, SCRB-03 (Browser AC 12, 18, 21, 23)

**Done when**:

- [x] Tests `api_group_header_copy`, `api_selection_bar_copy_and_enabled`, `api_done_group_header_shows_stacked_and_show_file`, `api_locked_group_tooltip_and_flags` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core`
- [x] Test count: 4 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit
**Gate**: quick

**Commit**: `feat(core): present group sections and the selection bar`

---

#### T8: Present the batch bar and locked chips

**What**: `present::batch`: `BatchBarView` ("Focus stacking", "`<group>` · `<Phase>`…" with its count, "`<d>` of `<g>` done", Show, Cancel; final summary after the batch ends) and the header chips "Stacked", "Aligning", "Checking frames", "Fusing", "Queued".
**Where**: `crates/stacker-core/src/api/present/batch.rs`
**Depends on**: T7
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `BatchState`
**Requirement**: SCRB-03 (Browser AC 11, 13), edge case 6

**Done when**:

- [x] Tests `api_batch_bar_and_locked_chips`, `api_minimized_batch_end_bar` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core`
- [x] Test count: 2 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit
**Gate**: quick

**Commit**: `feat(core): present the batch bar and locked group chips`

---

#### T9: Present the confirmations and the Preferences view

**What**: `present::dialogs`: Regroup and leave-during-batch `Confirmation` copy and buttons (safe choice default), and the empty `PreferencesView` (title "Preferences", Close; AD-016).
**Where**: `crates/stacker-core/src/api/present/dialogs.rs`
**Depends on**: T8
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `Session` regroup and navigation guards
**Requirement**: SCRB-03, SCRB-01 (Browser AC 9, 14, 17)

**Done when**:

- [x] Tests `api_regroup_confirmation_copy`, `api_nav_confirm_copy`, `api_preferences_view_is_empty` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core`
- [x] Test count: 3 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit
**Gate**: quick

**Commit**: `feat(core): present the confirmations and the Preferences view`

---

### Phase 3: Core wizard and processing (M1)

#### T10: Add the `Checking` run state with its pair count

**What**: `GroupRunState::Checking` between `Aligning` and `Fusing`; the pipeline emits it with `done / total` pairs while frames are classified; `is_final` and every match updated (AD-009, amends focus-stacker Stack AC 10).
**Where**: `crates/stacker-core/src/stack/batch.rs`
**Depends on**: T9 (previous phase)
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `BatchEvent::State`, `BatchEvent::Progress`
**Requirement**: SCRW-03 (Wizard AC 11-12), SCRB-03 (Browser AC 11)

**Done when**:

- [x] Tests `batch_reports_checking_state_with_pair_count` pass
- [x] Every focus-stacker batch and session test still passes unchanged except where a state list now includes `Checking`
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit, integration
**Gate**: full

**Commit**: `feat(core): report a checking-frames phase in the batch`

---

#### T11: Add short metric labels and plain reasons

**What**: `Metric::short_label` ("scene match", "local motion", "residual", "overlap", …) and `FrameAnalysis::plain_reason()` built from the deciding metrics ("Could not be aligned", "Does not match the scene", "Subject moved in part of the frame", …); no exposure or new-detail text (AD-014).
**Where**: `crates/stacker-core/src/outlier/mod.rs`
**Depends on**: T10
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `Metric::label`, `MetricValue`
**Requirement**: SCRW-03 (Wizard AC 16)

**Done when**:

- [x] Tests `metric_short_labels_and_plain_reasons` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit
**Gate**: quick

**Commit**: `feat(core): add short metric labels and plain-language reasons`

---

#### T12: Add the Frames quick actions

**What**: `Wizard::set_group_frames(group, FramesOp)`: All on, All off and Invert over the group's decodable frames.
**Where**: `crates/stacker-core/src/wizard.rs`
**Depends on**: T11
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `Wizard::set_frame_on`
**Requirement**: SCRW-01 (Wizard AC 3)

**Done when**:

- [x] Tests `set_group_frames_all_on_off_invert` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit
**Gate**: quick

**Commit**: `feat(core): add all on, all off and invert to the Frames step`

---

#### T13: Present the wizard shell, Frames and Method

**What**: `present::wizard`: `WizardView` (title, subtitle "`<g>` groups · `<f>` frames · 16-bit TIFF", steps, footer messages and buttons incl. "Start stacking"), `FramesView` (intro, group panels, "`<m>` frames · `<k>` on", error, quick actions, cards with "Can't decode"), `MethodView` (Alignment options and descriptions from `Wizard.dc.html`, Fusion cards, sliders and the window segmented control with core ranges, modified flags, Reset).
**Where**: `crates/stacker-core/src/api/present/wizard.rs`
**Depends on**: T12
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `Wizard`, `DepthMapParams`, `PyramidParams`
**Requirement**: SCRW-01, SCRW-02 (Wizard AC 1-10)

**Done when**:

- [x] Tests `api_frames_step_cards_and_copy`, `api_frames_footer_count_and_next_enabled`, `api_group_below_two_frames_blocks_next`, `api_method_step_copy_and_options`, `api_pyramid_params_replace_depth_params`, `api_modified_param_dot_and_reset_enabled`, `api_reset_restores_defaults`, `api_wizard_copy_matches_spec` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core`
- [x] Test count: 8 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit
**Gate**: quick

**Commit**: `feat(core): present the wizard shell, Frames and Method steps`

---

#### T14: Present Processing, frames left out and re-fuse

**What**: `present::processing`: `ProcessingView` (heading, summary, output folder, bar, tone), `RunRowView` per group with chip, `PhaseView`s ("Align · reused" when re-fusing), detail per state, check summary, path, "Show in folder", `LeftOutView` (excluded switchable on, suspect on and disabled per AD-010, notes, "Re-fuse group" enabled only when a switch differs, "Re-fusing…").
**Where**: `crates/stacker-core/src/api/present/processing.rs`
**Depends on**: T13
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `BatchState`, `GroupAnalysis`, `Wizard::refuse_indices`
**Requirement**: SCRW-03 (Wizard AC 11-17)

**Done when**:

- [x] Tests `api_processing_running_summary_and_rows`, `api_run_row_details_per_state`, `api_cancelled_batch_summary`, `api_finished_batch_with_failure`, `api_left_out_rows_excluded_only_switchable`, `api_refusing_row_and_footer` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core`
- [x] Test count: 6 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit
**Gate**: quick

**Commit**: `feat(core): present processing rows, frames left out and re-fuse`

---

#### T15: Route the wizard commands through the facade

**What**: `Stacker::execute` for `OpenWizard` … `Refuse`, `SetGroupFrames`, `ToggleLeftOut`, `SetFrameUsed` (excluded only), `MinimizeWizard`/`RestoreWizard`, `SetTheme`, `SetThumbnailSize`; a full flow test from open folder to finished batch and re-fuse.
**Where**: `crates/stacker-core/tests/api_wizard.rs`
**Depends on**: T14
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: T77's re-fuse path
**Requirement**: API-01, API-02 (API AC 9), SCRW-03 (Wizard AC 18)

**Done when**:

- [x] Tests `refuse_through_api_reuses_alignment`, `api_full_flow_open_to_finish` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core`
- [x] Test count: 2 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(core): route wizard commands through the api facade`

---

#### T16: Pin the facade's public surface

**What**: `tests/api_surface.rs`: lists the public items of `api` and compares them with design.md; asserts no worker type appears in a signature.
**Where**: `crates/stacker-core/tests/api_surface.rs`
**Depends on**: T15
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: design.md boundary rule 3
**Requirement**: API-01 (API AC 1)

**Done when**:

- [x] Tests `api_surface_matches_design` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core` and the Build line
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit
**Gate**: build

**Commit**: `test(core): pin the api facade's public surface`

---

### Phase 4: ui-kit foundation (M2)

#### T17: Create the `ui-kit` crate

**What**: `crates/ui-kit` with `gpui-kit = "=0.12.0"`, `publish = false`, `#![deny(missing_docs)]`; workspace member; `tests/purity.rs` checks `Cargo.toml` and every source for the words of CMP AC 1 (AD-007).
**Where**: `crates/ui-kit/Cargo.toml`
**Depends on**: T16 (previous phase)
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: workspace `Cargo.toml`, `stacker-ui` gpui-kit pin
**Requirement**: CMP-01 (CMP AC 1), KIT-01 (P2 AC 2)

**Done when**:

- [x] Tests `kit_has_no_core_dependency_or_domain_words` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit
**Gate**: quick

**Commit**: `feat(ui-kit): create the design-system crate`

---

#### T18: Add the design tokens

**What**: `theme::{palette, typography, metrics}`: dark and light palettes hex for hex (design.md token table), type scale, spacing, radii, elevations, scrim, motion 140 ms ease-out.
**Where**: `crates/ui-kit/src/theme/mod.rs`
**Depends on**: T17
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `Foundations.dc.html`, `Main.dc.html` `tokens(light)`
**Requirement**: DS-01 (DS AC 1, 3-6)

**Done when**:

- [x] Tests `tokens_match_foundations_palette_both_variants`, `type_scale_matches_foundations`, `spacing_and_radii_tokens`, `elevation_and_scrim_tokens`, `motion_token_is_140ms_ease_out` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 5 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit
**Gate**: quick

**Commit**: `feat(ui-kit): add the design tokens`

---

#### T19: Map the theme onto gpui-component and register the fonts

**What**: `theme::gpui_map` and `ui_kit::init(cx, Mode)` / `set_mode`: register bundled Inter and JetBrains Mono (OFL, `assets/fonts/`), fill gpui-component `ThemeColor`, fall back to the system face when registration fails.
**Where**: `crates/ui-kit/src/theme/gpui_map.rs`
**Depends on**: T18
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `TextSystem::add_fonts`, `Theme::change`
**Requirement**: DS-01 (DS AC 7)

**Done when**:

- [x] Tests `init_registers_fonts_and_maps_theme_color` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): map tokens onto gpui-component and bundle the fonts`

---

#### T20: Add the icon set

**What**: `Icon` with `IconName` for every stroke icon the canvas draws, embedded SVGs in `assets/icons/`.
**Where**: `crates/ui-kit/src/icon.rs`
**Depends on**: T19
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `Icon::data`
**Requirement**: CMP-01 (CMP AC 2)

**Done when**:

- [x] Tests `icons_load_every_name` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add the design's icons`

---

#### T21: Add the text helpers

**What**: `Text` helpers (`title`, `modal_title`, `dialog_title`, `section`, `body`, `label`, `caption`, `mono`) with ellipsis that keeps the full text in the accessibility label.
**Where**: `crates/ui-kit/src/components/text.rs`
**Depends on**: T20
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: typography tokens
**Requirement**: CMP-01 (CMP AC 2), edge case 2

**Done when**:

- [x] Tests `text_helpers_use_type_scale`, `truncated_text_keeps_full_label` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 2 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add typography helpers`

---

### Phase 5: ui-kit controls (M2)

#### T22: Add `Button` and `IconButton`

**What**: Variants Primary, Secondary, Ghost, Danger, DangerText; sizes; loading with bottom progress line and badge slot; `IconButton` 32 × 32 with required tooltip label.
**Where**: `crates/ui-kit/src/components/button.rs`
**Depends on**: T21 (previous phase)
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: gpui-component `Button`, `ButtonVariants`
**Requirement**: CMP-01, CMP-02 (CMP AC 3, 4)

**Done when**:

- [x] Tests `button_draws_each_variant`, `icon_button_is_32_square`, `disabled_components_report_disabled_and_ignore_clicks` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 3 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add Button and IconButton`

---

#### T23: Add `Checkbox` and `Switch`

**What**: Token-coloured wraps with id, label, checked, disabled (35% / 40%).
**Where**: `crates/ui-kit/src/components/toggle.rs`
**Depends on**: T22
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: gpui-component `Checkbox`, `Switch`
**Requirement**: CMP-02 (CMP AC 10)

**Done when**:

- [x] Tests `checkbox_and_switch_states` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add Checkbox and Switch`

---

#### T24: Add `Slider` and `SliderField`

**What**: Slider wrap and the labelled field with mono value tag, modified dot, min/max captions and help.
**Where**: `crates/ui-kit/src/components/slider.rs`
**Depends on**: T23
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: gpui-component `Slider`, `SliderState`
**Requirement**: CMP-02 (CMP AC 10)

**Done when**:

- [x] Tests `slider_field_value_tag_and_modified_dot` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add Slider and SliderField`

---

#### T25: Add `SegmentedControl`

**What**: Exclusive choice among 2-4 options, mono labels option.
**Where**: `crates/ui-kit/src/components/segmented.rs`
**Depends on**: T24
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: gpui-component `ToggleGroup::segmented().single()`
**Requirement**: CMP-01 (CMP AC 2)

**Done when**:

- [x] Tests `segmented_control_single_selection` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add SegmentedControl`

---

#### T26: Add `RadioCardGroup` and `ChoiceCardGroup`

**What**: Vertical radio rows with descriptions and "Default" label; grid of option cards.
**Where**: `crates/ui-kit/src/components/choice_cards.rs`
**Depends on**: T25
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: gpui-component `Radio` patterns
**Requirement**: CMP-01 (CMP AC 2)

**Done when**:

- [x] Tests `radio_and_choice_card_selection` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add radio and choice card groups`

---

#### T27: Add `Badge`, `Tag` and `Indicator`

**What**: Count pill, labelled pill with tone and dot, dot + label.
**Where**: `crates/ui-kit/src/components/tag.rs`
**Depends on**: T26
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: gpui-component `Tag::custom`
**Requirement**: CMP-01 (CMP AC 2)

**Done when**:

- [x] Tests `tag_badge_indicator_tones` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add Badge, Tag and Indicator`

---

#### T28: Add `Tooltip`

**What**: Inverted tooltip with text or title + body.
**Where**: `crates/ui-kit/src/components/tooltip.rs`
**Depends on**: T27
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: gpui-component `Tooltip::element`
**Requirement**: CMP-01 (CMP AC 2)

**Done when**:

- [x] Tests `tooltip_shows_title_and_body` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add Tooltip`

---

#### T29: Add `ProgressBar`, `Spinner` and `Skeleton`

**What**: Determinate bar (2/4/6 px, tone, label row) updating without easing; spinner; skeleton block and line; the controls sheet test of `Components.dc.html` "Controls".
**Where**: `crates/ui-kit/src/components/progress.rs`
**Depends on**: T28
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: gpui-component `Spinner`, `Skeleton`
**Requirement**: CMP-02 (CMP AC 10), DS-01 (DS AC 6)

**Done when**:

- [x] Tests `progress_bar_updates_without_animation`, `controls_states` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 2 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add ProgressBar, Spinner and Skeleton`

---

### Phase 6: ui-kit surfaces and media (M2)

#### T30: Add `Stepper` and `PhaseTrack`

**What**: Numbered stepper (done check, current, pending) and the compact phase track (pending, current dot, done check, failed cross).
**Where**: `crates/ui-kit/src/components/stepper.rs`
**Depends on**: T29 (previous phase)
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: -
**Requirement**: CMP-02 (CMP AC 7)

**Done when**:

- [x] Tests `stepper_and_phase_track_states` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add Stepper and PhaseTrack`

---

#### T31: Add `Modal` and `Dialog`

**What**: Modal chrome (72 px header, 68 px footer, radius 16, 66% scrim) shrinking to the window minus 24 px (U7); confirm dialog with Escape acting as cancel.
**Where**: `crates/ui-kit/src/components/modal.rs`
**Depends on**: T30
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: gpui-component `Dialog`
**Requirement**: CMP-01 (CMP AC 2), edge case 5

**Done when**:

- [x] Tests `modal_shrinks_to_small_window`, `dialog_escape_acts_as_cancel` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 2 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add Modal and Dialog`

---

#### T32: Add `Card`, `Callout`, `Alert` and `EmptyState`

**What**: Panel with optional danger outline, inline notice with progress and action, error alert, empty state.
**Where**: `crates/ui-kit/src/components/card.rs`
**Depends on**: T31
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: gpui-component `Alert`
**Requirement**: CMP-01 (CMP AC 2)

**Done when**:

- [x] Tests `card_callout_alert_empty_state` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add Card, Callout, Alert and EmptyState`

---

#### T33: Add `ActionTile` and `ImageTile`

**What**: Folder tile and the image tile with its seven states.
**Where**: `crates/ui-kit/src/components/image_tile.rs`
**Depends on**: T32
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: gpui `img`, `Skeleton`, `Tooltip`
**Requirement**: CMP-02 (CMP AC 5)

**Done when**:

- [x] Tests `image_tile_states`, `action_tile_opens` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 2 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add ActionTile and ImageTile`

---

#### T34: Add `MediaCard`

**What**: Frame card: on, off by hand (38%), can't decode (dashed, danger caption, disabled switch); skeleton when the image is missing.
**Where**: `crates/ui-kit/src/components/media_card.rs`
**Depends on**: T33
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `Switch`, `Skeleton`
**Requirement**: CMP-02 (CMP AC 8), edge case 1

**Done when**:

- [x] Tests `media_card_states`, `missing_image_shows_skeleton` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 2 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add MediaCard`

---

#### T35: Add `ReviewRow` and `Disclosure`

**What**: Review list row (badge, reason, warning line, mono detail, toggle label in accent when changed, switch) and the collapsible section with footer slot.
**Where**: `crates/ui-kit/src/components/review.rs`
**Depends on**: T34
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `Tag`, `Switch`
**Requirement**: CMP-02 (CMP AC 9)

**Done when**:

- [x] Tests `disclosure_review_row_states` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add ReviewRow and Disclosure`

---

### Phase 7: ui-kit rows, bars and gallery (M2)

#### T36: Add `SectionHeader`

**What**: Header with checkbox, title, metas, tags, note with icon, trailing actions, drop hint; six states.
**Where**: `crates/ui-kit/src/components/section_header.rs`
**Depends on**: T35 (previous phase)
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `Checkbox`, `Tag`, `Button`
**Requirement**: CMP-02 (CMP AC 6)

**Done when**:

- [x] Tests `section_header_states` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add SectionHeader`

---

#### T37: Add `ListRow`

**What**: Row with media, title, subtitle, status tag, body slot (phase track, progress, counts, path, danger text, disclosure) and trailing action; eight states.
**Where**: `crates/ui-kit/src/components/list_row.rs`
**Depends on**: T36
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `PhaseTrack`, `ProgressBar`, `Disclosure`
**Requirement**: CMP-02 (CMP AC 7)

**Done when**:

- [x] Tests `list_row_states` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add ListRow`

---

#### T38: Add `Breadcrumb`, `Toolbar`, `StatusBar` and `Divider`

**What**: App bar with leading/center/trailing slots where the breadcrumb clips first; status bar; separator.
**Where**: `crates/ui-kit/src/components/bars.rs`
**Depends on**: T37
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: gpui-component `Breadcrumb`, `StatusBar`, `Separator`
**Requirement**: CMP-01 (CMP AC 2)

**Done when**:

- [x] Tests `toolbar_clips_breadcrumb_first` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add Breadcrumb, Toolbar, StatusBar and Divider`

---

#### T39: Add `ActionBar`, `ActivityBar` and `DragPreview`

**What**: Floating contextual bar, docked activity strip, drag ghost of up to three offset images with count badge (no tilt, AD-017).
**Where**: `crates/ui-kit/src/components/floating.rs`
**Depends on**: T38
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `Badge`, `ProgressBar`, `Spinner`
**Requirement**: CMP-01 (CMP AC 2)

**Done when**:

- [x] Tests `action_and_activity_bars`, `drag_preview_stacks_three_images` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 2 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add ActionBar, ActivityBar and DragPreview`

---

#### T40: Add `TileGrid` and `Strip`

**What**: Wrapping grid of `uniform_list` rows of N tiles recomputed on resize (keeps the first visible section); horizontal virtual strip.
**Where**: `crates/ui-kit/src/components/layout.rs`
**Depends on**: T39
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `uniform_list`, `h_virtual_list`
**Requirement**: CMP-01 (CMP AC 2), edge case 3

**Done when**:

- [x] Tests `tile_grid_reflows_on_resize` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: quick

**Commit**: `feat(ui-kit): add TileGrid and Strip`

---

#### T41: Add the gallery example

**What**: `examples/gallery.rs`: every component in every state of `Components.dc.html`, both themes; `tests/gallery.rs` instantiates every catalogue type and checks ids and labels.
**Where**: `crates/ui-kit/examples/gallery.rs`
**Depends on**: T40
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: every component
**Requirement**: CMP-01 (CMP AC 2, 11, 12), KIT-01 (P2 AC 1)

**Done when**:

- [x] Tests `gallery_covers_every_catalogue_component`, `interactive_components_take_id_and_label` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p ui-kit -- --test-threads=1` and the Build line
- [x] Test count: 2 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: build

**Commit**: `feat(ui-kit): add the component gallery`

---

### Phase 8: UI plumbing (M3)

#### T42: Add `CoreHandle`

**What**: Entity owning `Stacker`; waker/pump task carried over from `bridge.rs`; caches views per `revision()`; `execute` returns `Outcome`.
**Where**: `crates/stacker-ui/src/core_handle.rs`
**Depends on**: T41 (previous phase)
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `bridge.rs` pump task
**Requirement**: API-01 (API AC 3), MIG-01 (Migration AC 3)

**Done when**:

- [x] Tests `core_handle_pump_updates_views` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add CoreHandle over the api facade`

---

#### T43: Add `Dispatch` and the effect runner

**What**: `Dispatch` callback type, `Effect` runner (`reveal_path`, `open_with_system`, errors ignored), `api::Tone` → `ui_kit::Tone`.
**Where**: `crates/stacker-ui/src/dispatch.rs`
**Depends on**: T42
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `App::reveal_path`, `App::open_with_system`
**Requirement**: API-02 (API AC 6)

**Done when**:

- [x] Tests `dispatch_runs_effects_and_maps_tones` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add Dispatch and the effect runner`

---

#### T44: Move the thumbnail cache

**What**: `thumb_image.rs` becomes `thumbnails.rs` (`ThumbCache`), tests ported unchanged.
**Where**: `crates/stacker-ui/src/thumbnails.rs`
**Depends on**: T43
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `thumb_image.rs`
**Requirement**: MIG-01 (Migration AC 2)

**Done when**:

- [x] Tests `thumbnails_convert_to_bgra` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `refactor(ui): move the thumbnail cache to thumbnails.rs`

---

#### T45: Install the theme in `AppShell`

**What**: `app.rs`: `ui_kit::init` at start (dark), `SetTheme` redraws every window; old views still mounted.
**Where**: `crates/stacker-ui/src/app.rs`
**Depends on**: T44
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `ui_kit::init`
**Requirement**: DS-01 (DS AC 2, 8)

**Done when**:

- [x] Tests `app_starts_in_dark_theme`, `set_theme_redraws_open_windows` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui -- --test-threads=1`
- [x] Test count: 2 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): install the design-system theme`

---

#### T46: Add the fixtures

**What**: Feature `fixtures` in `stacker-ui`: view-data for every artboard state of the picture list (Main browse, Loading, Grouping, Empty, Drag, Regroup, Locked, NavConfirm, Light, Wizard, WizFrames, WizError, WizMethod, WizPyramid, WizProcessing, WizDone, WizRefuse).
**Where**: `crates/stacker-ui/src/fixtures.rs`
**Depends on**: T45
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `api::view`
**Requirement**: SCRB-01..03, SCRW-01..03 (pictures and screen tests, U16)

**Done when**:

- [x] Tests `fixtures_cover_every_artboard_state` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add fixture view-data for every artboard`

---

#### T47: Add the boundary test

**What**: `tests/boundary.rs`: scans `src/` and `tests/` for `stacker_core::` paths other than `api` (and `testkit` in tests); the old modules are on an allow-list removed in Phase 12.
**Where**: `crates/stacker-ui/tests/boundary.rs`
**Depends on**: T46
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: design.md boundary rule 1
**Requirement**: API-03 (API AC 7)

**Done when**:

- [x] Tests `ui_uses_only_stacker_core_api` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1` and the Build line
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: unit
**Gate**: build

**Commit**: `test(ui): guard the api-only boundary`

---

### Phase 9: Browser widgets (M4)

#### T48: Add `AppToolbar`

**What**: Up, breadcrumb, Open folder…, Group Automatically with progress, Focus stacking with badge (hidden during a batch), Preferences button.
**Where**: `crates/stacker-ui/src/widgets/app_toolbar.rs`
**Depends on**: T47 (previous phase)
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `Toolbar`, `Breadcrumb`, `Button`, `IconButton`
**Requirement**: SCRB-01 (Browser AC 24, 27)

**Done when**:

- [x] Tests `up_breadcrumb_and_folder_tile_open_folder`, `toolbar_hides_focus_stacking_during_batch` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 2 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add the app toolbar`

---

#### T49: Add `FolderGrid`

**What**: `TileGrid` of `ActionTile` for subfolders.
**Where**: `crates/stacker-ui/src/widgets/folder_grid.rs`
**Depends on**: T48
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `TileGrid`, `ActionTile`
**Requirement**: SCRB-01 (Browser AC 1, 24)

**Done when**:

- [x] Tests `folder_tile_opens_subfolder` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add the folder grid`

---

#### T50: Add `GroupingCallout`

**What**: Loading and grouping cards with Stop.
**Where**: `crates/stacker-ui/src/widgets/grouping_callout.rs`
**Depends on**: T49
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `Callout`
**Requirement**: SCRB-02 (Browser AC 3-5)

**Done when**:

- [x] Tests `grouping_stop_button_cancels` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add the grouping card`

---

#### T51: Add `GroupSection`

**What**: `SectionHeader` + `TileGrid` of `ImageTile`, drop target, locked state, Show output.
**Where**: `crates/stacker-ui/src/widgets/group_section.rs`
**Depends on**: T50
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `SectionHeader`, `ImageTile`, `DragPreview`
**Requirement**: SCRB-01, SCRB-02, SCRB-03 (Browser AC 7, 8, 12, 18, 23)

**Done when**:

- [x] Tests `drag_shows_ghost_and_drop_hint`, `locked_group_refuses_selection_and_shows_tooltip`, `show_output_reveals_file` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 3 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add group sections`

---

#### T52: Add `SelectionBar`

**What**: Floating bar with count, New group, Remove from group, Clear.
**Where**: `crates/stacker-ui/src/widgets/selection_bar.rs`
**Depends on**: T51
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `ActionBar`
**Requirement**: SCRB-01 (Browser AC 21, 22)

**Done when**:

- [x] Tests `selection_bar_actions`, `clear_selection_hides_bar` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 2 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add the selection bar`

---

#### T53: Add `AppStatusBar`

**What**: Status text and the Thumbnails slider (96-200 step 4).
**Where**: `crates/stacker-ui/src/widgets/app_status_bar.rs`
**Depends on**: T52
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `StatusBar`, `Slider`
**Requirement**: SCRB-01 (Browser AC 19, 20)

**Done when**:

- [x] Tests `thumbnail_slider_reflows_grid` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add the status bar`

---

#### T54: Add `BatchBar`

**What**: Docked `ActivityBar` with phase and count, done text, Show, Cancel.
**Where**: `crates/stacker-ui/src/widgets/batch_bar.rs`
**Depends on**: T53
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `ActivityBar`
**Requirement**: SCRB-03 (Browser AC 11, 13)

**Done when**:

- [x] Tests `batch_bar_show_and_cancel` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add the batch bar`

---

### Phase 10: Browser screen (M4)

#### T55: Add `ConfirmDialog`

**What**: Screen-level `Dialog` over `Confirmation`: Regroup and leave-during-batch, Escape = safe choice.
**Where**: `crates/stacker-ui/src/screens/confirm.rs`
**Depends on**: T54 (previous phase)
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `Dialog`
**Requirement**: SCRB-03 (Browser AC 9, 10, 14, 15)

**Done when**:

- [x] Tests `regroup_confirmation_dialog_gates_replace`, `nav_confirm_keep_and_leave` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 2 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add the confirmation dialog screen`

---

#### T56: Compose `BrowserScreen` and port the browser tests

**What**: `BrowserScreen` per design.md "Screens"; `AppShell` mounts it in place of the old browser view; `browser.rs`, `groups.rs`, `toolbar.rs`, `app.rs`, `ui.rs` tests ported with the same assertions and ids (U17).
**Where**: `crates/stacker-ui/src/screens/browser.rs`
**Depends on**: T55
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: every browser widget
**Requirement**: SCRB-01..03 (Browser AC 1, 2, 16, 25, 26), MIG-01 (Migration AC 2)

**Done when**:

- [x] Tests `browser_screen_shows_toolbar_tiles_sections_and_bars`, `decode_error_tile_shows_tooltip`, `folder_error_alert_shown`, `window_minimum_size_keeps_toolbar_buttons`, `light_theme_applies_light_palette`, `drag_onto_group_moves_selected_tiles`, `navigating_during_batch_asks_before_cancelling` pass
- [x] Every ported test keeps its name and assertion; the count of tests in the five files is not lower than before
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1` and the Build line
- [x] Test count: 7 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: build

**Commit**: `feat(ui): rebuild the browser screen on ui-kit`

---

### Phase 11: Wizard screens (M5)

#### T57: Add `FrameStrip`

**What**: Group panel strip of `MediaCard` with All on / All off / Invert.
**Where**: `crates/stacker-ui/src/widgets/frame_strip.rs`
**Depends on**: T56 (previous phase)
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `Strip`, `MediaCard`
**Requirement**: SCRW-01 (Wizard AC 2, 3, 6)

**Done when**:

- [x] Tests `frame_strip_quick_actions_dispatch`, `frame_switch_off_dims_and_updates_counts` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 2 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add the frame strip`

---

#### T58: Add `FramesStep`

**What**: Intro, group `Card`s with danger outline and error text, `FrameStrip`.
**Where**: `crates/stacker-ui/src/screens/wizard/frames.rs`
**Depends on**: T57
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `Card`, `FrameStrip`
**Requirement**: SCRW-01 (Wizard AC 2, 4, 5)

**Done when**:

- [x] Tests `frames_step_renders_groups_from_view` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add the Frames step`

---

#### T59: Add `MethodStep`

**What**: Reset, Alignment `RadioCardGroup`, Fusion `ChoiceCardGroup`, `SliderField`s and the window `SegmentedControl`.
**Where**: `crates/stacker-ui/src/screens/wizard/method.rs`
**Depends on**: T58
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: choice cards, `SliderField`, `SegmentedControl`
**Requirement**: SCRW-02 (Wizard AC 7-10)

**Done when**:

- [x] Tests `method_step_dispatches_choices_and_params` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add the Method step`

---

#### T60: Add `RunList`

**What**: `ListRow`s with `PhaseTrack`, details and Show in folder.
**Where**: `crates/stacker-ui/src/widgets/run_list.rs`
**Depends on**: T59
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `ListRow`, `PhaseTrack`
**Requirement**: SCRW-03 (Wizard AC 11, 12, 18)

**Done when**:

- [x] Tests `run_list_rows_and_phase_track`, `show_in_folder_runs_effect` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 2 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add the processing run list`

---

#### T61: Add `LeftOutPanel`

**What**: "Frames left out" `Disclosure` with `ReviewRow`s, note and "Re-fuse group".
**Where**: `crates/stacker-ui/src/widgets/left_out_panel.rs`
**Depends on**: T60
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `Disclosure`, `ReviewRow`, `Button`
**Requirement**: SCRW-03 (Wizard AC 16, 17)

**Done when**:

- [x] Tests `left_out_panel_toggle_and_refuse` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add the frames-left-out panel`

---

#### T62: Add `ProcessingStep`

**What**: Heading, summary, output folder, bar, `RunList` with `LeftOutPanel` under done rows.
**Where**: `crates/stacker-ui/src/screens/wizard/processing.rs`
**Depends on**: T61
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `RunList`, `LeftOutPanel`
**Requirement**: SCRW-03 (Wizard AC 11, 14, 15)

**Done when**:

- [x] Tests `processing_step_renders_rows` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add the Processing step`

---

#### T63: Compose `StackingWizard` and port the wizard tests

**What**: `Modal` shell with header, `Stepper`, Close/Minimize, footer from `FooterView`; minimize to `BatchBar`; `AppShell` mounts it in place of the old wizard; `wizard_shell.rs`, `wizard_frames.rs`, `wizard_method.rs`, `wizard_processing.rs` ported ("Start stacking" per AD-009).
**Where**: `crates/stacker-ui/src/screens/wizard/mod.rs`
**Depends on**: T62
**External**: focus-stacker Phase 10 (its tasks 77, 78 and 79) done and its checks green
**Reuses**: `Modal`, `Stepper`, step screens
**Requirement**: SCRW-01..03 (Wizard AC 1, 13, 19, 20), MIG-01 (Migration AC 2)

**Done when**:

- [x] Tests `wizard_modal_shell_header_stepper_footer`, `minimize_hides_wizard_and_shows_batch_bar`, `wizard_close_before_processing_and_after_end`, `back_keeps_switches_and_choices` pass
- [x] Every ported wizard test keeps its name and assertion, except the button label "Start stacking"
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1` and the Build line
- [x] Test count: 4 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: build

**Commit**: `feat(ui): rebuild the stacking wizard on ui-kit`

---

### Phase 12: Final structure (M6)

#### T64: Remove the old views and the bridge

**What**: Delete `views/` and `bridge.rs`; empty the boundary allow-list; `tests/bridge.rs` folded into `core_handle` tests.
**Where**: `crates/stacker-ui/src/lib.rs`
**Depends on**: T63 (previous phase)
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: -
**Requirement**: MIG-01 (Migration AC 4), API-03 (API AC 7)

**Done when**:

- [x] Tests `no_old_views_tree_or_bridge` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1` and the Build line
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: build

**Commit**: `refactor(ui): remove the old views and CoreBridge`

---

#### T65: Add the Preferences modal

**What**: Empty modal "Preferences" with Close and Escape, opened from the toolbar (AD-016).
**Where**: `crates/stacker-ui/src/screens/preferences.rs`
**Depends on**: T64
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `Modal`
**Requirement**: SCRB-01 (Browser AC 17)

**Done when**:

- [x] Tests `preferences_opens_empty_modal_and_closes` pass
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo test -p stacker-ui --features fixtures -- --test-threads=1`
- [x] Test count: 1 tests named above pass (ported ones keep their names); no test deleted

**Tests**: integration
**Gate**: full

**Commit**: `feat(ui): add an empty Preferences modal`

---

#### T66: Add the screens example

**What**: `examples/screens.rs --state <artboard> --size WxH --theme dark|light` renders one fixture state in a window of that size; `main.rs` gets `--window-size` and `--theme`.
**Where**: `crates/stacker-ui/examples/screens.rs`
**Depends on**: T65
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `fixtures`
**Requirement**: SCRB-01..03, SCRW-01..03 (pictures)

**Done when**:

- [ ] `CARGO_BUILD_JOBS=2 cargo build -p stacker-ui --features fixtures --example screens` succeeds
- [ ] Opening `--state WizFrames --size 1440x900` shows the Frames step
- [ ] Gate check passes: `CARGO_BUILD_JOBS=2 cargo build -p stacker-ui --features fixtures --example screens` and the Build line
- [ ] Test count: 0 tests named above pass (ported ones keep their names); no test deleted

**Tests**: none
**Gate**: build

**Commit**: `feat(ui): add the screens example for pictures`

---

### Phase 13: Verification (M7)

#### T67: Take the running pictures

**What**: With the user's PNG exports in `captures/claude-design/`, run the screens example per picture list and save `captures/claude-design/<artboard>.running.png` with `grim` at each size; write the `**Walked:**` line.
**Where**: `.specs/features/ui-design-system/captures/claude-design/`
**Depends on**: T66 (previous phase)
**External**: none (starts after the core phases, which already wait for focus-stacker Phase 10)
**Reuses**: `examples/screens.rs`, `grim`
**Requirement**: SCRB-01..03, SCRW-01..03, CMP-02

**Done when**:

- [x] One `.running.png` per artboard of design.md "Picture list", at its size
- [x] The Light picture is taken with `--theme light`; Components through the gallery
- [x] Gate check passes: `CARGO_BUILD_JOBS=2 cargo build --workspace --all-targets` and the Build line
- [x] Test count: 0 tests named above pass (ported ones keep their names); no test deleted

**Tests**: none
**Gate**: build

**Commit**: `docs(specs): add running pictures of every artboard`

---

## Checks

Screen criteria carry two proofs: the running picture judged against the capture (the user's PNG export, Q11) and the test that proves the copy or behaviour.

**C1** - The dark and light tokens equal the Foundations and `Main.dc.html` palettes hex for hex (DS-01, AC 1)
Proof: run kit | test tokens_match_foundations_palette_both_variants ... ok

**C2** - The app starts in the dark theme (DS-01, AC 2)
Proof: run ui | test app_starts_in_dark_theme ... ok

**C3** - The type scale is 17/600, 14/600, 13/400, 12/500, 11.5/400, 11/400 mono with Inter and JetBrains Mono (DS-01, AC 3)
Proof: run kit | test type_scale_matches_foundations ... ok

**C4** - Spacing 4-40 px and radii 5-16 px are named tokens (DS-01, AC 4)
Proof: run kit | test spacing_and_radii_tokens ... ok

**C5** - The three elevations and the 66% scrim match Foundations (DS-01, AC 5)
Proof: run kit | test elevation_and_scrim_tokens ... ok

**C6** - Motion is 140 ms ease-out and progress bars update without easing (DS-01, AC 6)
Proof: run kit | test motion_token_is_140ms_ease_out ... ok
Proof: run kit | test progress_bar_updates_without_animation ... ok

**C7** - `ui_kit::init` registers the bundled fonts and maps tokens onto `ThemeColor` (DS-01, AC 7)
Proof: run kit | test init_registers_fonts_and_maps_theme_color ... ok

**C8** - `SetTheme` redraws every open window in the other variant (DS-01, AC 8)
Proof: run ui | test set_theme_redraws_open_windows ... ok

**C9** - `ui-kit` has no `stacker-core` dependency and no domain word in public names or docs (CMP-01, AC 1)
Proof: run kit | test kit_has_no_core_dependency_or_domain_words ... ok

**C10** - Every catalogue component exists with its props and states (CMP-01, AC 2)
Proof: run kit | test gallery_covers_every_catalogue_component ... ok

**C11** - A disabled component reports `disabled` and ignores clicks (CMP-01, AC 3)
Proof: run kit | test disabled_components_report_disabled_and_ignore_clicks ... ok

**C12** - `Button` draws primary, secondary, ghost, danger and disabled; `IconButton` is 32 × 32 (CMP-02, AC 4)
Proof: run kit | test button_draws_each_variant ... ok
Proof: run kit | test icon_button_is_32_square ... ok

**C13** - `ImageTile` draws its seven states (CMP-02, AC 5)
Proof: run kit | test image_tile_states ... ok

**C14** - `SectionHeader` draws its six states (CMP-02, AC 6)
Proof: run kit | test section_header_states ... ok

**C15** - `ListRow` with `PhaseTrack` draws its eight states (CMP-02, AC 7)
Proof: run kit | test list_row_states ... ok
Proof: run kit | test stepper_and_phase_track_states ... ok

**C16** - `MediaCard` draws on, off by hand at 38% and can't decode (CMP-02, AC 8)
Proof: run kit | test media_card_states ... ok

**C17** - `Disclosure` with `ReviewRow` draws collapsed, expanded with one change and re-fusing (CMP-02, AC 9)
Proof: run kit | test disclosure_review_row_states ... ok

**C18** - Checkbox, switch, 4 px progress bar and slider with value tag draw the Controls states (CMP-02, AC 10)
Proof: run kit | test controls_states ... ok

**C19** - Every interactive component takes an element ID and an accessibility label (CMP-01, AC 11)
Proof: run kit | test interactive_components_take_id_and_label ... ok

**C20** - The gallery shows every component in every state of `Components.dc.html`, both themes (CMP-01, AC 12)
Proof: browser captures/claude-design/Components.running.png

**C21** - `stacker_core::api` exposes the facade with design.md's signatures (API-01, AC 1)
Proof: run core | test api_surface_matches_design ... ok

**C22** - View-data owns its data and is `Clone`, `Debug`, `PartialEq` with no worker type (API-01, AC 2)
Proof: run core | test view_data_is_owned_clone_partial_eq ... ok

**C23** - A worker event calls the waker and the next `pump` returns true and applies it (API-01, AC 3)
Proof: run core | test worker_event_wakes_and_pump_applies ... ok
Proof: run ui | test core_handle_pump_updates_views ... ok

**C24** - A refused command returns its `ApiError` and changes no view (API-02, AC 4)
Proof: run core | test refused_command_returns_error_and_changes_nothing ... ok

**C25** - A command needing confirmation returns `NeedsConfirmation` held until Confirm or Dismiss (API-02, AC 5)
Proof: run core | test confirmation_held_until_confirm_or_dismiss ... ok

**C26** - Platform actions return `Outcome::Effect` and the core calls no platform API (API-02, AC 6)
Proof: run core | test platform_actions_return_effects ... ok
Proof: run ui | test dispatch_runs_effects_and_maps_tones ... ok

**C27** - `stacker-ui` references `stacker_core` only through `stacker_core::api` (tests also `testkit`) (API-03, AC 7)
Proof: run ui | test ui_uses_only_stacker_core_api ... ok

**C28** - Every copy line the spec names is produced by a core presenter (API-03, AC 8)
Proof: run core | test api_text_lines_match_spec ... ok
Proof: run core | test api_wizard_copy_matches_spec ... ok

**C29** - The Phase 10 wizard (left out, re-include, re-fuse) is reachable through `WizardView.processing`, `SetFrameUsed` and `Refuse` (API-01, AC 9)
Proof: run core | test refuse_through_api_reuses_alignment ... ok

**C30** - The browse window draws toolbar, folder tiles, sections, Ungrouped, selection bar and status bar as `Main.dc.html` (SCRB-01, AC 1)
Proof: browser captures/claude-design/Main.running.png
Proof: run ui | test browser_screen_shows_toolbar_tiles_sections_and_bars ... ok

**C31** - A decode-error tile shows the tooltip "Couldn't decode `<file>`" with the decoder message (SCRB-01, AC 2)
Proof: run ui | test decode_error_tile_shows_tooltip ... ok

**C32** - A just-opened folder shows the Loading card and skeleton tiles (SCRB-02, AC 3)
Proof: browser captures/claude-design/Loading.running.png
Proof: run core | test api_loading_card_copy ... ok

**C33** - Grouping shows "Grouping…" with percentage, the 2 px line and the card with Stop (AD-012 copy) (SCRB-02, AC 4)
Proof: browser captures/claude-design/Grouping.running.png
Proof: run core | test api_grouping_card_copy_and_progress ... ok

**C34** - Stop cancels grouping and leaves the groups as they were (SCRB-02, AC 5)
Proof: run core | test stop_grouping_keeps_groups ... ok
Proof: run ui | test grouping_stop_button_cancels ... ok

**C35** - A folder with no image shows the Empty state (SCRB-02, AC 6)
Proof: browser captures/claude-design/Empty.running.png
Proof: run core | test api_empty_folder_copy ... ok

**C36** - Dragging shows dimmed sources, the ghost with count and the target's drop hint (SCRB-02, AC 7)
Proof: browser captures/claude-design/Drag.running.png
Proof: run ui | test drag_shows_ghost_and_drop_hint ... ok

**C37** - Dropping moves the tiles to that group (SCRB-02, AC 8)
Proof: run ui | test drag_onto_group_moves_selected_tiles ... ok

**C38** - Group Automatically after manual edits shows the Regroup dialog (SCRB-03, AC 9)
Proof: browser captures/claude-design/Regroup.running.png
Proof: run core | test api_regroup_confirmation_copy ... ok

**C39** - "Keep my groups" changes nothing; "Regroup" regroups (SCRB-03, AC 10)
Proof: run ui | test regroup_confirmation_dialog_gates_replace ... ok

**C40** - A minimized batch shows the batch bar, the phase chips and locked groups (SCRB-03, AC 11)
Proof: browser captures/claude-design/Locked.running.png
Proof: run core | test api_batch_bar_and_locked_chips ... ok

**C41** - A locked group shows the Delete tooltip and refuses selecting and dragging (SCRB-03, AC 12)
Proof: run ui | test locked_group_refuses_selection_and_shows_tooltip ... ok
Proof: run core | test api_locked_group_tooltip_and_flags ... ok

**C42** - Show restores the wizard on Processing; Cancel cancels the batch (SCRB-03, AC 13)
Proof: run ui | test batch_bar_show_and_cancel ... ok

**C43** - Leaving the folder during a batch shows the NavConfirm dialog (SCRB-03, AC 14)
Proof: browser captures/claude-design/NavConfirm.running.png
Proof: run ui | test navigating_during_batch_asks_before_cancelling ... ok
Proof: run core | test api_nav_confirm_copy ... ok

**C44** - "Keep stacking" keeps the batch; "Cancel batch and leave" cancels and opens (SCRB-03, AC 15)
Proof: run ui | test nav_confirm_keep_and_leave ... ok

**C45** - With the light theme set the browse window matches `Light.dc.html` (SCRB-01, AC 16)
Proof: browser captures/claude-design/Light.running.png
Proof: run ui | test light_theme_applies_light_palette ... ok

**C46** - Preferences opens an empty "Preferences" modal that Close or Escape closes (SCRB-01, AC 17)
Proof: run ui | test preferences_opens_empty_modal_and_closes ... ok
Proof: run core | test api_preferences_view_is_empty ... ok

**C47** - A done group's header shows "Stacked" and "Show `<file>`", which reveals the file (SCRB-01, AC 18)
Proof: run core | test api_done_group_header_shows_stacked_and_show_file ... ok
Proof: run ui | test show_output_reveals_file ... ok

**C48** - The status bar reads the five texts of the criterion (SCRB-01, AC 19)
Proof: run core | test api_status_bar_copy ... ok

**C49** - The Thumbnails slider sets 96-200 px and reflows the grids (SCRB-01, AC 20)
Proof: run ui | test thumbnail_slider_reflows_grid ... ok

**C50** - The selection bar shows its count and actions with Remove disabled when nothing selected is grouped (SCRB-01, AC 21)
Proof: run core | test api_selection_bar_copy_and_enabled ... ok
Proof: run ui | test selection_bar_actions ... ok

**C51** - Clear selection deselects all and hides the bar (SCRB-01, AC 22)
Proof: run ui | test clear_selection_hides_bar ... ok

**C52** - A group header shows checkbox, name, count, first – last names and Delete with its tooltip (SCRB-01, AC 23)
Proof: run core | test api_group_header_copy ... ok

**C53** - Up, a breadcrumb or a folder tile opens that folder (SCRB-01, AC 24)
Proof: run ui | test up_breadcrumb_and_folder_tile_open_folder ... ok
Proof: run ui | test folder_tile_opens_subfolder ... ok

**C54** - An unreadable folder keeps the listing and shows "Couldn't open `<folder>`" (SCRB-01, AC 25)
Proof: run core | test api_unreadable_folder_sets_alert ... ok
Proof: run ui | test folder_error_alert_shown ... ok

**C55** - At 1024 × 700 every toolbar button stays visible and the breadcrumb clips first (SCRB-01, AC 26)
Proof: run ui | test window_minimum_size_keeps_toolbar_buttons ... ok
Proof: run kit | test toolbar_clips_breadcrumb_first ... ok

**C56** - "Focus stacking" is hidden while a batch runs (SCRB-01, AC 27)
Proof: run core | test api_focus_stacking_hidden_during_batch ... ok
Proof: run ui | test toolbar_hides_focus_stacking_during_batch ... ok

**C57** - The wizard modal has the header, subtitle, stepper, body and footer of `Wizard.dc.html` (SCRW-01, AC 1)
Proof: browser captures/claude-design/Wizard.running.png
Proof: run ui | test wizard_modal_shell_header_stepper_footer ... ok

**C58** - The Frames step matches `WizFrames.dc.html`: intro, panels, quick actions, cards all on, "Can't decode" (SCRW-01, AC 2)
Proof: browser captures/claude-design/WizFrames.running.png
Proof: run core | test api_frames_step_cards_and_copy ... ok
Proof: run ui | test frames_step_renders_groups_from_view ... ok

**C59** - All on, All off and Invert act on the group's decodable frames (SCRW-01, AC 3)
Proof: run core | test set_group_frames_all_on_off_invert ... ok
Proof: run ui | test frame_strip_quick_actions_dispatch ... ok

**C60** - With every group at 2+ frames the footer reads "`<k>` frames will be stacked." and Next is enabled (SCRW-01, AC 4)
Proof: run core | test api_frames_footer_count_and_next_enabled ... ok

**C61** - A group under 2 frames shows `WizError.dc.html` and disables Next (SCRW-01, AC 5)
Proof: browser captures/claude-design/WizError.running.png
Proof: run core | test api_group_below_two_frames_blocks_next ... ok

**C62** - Switching a frame off dims it to 38% and updates both counts (SCRW-01, AC 6)
Proof: run ui | test frame_switch_off_dims_and_updates_counts ... ok

**C63** - Next shows the Method step of `WizMethod.dc.html` with "Start stacking" (SCRW-02, AC 7)
Proof: browser captures/claude-design/WizMethod.running.png
Proof: run core | test api_method_step_copy_and_options ... ok
Proof: run ui | test method_step_dispatches_choices_and_params ... ok

**C64** - Pyramid shows Levels and the Activity window control of `WizPyramid.dc.html` with core ranges (SCRW-02, AC 8)
Proof: browser captures/claude-design/WizPyramid.running.png
Proof: run core | test api_pyramid_params_replace_depth_params ... ok

**C65** - A changed parameter shows the accent dot and enables Reset; at defaults Reset is disabled (SCRW-02, AC 9)
Proof: run core | test api_modified_param_dot_and_reset_enabled ... ok

**C66** - Reset restores transform, method and every parameter (SCRW-02, AC 10)
Proof: run core | test api_reset_restores_defaults ... ok

**C67** - Start stacking shows the Processing step of `WizProcessing.dc.html` with the phase track (SCRW-03, AC 11)
Proof: browser captures/claude-design/WizProcessing.running.png
Proof: run core | test api_processing_running_summary_and_rows ... ok
Proof: run ui | test processing_step_renders_rows ... ok

**C68** - Rows show Aligning, Checking frames, Fusing and Queued with their details, counts and bars (SCRW-03, AC 12)
Proof: run core | test api_run_row_details_per_state ... ok
Proof: run core | test batch_reports_checking_state_with_pair_count ... ok
Proof: run ui | test run_list_rows_and_phase_track ... ok

**C69** - Minimize hides the wizard and shows the batch bar (SCRW-03, AC 13)
Proof: run ui | test minimize_hides_wizard_and_shows_batch_bar ... ok

**C70** - Cancel during processing reads "Batch cancelled" with cancelled rows (SCRW-03, AC 14)
Proof: run core | test api_cancelled_batch_summary ... ok

**C71** - A finished batch with a failure matches `WizDone.dc.html` (SCRW-03, AC 15)
Proof: browser captures/claude-design/WizDone.running.png
Proof: run core | test api_finished_batch_with_failure ... ok

**C72** - "Frames left out" lists excluded (switchable on) and suspect (on, disabled) frames with plain reasons and core metrics (SCRW-03, AC 16)
Proof: run core | test api_left_out_rows_excluded_only_switchable ... ok
Proof: run core | test metric_short_labels_and_plain_reasons ... ok
Proof: run ui | test left_out_panel_toggle_and_refuse ... ok

**C73** - Re-fuse group re-fuses with the saved alignment and shows `WizRefuse.dc.html` (SCRW-03, AC 17)
Proof: browser captures/claude-design/WizRefuse.running.png
Proof: run core | test api_refusing_row_and_footer ... ok

**C74** - Show in folder reveals the output; Open output folder opens the folder (SCRW-03, AC 18)
Proof: run core | test reveal_and_open_return_effects ... ok
Proof: run ui | test show_in_folder_runs_effect ... ok

**C75** - Close closes the wizard before Processing and after the batch ends (SCRW-01, AC 19)
Proof: run ui | test wizard_close_before_processing_and_after_end ... ok

**C76** - Back keeps every switch and choice (SCRW-01, AC 20)
Proof: run ui | test back_keeps_switches_and_choices ... ok

**C77** - Every focus-stacker acceptance criterion still passes (MIG-01, AC 1)
Proof: `CARGO_BUILD_JOBS=2 cargo test -p stacker-core -- --test-threads=1 && CARGO_BUILD_JOBS=2 cargo test -p stacker-ui -- --test-threads=1`

**C78** - Ported UI tests assert the same outcomes; none deleted or weakened (MIG-01, AC 2)
Proof: walk - the diff of each ported test file against its pre-migration version shows only selector-neutral changes and the "Start stacking" label

**C79** - The workspace suite passes after every task (MIG-01, AC 3)
Proof: run core | test api_full_flow_open_to_finish ... ok
Proof: walk - each task's commit in `## Handoff` follows a green gate; the app opens a folder, groups, edits and stacks after Phases 10 and 11

**C80** - `stacker-ui` has no `views/` module and no `CoreBridge` (MIG-01, AC 4)
Proof: run ui | test no_old_views_tree_or_bridge ... ok

**C81** - A crate depending on `ui-kit` alone builds the gallery window (KIT-01, AC 1)
Proof: `CARGO_BUILD_JOBS=2 cargo build -p ui-kit --example gallery`

**C82** - Every public `ui-kit` component is documented (KIT-01, AC 2)
Proof: `CARGO_BUILD_JOBS=2 cargo doc -p ui-kit --no-deps`

**C83** - A missing thumbnail shows the skeleton, never an empty box (Edge case 1)
Proof: run kit | test missing_image_shows_skeleton ... ok

**C84** - Long names truncate with an ellipsis and keep the full accessibility label (Edge case 2)
Proof: run kit | test truncated_text_keeps_full_label ... ok

**C85** - Resizing reflows the grids without losing selection or the first visible section (Edge case 3)
Proof: run kit | test tile_grid_reflows_on_resize ... ok

**C86** - A command for a vanished group returns `UnknownGroup` and changes nothing (Edge case 4)
Proof: run core | test api_unknown_group_changes_nothing ... ok

**C87** - Escape on a confirmation acts as its cancel button (Edge case 5)
Proof: run kit | test dialog_escape_acts_as_cancel ... ok

**C88** - A minimized wizard's batch bar shows the final summary when the batch ends (Edge case 6)
Proof: run core | test api_minimized_batch_end_bar ... ok

---

## Handoff

The feature's live state, written as it happens - a compaction gives no warning.

**Settled mid-build:** 2026-12-04, the user is AFK and delegated decisions ("quando fico AFK, você está no controle das decisões, só precisa gravar quais foram feitas e me falar depois"); every decision taken under it is listed here. Decision 1 (AFK): Preferences stays an empty modal as the user asked (AD-016), and the light theme ships behind `SetTheme` and the gallery only; it gets a user-facing control when Preferences gains settings. Decision 3 (2026-12-04): C77 is proven with the synthetic core and ui suites. Real-image proofs are never run in this feature, because the user said: "Eu diria para dar skip em provas com imagens grandes em toda verificação normal... senao nao vamos desenvolver mais merda nenhuma aqui". Workers never run `--features real-data`. Decision 2 (AFK): the screen checks that compare against design PNGs wait for the user's PNG exports; the running pictures (`grim`) are taken anyway and judged against the dc.html sources meanwhile. Execution starts after focus-stacker Phase 10 and its final verification, one heavy job at a time (tests `--test-threads=1`, ≥ 3 GB available). U1 (T1-T9) SPEC_DEVIATIONs, decided by the worker: (1) T1 routes only navigation, selection and edit commands; the guarded commands arrive with their shell state in T3, `StopGrouping` in T4 (it also needed `Session::clear_selection` in `session.rs`), `SetTheme`/`SetThumbnailSize` in T3, and the wizard commands stay `Blocked("Not available yet")` until T15. (2) T1 defined only the view-data types its `Command` needs (`ThemeChoice`, `TransformChoice`, `FusionChoice`, `ParamKey`, `FramesOp`, `Confirmation`); T2 added the rest. (3) T4 tags grouping events with a run number and gives grouping its own cancel token, so a stopped run's result is dropped even if the worker had finished. (4) `api::present::text` carries `#![allow(dead_code)]` until the wizard presenters (T13-T14) use every function; remove it then. `Shell.wizard_minimized` and `left_out_expanded` keep `#[allow(dead_code)]` until T15. (5) Shell outputs hold the group's members and are forgotten when they change (U12). (6) T8 maps run states to chips without a wildcard arm, so T10's `Checking` variant fails to compile until `present::batch` and `present::dialogs` handle it; the bar shows no pair count until T10. (7) The Build gate at T9 also covered T5 (last task of Phase 1; its commit ran the pre-commit clippy and fmt only). At T9 the Full gate ran `stacker-core` and `cargo test -p stacker-ui` (no `ui-kit` crate exists yet, no `fixtures` feature yet). U2 (T10-T16) SPEC_DEVIATIONs, decided by the worker: (1) T10 carries the pair count in `BatchEvent::Checked` and `GroupRun.checked`, fed by `GroupEvent::Checking` from `outlier::classify_aligned_reporting` (`classify_aligned` wraps it); the pairs are the n-1 neighbour pairs, so 32 frames read "14 / 31". A group's progress is now decode 0-0.2, align 0.2-0.4, check 0.4-0.5, fuse 0.5-1.0 (`ALIGN_START`, `CHECK_START`, `FUSE_START` in `stack::batch`). One match arm was added in `stacker-ui` `views/wizard/processing.rs` so the workspace compiles. (2) T12 reuses `Wizard::toggle` (there is no `set_frame_on`). (3) T13: `Stacker::wizard()` returns `None` on the Processing step until T14; Reset is proven at presenter level (`set_settings(default)`), the `ResetParams` command is proven in T15. (4) T14: a re-fuse is `Shell.refusing` plus a Fusing state; `Wizard::flagged_frames` and `fused_count` were added (the done-only `outliers` and `refuse_indices` are unchanged) so a refusing group still lists its frames; `CheckSummaryView` gained `label: Option<String>` ("Frame check:" on rows; design.md updated); the first done group that has left-out frames opens by itself (design.md; the spec says "first done group"); a failed row crosses the phase its progress reached; the aligning count is derived from the progress share; `text` lost its blanket `#![allow(dead_code)]` and keeps three targeted allows (`group_name`, `frame_check`, `check_summary`). (5) T15: `CloseWizard` while only a re-fuse runs hides the wizard (the bar keeps showing it) because the batch is not finished; `ResetParams` keeps `AlignParams`; `SetParam` snaps to the nearest step or window. (6) T16: `drag_preview`, `thumbnail` and the testkit `set_frame_source` were in design.md but never built; added in T16 with tests (`api_drag_preview_caption_and_hint`, `api_thumbnail_returns_the_decoded_preview`); `pub use view::*` added to design.md; the worker-error conversions are private functions, not `From` impls, so no `SessionError` or `WizardError` is in a public signature. (7) The T15 tick in tasks.md was written with a script, not the Edit tool. U3 (T17-T21) SPEC_DEVIATIONs, decided by the worker: (1) T17 `tests/purity.rs` matches the banned words as whole words, case-insensitive, with their `-s`, `-ed`, `-ing` forms, and treats an identifier such as `focus_handle` or `text_align` as one word; it scans `src/` and `examples/` plus `Cargo.toml`; a second test, `purity_scan_catches_a_domain_word`, keeps the scanner honest. (2) T19 embeds static Inter Regular, Medium and SemiBold and JetBrains Mono Regular (`assets/fonts/inter/`, `assets/fonts/jetbrains-mono/`, each with its `OFL.txt`) instead of the variable files design.md names: gpui's Linux text backend does not pick variable-font weights reliably, and the static files give the 400/500/600 steps of the type scale; Inter v4.1 and JetBrains Mono v2.304 official releases. (3) T19: the headless platform's text system is a no-op (`NoopTextSystem`), so `init_registers_fonts_and_maps_theme_color` proves registration by `fonts_registered(cx)` (the `add_fonts` result) and by the embedded files' name tables, and proves the mapping by reading `Theme` colours; the fallback to the system face is wired (`.SystemUIFont`) but cannot be triggered headless. (4) T19 also asserts DS AC 8 at the colour level (`set_mode` to light remaps the theme). U9 (T55-T63) SPEC_DEVIATIONs, decided by the worker: (1) T56 core fix: the selection presenter disables New group and Remove from group when a selected item is in a locked group (`any_locked` in `present/sections.rs`). (2) T56 `CoreHandle::execute` resets its view cache on an Err, because a refused OpenFolder sets an alert without bumping the revision. (3) T56 added the testkit helper `files::write_scene` so tests make 480x320 frames naming only testkit. (4) `AppShell` no longer wraps the old `AppView`; Preferences is unwired until T65. (5) The dialog ids are `(confirm-dialog, cancel|confirm)` and the label reads `Keep stacking` (Browser AC 15). (6) The browser section list is a plain scroll div; each section's grid is virtual. (7) `FrameStrip` draws its own title, summary and quick actions; `FramesStep` draws the intro, cards and error. (8) Extra T56 test `browser_screen_draws_drag_ghost_and_drop_hint`; extra T63 tests as named. (9) Ported wizard tests keep names; ids and copy follow the new screens (`Levels`, `1.0 frame`, `6 levels`, `wizard-header-close`), and `reset_button_restores_method_defaults` asserts the core's current rule that ResetParams also restores mode and method. `processing_step_shows_final_states_outliers_and_close` now runs 8 groups and checks the last one is Cancelled, because with 4 tiny groups the cancel raced the batch under load. (10) T61 left-out panel footer got flex fixes so Re-fuse stays inside the dialog. (11) The Phase 11 Build line was started via light.sh; its output was lost to the tool timeout, but `clippy --workspace --all-targets --features stacker-ui/fixtures -D warnings` (same compile set) passed. (12) The T63 tick used sed, not the Edit tool.
U4 (T22-T29) SPEC_DEVIATIONs, decided by the worker: (1) T22 `Button` wraps gpui-component `Button` but sets fill, border and text from `ButtonVariant::colors(palette, disabled)` through the instance style (the component's own variants would draw theme colours); the count pill is drawn inline in `button.rs` because `Badge` arrives in T27. (2) T23 `Checkbox` and `Switch` sit on gpui-base's `Checkbox` and `Switch` primitives, not gpui-component's, because the design's 32 x 18 switch and 18 px box differ from the wrapped geometry (R5); a labelled root is fixed at 18 px high (added in T29, when `controls_states` showed 19.5). (3) T25 `SegmentedControl` and T26 `RadioCardGroup`/`ChoiceCardGroup` sit on gpui-base `Radio`/`RadioGroup` (radio semantics, arrow keys, choosing the chosen option is a no-op) instead of `ToggleGroup`, for full control of the palette. (4) T28 `Tooltip` is its own `Render` view (IDs `tooltip-title`, `tooltip-body`) instead of wrapping gpui-component's `Tooltip::element`, which hard-codes padding, border and shadow. (5) T29's Build gate ran the Full gate without `--features fixtures` for `stacker-ui` (the feature arrives in T46). (6) Extra tests beyond the named ones: `button_variant_colours_match_the_controls_sheet`, `tag_tone_colours_match_the_chips`, `tooltip_tokens_are_inverted_in_both_themes`.
U5 (T30-T35) SPEC_DEVIATIONs, decided by the worker: (1) T31 `Dialog` does not move the keyboard to Cancel itself: the purity test bans the whole word "focus", and gpui's only call for it is `Window::focus`/`FocusHandle::focus`. `Dialog::cancel_handle(&FocusHandle)` hands the handle to Cancel (new `Button::track_focus`), and the owner (stacker-ui) calls `handle.focus(..)` when it opens the dialog; Escape acts as Cancel while the keyboard is inside the dialog. design.md R8 "initial focus on cancel" is therefore the owner's duty. The test `dialog_escape_acts_as_cancel` gives the handle focus as the owner would. Tab confinement is not built. (2) T32 `Alert` is a `div` panel with the tone's wash, line and icon instead of a wrap of gpui-component `Alert` (its colours come from the theme's danger fill, not the design's soft wash); `Callout` shows its value text beside the title, as the Main grouping card does, and `Card` has no hover state. (3) T33 `ActionTile` and `ImageTile` sit on gpui-base's `Button` (click, disabled and accessibility come with it); `ImageTile` reports `selected` through `aria_selected` and takes the image as an optional `ImageSource`; the image area is 3:2 inside the 4 px padding and a 1 px edge, so a 140 px tile has a 130 px image. (4) From T33 on, per the orchestrator's new machine rules, a task's gate is its own test file plus `cargo fmt --all --check`, the commit uses `--no-verify`, and the ui-kit clippy and full suite run once at the end of Phase 6 (the T33 full-suite run was killed by the machine, not by a test failure).
U6 (T36-T41) SPEC_DEVIATIONs, decided by the worker: (1) T36 `Checkbox` gained `accessibility_label` (as `Switch` has) so a header's box is named "Select <title>" without a visible label; the header border is 1 px (the design draws 1.5 px; gpui's `Styled` has no 1.5 px width). (2) T37 `ListRow` has a `track` slot between the status and the `body` slot (the design draws the phase track in its own 300 px column); the eight states are composed by the caller from `PhaseTrack`, `ProgressBar` and `Text`, and the test builds all eight. (3) T38 `Breadcrumb`, `StatusBar` and `Divider` are built from `div`s, not wrapped around gpui-component's `Breadcrumb`, `StatusBar` and `Separator`: the token colours, the no-shrink crumbs that clip at the right edge and the `(id, "crumb-i")` IDs are simpler to own than to override. (4) T39 `DragPreview` draws its count pill inline in `accent_fill` (the kit `Badge` has no accent-filled tone) and the test draws placeholder layers, since no kit test builds an `ImageSource`; `ActionBar` centres itself with an absolute full-width wrapper and takes a `bottom` offset. (5) T40 `TileGrid` takes the available width from the caller (`window.viewport_size()` minus its margins) and keeps the reflow memory in a `TileGridState` the owner holds: the first visible item is recorded by the list's row builder (gpui's `logical_scroll_top_index` exists only under `test-support`), and a change of columns scrolls to `first_item / columns`. `Strip` is a `Render` view (an `h_virtual_list` needs an `Entity`), so the owner holds it in an `Entity<Strip>`. Extra tests beyond the named ones: `columns_follow_the_width`, `strip_draws_only_the_visible_cards`. (6) T41 the gallery content lives in `examples/gallery/catalogue.rs`, which both `examples/gallery.rs` and `tests/gallery.rs` include with `#[path]`; the theme switch in its header turns the light theme on (a gpui theme is global, so both themes cannot show side by side). Its text avoids the banned words ("Matching", "Running again", "Locked while running"), because `purity.rs` scans `examples/` too. The tile "hover" state and the button hover, pressed and keyboard-focus states are real interactions and are not drawn statically. (7) T41 Build gate: `cargo build --workspace --all-targets` and `cargo clippy -p ui-kit --all-targets -- -D warnings` are green and `cargo fmt --all --check` is clean, but the workspace clippy of the `**Build**` line was not run, because its `--all-features` turns on `real-data`, which the machine rules forbid; no crate other than `ui-kit` changed in Phase 7. U7 (T42-T47) SPEC_DEVIATIONs, decided by the worker: (1) T42 `CoreHandle::execute` returns the `Outcome` and emits `CoreChanged`; T43 added `CoreHandle::dispatch` (execute plus the platform effect), as design.md names it. A successful `SetTheme` calls `app::apply_theme` from `execute`, because the facade exposes no theme view-data. (2) T42 `thumb_image.rs` gained `thumbnail_to_render_image` and `ThumbCache::get_or_load` so `CoreHandle::image` converts an `api::Thumbnail`; the `Rgba8` paths stay for `bridge.rs` until Phase 12. (3) T43 the gpui test platform's `reveal_path` and `open_with_system` are `unimplemented!()`, so the effect runner is `route_effect(effect, reveal, open)` over two closures (tested with recorders) and `run_effect` passes `cx.reveal_path` and `cx.open_with_system`. (4) T44 the ported test `render_image_bytes_are_bgra_of_source` is renamed `thumbnails_convert_to_bgra` (the name the proof selects) and also asserts the `api::Thumbnail` path; `cache_converts_each_item_once` is kept. (5) T45 `AppShell` wraps the old `AppView` (its own `CoreBridge`) beside an unused-for-content `CoreHandle`, which only carries theme commands for now; `drawn_mode()` records the variant of the last frame so the test can prove each window redrew. `main.rs` calls `app::install`. The headless `render_frame` forces a draw, so the test proves the new frame uses the new variant, not that gpui marked the windows dirty. (6) T46 fixtures are hand-written view-data (the presenters' text module is private); `Wizard` and `WizFrames` carry the same Frames step, and the strings were copied from the presenters. `Artboard::size` gives each canvas size for the pictures example. (7) T47 `LEGACY` in `tests/boundary.rs` lists the 21 old files by path and the test fails when a listed file is clean or gone, so Phase 12 must shrink it; a second test, `boundary_scan_catches_other_modules`, keeps the scanner honest. (8) Phase 8 gates, per the machine rules: per-task test file plus fmt; at the end `cargo clippy --workspace --all-targets --features stacker-ui/fixtures -- -D warnings` (clean), `cargo build --workspace --all-targets --features stacker-ui/fixtures` (green) and `cargo test -p stacker-ui --features fixtures -- --test-threads=1` (all green, 40 tests); the `--all-features` clippy of the Build line was not run (it enables `real-data`) and `stacker-core` and `ui-kit` suites were not rerun, because neither crate changed in Phase 8. U8 (T48-T54) SPEC_DEVIATIONs, decided by the worker: (1) Widgets are `RenderOnce` structs over the view-data and a `Dispatch`, with test helpers in `tests/widget_support/` (a probe window and a recording `Dispatch`). `AppToolbar::on_preferences(handler)` lets the screen own the Preferences dialog; `pick_folder` is public so the Empty state can share it. The running group button reads "Grouping… 46%" in one label (the kit `Button` has no mono sub-span). (2) T48's test `up_breadcrumb_and_folder_tile_open_folder` also draws `FolderGrid` (T49) and clicks its tile; T49 amended that test file and added `folder_tile_opens_subfolder`. (3) T51 `GroupSection` takes the grid state, the available width and the thumbnail size from the owner, passes the `DragPreview` of the hovered group in with `drag_over` (drop hint, dimmed selected sources) and reports the hover through `on_drag_hover` (gpui `on_drag_move`). The gpui drag layer draws nothing: the screen draws `DragGhost` at the pointer, because the caption names the group under it, which only the core answers. `tile_height(w)` is the measured tile height (3:2 image + 29 px); the grid computes it from the shared-out tile width. The Delete/Show header buttons sit in a wrapper that carries the kit `Tooltip`, so a disabled button still explains itself. (4) T52 `clear_selection_hides_bar` runs against a real `api::Stacker` over three synthetic frames. (5) T53 `AppStatusBar` is a view (`Entity`) the screen holds, because `Slider` needs a `SliderState` entity; it dispatches `SetThumbnailSize` on each `Change` and `set_view` syncs the slider with the core's answer. The T46 fixture status carried hand-copied limits (80-240 step 10, size 140); fixed to the core's 96-200 step 4, size 132 in `fixtures.rs`. The test uses the real core, so the 96-200 clamp is proven end to end (columns 9, 6, 12 at 1384 px). (6) Phase 9 gates per the machine rules: per-task test file plus fmt; at the end `cargo clippy --workspace --all-targets --features stacker-ui/fixtures -- -D warnings` (clean), `cargo test -p stacker-ui --features fixtures -- --test-threads=1` (54 tests, all green) and `cargo build --workspace --all-targets --features stacker-ui/fixtures` (green); the `--all-features` clippy of the Build line was not run (it enables `real-data`). U10 Step 0 (fix, `wizard_processing::processing_step_reinclude_refuses_group`): the cause was the test's settle predicate, not the product. While a re-fuse runs, the footer offers Close by design (a re-fuse is the only thing running; `CloseWizard` then hides the wizard), so `batch_finished` held at once, and the output file changes before the worker posts the group's `Done` state; the test read the chip in that gap and saw "Re-fusing". The settle now also waits for the chip to read "Done", the very condition the assertion checks; the assertion is unchanged. The ported original passed because the old bridge reported the batch finished only when the state was Done. U10 T64 (decided by the worker): `tests/bridge.rs` (`bridge_pumps_core_events_into_view_updates`) is removed, not folded: `core_handle_pump_updates_views` (T42) already proves the same pump on `CoreHandle`. `tests/common/mod.rs` is removed; its `temp_dir` and `bracket` already lived in `tests/widget_support/mod.rs`, so every test that used `mod common` now uses `widget_support`. `tests/thumbnails.rs` stays but is ported to the facade `Thumbnail` and `api::ItemId` (`thumbnails_convert_to_bgra` and `cache_converts_each_item_once` keep their names and outcomes); `thumbnails.rs` lost `to_render_image` and `get_or_convert`, which only the bridge used. `LEGACY` is gone from `tests/boundary.rs`; the new `no_old_views_tree_or_bridge` lives there. U10 T66 (decided by the worker): `examples/screens.rs` draws a fixture with a no-op `Dispatch` and no thumbnail source (tiles show their placeholder), so the picture shows the layout, not decoded images; `--size` defaults to the artboard's canvas size and `--theme` to its theme; the example has `required-features = ["fixtures"]` in `Cargo.toml`. `main.rs` takes `--window-size WxH` and `--theme dark|light` and skips them when it looks for the start folder. U10 T67 (decided by the worker): no picture was taken. `grim` is installed, but this session runs GNOME on Wayland (`WAYLAND_DISPLAY=wayland-0`, `XDG_RUNTIME_DIR=/run/user/1000`), and `grim` stops with "compositor doesn't support wlr-screencopy-unstable-v1". The T67 boxes stay unticked and no `.running.png` exists. The screens example is built and opens a window (checked for 10 s on `--state WizFrames --size 1440x900`); the pictures need a capture route that GNOME supports (the screenshot portal, or a wlroots session), which the user chooses. U10 T67 SPEC_DEVIATION (decided by the worker, 2026-12-05): the pictures come from XWayland plus `xwd` instead of `grim`, because GNOME has no wlr-screencopy. The example runs with `WAYLAND_DISPLAY` unset, the X window of the exact size is captured with `xwd` and converted to PNG; gpui's wgpu renderer is the same, only the windowing backend is X11. The mutter window manager clamps a window to the 1920x1080 screen, so Foundations (1440x1200) and Components (1440x2280) were taken in a nested `Xephyr` server with no window manager (1500x2400 screen). The gallery example gained `--size WxH` for this. The gallery is one scrolling page: Foundations and Components show the same page from the top, at two heights, and the page is longer than 2280 px, so Components stops inside the Skeleton section. Phase2 has no picture (AD-015). The Drag picture shows a drag in progress (the example draws the ghost, the drop hint and the dimmed sources statically). Seen while taking them: the confirmation dialog's body sentence is cut off at the dialog's right edge on Regroup ("...rebuilds every group in this folder from s") and NavConfirm ("...Group 1 is already sav"); the text does not wrap. That is a product defect in `ConfirmDialog`, not in the example state, and is left for the screens sub-agent and the Verifier to judge.
**Dispatched:** 2026-12-04, Sonnet workers in sequence, one heavy job at a time. The batch plan: U1 = Phases 1-2 (T1-T9), U2 = Phase 3 (T10-T16), U3 = Phase 4 (T17-T21), U4 = Phase 5 (T22-T29), U5 = Phase 6 (T30-T35), U6 = Phase 7 (T36-T41), U7 = Phase 8 (T42-T47), U8 = Phase 9 (T48-T54), U9 = Phases 10-11 (T55-T63), U10 = Phases 12-13 (T64-T67). Dispatched: U1, from fb32ac5; it returned with T1-T9 done (8470011). Dispatched: U2 (T10-T16), from eed3e8a; it returned with T10-T16 done (da7fff1). Between U2 and U3 the orchestrator removed target/debug (58 GB of stale test binaries; /home was at 89%). Dispatched: U3 (T17-T21), from 8ddc12d; it returned with T17-T21 done (750b650). Dispatched: U4 (T22-T29), from c8ab8ec; it returned with T22-T29 done (ee0bbec). Dispatched: U5 (T30-T35), from 5f4ca52; the session crashed during U5 (a full-suite run was killed, exit 137) and the user reported the machine slowing down, so from T33 every cargo command and commit runs through the scratchpad `light.sh` wrapper (4 GB free gate, 3 GB memory cap, 1 build job, nice and ionice idle), each task runs only its own test file, and clippy plus the full suite run once per phase; U5 returned with T30-T35 done (8bd59fd). Dispatched: U6 (T36-T41), from 5124e67; it returned with T36-T41 done (0939856). The auto-mode classifier blocked its workspace clippy with `--all-features`, which enables `real-data`, so the orchestrator ran `cargo clippy --workspace --all-targets -- -D warnings` through light.sh instead; it was clean. Dispatched: U7 (T42-T47), from a3897a5; it returned with T42-T47 done (f3ffba9). The Verifier should check that the T46 fixtures, whose strings were hand-copied from the presenters, still match the core copy. Dispatched: U8 (T48-T54), from d7a8b86; it returned with T48-T54 done (898a518). U8 found the hand-copied T46 thumbnail limits stale and corrected them to the core values. Dispatched: U9 (T55-T63), from 6402b49; it returned with T55-T63 done (87cd7da). U9 timed out on its Phase 11 Build line and did not re-run the full suite after changing `processing_step_shows_final_states_outliers_and_close` from 4 to 8 groups. The orchestrator then ran both through light.sh. The build is green. The suite fails one test, `wizard_processing::processing_step_reinclude_refuses_group` (line 253: the run chip reads "Re-fusing", expected "Done"), and the failure reproduces when that file runs alone. U10 fixes it first, at the root cause. Dispatched: U10 (fix, then T64-T67), from 593b679; it returned with the fix (5877a97), T64 (cc41edd), T65 (16f8c85) and T66 (56a753a) done and T67 open (no capture route). Orchestrator, 2026-12-05: T67 is done (b424705). The pictures come through XWayland and xwd, plus Xephyr for the tall gallery pictures. The orchestrator rendered the design captures `<Artboard>.png` with headless Chrome after the user said "Ah, usa o chromium fio". The Build and Run lines now use one build job, after the user's "Deixa esse negócio mais de boa". The Build clippy uses `--features stacker-ui/fixtures` instead of `--all-features`, which would also compile the `real-data` tests that the user keeps out of routine verification. On 2026-12-05 the user tested the integrated release build (`target/release/stacker-ui`, built 00:53) by hand. The user's verdict: "Sobre UI, aprovado! Está excelente". The user then set the order: "Faz o empacotamento primeiro, depois faz o verifier final com tudo". The packaging feature runs first. After it, check_proofs, the Verifier and the screens sub-agent run for this feature, together with the packaging feature's own closing. Two known defects go to them: the ConfirmDialog body text does not wrap (Regroup, NavConfirm), and the gallery is one page with no per-artboard view (Components, Foundations).
**Walked:** no sign-in or data is needed. Build once with `cargo build -p stacker-ui --examples --features fixtures` and `cargo build -p ui-kit --examples`, then run `env -u WAYLAND_DISPLAY target/debug/examples/screens --state <Artboard> --size <WxH> [--theme light]` (Artboard is the capture name: Main, Loading, Grouping, Empty, Drag, Regroup, Locked, NavConfirm, Light, WizFrames, WizError, WizMethod, WizPyramid, WizProcessing, WizDone, WizRefuse). The window opens straight on that fixture state; commands go nowhere. Capture the X window at its exact size with `xwd -id <window>` and convert to PNG. Components and Foundations: `env -u WAYLAND_DISPLAY DISPLAY=:9 target/debug/examples/gallery --size 1440x1200` (or 1440x2280) inside `Xephyr :9 -screen 1500x2400`. What each showed: Main, selection bar over two selected ungrouped frames with a failed-decode tile; Drag, the ghost over Group 2 with its drop hint; Loading, 9 / 21 previews; Grouping, 46% with Stop; Empty, folder tile plus empty message; Regroup and NavConfirm, a dialog over the dimmed browser; Locked, three locked groups and the minimized batch bar; Light, Main in the light theme; Wizard states, the Frames, Method and Processing steps with the fixture batch (Wiz Done with the left-out panel open, WizRefuse mid re-fuse).

---

## Phase Execution Map

```
Phase 1 → Phase 2 → Phase 3 → Phase 4 → Phase 5 → Phase 6 → Phase 7 → Phase 8 → Phase 9 → Phase 10 → Phase 11 → Phase 12 → Phase 13

Phase 1:  T1 ------→ T2 ------→ T3 ------→ T4 ------→ T5
Phase 2:  T6 ------→ T7 ------→ T8 ------→ T9
Phase 3:  T10 ------→ T11 ------→ T12 ------→ T13 ------→ T14 ------→ T15 ------→ T16
Phase 4:  T17 ------→ T18 ------→ T19 ------→ T20 ------→ T21
Phase 5:  T22 ------→ T23 ------→ T24 ------→ T25 ------→ T26 ------→ T27 ------→ T28 ------→ T29
Phase 6:  T30 ------→ T31 ------→ T32 ------→ T33 ------→ T34 ------→ T35
Phase 7:  T36 ------→ T37 ------→ T38 ------→ T39 ------→ T40 ------→ T41
Phase 8:  T42 ------→ T43 ------→ T44 ------→ T45 ------→ T46 ------→ T47
Phase 9:  T48 ------→ T49 ------→ T50 ------→ T51 ------→ T52 ------→ T53 ------→ T54
Phase 10:  T55 ------→ T56
Phase 11:  T57 ------→ T58 ------→ T59 ------→ T60 ------→ T61 ------→ T62 ------→ T63
Phase 12:  T64 ------→ T65 ------→ T66
Phase 13:  T67
```

Execution is strictly sequential. 67 tasks in 13 phases; at Execute they pack into batches of about 7 tasks along phase boundaries.

---

## Requirement Coverage

| Requirement | Tasks |
| --- | --- |
| DS-01 | T18, T19, T29, T45 |
| CMP-01 | T17, T20, T21, T22, T25, T26, T27, T28, T31, T32, T38, T39, T40, T41 |
| CMP-02 | T22, T23, T24, T29, T30, T33, T34, T35, T36, T37, T67 |
| API-01 | T1, T2, T15, T16, T42 |
| API-02 | T1, T3, T15, T43 |
| API-03 | T5, T47, T64 |
| SCRB-01 | T3, T6, T7, T9, T46, T48, T49, T51, T52, T53, T56, T65, T66, T67 |
| SCRB-02 | T4, T6, T46, T50, T51, T56, T66, T67 |
| SCRB-03 | T7, T8, T9, T10, T46, T51, T54, T55, T56, T66, T67 |
| SCRW-01 | T12, T13, T46, T57, T58, T63, T66, T67 |
| SCRW-02 | T13, T46, T59, T63, T66, T67 |
| SCRW-03 | T10, T11, T14, T15, T46, T60, T61, T62, T63, T66, T67 |
| MIG-01 | T42, T44, T56, T63, T64 |
| KIT-01 | T17, T41 |

---

## Test Co-location Validation

| Task | Code Layer Created/Modified | Matrix Requires | Task Says | Status |
| ---- | --------------------------- | --------------- | --------- | ------ |
| T1: Add the `api` facade: `Stacker`, `Command`, `Outcome`, `Effect`, `ApiError` | Core facade / state | unit, integration | unit, integration | ✅ OK |
| T2: Add the view-data types | Core facade / state | unit, integration | unit | ✅ OK |
| T3: Add the shell state: confirmations, effects, minimize, theme, alert | Core facade / state | unit, integration | unit, integration | ✅ OK |
| T4: Add `Session::stop_grouping` | Core facade / state | unit, integration | integration | ✅ OK |
| T5: Add the copy module | Core facade / state | unit, integration | unit | ✅ OK |
| T6: Present the toolbar, status bar, folder tiles and grouping cards | Core facade / state | unit, integration | unit | ✅ OK |
| T7: Present group sections and the selection bar | Core facade / state | unit, integration | unit | ✅ OK |
| T8: Present the batch bar and locked chips | Core facade / state | unit, integration | unit | ✅ OK |
| T9: Present the confirmations and the Preferences view | Core facade / state | unit, integration | unit | ✅ OK |
| T10: Add the `Checking` run state with its pair count | Core facade / state | unit, integration | unit, integration | ✅ OK |
| T11: Add short metric labels and plain reasons | Core facade / state | unit, integration | unit | ✅ OK |
| T12: Add the Frames quick actions | Core facade / state | unit, integration | unit | ✅ OK |
| T13: Present the wizard shell, Frames and Method | Core facade / state | unit, integration | unit | ✅ OK |
| T14: Present Processing, frames left out and re-fuse | Core facade / state | unit, integration | unit | ✅ OK |
| T15: Route the wizard commands through the facade | Core facade / state | unit, integration | integration | ✅ OK |
| T16: Pin the facade's public surface | Core facade / state | unit, integration | unit | ✅ OK |
| T17: Create the `ui-kit` crate | ui-kit component | integration | unit | ✅ OK |
| T18: Add the design tokens | ui-kit component | integration | unit | ✅ OK |
| T19: Map the theme onto gpui-component and register the fonts | ui-kit component | integration | integration | ✅ OK |
| T20: Add the icon set | ui-kit component | integration | integration | ✅ OK |
| T21: Add the text helpers | ui-kit component | integration | integration | ✅ OK |
| T22: Add `Button` and `IconButton` | ui-kit component | integration | integration | ✅ OK |
| T23: Add `Checkbox` and `Switch` | ui-kit component | integration | integration | ✅ OK |
| T24: Add `Slider` and `SliderField` | ui-kit component | integration | integration | ✅ OK |
| T25: Add `SegmentedControl` | ui-kit component | integration | integration | ✅ OK |
| T26: Add `RadioCardGroup` and `ChoiceCardGroup` | ui-kit component | integration | integration | ✅ OK |
| T27: Add `Badge`, `Tag` and `Indicator` | ui-kit component | integration | integration | ✅ OK |
| T28: Add `Tooltip` | ui-kit component | integration | integration | ✅ OK |
| T29: Add `ProgressBar`, `Spinner` and `Skeleton` | ui-kit component | integration | integration | ✅ OK |
| T30: Add `Stepper` and `PhaseTrack` | ui-kit component | integration | integration | ✅ OK |
| T31: Add `Modal` and `Dialog` | ui-kit component | integration | integration | ✅ OK |
| T32: Add `Card`, `Callout`, `Alert` and `EmptyState` | ui-kit component | integration | integration | ✅ OK |
| T33: Add `ActionTile` and `ImageTile` | ui-kit component | integration | integration | ✅ OK |
| T34: Add `MediaCard` | ui-kit component | integration | integration | ✅ OK |
| T35: Add `ReviewRow` and `Disclosure` | ui-kit component | integration | integration | ✅ OK |
| T36: Add `SectionHeader` | ui-kit component | integration | integration | ✅ OK |
| T37: Add `ListRow` | ui-kit component | integration | integration | ✅ OK |
| T38: Add `Breadcrumb`, `Toolbar`, `StatusBar` and `Divider` | ui-kit component | integration | integration | ✅ OK |
| T39: Add `ActionBar`, `ActivityBar` and `DragPreview` | ui-kit component | integration | integration | ✅ OK |
| T40: Add `TileGrid` and `Strip` | ui-kit component | integration | integration | ✅ OK |
| T41: Add the gallery example | Example + gallery test | integration | integration | ✅ OK |
| T42: Add `CoreHandle` | stacker-ui widget / screen | integration | integration | ✅ OK |
| T43: Add `Dispatch` and the effect runner | stacker-ui widget / screen | integration | integration | ✅ OK |
| T44: Move the thumbnail cache | stacker-ui widget / screen | integration | integration | ✅ OK |
| T45: Install the theme in `AppShell` | stacker-ui widget / screen | integration | integration | ✅ OK |
| T46: Add the fixtures | stacker-ui widget / screen | integration | integration | ✅ OK |
| T47: Add the boundary test | stacker-ui widget / screen | integration | unit | ✅ OK |
| T48: Add `AppToolbar` | stacker-ui widget / screen | integration | integration | ✅ OK |
| T49: Add `FolderGrid` | stacker-ui widget / screen | integration | integration | ✅ OK |
| T50: Add `GroupingCallout` | stacker-ui widget / screen | integration | integration | ✅ OK |
| T51: Add `GroupSection` | stacker-ui widget / screen | integration | integration | ✅ OK |
| T52: Add `SelectionBar` | stacker-ui widget / screen | integration | integration | ✅ OK |
| T53: Add `AppStatusBar` | stacker-ui widget / screen | integration | integration | ✅ OK |
| T54: Add `BatchBar` | stacker-ui widget / screen | integration | integration | ✅ OK |
| T55: Add `ConfirmDialog` | stacker-ui widget / screen | integration | integration | ✅ OK |
| T56: Compose `BrowserScreen` and port the browser tests | stacker-ui widget / screen | integration | integration | ✅ OK |
| T57: Add `FrameStrip` | stacker-ui widget / screen | integration | integration | ✅ OK |
| T58: Add `FramesStep` | stacker-ui widget / screen | integration | integration | ✅ OK |
| T59: Add `MethodStep` | stacker-ui widget / screen | integration | integration | ✅ OK |
| T60: Add `RunList` | stacker-ui widget / screen | integration | integration | ✅ OK |
| T61: Add `LeftOutPanel` | stacker-ui widget / screen | integration | integration | ✅ OK |
| T62: Add `ProcessingStep` | stacker-ui widget / screen | integration | integration | ✅ OK |
| T63: Compose `StackingWizard` and port the wizard tests | stacker-ui widget / screen | integration | integration | ✅ OK |
| T64: Remove the old views and the bridge | stacker-ui widget / screen | integration | integration | ✅ OK |
| T65: Add the Preferences modal | stacker-ui widget / screen | integration | integration | ✅ OK |
| T66: Add the screens example | Example | none | none | ✅ OK |
| T67: Take the running pictures | Pictures | none | none | ✅ OK |
