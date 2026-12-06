# Architecture

How the data of Focus Stacker moves through the workspace, and which type owns each stage. Read
this file with the `//!` header of each crate's `lib.rs` (purpose, module map, data path). The
rules for the code are in [docs/rust-practices.md](docs/rust-practices.md); the tests in
`crates/code-rules` check that this file still matches the code (every type named in the stage
table exists, every entry chain calls its stages in the order written here).

## The crates and their arrows

| Crate | Depends on | Dev-dependencies |
|---|---|---|
| `stacker-core` | (nothing in the workspace) | `stacker-core` (turns on `testkit`), `stacker-core-fixtures` |
| `ui-kit` | (nothing in the workspace) | `ui-kit-fixtures` |
| `stacker-ui` | `stacker-core` (only `api`), `ui-kit` | `stacker-core`, `stacker-ui-fixtures` |
| `stacker-core-fixtures` | `stacker-core` | none |
| `ui-kit-fixtures` | none | none |
| `stacker-ui-fixtures` | `stacker-core`, `stacker-core-fixtures`, `stacker-ui`, `ui-kit`, `ui-kit-fixtures` | none |
| `code-rules` | none | none |

`architecture::dependency_arrows_match_the_design` fails when a manifest differs from the table in `dependency_arrows.rs`, which this one copies.
`stacker-ui` reaches `stacker-core` only through `stacker_core::api`; `ui-kit` never depends on
`stacker-core`.

## The path of the data

One row per stage, from the folder on disk to the pixels on the screen. The entry method is the
function that starts the stage; the owning type is the type that holds the stage's state and
rules. `architecture::every_stage_owner_exists` fails when a type or an entry method named here
does not exist in the crate on the row.

| Stage | Crate | Entry method | Owning type | Input type | Output type |
|---|---|---|---|---|---|
| List the folder | `stacker-core` | `Listing::scan` | `Listing` | `Path` | `ListedFile` |
| Thumbnails | `stacker-core` | `ThumbnailLoader::load` | `ThumbnailLoader` | `Path` | `Rgba8` |
| Capture metadata | `stacker-core` | `FrameMetadata::read` | `FrameMetadata` | `Path` | `FrameMetadata` |
| Group into brackets | `stacker-core` | `AutomaticGrouping::run` | `AutomaticGrouping` | `GroupingItem` | `ItemId` |
| Groups, selection and edits | `stacker-core` | `Library::replace_groups` | `Library` | `ItemId` | `Group` |
| Wizard plan | `stacker-core` | `Wizard::start` | `Wizard` | `WizardGroupInput` | `PlannedGroup` |
| Batch of groups | `stacker-core` | `Batch::run` | `Batch` | `GroupJob` | `BatchEvent` |
| One group | `stacker-core` | `GroupPipeline::process` | `GroupPipeline` | `GroupJob` | `PathBuf` |
| Decode a RAW frame | `stacker-core` | `RawDecoder::decode` | `RawDecoder` | `Path` | `Rgb16` |
| Decode an ordinary frame | `stacker-core` | `RasterDecoder::decode` | `RasterDecoder` | `Path` | `Rgb16` |
| Cache the decoded frames | `stacker-core` | `FrameCache::build` | `FrameCache` | `FrameSource` | `FrameCache` |
| Align | `stacker-core` | `StackAligner::align_cached` | `StackAligner` | `FrameCache` | `GroupAlignment` |
| Detect outliers | `stacker-core` | `OutlierAnalysis::run` | `OutlierAnalysis` | `GroupAlignment` | `GroupAnalysis` |
| Fuse, depth map | `stacker-core` | `DepthMap::fuse` | `DepthMap` | `AlignedFrames` | `Rgb16` |
| Fuse, pyramid | `stacker-core` | `Pyramid::fuse` | `Pyramid` | `AlignedFrames` | `Rgb16` |
| Name the output file | `stacker-core` | `OutputPath::next_free` | `OutputPath` | `Path` | `PathBuf` |
| Write the TIFF | `stacker-core` | `TiffWriter::write` | `TiffWriter` | `Rgb16` | `Result` |
| Session events | `stacker-core` | `Session::pump` | `Session` | `BatchEvent` | `Library` |
| Commands to view-data | `stacker-core` | `Stacker::execute` | `Stacker` | `Command` | `Outcome` |
| Browser view-data | `stacker-core` | `BrowserPresenter::browser` | `BrowserPresenter` | `Session` | `BrowserView` |
| Wizard view-data | `stacker-core` | `WizardPresenter::wizard` | `WizardPresenter` | `Session` | `WizardView` |
| The core in the UI | `stacker-ui` | `CoreHandle::execute` | `CoreHandle` | `Command` | `Outcome` |
| The window | `stacker-ui` | `ApplicationShell::render` | `ApplicationShell` | `BrowserView` | `Div` |
| Theme and tokens | `ui-kit` | `Theme::install` | `Theme` | `Mode` | `Theme` |

`Div`, `Path`, `PathBuf` and `Result` are types of gpui and of the standard library. The
check accepts a capitalised name in the input and output columns when it is declared in some
crate of the workspace or is one of those four.

## Entry chains

The entry points that run several stages in one body. The calls of each row appear in the body of
the entry, left to right, in the order written here, so the code reads as the flow does.
`architecture::entry_points_call_stages_in_flow_order` checks it.

| Entry | Crate | File | Calls, in flow order |
|---|---|---|---|
| `Session::pump` | `stacker-core` | `src/session.rs` | `set_thumbnail`, `start_grouping_when_ready`, `replace_groups`, `apply_batch` |
| `AutomaticGrouping::run` | `stacker-core` | `src/grouping/mod.rs` | `prepare`, `cut_runs` |
| `GroupPipeline::run` | `stacker-core` | `src/stack/pipeline.rs` | `prepare`, `resolve_included`, `fuse`, `next_free`, `write_output` |
| `StackAligner::align_planes` | `stacker-core` | `src/align/mod.rs` | `start`, `decode_missing`, `measure_batch`, `solve_chain` |

The order of a chain fixes the order of the `match` arms of the entry (for `Session::pump`, the arms
of the event match), not the order in which things run.

`StackAligner::align` calls `align_with`, which calls `align_planes`: that is the body that holds the
stages, so it is the entry of the chain.

## Where `unsafe` may live

| File | Holds |
|---|---|
| `crates/stacker-core/src/ffi/libraw.rs` | The LibRaw bindings and `LibRawHandle`, the only caller of the `libraw_*` functions. |
| `crates/stacker-core/src/ffi/vips.rs` | The libvips bindings, `Vips`, `VipsImage`, `VipsOperation`. |
| `crates/stacker-core/src/ffi/memory.rs` | `AlignedBuffer`, `MappedFile` and `DirectFile`: aligned allocation, memory maps and direct I/O. |
| `crates/stacker-ui/src/console.rs` | `WindowsConsole`: `AttachConsole` and `GetStdHandle`. |

Any other `unsafe` fails the `unsafe_sites` guard.

## Permanent exceptions

Each guard of `crates/code-rules` is a ratchet: a rule's findings over a crate must equal the
lines of `crates/<crate>/code-rules/<rule>.allow`. The tests `closed::*` fail on a line without a
reason, so the 20 lines that remain are all permanent, each with its reason in the file.

| Rule | Crate | Lines | Why they stay |
|---|---|---|---|
| `free_functions` | `code-rules` | 1 | `main` of the `write_pins` binary: a binary starts at `main`. |
| `free_functions` | `stacker-core` | 2 | `main` of `build.rs` and of the `ab_regulariser` example. |
| `free_functions` | `ui-kit` | 1 | `main` of the gallery example. |
| `free_functions` | `stacker-ui` | 5 | `main` of the binary, of `build.rs` and of the `screens` example, and the two Win32 `extern` declarations in `console.rs`. |
| `lint_suppressions` | `stacker-core` | 2 | The generated LibRaw and libvips bindings cannot satisfy the lints they allow. |
| `panics_in_production` | `stacker-core` | 6 | Invariants that no input can break (the reason of each line names it). |
| `panics_in_production` | `stacker-ui` | 1 | A facade thumbnail holds `width * height * 4` bytes. |
| `names` | `stacker-ui` | 2 | The Win32 names `STD_OUTPUT_HANDLE` and `GetStdHandle`, as the system declares them. |

Every other rule has no line in any crate.
