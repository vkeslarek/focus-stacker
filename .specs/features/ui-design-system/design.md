# UI Design System Design

**Spec**: `.specs/features/ui-design-system/spec.md`
**Status**: Approved with the spec (2026-12-04); decisions AD-007 to AD-017

---

## Architecture Overview

Three crates, each depending only on the one below it:

- **`ui-kit`** (new): the design system. Tokens, theme, fonts, icons and ~35 generic components. Depends on `gpui-kit =0.12.0` only. Knows nothing about photos or stacking.
- **`stacker-core`**: unchanged internally, plus a new module **`api`**: the facade the UI uses like a library. Commands in, owned view-data out, a waker and `pump()` for change notification.
- **`stacker-ui`**: the app. A `CoreHandle` entity wraps `api::Stacker`. Screens and app-level widgets are composed from `ui-kit` components and read only `api` view-data. Gestures become `api::Command`s.

```mermaid
flowchart TD
    subgraph UI["stacker-ui (app)"]
        SH[AppShell] --> BS[BrowserScreen]
        SH --> WZ[StackingWizard: FramesStep / MethodStep / ProcessingStep]
        SH --> DL[ConfirmDialog / PreferencesDialog]
        BS --> W[App widgets: GroupSection, TileGrid, SelectionBar, BatchBar, ...]
        WZ --> W
        W --> CH[CoreHandle entity]
        BS --> CH
        WZ --> CH
    end
    subgraph KIT["ui-kit (design system)"]
        T[Theme + tokens + fonts + icons]
        C[Components: Button, ImageTile, SectionHeader, MediaCard, Modal, ...]
    end
    subgraph CORE["stacker-core"]
        API["api: Stacker, Command, view-data, Effect, ApiError"]
        API --> S[Session, Wizard, Library, Batch (unchanged)]
    end
    W --> C
    BS --> C
    WZ --> C
    C --> T
    C --> GC[(gpui-component 0.12.0 via gpui-kit)]
    CH -->|"execute(Command) / views / pump()"| API
    S -.->|"waker()"| CH
```

### Approaches considered

All three deliver the same scope.

| Approach | Trade-off | Verdict |
| --- | --- | --- |
| **A. Third crate `ui-kit` + `stacker_core::api` module** (chosen) | The crate graph forbids core types in the kit; another app adds one dependency. Costs one more `Cargo.toml` and a theme init call | Recommended |
| B. `stacker-ui::kit` module + `stacker_core::api` | Fewer crates; nothing stops a component from importing `stacker_core`, so "generic" rests on review only, and another app must depend on the whole stacker UI | Rejected |
| C. Kit as a separate repository / published crate | Strongest reuse, but versioning and publishing for one consumer today; the workspace is `publish = false` | Rejected for now; A can be extracted later unchanged |

For the facade, a separate `stacker-api` crate was rejected: the facade drives `Session` internals, so they would have to become public to another crate anyway. A module with an enforced rule ("the UI imports only `stacker_core::api`") gives the same boundary with no internal API change.

### Data flow: gesture → command → view-data

```mermaid
sequenceDiagram
    participant U as User
    participant V as Screen / widget (stacker-ui)
    participant H as CoreHandle (gpui entity)
    participant A as api::Stacker
    participant S as Session + workers
    U->>V: click "Group Automatically"
    V->>H: dispatch(Command::GroupAutomatically)
    H->>A: execute(cmd)
    A->>S: session.group_automatically()
    A-->>H: Ok(Outcome::NeedsConfirmation(c))  (A also keeps c in confirmation())
    H->>H: revision changed → emit CoreChanged, notify
    V->>H: read views (browser(), confirmation())
    H-->>V: &BrowserView, Some(&Confirmation) (cached per revision)
    U->>V: click "Regroup"
    V->>H: dispatch(Command::Confirm)
    H->>A: execute → session.confirm_regroup()
    S-->>A: worker events (progress, done) via inbox; waker() fires
    A-->>H: waker → H awaits, calls pump() → true → emit CoreChanged
    V->>H: re-read browser(): Running { "Grouping…", "46%" } ... then sections
```

`Effect`s (reveal a file, open a folder) come back from `execute`; `CoreHandle` runs them with gpui's `App::reveal_path` / `App::open_with_system` **[verified in gpui-pre 0.3.15 `app.rs:2211,2216`]**. The core never calls the platform.

### Where the rules run

| Rule the user sees | Location | Reached by |
| --- | --- | --- |
| Every string of the spec (toolbar, cards, headers, chips, status bar, dialogs, wizard, footer messages) | `stacker_core::api::present::*` | `crates/stacker-core/tests/api_*.rs` |
| Counts, percentages, "`<k>` on", "1 of 3 done", batch % (U10), subtitle frames (U11) | `api::present` | core tests |
| Enabled/disabled of every control, which buttons a footer shows, Close vs Minimize | `api::present` from `Wizard`/`Library` state | core tests |
| Tone of each chip/badge/message | `api::present` (`api::Tone`) | core tests |
| Pending confirmation and its copy; minimized wizard; theme and thumbnail size preferences | `api::Stacker` shell state | core tests |
| Drop allowed + drag captions | `api::Stacker::drag_preview` | core tests |
| Mapping `api::Tone` → colour, layout, hover, motion | `stacker-ui` / `ui-kit` | screen and component tests (accessibility state) |

The UI tests prove that each element exists, carries the label the core produced, is disabled when the core says so, and that a click dispatches the right `Command`.

---

## Code Reuse Analysis

### Existing Components to Leverage

| Component | Location | How to Use |
| --- | --- | --- |
| `Session` (navigation, grouping, edits, wizard, batch, locks, pump, waker) | `crates/stacker-core/src/session.rs` | Wrapped by `api::Stacker`; unchanged except `stop_grouping()` (new, cancels the grouping token) and Phase 10's `reinclude`/`refuse` |
| `Wizard`, `Step`, `StackSettings`, `BatchState`, `GroupRunState` | `wizard.rs`, `stack/settings.rs`, `stack/batch.rs` | Read by `api::present`; never exported |
| `Library` (items, groups, selection, locks, `manually_edited`, `empty_message`) | `library/` | Read by `api::present` |
| `Metric::label`, `FrameClass`, `MetricValue` | `outlier/` | Read by the left-out presenter; plain reasons and short labels added (AD-014) |
| `ThumbCache`, `to_render_image` | `crates/stacker-ui/src/thumb_image.rs` | Kept; input becomes `api::Thumbnail` |
| `open_dir_guarded` logic | `crates/stacker-ui/src/views/navigation.rs` | Replaced by core confirmation state (`ConfirmKind::LeaveDuringBatch`) |
| UI test helpers (temp dirs, synthetic brackets) | `crates/stacker-ui/tests/common/mod.rs` | Kept |
| gpui-component `Button`, `Checkbox`, `Switch`, `Slider`/`SliderState`, `ToggleGroup` (segmented, single), `Tag`, `Tooltip`, `Skeleton`, `Spinner`, `Breadcrumb`, `StatusBar`, `Alert`, `Icon::data` | gpui-component 0.12.0 `src/` | Wrapped by `ui-kit` (APIs verified, see catalogue) |
| gpui `img`, `on_drag`/`drag_over`/`on_drop`, `uniform_list`, `v_virtual_list`/`h_virtual_list`, `border_dashed`, `opacity`, `TextSystem::add_fonts` | gpui-pre 0.3.15 / gpui-component | Used by `ui-kit` and widgets **[verified]** |

### Integration Points

| System | Integration Method |
| --- | --- |
| `stacker-core` ↔ `stacker-ui` | `stacker_core::api` only; enforced by `crates/stacker-ui/tests/boundary.rs` |
| `ui-kit` ↔ gpui-component | `ui_kit::init(cx, Mode)` calls `gpui_kit::init`, registers fonts, then `Theme::update` maps tokens onto `ThemeColor` fields; components wrap gpui-component types |
| Platform | `Effect::RevealPath` → `cx.reveal_path`; `Effect::OpenPath` → `cx.open_with_system`; folder picker stays `cx.prompt_for_paths` in the toolbar widget |
| Focus-stacker Phase 10 | `api` presents `Wizard` after T77 (no analysis; frames left out per done group; `reinclude`/`refuse`). This feature starts after T77 lands. AD-009 adds a `Checking` run state to the batch, made in M1 with its tests; AD-010 keeps re-include for excluded frames only, so `set_reinclude`/`refuse_indices` do not change |

---

## Workspace Layout

```
Cargo.toml                      members += "crates/ui-kit"
crates/
  ui-kit/                       NEW - design system, no stacker dependency
    Cargo.toml                  gpui-kit = "=0.12.0"; dev: gpui-kit test-support
    assets/fonts/               Inter (variable), JetBrains Mono (variable), OFL.txt
    assets/icons/*.svg          the design's 24 px stroke icons (see Icon)
    src/lib.rs                  init(cx, Mode), set_mode, prelude
    src/theme/{mod,palette,typography,metrics,gpui_map}.rs
    src/icon.rs
    src/components/*.rs         one file per component (catalogue below)
    examples/gallery.rs         every component, every state, both themes
    tests/<component>.rs        state tests per component, tests/tokens.rs, tests/purity.rs
  stacker-core/
    src/api/                    NEW - the facade
      mod.rs                    Stacker, Command, Outcome, Effect, ApiError, re-exported ids
      view.rs                   view-data structs (owned, Clone, PartialEq)
      present/{browser,wizard,processing,dialogs,text}.rs   session state → view-data, all copy
      shell.rs                  confirmation, minimized wizard, preferences, last outputs
    tests/api_browser.rs, api_wizard.rs, api_processing.rs, api_dialogs.rs
  stacker-ui/
    src/main.rs                 window options, --window-size/--theme flags (pictures)
    src/lib.rs
    src/core_handle.rs          CoreHandle entity (replaces bridge.rs)
    src/dispatch.rs             Dispatch type, effect runner, tone mapping
    src/thumbnails.rs           ThumbCache (was thumb_image.rs)
    src/app.rs                  AppShell: theme install, layout, overlays
    src/widgets/                app-level composites (domain-aware, built from ui-kit)
      app_toolbar.rs folder_grid.rs grouping_callout.rs group_section.rs tile_grid.rs
      selection_bar.rs batch_bar.rs app_status_bar.rs frame_strip.rs run_list.rs left_out_panel.rs
    src/screens/
      browser.rs                BrowserScreen
      preferences.rs            PreferencesDialog
      wizard/{mod,frames,method,processing}.rs   StackingWizard + step screens
    src/fixtures.rs             (feature "fixtures") view-data for every artboard state
    examples/screens.rs         renders one artboard state at a size and theme
    tests/                      boundary.rs, screen tests, ported integration tests
```

Rules: `ui-kit` never imports `stacker_core`. `stacker-ui/src` imports `stacker_core::api::*` only. `widgets/` and `screens/` never call gpui-component directly; they use `ui-kit` (gpui layout primitives `div`, `h_flex`, `v_flex`, `img`, `uniform_list` are allowed).

---

## Design Tokens (DS-01)

```rust
// ui_kit::theme
pub enum Mode { Dark, Light }

pub struct Palette {
    pub bg: Hsla, pub panel: Hsla, pub raised: Hsla, pub sunken: Hsla, pub hover: Hsla,
    pub line: Hsla, pub line_soft: Hsla,
    pub text: Hsla, pub text_secondary: Hsla, pub text_tertiary: Hsla, pub on_fill: Hsla,
    pub accent: Hsla, pub accent_fill: Hsla, pub accent_soft: Hsla, pub accent_line: Hsla,
    pub success: Hsla, pub success_soft: Hsla,
    pub warning: Hsla, pub warning_soft: Hsla, pub warning_line: Hsla,
    pub danger: Hsla, pub danger_soft: Hsla, pub danger_line: Hsla, pub danger_fill: Hsla,
    pub scrim: Hsla, pub tooltip: Hsla, pub tooltip_text: Hsla, pub skeleton: Hsla, pub track_off: Hsla,
}
impl Palette { pub fn dark() -> Palette; pub fn light() -> Palette; }

pub struct TextToken { pub size: Pixels, pub weight: FontWeight, pub mono: bool }
pub struct TypeScale { pub title: TextToken /*17/600*/, pub modal_title: TextToken /*16/600*/,
    pub dialog_title: TextToken /*15.5/600*/, pub section: TextToken /*14/600*/, pub body: TextToken /*13/400*/,
    pub label: TextToken /*12/500*/, pub caption: TextToken /*11.5/400*/, pub mono: TextToken /*11/400*/ }
pub struct Space { pub xs: Pixels /*4*/, pub sm /*8*/, pub md /*12*/, pub lg /*16*/, pub xl /*20*/, pub xxl /*28*/, pub xxxl /*40*/ }
pub struct Radius { pub xs: Pixels /*5*/, pub sm /*6*/, pub md /*8*/, pub lg /*10*/, pub xl /*12*/, pub dialog /*14*/, pub modal /*16*/ }
pub struct Elevation { pub floating: Vec<BoxShadow>, pub modal: Vec<BoxShadow> }
pub struct Motion { pub duration: Duration /*140 ms*/ }   // ease-out; progress bars never animate
pub enum Tone { Neutral, Muted, Accent, Success, Warning, Danger }

pub struct Tokens { pub mode: Mode, pub palette: Palette, pub text: TypeScale, pub space: Space,
                    pub radius: Radius, pub elevation: Elevation, pub motion: Motion }
impl Global for Tokens {}
pub trait ActiveTokens { fn tokens(&self) -> &Tokens; }   // impl for App
pub fn init(cx: &mut App, mode: Mode);   // gpui_kit::init + fonts + icons + set_mode
pub fn set_mode(cx: &mut App, mode: Mode); // replaces Tokens, maps onto gpui-component Theme, refreshes windows
```

Values (dark · light), from `Foundations.dc.html` and `Main.dc.html` `tokens()`:

| Token | Dark | Light | Token | Dark | Light |
| --- | --- | --- | --- | --- | --- |
| bg | #0D0E10 | #F3F4F6 | accent | #86A4FF | #2E5BD6 |
| panel | #141518 | #FFFFFF | accent_fill | #3A62DE | #2E5BD6 |
| raised | #1B1D21 | #FFFFFF | accent_soft | rgba(134,164,255,.13) | rgba(46,91,214,.10) |
| sunken | #09090B | #E9EBEF | accent_line | rgba(134,164,255,.6) | rgba(46,91,214,.55) |
| hover | #23262B | #ECEEF1 | success / soft | #52C98F / .13 | #16804D / rgba(22,128,77,.11) |
| line | #272A30 | #DCDFE4 | warning / soft | #F1B34D / .13 | #955800 / rgba(214,140,20,.15) |
| line_soft | #1E2125 | #E6E8EC | warning_line | rgba(241,179,77,.5) | rgba(214,140,20,.55) |
| text | #E9EBEE | #15171B | danger / soft | #F47A73 / .13 | #C2382F / rgba(194,56,47,.10) |
| text_secondary | #A7ADB6 | #4B525C | danger_line | rgba(244,122,115,.6) | rgba(194,56,47,.6) |
| text_tertiary | #7F8690 | #666E78 | danger_fill | #C43D36 | #C2382F |
| tooltip / text | #EDEFF2 / #111317 | #1B1D22 / #F2F3F5 | scrim | rgba(3,4,6,.66) | rgba(18,20,24,.36) |
| skeleton | #1F2226 | #E1E4E8 | track_off | #3A3E45 | #C8CCD2 |

Modal shadow dark `0 24px 64px rgba(0,0,0,.55), 0 2px 8px rgba(0,0,0,.35)`, light `0 18px 48px rgba(16,20,28,.16), 0 2px 6px rgba(16,20,28,.08)`; floating `0 12px 32px rgba(0,0,0,.5)`.

Mapping onto gpui-component `ThemeColor` (field names **[verified]** in `theme/theme_color.rs`) in `theme/gpui_map.rs`, through `Theme::update` after `Theme::change(mode)`: `background←bg`, `foreground←text`, `muted←hover`, `muted_foreground←text_secondary`, `border←line`, `input←line`, `ring←accent`, `primary←accent_fill`, `primary_foreground←on_fill`, `primary_hover/active←accent_fill` lightened/darkened 6%, `secondary←raised`, `secondary_foreground←text`, `danger←danger_fill`, `danger_foreground←on_fill`, `success←success`, `warning←warning`, `switch←track_off`, `switch_thumb←#FFFFFF`, `slider_bar←accent_fill`, `slider_thumb←#FFFFFF`, `progress_bar←accent`, `skeleton←skeleton`, `selection←accent_soft`, `overlay←scrim`, `popover←tooltip`, `popover_foreground←tooltip_text`, `status_bar←panel`, `status_bar_border←line`, `title_bar←panel`, `title_bar_border←line`. `Theme.font_family = "Inter"`, `mono_font_family = "JetBrains Mono"`, `font_size = 13px`, `radius = 8px`, `radius_lg = 14px`, `shadow = true`.

Fonts: `cx.text_system().add_fonts(vec![include_bytes!(...).into(), ...])` **[verified `TextSystem::add_fonts` in gpui-pre `text_system.rs:302`]**. Icons: SVG bytes through `gpui_component::Icon::default().data(bytes)` **[verified `icon.rs:194`]**, so no asset source is needed.

---

## Component Catalogue (CMP-01, CMP-02)

Every component: an `ElementId`, an accessibility label where interactive, `.test_support()` on the identified element, `disabled` reported natively. "Wrap" = a `ui-kit` type that builds the gpui-component type with token colours and the design's geometry; "Build" = `div`-based. A wrapped component whose geometry the screens sub-agent marks `differs` is rebuilt (risk R5).

| Component | Purpose | Key props | States drawn | Base | Source artboard |
| --- | --- | --- | --- | --- | --- |
| `Icon` | Design's stroke icons | `IconName` (Layers, ArrowUp, ChevronRight, Folder, GridAuto, ListQueue, Sliders, Lock, Trash, ArrowDown, Plus, Minus, Close, Check, AlertCircle, AlertTriangle, ImageOff, ImageFrame, Reset, MinimizeDown, SplitArrows, Arc), size, color | - | Wrap `Icon::data` | Main, Wizard, Components (inline SVGs) |
| `Text` helpers | Typography | `title`, `modal_title`, `dialog_title`, `section`, `body`, `label`, `caption`, `mono`; tone; truncate | - | Build | Foundations "Type" |
| `Button` | Command button | label, `variant` (Primary, Secondary, Ghost, Danger, DangerText), `size` (Sm 28, Md 32, Lg 34), leading `Icon`, `badge: Option<usize>`, `progress: Option<f32>` (2 px line on the bottom edge), disabled, tooltip | default, hover, pressed, focus, disabled, with badge, with progress | Wrap `Button` + `ButtonCustomVariant` **[verified `button.rs` 51-160, 392-546]** | Components "Controls"; Main toolbar, Grouping button |
| `IconButton` | Icon-only button | `IconName`, accessibility label = tooltip (required), size 32 | default, hover, disabled | Wrap `Button::icon` + `tooltip` | Components "Up one folder"; Main header |
| `Checkbox` | Binary choice | checked, disabled, label (accessibility) | off, on, disabled (35%) | Wrap `Checkbox` **[verified `checkbox.rs`]** | Components "Controls", "Group header" |
| `Switch` | On/off toggle | checked, disabled, label | on, off, disabled (40%) | Wrap `Switch` (`Size::Small`) **[verified `switch.rs`]** | Components frame card, "Controls" |
| `Slider` | Continuous value | `Entity<SliderState>`, min, max, step, label | idle, dragging, disabled | Wrap `Slider` **[verified `slider.rs`]** | Wizard sliders, Main status bar |
| `SliderField` | Labelled slider | label, value text (mono `Tag`), modified dot, min/max captions, help | default, modified | Build on `Slider` + `Tag` | Wizard Method sliders, Components "Slider 16 px" |
| `SegmentedControl` | Exclusive choice among 2-4 | options (label, value), selected, mono option labels | each option selected; a click on the selected one emits nothing | Wrap `ToggleGroup::segmented().single()` **[verified `toggle.rs` 231-300]** | Wizard "Activity window"; Phase2 Before/Split/After (later) |
| `RadioCardGroup` | Vertical options with descriptions | options (label, description, `default_label`), selected | unselected, selected (accent soft fill, accent line, filled dot) | Build (gpui-component `Radio` has a label only) | Wizard "Alignment" |
| `ChoiceCardGroup` | Grid of option cards | options (label, description, default label), columns | unselected, selected (1.5 px accent border) | Build | Wizard "Fusion" |
| `Badge` | Count pill | count, `tone` (on-fill or neutral), size 18 / 24 | - | Build (gpui-component `Badge` decorates a child corner, a different shape) | Main toolbar counts, drag ghost |
| `Tag` | Small labelled pill | label, `tone`, `dot: bool`, size Sm 20 / Md 22, mono | Neutral, Muted, Accent, Success, Warning, Danger; with/without dot | Wrap `Tag::custom(..).rounded_full()` + dot child **[verified `tag.rs`]** | Components chips and class badges |
| `Indicator` | Dot + label | tone, label | - | Build | Wizard legend/summary dots (outlier summary) |
| `Tooltip` | Hover/focus help | text, or title + body; inverted | - | Wrap `Tooltip::element` with tooltip tokens **[verified `tooltip.rs`]** | Components "Error tooltip" |
| `ProgressBar` | Determinate progress | fraction, height 2 / 4 / 6, tone, optional label row (text left, mono value right) | 0-100%, tones Accent, Success, Muted | Build (no easing; gpui-component `Progress` height is fixed by `Size`) | Components "Progress", Wizard summary |
| `Spinner` | Indeterminate activity | size, tone | spinning | Wrap `Spinner::icon(Arc)` **[verified `spinner.rs`]** | Grouping button/card, batch bar |
| `Skeleton` | Loading placeholder | shape (block, line), width | - | Wrap `Skeleton` (theme `skeleton` token) | Components tile "Loading", card "Waiting" |
| `Stepper` | Numbered steps | steps (label), current, done set | Done (check, accent fill), Current (accent soft, accent ring, bold), Upcoming | Build (gpui-component `StepperItem` takes icons, not numbers) | Wizard header |
| `Modal` | Overlay surface with chrome | width, height (shrink to window − 48, U7), header/body/footer slots, radius 16 | open | Build (scrim token + modal elevation; owner closes it) | Wizard shell |
| `Dialog` (confirm) | Two-choice confirmation | icon tone, title, body, cancel label, confirm label, destructive | open; Escape = cancel; initial focus on cancel | Build on `Modal` (452 px, radius 14) | Main `alertdialog` (Regroup, NavConfirm) |
| `Card` | Panel container | padding, `outline: Option<Tone>` | default, outlined danger | Build | Wizard group panels, Method panels |
| `Callout` | Inline notice with icon tile | icon, title, body, optional `ProgressBar` + value, optional action | info, progress | Build on `Card` | Main loading card, grouping card |
| `Alert` | Inline error/warning | tone, title, message | danger | Wrap `Alert::error(..).title(..)` **[verified `alert.rs`]** | none (U15) |
| `EmptyState` | Nothing to show | icon, title, body, action | - | Build | Main `screen=empty` |
| `ActionTile` | Clickable tile with icon | icon, title, meta | default, hover | Build | Main folder tiles |
| `ImageTile` | Image with caption | image (`ImageSource`), caption (mono), `state` (Loading, Ready, Error{badge, tooltip}), selected, dragging, disabled | loading, ready, hover, selected, error + tooltip, being dragged, locked | Build (gpui `img` cover 3:2 + `Skeleton` + `Tag` + `Tooltip`) | Components "Thumbnail tile" (7 states) |
| `MediaCard` | Compact card with image and toggle | image, index overlay (`#NN`), caption (mono, ellipsis), `Switch`, `broken` (dashed placeholder, danger caption, switch disabled), dimmed (38%) | on, off by hand, can't decode | Build | Components "Frame card with toggle (Frames step)" (3 states) |
| `ReviewRow` | List row of a media item with a verdict and a toggle | thumbnail, title (mono), subtitle, badge `Tag`, reason, optional warning line with icon, mono detail, toggle label (accent when changed) + `Switch` | used, left out, changed, disabled | Build | Components "Frames left out" panel rows |
| `Disclosure` | Collapsible section | chevron (0° / 90°), label, trailing inline content, body, footer slot | collapsed, expanded | Build (gpui-component `Collapsible` if its 0.12 API fits, else a `Button` + conditional child) | Components "Frames left out" panel (3 states) |
| `PhaseTrack` | Compact horizontal step track | phases (label, state Pending/Current/Done/Failed) | pending, current (dot), done (check), failed (cross) | Build (14 px dots + 14 px connectors; `Stepper` takes icons only) | Components "Group row in processing" |
| `SectionHeader` | Header of a list section | leading `Checkbox`, title, meta, mono meta, `Tag`s, note with icon, trailing actions, `drop_hint` | default, checked, drop target (accent soft, dashed accent line, hint), waiting+lock, processing+lock, done | Build | Components "Group header" (6 states) |
| `ListRow` | Row with media, status and detail | media (image, dimmed), title, subtitle, status `Tag`, body slot (`PhaseTrack`, text, `ProgressBar` + label + value, inline counts, mono path, danger text, `Disclosure`), trailing action | queued, aligning, checking frames, fusing, done, failed, cancelled, re-fusing | Build | Components "Group row in processing" (8 states), Wizard Processing |
| `Breadcrumb` | Path navigation | items (label, on_click), current last | default, hover, clipped | Wrap `Breadcrumb`/`BreadcrumbItem` (both `Styled`) **[verified `breadcrumb.rs`]** | Main header |
| `Toolbar` | Top app bar | leading, center (flex, clips), trailing slots, `Divider` | - | Build (gpui-component `Toolbar` is a grouped-controls widget, not an app bar) | Main header 52 px |
| `StatusBar` | Bottom bar | left, right slots, caption text | - | Wrap `StatusBar::left/right` **[verified `status_bar.rs`]** | Main footer 28 px |
| `ActionBar` | Floating contextual actions | label, actions (ghost buttons, icon button), dividers, bottom offset | shown | Build (floating elevation, radius 12) | Main selection bar |
| `ActivityBar` | Docked progress strip | spinner, title, detail, `ProgressBar` (flex), value text, actions | running, finished | Build | Main batch bar (`Locked`) |
| `DragPreview` | Drag ghost | up to 3 images, count `Badge`, caption | dragging | Build; offset stack without tilt (gpui rotates only `svg`: R6, AD-017) | Main `screen=drag` |
| `Divider` | 1 px separator | vertical/horizontal, height | - | Wrap `Separator` **[verified `separator.rs`]** | Main header, selection bar |
| `TileGrid` (layout) | Wrapping grid of equal tiles | min tile width, gaps 14 × 12, items | reflow on resize | Build with `uniform_list` rows of N tiles (`N = width ÷ min width`) | Mapping "Content area" |
| `Strip` (layout) | Horizontal scroller of fixed cards | card width, gap 10, items | scrolls | Build on `h_virtual_list` **[verified re-export]** | Mapping "Frame strip and card" |

Every component has a test file `crates/ui-kit/tests/<component>.rs` that renders each listed state headless and asserts its accessibility snapshot (label, checked, selected, disabled, visible, bounds where size matters, e.g. `IconButton` 32 × 32, `Modal` shrink at 1024 × 700) and that handlers fire (or not, when disabled). `tests/tokens.rs` compares every token with the table above. `tests/purity.rs` reads `Cargo.toml` (no `stacker-core`) and every source file (no word of CMP AC 1).

---

## App Widgets (stacker-ui `widgets/`)

Domain-aware composites. Each takes a view-data struct from `api`, a `Dispatch` and an image lookup; none reads `CoreHandle` internals.

| Widget | Built from | View-data | Commands it dispatches |
| --- | --- | --- | --- |
| `AppToolbar` | `Toolbar`, `Icon` logo, `IconButton` (Up, Preferences), `Breadcrumb`, `Button` (Open folder…, Group Automatically with `progress`, Focus stacking with `badge`), `Divider` | `ToolbarView` | `OpenParent`, `OpenFolder(crumb)`, folder picker → `OpenFolder`, `GroupAutomatically`, `OpenWizard`; Preferences opens `PreferencesDialog` |
| `FolderGrid` | `TileGrid` of `ActionTile` | `Vec<FolderTileView>` | `OpenSubfolder(name)` |
| `GroupingCallout` | `Callout` | `CalloutView` | `StopGrouping` |
| `GroupSection` | `SectionHeader` + `TileGrid` of `ImageTile`; drop target | `SectionView` | `SetGroupChecked`, `DeleteGroup`, `RevealGroupOutput`, `SelectItem`, `DropOnGroup` |
| `SelectionBar` | `ActionBar` | `SelectionView` | `NewGroupFromSelection`, `RemoveSelectionFromGroup`, `ClearSelection` |
| `BatchBar` | `ActivityBar` | `BatchBarView` | `RestoreWizard`, `CancelBatch` |
| `AppStatusBar` | `StatusBar`, `Text`, `Slider` | `StatusView` | `SetThumbnailSize` |
| `FrameStrip` | `Strip` of `MediaCard`, header quick actions (`SegmentedControl`-style buttons "All on", "All off", "Invert") | `FrameGroupView` | `SetFrameOn`, `SetGroupFrames { group, op: All/None/Invert }` |
| `RunList` | `ListRow`s with `PhaseTrack`, `Button` "Show in folder" | `Vec<RunRowView>` | `RevealOutput` |
| `LeftOutPanel` | `Disclosure` "Frames left out" + counts, list of `ReviewRow`, footer note with info icon + primary small `Button` "Re-fuse group" | `LeftOutView` | `ToggleLeftOut(GroupId)`, `SetFrameUsed`, `Refuse` |

## Screens

| Screen | Composition | Reads | Artboards |
| --- | --- | --- | --- |
| `BrowserScreen` | `AppToolbar`; `Alert`; `GroupingCallout`/loading `Callout`; `FolderGrid`; `EmptyState`; `GroupSection`s (groups, then Ungrouped) in one virtual list; `BatchBar` (docked); `AppStatusBar`; `SelectionBar` (floating); `DragPreview` | `BrowserView`, `BatchBarView` | Main (browse), Loading, Grouping, Empty, Drag, Locked, Light |
| `StackingWizard` | `Modal` with header (title, subtitle, `Stepper`, `IconButton` Close or Minimize), body = the step screen, footer (message with icon or spinner + buttons from `FooterView`) | `WizardView` | Wizard, WizFrames, WizError, WizMethod, WizPyramid, WizProcessing, WizDone, WizRefuse |
| `FramesStep` | intro `Text`; per group `Card` (outline danger on error) with title, summary, error text, quick actions, `FrameStrip` | `FramesView` | WizFrames, WizError |
| `MethodStep` | intro + `Button` "Reset to defaults"; two `Card`s: `RadioCardGroup` (Alignment), `ChoiceCardGroup` (Fusion) + `Divider` + `SliderField`s / `SegmentedControl` | `MethodView` | WizMethod, WizPyramid |
| `ProcessingStep` | heading, summary, output folder (mono, folder icon), 4 px `ProgressBar`; `RunList` with `LeftOutPanel` under done rows | `ProcessingView` | WizProcessing, WizDone, WizRefuse |
| `ConfirmDialog` (screen-level use of `Dialog`) | `Dialog` | `Confirmation` | Regroup, NavConfirm |
| `PreferencesDialog` | `Modal` (small): header "Preferences", empty body, footer `Button` "Close"; the place for later settings (parallelism, cache, output folder) | `PreferencesView` | none (AD-016) |
| `AppShell` | `BrowserScreen` + overlay layer: `StackingWizard` (when not minimized), `ConfirmDialog` (when `confirmation()` is some), `PreferencesDialog` | all | - |

`MethodStep` is the only screen with local state: three `Entity<SliderState>` kept in step with `ParamView.value` on each render, because `Slider` needs an entity.

---

## Core API Facade (API-01..03)

Module `crates/stacker-core/src/api/`. Everything the UI may touch is in it; everything in it is plain data or the facade.

```rust
//! stacker_core::api - the only surface stacker-ui uses.

pub use crate::library::{GroupId, ItemId, SelectMode};   // plain Copy ids and a value enum
pub use view::*;                                          // the view-data below
pub use crate::platform::{Os, start_dir_for};            // packaging: the start folder per OS (PKG-05)

/// Versions of the native libraries that are loaded (`--version`, packaging PKG-40).
pub struct LibraryVersions { pub libraw: String, pub libvips: String, pub opencv: String }

/// Called from worker threads when `Stacker::pump` has work.
pub type Waker = std::sync::Arc<dyn Fn() + Send + Sync>;

pub struct Stacker { /* session: Session, shell: Shell, revision: u64 */ }

impl Stacker {
    pub fn new(waker: Waker) -> Stacker;
    /// Drains worker events; true when any view changed. Call on the UI thread.
    pub fn pump(&mut self) -> bool;
    /// Increments whenever any view may have changed (pump or execute).
    pub fn revision(&self) -> u64;
    pub fn execute(&mut self, command: Command) -> Result<Outcome, ApiError>;

    // Queries: owned snapshots, built on demand.
    pub fn browser(&self) -> BrowserView;
    pub fn wizard(&self) -> Option<WizardView>;          // None when no wizard exists
    pub fn batch_bar(&self) -> Option<BatchBarView>;     // Some while the wizard is minimized
    pub fn confirmation(&self) -> Option<Confirmation>;
    pub fn preferences(&self) -> PreferencesView;
    pub fn drag_preview(&self, dragged: ItemId, target: GroupId) -> DragPreview;
    pub fn thumbnail(&self, item: ItemId) -> Option<Thumbnail>;
}

#[cfg(feature = "testkit")]
impl Stacker {
    /// Where frame files come from (tests observe which frames are decoded).
    pub fn set_frame_source(&mut self, factory: crate::testkit::FrameSourceFactory);
}

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    // Navigation (guarded: a running batch yields NeedsConfirmation(LeaveDuringBatch))
    OpenFolder(std::path::PathBuf), OpenParent, OpenSubfolder(String),
    // Grouping
    GroupAutomatically, StopGrouping,
    // The pending confirmation
    Confirm, Dismiss,
    // Selection and editing
    SelectItem { item: ItemId, mode: SelectMode }, ClearSelection,
    SetGroupChecked { group: GroupId, checked: bool },
    NewGroupFromSelection, RemoveSelectionFromGroup,
    DropOnGroup { dragged: ItemId, group: GroupId },   // moves the selection when `dragged` is selected
    DeleteGroup(GroupId), RevealGroupOutput(GroupId),
    // Preferences (session only)
    SetThumbnailSize(u32), SetTheme(ThemeChoice),
    // Wizard
    OpenWizard, CloseWizard, MinimizeWizard, RestoreWizard,
    SetFrameOn { group: GroupId, item: ItemId, on: bool },
    Next, Back,
    SetTransform(TransformChoice), SetFusion(FusionChoice),
    SetParam { key: ParamKey, value: f64 },   // clamped to the core range, snapped to its step
    ResetParams,
    StartStacking, CancelBatch,
    SetGroupFrames { group: GroupId, op: FramesOp },          // All on / All off / Invert
    ToggleLeftOut(GroupId),                                   // the "Frames left out" disclosure
    SetFrameUsed { group: GroupId, item: ItemId, used: bool }, // excluded frames only (AD-010); wraps `set_reinclude`
    Refuse(GroupId),
    RevealOutput(GroupId), OpenOutputFolder,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome { Done, NeedsConfirmation(Confirmation), Effect(Effect) }

#[derive(Clone, Debug, PartialEq)]
pub enum Effect { RevealPath(std::path::PathBuf), OpenPath(std::path::PathBuf) }

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApiError {
    NoFolder, FolderUnreadable(String), NoGroupSelected, WizardOpen, NoWizard,
    BatchRunning, WrongStep, Blocked(String), GroupLocked(GroupId),
    ItemNotDecodable(ItemId), UnknownItem(ItemId), UnknownGroup(GroupId),
    NoConfirmation, NothingToRefuse(GroupId), NoOutput(GroupId),
}
impl std::fmt::Display for ApiError { /* one English sentence each */ }
impl std::error::Error for ApiError {}
```

### View-data (`api::view`)

All `#[derive(Clone, Debug, PartialEq)]`, all fields `pub`, all owned. No `Arc<dyn …>`, no core state type.

```rust
pub enum Tone { Neutral, Muted, Accent, Success, Warning, Danger }
pub enum Emphasis { Primary, Normal, Destructive }
pub enum ThemeChoice { Dark, Light }

pub struct ActionView { pub label: String, pub enabled: bool, pub tooltip: Option<String> }
pub struct ChipView { pub label: String, pub tone: Tone }
pub struct ProgressView { pub label: String, pub value_text: String, pub fraction: f32 }
pub struct Thumbnail { pub width: u32, pub height: u32, pub rgba: std::sync::Arc<[u8]> }

// ---- Browser ----
pub struct BrowserView {
    pub toolbar: ToolbarView,
    pub alert: Option<AlertView>,              // U15
    pub callout: Option<CalloutView>,          // loading or grouping card
    pub folders: Vec<FolderTileView>,
    pub empty: Option<EmptyView>,
    pub sections: Vec<SectionView>,            // groups in order, then Ungrouped
    pub selection: Option<SelectionView>,      // None while a dialog or the wizard shows
    pub status: StatusView,
}
pub struct ToolbarView {
    pub crumbs: Vec<CrumbView>, pub up: ActionView, pub open_folder_label: String,
    pub group_button: GroupButtonView, pub stack_action: Option<StackActionView>,
    pub preferences_label: String,
}
pub struct CrumbView { pub label: String, pub path: std::path::PathBuf, pub current: bool }
pub enum GroupButtonView {
    Idle { label: String, emphasized: bool },                         // primary while nothing is grouped
    Running { label: String, value_text: String, fraction: f32 },     // "Grouping…", "46%"
}
pub struct StackActionView { pub label: String, pub count: usize }    // "Focus stacking", 3
pub struct AlertView { pub title: String, pub message: String }
pub enum CalloutView {
    Info { title: String, body: String },
    Progress { title: String, body: String, value_text: String, fraction: f32, stop_label: String },
}
pub struct FolderTileView { pub name: String, pub meta: String }
pub struct EmptyView { pub title: String, pub body: String, pub action_label: String }
pub enum SectionKey { Group(GroupId), Ungrouped }
pub struct SectionView {
    pub key: SectionKey,
    pub title: String, pub count_text: String, pub range_text: Option<String>,
    pub check: Option<CheckView>,
    pub chip: Option<ChipView>,
    pub lock_note: Option<String>,             // "Locked while stacking"
    pub reveal: Option<ActionView>,            // "Show IMG_9712_stack.tif"
    pub delete: Option<ActionView>,            // tooltip per Browser AC 12 / 23
    pub loading: Option<ProgressView>,         // "Loading previews", "21 / 93"
    pub accepts_drop: bool,
    pub tiles: Vec<TileView>,
}
pub struct CheckView { pub checked: bool, pub enabled: bool, pub label: String }
pub struct TileView {
    pub item: ItemId, pub name: String, pub state: TileState,
    pub selected: bool, pub interactive: bool, pub accessible_label: String,
}
pub enum TileState { Loading, Ready, Error { badge: String, title: String, message: String } }
pub struct SelectionView { pub text: String, pub new_group: ActionView, pub remove: ActionView, pub clear: ActionView }
pub struct StatusView {
    pub summary: String, pub selection: Option<String>,
    pub thumbnails_label: String, pub thumbnail_size: u32, pub thumbnail_min: u32, pub thumbnail_max: u32, pub thumbnail_step: u32,
}
pub struct DragPreview { pub allowed: bool, pub count: usize, pub images: Vec<ItemId>, pub caption: String, pub drop_hint: String }
pub enum ConfirmKind { Regroup, LeaveDuringBatch }
pub struct Confirmation {
    pub kind: ConfirmKind, pub title: String, pub body: String,
    pub cancel_label: String, pub confirm_label: String, pub destructive: bool,
}
pub struct BatchBarView {
    pub title: String, pub detail: String, pub fraction: f32, pub done_text: String,
    pub running: bool, pub show: ActionView, pub cancel: Option<ActionView>,
}
pub struct PreferencesView { pub title: String, pub close: ActionView }   // empty for now (AD-016); settings are added as fields later

// ---- Wizard ----
pub struct WizardView {
    pub title: String, pub subtitle: String,
    pub steps: Vec<StepView>, pub step: WizardStep, pub minimized: bool,
    pub header_action: HeaderAction,
    pub body: WizardBody,
    pub footer: FooterView,
}
pub enum WizardStep { Frames, Method, Processing }
pub enum StepState { Done, Current, Upcoming }
pub struct StepView { pub number: u8, pub label: String, pub state: StepState }
pub enum HeaderAction { Close(ActionView), Minimize(ActionView) }
pub enum WizardBody { Frames(FramesView), Method(MethodView), Processing(ProcessingView) }
pub struct FooterView { pub message: Option<MessageView>, pub buttons: Vec<FooterButton> }
pub enum MessageKind { Info, Busy, Warning, Error }
pub struct MessageView { pub text: String, pub tone: Tone, pub kind: MessageKind }
pub enum FooterAction { Back, Next, Start, Minimize, Cancel, OpenOutputFolder, Close }
pub struct FooterButton { pub action: FooterAction, pub label: String, pub enabled: bool, pub emphasis: Emphasis }

pub struct FramesView { pub intro: String, pub groups: Vec<FrameGroupView> }
pub struct FrameGroupView { pub group: GroupId, pub title: String, pub summary: String, pub error: Option<String>,
    pub quick_actions: Vec<ActionView> /* "All on", "All off", "Invert" */, pub frames: Vec<FrameCardView> }
pub struct FrameCardView { pub item: ItemId, pub index_label: String, pub name: String, pub on: bool, pub broken: Option<String> /* "Can't decode" */, pub enabled: bool, pub accessible_label: String }
pub enum FramesOp { AllOn, AllOff, Invert }   // decodable frames only

pub enum TransformChoice { Auto, Reposition, ScaleTranslation, Similarity, Perspective }
pub enum FusionChoice { DepthMap, Pyramid }
pub enum ParamKey { SmoothingRadius, TransitionWidth, PyramidLevels, ActivityWindow }
pub struct ChoiceView<K> { pub key: K, pub label: String, pub description: String, pub default_label: Option<String>, pub selected: bool }
pub struct ChoiceGroupView<K> { pub title: String, pub description: String, pub options: Vec<ChoiceView<K>> }
pub struct SegmentView { pub label: String, pub value: f64, pub selected: bool }
pub enum ParamView {
    Slider { key: ParamKey, label: String, value: f64, min: f64, max: f64, step: f64,
             value_text: String, min_text: String, max_text: String, help: String, modified: bool },
    Segmented { key: ParamKey, label: String, options: Vec<SegmentView>, help: String, modified: bool },
}
pub struct MethodView {
    pub intro: String, pub reset: ActionView,
    pub alignment: ChoiceGroupView<TransformChoice>, pub fusion: ChoiceGroupView<FusionChoice>,
    pub params: Vec<ParamView>,
}

pub struct ProcessingView {
    pub heading: String,                        // "Stacking 3 groups" / "Batch finished" / "Batch cancelled"
    pub summary: String,                        // "1 of 3 done · Group 2 checking frames", "2 stacked · 1 failed · re-fusing Group 1"
    pub output_dir: String, pub fraction: f32, pub tone: Tone,
    pub rows: Vec<RunRowView>,
}
pub struct RunRowView {
    pub group: GroupId, pub title: String, pub frames_text: String,   // "31 frames in" / "21 of 23 fused"
    pub thumbnail: Option<ItemId>, pub dimmed: bool, pub chip: ChipView,
    pub phases: Vec<PhaseView>,                 // Align (or "Align · reused"), Check frames, Fuse
    pub detail: RunDetail, pub check_summary: Option<CheckSummaryView>,
    pub reveal: Option<ActionView>, pub left_out: Option<LeftOutView>,
}
pub enum PhaseState { Pending, Current, Done, Failed }
pub struct PhaseView { pub label: String, pub state: PhaseState }
pub struct CheckSummaryView { pub label: Option<String>, pub excluded_text: String, pub suspect_text: String } // "Frame check:" (rows only), "2 excluded", "1 suspect"
pub enum RunDetail {
    Text { text: String, tone: Tone },          // "Waiting for Group 2", "Cancelled. Nothing was written."
    Progress(ProgressView),                     // "Aligning frames" "14 / 32"; "Checking frames for outliers" "14 / 31"; "Fusing with the depth map" "62%"; "Re-fusing with the saved alignment" "40%"
    Output { path_text: String },               // "stacked/<stem>_stack.tif" (AD-011)
    Failure { reason: String },
}
pub struct LeftOutView {
    pub label: String, pub expanded: bool,      // "Frames left out"
    pub summary: CheckSummaryView,
    pub rows: Vec<LeftOutRowView>,
    pub note: String,                           // "Changes ready. Re-fuse reuses this group’s alignment…"
    pub refuse: ActionView,                     // "Re-fuse group" / "Re-fusing…", enabled only when a switch differs
}
pub struct LeftOutRowView {
    pub item: ItemId, pub name: String, pub index_label: String,   // "Frame #18"
    pub badge: ChipView,                        // "Excluded" (danger) / "Suspect" (warning)
    pub reason: String, pub warning: Option<String>,               // "Used in the fusion. Check this area in the result."
    pub metrics_text: String,                   // "scene match 0.41 · local motion 7.2% of area" (AD-014)
    pub used: bool, pub changed: bool, pub enabled: bool, pub toggle_label: String, // "Used" / "Left out"
    pub accessible_label: String,
}
```

(The disclosure is core state through `Command::ToggleLeftOut`; the first done group with left-out frames starts expanded, as `WizDone.dc.html` draws it.)

### Boundary rules

1. `stacker-ui/src` and `stacker-ui/tests` reference `stacker_core` only as `stacker_core::api::…` (tests may add `stacker_core::testkit::…`). `tests/boundary.rs` reads every `.rs` file under both and fails on any other `stacker_core::` path or `use stacker_core::{` group that names another module.
2. View-data is owned and cloneable; nothing borrowed from the session escapes `api`.
3. No core worker type (`Session`, `Wizard`, `BatchState`, `CancelToken`, `Inbox`, `FrameSource`, `AnalysisEvent`, …) appears in an `api` signature; `tests/api_surface.rs` in the core lists the public items of `api` and compares them with the list above.
4. All copy lives in `api::present::text` as functions (`fn frames_will_be_stacked(k) -> String`), one per sentence, each asserted by a core test with the spec's exact text.
5. The UI never formats a number into a sentence and never counts a list for display.

### How `CoreBridge` maps onto the facade

`bridge.rs` becomes `core_handle.rs`. Its waker/pump task stays as it is; every method becomes one `Command`.

| `CoreBridge` today | New |
| --- | --- |
| `session()`, `library()` (raw core state) | removed; screens read `browser()`, `wizard()`, `batch_bar()`, `confirmation()`, `preferences()` (cached per `revision()`) |
| `thumb_image(id, &Rgba8)` | `image(item) -> Option<Arc<RenderImage>>` from `Stacker::thumbnail`, cached in `ThumbCache` |
| `open_dir(dir)` + `navigation::open_dir_guarded` | `Command::OpenFolder(dir)` → `Outcome::NeedsConfirmation(LeaveDuringBatch)` while a batch runs |
| `resolve_navigation(bool)` | `Command::Confirm` / `Command::Dismiss` |
| `edit(EditOp::…)` | `NewGroupFromSelection`, `RemoveSelectionFromGroup`, `DropOnGroup`, `DeleteGroup` |
| `select_item`, `select_group` | `SelectItem`, `SetGroupChecked` |
| `lock_groups`, `unlock_group` (test hooks) | removed from the UI; core tests lock through `Session`; UI tests reach a locked state by starting a batch on synthetic frames (as `app.rs` does today) |
| `group_automatically`, `confirm_regroup` | `GroupAutomatically` → `NeedsConfirmation(Regroup)`; `Confirm` |
| `open_wizard`, `toggle_frame`, `wizard_next`, `wizard_back`, `set_settings`, `start_processing`, `cancel_batch`, `close_wizard` | `OpenWizard`, `SetFrameOn`, `Next`, `Back`, `SetTransform`/`SetFusion`/`SetParam`/`ResetParams`, `StartStacking`, `CancelBatch`, `CloseWizard` |
| (Phase 10) reinclude / refuse | `SetFrameUsed`, `Refuse` (and `ToggleLeftOut`, `SetGroupFrames`, new) |

```rust
// stacker-ui/src/core_handle.rs
pub struct CoreHandle { stacker: Stacker, thumbs: ThumbCache, cache: ViewCache, _pump: Task<()> }
pub struct CoreChanged;
impl EventEmitter<CoreChanged> for CoreHandle {}
impl CoreHandle {
    pub fn new(cx: &mut Context<Self>) -> Self;
    pub fn dispatch(&mut self, command: Command, cx: &mut Context<Self>) -> Result<Outcome, ApiError>; // runs Effects, emits CoreChanged
    pub fn browser(&mut self) -> &BrowserView;
    pub fn wizard(&mut self) -> Option<&WizardView>;
    pub fn batch_bar(&mut self) -> Option<&BatchBarView>;
    pub fn confirmation(&mut self) -> Option<&Confirmation>;
    pub fn preferences(&mut self) -> &PreferencesView;
    pub fn drag_preview(&self, dragged: ItemId, target: GroupId) -> DragPreview;
    pub fn image(&mut self, item: ItemId) -> Option<Arc<RenderImage>>;
}
// stacker-ui/src/dispatch.rs
pub type Dispatch = Rc<dyn Fn(Command, &mut Window, &mut App)>;
pub type Images = Rc<dyn Fn(ItemId, &mut App) -> Option<Arc<RenderImage>>>;
pub fn tone(t: api::Tone) -> ui_kit::Tone;   // the one mapping between the crates
```

Screens and widgets are `RenderOnce` over `(view-data, Dispatch, Images)`. That makes each screen renderable from fixture view-data with a recording `Dispatch`, which is what the screen tests and the pictures example use.

---

## Data Models

The view-data above is the model. Shell state added in the core (`api::shell::Shell`):

```rust
struct Shell {
    confirmation: Option<Confirmation>,            // with the command to resume on Confirm
    wizard_minimized: bool,
    theme: ThemeChoice,                            // Dark
    thumbnail_size: u32,                           // 132, clamp 96..=200, step 4
    outputs: HashMap<GroupId, PathBuf>,            // last done output per group (U12)
    left_out_expanded: HashSet<GroupId>,       // "Frames left out" disclosures
    alert: Option<AlertView>,                      // cleared by the next successful navigation
}
```

Copy and numbers the presenters produce (each a core test with the spec's text): see spec Browser AC 1-27 and Wizard AC 1-20; method option labels and descriptions are copied from `Wizard.dc.html` `TF`, `MT` and the slider `help` strings; parameter ranges come from `DepthMapParams::RADIUS_RANGE`, `TRANSITION_RANGE`, `PyramidParams::LEVELS_RANGE`, `ACTIVITY_WINDOWS` (AD-013).

---

## Testing Strategy

| Level | Where | What | Harness |
| --- | --- | --- | --- |
| Core presenters | `stacker-core/tests/api_*.rs` | every string, count, tone, enabled flag, confirmation and effect; command refusals; Phase 10 outliers and re-fuse through `api` | `cargo test -p stacker-core` |
| Components | `ui-kit/tests/<component>.rs` | each state of the catalogue renders, reports its accessibility state, fires or blocks its handler; tokens; purity | `#[gpui_kit::test]`, `cargo test -p ui-kit` |
| Screens (fixture) | `stacker-ui/tests/screen_*.rs` | a screen rendered from `fixtures::<artboard>()` exposes each element with the label of its view-data field; a click dispatches the expected `Command` (recording `Dispatch`) | `#[gpui_kit::test]` |
| Integration | `stacker-ui/tests/{app,browser,groups,toolbar,wizard_*}.rs` (ported) | real `CoreHandle` on synthetic folders: the focus-stacker UI criteria, same assertions | `#[gpui_kit::test]` |
| Boundary | `stacker-ui/tests/boundary.rs`, `stacker-core/tests/api_surface.rs`, `ui-kit/tests/purity.rs` | API-03, CMP AC 1 | plain tests |
| Pictures | `cargo run -p stacker-ui --features fixtures --example screens -- --state <artboard> --size WxH --theme dark|light` | one running picture per kept artboard state, judged by the screens sub-agent against the capture | verify-screens.md; `grim` under Wayland |

Picture list (capture → state → size): Main browse 1440×900; Loading 1280×800; Grouping 1280×800; Empty 1280×800; Drag 1440×900; Regroup 1440×900; Locked 1440×900; NavConfirm 1280×800; Light 1440×900; WizFrames 1440×900; WizError 1280×800; WizMethod 1440×900; WizPyramid 1280×800; WizProcessing 1440×900; WizDone 1440×900; WizRefuse 1280×800; Components and Foundations through the gallery at 1440 × their height. Phase2 has no picture (AD-015).

---

## Migration Plan (MIG-01)

Precondition: focus-stacker Phase 10 has landed T77 (core) and T78 (views), and its checks are green, so the facade wraps the final wizard and the baseline is known. Each step below ends with `cargo test --workspace` green and the app usable.

| Step | Work | App state after it |
| --- | --- | --- |
| M1 | `stacker_core::api`: facade, view-data, presenters, shell state, `stop_grouping`, short metric labels; core tests per copy line. Nothing in the UI changes | Old UI, new API unused |
| M2 | `ui-kit` crate: tokens, fonts, icons, theme mapping, components with their tests, gallery | Old UI; kit available |
| M3 | `CoreHandle` + `Dispatch` beside the old bridge; `AppShell` installs the theme; boundary test written but listing the old modules as allowed | Old views on new theme colours |
| M4 | Browser: `AppToolbar`, `FolderGrid`, callouts, `GroupSection`, `TileGrid`, `SelectionBar`, `AppStatusBar`, `DragPreview`, `ConfirmDialog`; port `browser.rs`, `groups.rs`, `toolbar.rs`, `app.rs`, `ui.rs` tests (same assertions, same IDs) | New browser, old wizard |
| M5 | Wizard: `Modal` shell, `Stepper`, Frames, Method, Processing with `PhaseTrack`, `LeftOutPanel`, minimize + `BatchBar`; port `wizard_*.rs` | New UI end to end |
| M6 | Remove `bridge.rs`, `views/`; boundary test strict; empty Preferences modal; light theme through `SetTheme`; fixtures + screens example | Final structure |
| M7 | Verification: the user's PNG exports of the artboards, running pictures with `grim`, screens sub-agent, focus-stacker proofs | Done |

Ported tests (assertion unchanged, selectors kept per U17):

| Today | After | Criterion it proves |
| --- | --- | --- |
| `browser.rs` (5 tests) | same file, `BrowserScreen` | Browse AC 2, 4, 5, 6, 3 |
| `groups.rs` (5 tests) | same file, `GroupSection`/`SelectionBar` | Edit AC 1-4, Stack AC 13 |
| `toolbar.rs` (4 tests) | same file, `AppToolbar` + `ConfirmDialog` | Stack AC 1, Group AC 5-6, Browse AC 3 |
| `app.rs` (3 tests) | same file; `navigating_during_batch_asks_before_cancelling` now clicks Up through the minimized wizard instead of calling the guard | Edge case 4, end-to-end |
| `wizard_shell.rs`, `wizard_frames.rs`, `wizard_method.rs`, `wizard_processing.rs` | same files, `StackingWizard` | Wizard AC 1-10, Stack AC 10-12 |
| `bridge.rs`, `thumb_image.rs` | `core_handle.rs`, `thumbnails.rs` tests | pump → view update; BGRA conversion |
| `ui.rs` | same | A12 minimum size, window opens |

Where a label changes with an approved departure ("Start stacking", AD-009), the test's expected label changes with the AC amendment, nothing else.

---

## Error Handling Strategy

| Error Scenario | Handling | User Impact |
| --- | --- | --- |
| Folder unreadable | `ApiError::FolderUnreadable(msg)`, shell `alert` set, listing kept | Error `Alert` "Couldn't open `<name>`" + OS text |
| Command for a vanished group/item (stale click) | `ApiError::UnknownGroup/UnknownItem`, nothing changes | None; next render shows current state |
| Edit on a locked group | `ApiError::GroupLocked`; controls are already disabled | None |
| `Next` while blocked | `ApiError::Blocked(msg)`; button already disabled | Footer shows the message |
| Platform reveal/open fails | `CoreHandle` ignores the platform error; no state changes | Nothing opens |
| Missing thumbnail | `thumbnail()` is `None` → `Skeleton` | Placeholder |
| Font registration fails | `ui_kit::init` logs and falls back to the system UI face (Foundations allows it) | Different typeface |

---

## Risks & Concerns

| # | Concern | Location | Impact | Mitigation |
| --- | --- | --- | --- | --- |
| R1 | Captures are Claude Design HTML; `support.js` was not saved, so no reference picture can be rendered | `captures/claude-design/*.dc.html` | The screens sub-agent has nothing to compare pictures with | User exports a PNG per artboard (Q11 answer) before M7; the spec then cites and shows them |
| R2 | Running pictures of a gpui window on Wayland need a screenshot tool; the user installed `grim` | environment | Pictures depend on `grim` under Wayland | `grim -g` at the window's geometry; the `screens` example renders any state at an exact window size |
| R3 | Focus-stacker Phase 10 (T76-T78) is changing `wizard.rs`, `session.rs` and the wizard views now | `crates/stacker-core/src/{wizard,session}.rs`, `views/wizard/` | Facade written against a moving API; T78 view work is rewritten here | Start after T77+T78 merge (precondition); the facade's `WizardView.processing` absorbs the new state (API AC 9) |
| R4 | Building full view-data on every render (hundreds of tiles, strings) | `api::present` | Frame drops on large folders | `CoreHandle` caches views per `revision()`; tile grids virtualised with `uniform_list` rows |
| R5 | Wrapped gpui-component widgets have fixed geometry (Switch 28×16 or 36×20 vs the design's 32×18; Progress height by `Size`) | `ui-kit` wraps | A `differs` row in screens | Already built where geometry differs (ProgressBar, Stepper); a wrap marked `differs` is rebuilt in the fix round |
| R6 | gpui applies transformations to `svg` only; the drag ghost's tilted images cannot rotate | `gpui-pre elements/svg.rs:69` | Drag ghost differs from `Drag.dc.html` | D14: offset stack, no tilt; asked |
| R7 | The UI computes rules today (`frames.rs` counts and summaries, `processing.rs` state words and "N of M finished") | `crates/stacker-ui/src/views/wizard/*.rs` | AD-002 drift; untested text | Moved into `api::present` with core tests (M1) |
| R8 | Own `Modal`/`Dialog` means own focus and Escape handling | `ui-kit` | Keyboard gaps | Component tests: Escape = cancel, initial focus on cancel, Tab stays inside |
| R9 | The harness cannot read drawn text | gpui-kit TESTING.md | A view could draw other text than its label | Elements draw and label from the same view-data field in one expression; text proven in core |
| R10 | Fonts must be fetched once (network) and add ~1-2 MB to the binary | `ui-kit/assets/fonts` | Build needs the files in the repo | Commit the variable TTFs with `OFL.txt`; fallback to the system face if registration fails |
| R11 | Minimizing makes the main window live during a batch | `Shell`, `Session` | Edits or navigation could race the batch | Existing core locks (Stack AC 13) and the LeaveDuringBatch confirmation; integration test clicks through it |
| R12 | Build weight on a 7.8 GB machine shared with another worker | workspace | Slow or OOM builds | `ui-kit` depends only on gpui-kit (already built); `cargo test -p ui-kit` runs without OpenCV |

---

## Tech Decisions

| Decision | Choice | Rationale |
| --- | --- | --- |
| Kit packaging | Crate `ui-kit` | Compile-time purity; reuse by another app (Approach A) |
| Facade packaging | Module `stacker_core::api` | Wraps crate-internal `Session` without exposing it |
| Command style | One `Command` enum + `execute` | One entry point, `Debug`-loggable, a test can assert "this click dispatched this command" without a core |
| Change notification | Waker + `pump()` + `revision()`; gpui event `CoreChanged` | Keeps the focus-stacker threading model (sync core, one mutating thread) |
| Confirmations | Core state (`confirmation()`), resolved by `Confirm`/`Dismiss` | Dialog presence and copy are testable headless and renderable from fixtures |
| Platform effects | Returned as `Effect`, run by the UI | Core stays platform-free and testable |
| Copy | In the core presenters | AD-002; harness cannot read text |
| Modal | Built in `ui-kit` | Design's own chrome (72 px header, 68 px footer, 66% scrim, radius 16) |
| Tile grid | `uniform_list` rows of N tiles | `Mapping.dc.html`: one list of mixed rows, N recomputed on resize |
| Fonts | Bundled Inter + JetBrains Mono variable fonts | Not installed here; Foundations names them |

### Project decisions

Written to `.specs/STATE.md` on approval: AD-007 (three crates), AD-008 (presenters own all visible text and rules; the design binds the look, the product the content), AD-009 (cross-feature amendments: `Checking` state, "Start stacking", hide "Focus stacking" during a batch), AD-010 (re-include excluded only), AD-011 (output name A4), AD-012 (groups install at the end), AD-013 (core parameters), AD-014 (core metrics, plain reasons), AD-015 (no phase 2), AD-016 (empty Preferences, no theme control), AD-017 (minor visual departures).

---

## Requirement Mapping

| Requirement | Components |
| --- | --- |
| DS-01 | `ui_kit::theme` (palette, typography, metrics, gpui_map), fonts, `tests/tokens.rs` |
| CMP-01 | `ui-kit` crate, catalogue, `tests/purity.rs`, gallery |
| CMP-02 | `Button`, `IconButton`, `ImageTile`, `SectionHeader`, `ListRow`, `PhaseTrack`, `MediaCard`, `ReviewRow`, `Disclosure`, `Checkbox`, `Switch`, `ProgressBar`, `SliderField` + their tests |
| API-01 | `stacker_core::api` (`Stacker`, view-data), `tests/api_surface.rs` |
| API-02 | `Command`, `Outcome`, `Effect`, `ApiError`, `Shell` |
| API-03 | `api::present::text`, `stacker-ui/tests/boundary.rs` |
| SCRB-01..03 | `BrowserScreen`, `AppToolbar`, `FolderGrid`, `GroupingCallout`, `GroupSection`, `TileGrid`, `SelectionBar`, `BatchBar`, `AppStatusBar`, `DragPreview`, `ConfirmDialog`, `PreferencesDialog` |
| SCRW-01..03 | `StackingWizard`, `FramesStep`, `MethodStep`, `ProcessingStep`, `FrameStrip`, `RunList`, `LeftOutPanel` |
| MIG-01 | Migration M1-M7, ported tests |
| KIT-01 | `ui-kit` docs, gallery with `ui-kit` only |
