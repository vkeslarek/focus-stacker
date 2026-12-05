//! View-data for every artboard state of the picture list (U16): the screens
//! and the pictures example render these without a core, so a transient state
//! (grouping at 46%, a batch at 62%) can be held still.

use stacker_core::api::*;
use std::path::PathBuf;

/// One state of the Claude Design canvas this feature keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Artboard {
    Main,
    Loading,
    Grouping,
    Empty,
    Drag,
    Regroup,
    Locked,
    NavConfirm,
    Light,
    Wizard,
    WizFrames,
    WizError,
    WizMethod,
    WizPyramid,
    WizProcessing,
    WizDone,
    WizRefuse,
}

impl Artboard {
    /// Every artboard, in the canvas order.
    pub const ALL: [Artboard; 17] = [
        Artboard::Main,
        Artboard::Loading,
        Artboard::Grouping,
        Artboard::Empty,
        Artboard::Drag,
        Artboard::Regroup,
        Artboard::Locked,
        Artboard::NavConfirm,
        Artboard::Light,
        Artboard::Wizard,
        Artboard::WizFrames,
        Artboard::WizError,
        Artboard::WizMethod,
        Artboard::WizPyramid,
        Artboard::WizProcessing,
        Artboard::WizDone,
        Artboard::WizRefuse,
    ];

    /// The artboard's file stem, as `--state` names it.
    pub fn name(self) -> &'static str {
        match self {
            Artboard::Main => "Main",
            Artboard::Loading => "Loading",
            Artboard::Grouping => "Grouping",
            Artboard::Empty => "Empty",
            Artboard::Drag => "Drag",
            Artboard::Regroup => "Regroup",
            Artboard::Locked => "Locked",
            Artboard::NavConfirm => "NavConfirm",
            Artboard::Light => "Light",
            Artboard::Wizard => "Wizard",
            Artboard::WizFrames => "WizFrames",
            Artboard::WizError => "WizError",
            Artboard::WizMethod => "WizMethod",
            Artboard::WizPyramid => "WizPyramid",
            Artboard::WizProcessing => "WizProcessing",
            Artboard::WizDone => "WizDone",
            Artboard::WizRefuse => "WizRefuse",
        }
    }

    /// The artboard called `name`, case-insensitively.
    pub fn from_name(name: &str) -> Option<Artboard> {
        Artboard::ALL
            .into_iter()
            .find(|a| a.name().eq_ignore_ascii_case(name))
    }

    /// The window size the canvas draws it at.
    pub fn size(self) -> (u32, u32) {
        match self {
            Artboard::Main
            | Artboard::Drag
            | Artboard::Locked
            | Artboard::Regroup
            | Artboard::Light
            | Artboard::WizMethod
            | Artboard::WizProcessing
            | Artboard::WizDone => (1440, 900),
            _ => (1280, 800),
        }
    }
}

/// Everything the app shows in one state: what the core's views would hold.
#[derive(Clone, Debug, PartialEq)]
pub struct Fixture {
    pub artboard: Artboard,
    pub theme: ThemeChoice,
    pub browser: BrowserView,
    pub wizard: Option<WizardView>,
    pub batch_bar: Option<BatchBarView>,
    pub confirmation: Option<Confirmation>,
    /// The drag ghost while frames are dragged over a group.
    pub drag: Option<DragPreview>,
}

/// The fixture of `artboard`.
pub fn fixture(artboard: Artboard) -> Fixture {
    let mut f = Fixture {
        artboard,
        theme: ThemeChoice::Dark,
        browser: browse(),
        wizard: None,
        batch_bar: None,
        confirmation: None,
        drag: None,
    };
    match artboard {
        Artboard::Main => {}
        Artboard::Loading => f.browser = loading(),
        Artboard::Grouping => f.browser = grouping(),
        Artboard::Empty => f.browser = empty(),
        Artboard::Drag => {
            f.drag = Some(DragPreview {
                allowed: true,
                count: 2,
                images: vec![ItemId(18), ItemId(19)],
                caption: "Move 2 frames to Group 2".into(),
                drop_hint: "Drop to add 2 frames to Group 2".into(),
            });
            for s in &mut f.browser.sections {
                s.accepts_drop = s.key != SectionKey::Ungrouped;
            }
        }
        Artboard::Regroup => {
            f.confirmation = Some(Confirmation {
                kind: ConfirmKind::Regroup,
                title: "Regroup will replace your manual edits".into(),
                body: "Group Automatically rebuilds every group in this folder from scratch. The frames you moved and the group you made by hand will be lost.".into(),
                cancel_label: "Keep my groups".into(),
                confirm_label: "Regroup".into(),
                destructive: true,
            })
        }
        Artboard::Locked => locked(&mut f),
        Artboard::NavConfirm => {
            locked(&mut f);
            f.confirmation = Some(Confirmation {
                kind: ConfirmKind::LeaveDuringBatch,
                title: "Cancel the stacking batch?".into(),
                body: "Opening another folder stops the batch. Group 1 is already saved. Group 2 (checking frames) and Group 3 (queued) will be cancelled.".into(),
                cancel_label: "Keep stacking".into(),
                confirm_label: "Cancel batch and leave".into(),
                destructive: true,
            });
        }
        Artboard::Light => f.theme = ThemeChoice::Light,
        Artboard::Wizard | Artboard::WizFrames => {
            f.wizard = Some(wizard_frames(&[5, 5, 5], None));
        }
        Artboard::WizError => f.wizard = Some(wizard_frames(&[5, 1, 5], Some(1))),
        Artboard::WizMethod => f.wizard = Some(wizard_method(false)),
        Artboard::WizPyramid => f.wizard = Some(wizard_method(true)),
        Artboard::WizProcessing => f.wizard = Some(wizard_processing(Run::Running)),
        Artboard::WizDone => f.wizard = Some(wizard_processing(Run::Done)),
        Artboard::WizRefuse => f.wizard = Some(wizard_processing(Run::Refusing)),
    }
    f
}

// ---- Small builders ----

fn act(label: &str, enabled: bool) -> ActionView {
    ActionView {
        label: label.into(),
        enabled,
        tooltip: None,
    }
}

fn chip(label: &str, tone: Tone) -> ChipView {
    ChipView {
        label: label.into(),
        tone,
    }
}

fn frames_text(n: usize) -> String {
    if n == 1 {
        "1 frame".into()
    } else {
        format!("{n} frames")
    }
}

fn photos_text(n: usize) -> String {
    format!("{n} photos")
}

fn file(n: u32) -> String {
    format!("IMG_{n:04}.CR3")
}

fn toolbar(group_button: GroupButtonView, stack: Option<usize>) -> ToolbarView {
    let crumb = |label: &str, path: &str, current| CrumbView {
        label: label.into(),
        path: PathBuf::from(path),
        current,
    };
    ToolbarView {
        crumbs: vec![
            crumb("~", "/home/ana", false),
            crumb("Pictures", "/home/ana/Pictures", false),
            crumb("Macro", "/home/ana/Pictures/Macro", true),
        ],
        up: act("Up one folder", true),
        open_folder_label: "Open folder…".into(),
        group_button,
        stack_action: stack.map(|count| StackActionView {
            label: "Focus stacking".into(),
            count,
        }),
        preferences_label: "Preferences".into(),
    }
}

fn idle(emphasized: bool) -> GroupButtonView {
    GroupButtonView::Idle {
        label: "Group Automatically".into(),
        emphasized,
    }
}

fn tile(n: u32, selected: bool, state: TileState, interactive: bool) -> TileView {
    let name = file(n);
    TileView {
        item: ItemId(n),
        accessible_label: name.clone(),
        name,
        state,
        selected,
        interactive,
    }
}

fn status(summary: &str, selection: Option<&str>) -> StatusView {
    StatusView {
        summary: summary.into(),
        selection: selection.map(Into::into),
        thumbnails_label: "Thumbnails".into(),
        thumbnail_size: 140,
        thumbnail_min: 80,
        thumbnail_max: 240,
        thumbnail_step: 10,
    }
}

fn base_section(key: SectionKey, title: &str, tiles: Vec<TileView>) -> SectionView {
    SectionView {
        key,
        title: title.into(),
        count_text: frames_text(tiles.len()),
        range_text: None,
        check: None,
        chip: None,
        lock_note: None,
        reveal: None,
        delete: None,
        loading: None,
        accepts_drop: false,
        tiles,
    }
}

/// A group of `count` frames from `first`, checked or not.
fn group_section(id: u32, first: u32, count: u32, checked: bool) -> SectionView {
    let tiles = (first..first + count)
        .map(|n| tile(n, false, TileState::Ready, true))
        .collect();
    let title = format!("Group {id}");
    let mut s = base_section(SectionKey::Group(GroupId(id)), &title, tiles);
    s.range_text = Some(format!("{} – {}", file(first), file(first + count - 1)));
    s.check = Some(CheckView {
        checked,
        enabled: true,
        label: format!("Select {title}"),
    });
    s.delete = Some(ActionView {
        label: "Delete group".into(),
        enabled: true,
        tooltip: Some("Delete group (frames go back to Ungrouped)".into()),
    });
    s
}

fn nothing_empty() -> BrowserView {
    BrowserView {
        toolbar: toolbar(idle(true), None),
        alert: None,
        callout: None,
        folders: Vec::new(),
        empty: None,
        sections: Vec::new(),
        selection: None,
        status: status("", None),
    }
}

// ---- Main window states ----

/// Browse: three groups of five, six ungrouped frames, two groups checked,
/// two frames selected and one that cannot be decoded.
fn browse() -> BrowserView {
    let mut ungrouped: Vec<TileView> = (16..21)
        .map(|n| tile(n, n == 17 || n == 18, TileState::Ready, true))
        .collect();
    ungrouped.push(tile(
        21,
        false,
        TileState::Error {
            badge: "!".into(),
            title: "Couldn't decode IMG_0021.CR3".into(),
            message: "The file is damaged or not a supported RAW.".into(),
        },
        false,
    ));
    let mut ungrouped = base_section(SectionKey::Ungrouped, "Ungrouped", ungrouped);
    ungrouped.accepts_drop = false;
    BrowserView {
        toolbar: toolbar(idle(false), Some(2)),
        folders: vec![FolderTileView {
            name: "stacked".into(),
            meta: photos_text(3),
        }],
        sections: vec![
            group_section(1, 1, 5, true),
            group_section(2, 6, 5, true),
            group_section(3, 11, 5, false),
            ungrouped,
        ],
        selection: Some(SelectionView {
            text: "2 frames selected".into(),
            new_group: act("New group from selection", true),
            remove: act("Remove from group", false),
            clear: act("Clear selection", true),
        }),
        status: status(
            "21 photos · 3 groups · 6 ungrouped",
            Some("2 frames selected"),
        ),
        ..nothing_empty()
    }
}

/// A folder just opened: every frame ungrouped, previews still loading.
fn loading() -> BrowserView {
    let tiles = (1..=21u32)
        .map(|n| {
            let state = if n <= 9 {
                TileState::Ready
            } else {
                TileState::Loading
            };
            tile(n, false, state, n <= 9)
        })
        .collect();
    let mut section = base_section(SectionKey::Ungrouped, "Ungrouped", tiles);
    section.loading = Some(ProgressView {
        label: "Loading previews".into(),
        value_text: "9 / 21".into(),
        fraction: 9.0 / 21.0,
    });
    BrowserView {
        toolbar: toolbar(idle(true), None),
        callout: Some(CalloutView::Info {
            title: "21 photos, nothing grouped yet".into(),
            body: "Group Automatically finds the focus brackets in this folder. You can fix any group by hand afterwards.".into(),
        }),
        sections: vec![section],
        status: status("21 photos · not grouped yet", None),
        ..nothing_empty()
    }
}

fn grouping() -> BrowserView {
    let tiles = (1..=21u32)
        .map(|n| tile(n, false, TileState::Ready, true))
        .collect();
    BrowserView {
        toolbar: toolbar(
            GroupButtonView::Running {
                label: "Grouping…".into(),
                value_text: "46%".into(),
                fraction: 0.46,
            },
            None,
        ),
        callout: Some(CalloutView::Progress {
            title: "Grouping 21 photos…".into(),
            body: "Comparing capture times and framing. Keep browsing while the folder is grouped."
                .into(),
            value_text: "46%".into(),
            fraction: 0.46,
            stop_label: "Stop".into(),
        }),
        sections: vec![base_section(SectionKey::Ungrouped, "Ungrouped", tiles)],
        status: status("21 photos · grouping…", None),
        ..nothing_empty()
    }
}

fn empty() -> BrowserView {
    BrowserView {
        toolbar: toolbar(idle(false), None),
        folders: vec![FolderTileView {
            name: "RAW".into(),
            meta: photos_text(48),
        }],
        empty: Some(EmptyView {
            title: "No images in this folder".into(),
            body: "Focus Stacker shows the RAW photos in the folder you open. Open the subfolder above, or choose another folder.".into(),
            action_label: "Open folder…".into(),
        }),
        status: status("No images · 1 folder", None),
        ..nothing_empty()
    }
}

/// A batch is running: Group 1 to 3 are locked and the wizard is minimized.
fn locked(f: &mut Fixture) {
    let mut b = browse();
    b.toolbar.stack_action = None;
    b.selection = None;
    b.status.selection = None;
    for s in b.sections.iter_mut().take(3) {
        s.lock_note = Some("Locked while stacking".into());
        if let Some(check) = &mut s.check {
            check.enabled = false;
        }
        if let Some(delete) = &mut s.delete {
            delete.enabled = false;
            delete.tooltip = Some("Locked while this group is in the stacking batch".into());
        }
        for t in &mut s.tiles {
            t.interactive = false;
        }
    }
    f.browser = b;
    f.batch_bar = Some(BatchBarView {
        title: "Focus stacking".into(),
        detail: "Group 2 · Checking frames… 14 / 31".into(),
        fraction: 0.46,
        done_text: "1 of 3 done".into(),
        running: true,
        show: act("Show", true),
        cancel: Some(act("Cancel", true)),
    });
}

// ---- Wizard states ----

fn steps(current: u8) -> Vec<StepView> {
    ["Frames", "Method", "Processing"]
        .iter()
        .enumerate()
        .map(|(i, label)| {
            let number = i as u8 + 1;
            StepView {
                number,
                label: (*label).into(),
                state: if number < current {
                    StepState::Done
                } else if number == current {
                    StepState::Current
                } else {
                    StepState::Upcoming
                },
            }
        })
        .collect()
}

fn button(action: FooterAction, label: &str, enabled: bool, emphasis: Emphasis) -> FooterButton {
    FooterButton {
        action,
        label: label.into(),
        enabled,
        emphasis,
    }
}

fn wizard_frames(group_sizes: &[u32], error_group: Option<usize>) -> WizardView {
    let mut next = 1;
    let mut groups = Vec::new();
    for (i, &n) in group_sizes.iter().enumerate() {
        let title = format!("Group {}", i + 1);
        let bad = error_group == Some(i);
        let cards = (next..next + n)
            .map(|k| FrameCardView {
                item: ItemId(k),
                index_label: format!("#{:02}", k - next + 1),
                name: file(k),
                on: !bad || k == next,
                broken: None,
                enabled: true,
                accessible_label: file(k),
            })
            .collect();
        groups.push(FrameGroupView {
            group: GroupId(i as u32 + 1),
            title: title.clone(),
            summary: if bad {
                format!("{} · 1 on", frames_text(n as usize))
            } else {
                format!("{} · {n} on", frames_text(n as usize))
            },
            error: bad.then(|| format!("{title} needs at least 2 frames")),
            quick_actions: vec![
                act("All on", true),
                act("All off", true),
                act("Invert", true),
            ],
            frames: cards,
        });
        next += n;
    }
    let total: u32 = group_sizes.iter().sum();
    let message = match error_group {
        Some(i) => MessageView {
            text: format!("Group {} needs at least 2 frames", i + 1),
            tone: Tone::Danger,
            kind: MessageKind::Error,
        },
        None => MessageView {
            text: format!("{} will be stacked.", frames_text(total as usize)),
            tone: Tone::Muted,
            kind: MessageKind::Info,
        },
    };
    WizardView {
        title: "Focus stacking".into(),
        subtitle: format!(
            "{} · {} · 16-bit TIFF",
            if group_sizes.len() == 1 {
                "1 group".to_owned()
            } else {
                format!("{} groups", group_sizes.len())
            },
            frames_text(total as usize)
        ),
        steps: steps(1),
        step: WizardStep::Frames,
        minimized: false,
        header_action: HeaderAction::Close(act("Close", true)),
        body: WizardBody::Frames(FramesView {
            intro: "Frames are in focus order, near to far, and all start on. Switch off any you already know are bad; outliers are also checked automatically after alignment.".into(),
            groups,
        }),
        footer: FooterView {
            message: Some(message),
            buttons: vec![
                button(FooterAction::Next, "Next", error_group.is_none(), Emphasis::Primary),
            ],
        },
    }
}

fn choice<K>(
    key: K,
    label: &str,
    description: &str,
    default: bool,
    selected: bool,
) -> ChoiceView<K> {
    ChoiceView {
        key,
        label: label.into(),
        description: description.into(),
        default_label: default.then(|| "Default".into()),
        selected,
    }
}

fn slider(
    key: ParamKey,
    label: &str,
    value: f64,
    range: (f64, f64, f64),
    texts: [&str; 3],
    help: &str,
) -> ParamView {
    ParamView::Slider {
        key,
        label: label.into(),
        value,
        min: range.0,
        max: range.1,
        step: range.2,
        value_text: texts[0].into(),
        min_text: texts[1].into(),
        max_text: texts[2].into(),
        help: help.into(),
        modified: false,
    }
}

fn wizard_method(pyramid: bool) -> WizardView {
    let alignment = ChoiceGroupView {
        title: "Alignment".into(),
        description: "How frames are lined up before fusing. Refocusing makes each frame slightly larger or smaller, so some correction is almost always needed.".into(),
        options: vec![
            choice(TransformChoice::Auto, "Auto", "Starts with the simplest model and steps up only when frames don’t line up.", true, true),
            choice(TransformChoice::Reposition, "Reposition", "Shift only. For a rail or stage that moves without any focus breathing.", false, false),
            choice(TransformChoice::ScaleTranslation, "Scale + translation", "Shift and zoom. Corrects focus breathing on a still subject; the usual pick for macro.", false, false),
            choice(TransformChoice::Similarity, "Similarity", "Adds rotation. For handheld sequences or a stage that twists slightly.", false, false),
            choice(TransformChoice::Perspective, "Perspective", "Full perspective correction for tilted setups. Slowest, and can bend the edges.", false, false),
        ],
    };
    let fusion = ChoiceGroupView {
        title: "Fusion".into(),
        description: "How the sharp parts of each frame are combined into one image.".into(),
        options: vec![
            choice(
                FusionChoice::DepthMap,
                "Depth map",
                "Takes each pixel from its sharpest frame. Clean, natural colour; best for solid subjects.",
                true,
                !pyramid,
            ),
            choice(
                FusionChoice::Pyramid,
                "Pyramid",
                "Blends detail from all frames at several scales. Keeps hairs and bristles, may add halos.",
                false,
                pyramid,
            ),
        ],
    };
    let params = if pyramid {
        vec![
            slider(ParamKey::PyramidLevels, "Levels", 6.0, (1.0, 8.0, 1.0), ["6 levels", "1 level", "8 levels"], "How many scales each frame is split into. More levels cope with large out-of-focus areas; fewer are faster."),
            ParamView::Segmented {
                key: ParamKey::ActivityWindow,
                label: "Activity window".into(),
                options: [3.0, 5.0, 7.0]
                    .iter()
                    .map(|&n| SegmentView {
                        label: format!("{n} × {n}"),
                        value: n,
                        selected: n == 5.0,
                    })
                    .collect(),
                help: "The area used to judge which frame is sharpest at each point. Larger is steadier on noisy frames; smaller keeps the finest texture.".into(),
                modified: false,
            },
        ]
    } else {
        vec![
            slider(
                ParamKey::SmoothingRadius,
                "Smoothing radius",
                16.0,
                (0.0, 64.0, 4.0),
                ["16 px", "0 px", "64 px"],
                "Evens out the depth map so stray pixels don’t jump between frames. Raise it if you see speckles; lower it to keep fine edges.",
            ),
            slider(
                ParamKey::TransitionWidth,
                "Transition width",
                2.0,
                (1.0, 5.0, 0.5),
                ["2.0 frames", "1.0 frame", "5.0 frames"],
                "How many neighbouring frames are blended where focus changes. Wider hides seams; narrower keeps edges crisp.",
            ),
        ]
    };
    WizardView {
        title: "Focus stacking".into(),
        subtitle: "3 groups · 15 frames · 16-bit TIFF".into(),
        steps: steps(2),
        step: WizardStep::Method,
        minimized: false,
        header_action: HeaderAction::Close(act("Close", true)),
        body: WizardBody::Method(MethodView {
            intro: "These settings apply to all 3 groups in this batch.".into(),
            reset: act("Reset to defaults", false),
            alignment,
            fusion,
            params,
        }),
        footer: FooterView {
            message: Some(MessageView {
                text: "Output: one 16-bit TIFF per group, saved in the stacked folder.".into(),
                tone: Tone::Muted,
                kind: MessageKind::Info,
            }),
            buttons: vec![
                button(FooterAction::Back, "Back", true, Emphasis::Normal),
                button(
                    FooterAction::Start,
                    "Start stacking",
                    true,
                    Emphasis::Primary,
                ),
            ],
        },
    }
}

#[derive(Clone, Copy)]
enum Run {
    Running,
    Done,
    Refusing,
}

fn phase(label: &str, state: PhaseState) -> PhaseView {
    PhaseView {
        label: label.into(),
        state,
    }
}

fn row(
    group: u32,
    frames: &str,
    chip_view: ChipView,
    phases: [PhaseView; 3],
    detail: RunDetail,
) -> RunRowView {
    RunRowView {
        group: GroupId(group),
        title: format!("Group {group}"),
        frames_text: frames.into(),
        thumbnail: Some(ItemId(group * 5 - 4)),
        dimmed: false,
        chip: chip_view,
        phases: phases.into(),
        detail,
        check_summary: None,
        reveal: None,
        left_out: None,
    }
}

fn progress(label: &str, value: &str, fraction: f32) -> RunDetail {
    RunDetail::Progress(ProgressView {
        label: label.into(),
        value_text: value.into(),
        fraction,
    })
}

fn stacked_row(group: u32, kept: u32, total: u32) -> RunRowView {
    use PhaseState::Done as D;
    let mut r = row(
        group,
        &format!("{kept} of {total} fused"),
        chip("Done", Tone::Success),
        [
            phase("Align", D),
            phase("Check frames", D),
            phase("Fuse", D),
        ],
        RunDetail::Output {
            path_text: format!("stacked/IMG_{:04}_stack.tif", group * 5 - 4),
        },
    );
    r.reveal = Some(act("Show in folder", true));
    r
}

fn left_out(refusing: bool) -> LeftOutView {
    let row = |item: u32,
               n: u32,
               badge: ChipView,
               reason: &str,
               warning: Option<&str>,
               used: bool,
               enabled: bool| LeftOutRowView {
        item: ItemId(item),
        name: file(item),
        index_label: format!("Frame #{n:02}"),
        badge,
        reason: reason.into(),
        warning: warning.map(Into::into),
        metrics_text: "scene match 0.41 · local motion 7.2% of area".into(),
        used,
        changed: false,
        enabled: enabled && !refusing,
        toggle_label: if used { "Used" } else { "Left out" }.into(),
        accessible_label: format!("Frame #{n:02}"),
    };
    LeftOutView {
        label: "Frames left out".into(),
        expanded: true,
        summary: CheckSummaryView {
            label: None,
            excluded_text: "1 excluded".into(),
            suspect_text: "1 suspect".into(),
        },
        rows: vec![
            row(
                8,
                3,
                chip("Excluded", Tone::Danger),
                "The frame does not match the scene.",
                None,
                false,
                true,
            ),
            row(
                9,
                4,
                chip("Suspect", Tone::Warning),
                "Part of the frame moved.",
                Some("Used in the fusion. Check this area in the result."),
                true,
                false,
            ),
        ],
        note: if refusing {
            "Re-fusing with the saved alignment. IMG_0006_stack.tif is replaced when it finishes; the other groups are untouched.".into()
        } else {
            "Re-fuse reuses this group’s alignment and only redoes the fusion. It’s quick and overwrites IMG_0006_stack.tif.".into()
        },
        refuse: act(
            if refusing {
                "Re-fusing…"
            } else {
                "Re-fuse group"
            },
            false,
        ),
    }
}

fn wizard_processing(run: Run) -> WizardView {
    use PhaseState::{Current, Done as D, Failed, Pending};
    let (heading, summary, fraction, tone, rows, buttons, message, header) = match run {
        Run::Running => {
            let mut second = row(
                2,
                "5 frames in",
                chip("Checking frames", Tone::Accent),
                [
                    phase("Align", D),
                    phase("Check frames", Current),
                    phase("Fuse", Pending),
                ],
                progress("Checking frames for outliers", "14 / 31", 0.45),
            );
            second.check_summary = Some(CheckSummaryView {
                label: Some("Frame check:".into()),
                excluded_text: "2 excluded".into(),
                suspect_text: "1 suspect".into(),
            });
            let mut third = row(
                3,
                "5 frames in",
                chip("Queued", Tone::Muted),
                [
                    phase("Align", Pending),
                    phase("Check frames", Pending),
                    phase("Fuse", Pending),
                ],
                RunDetail::Text {
                    text: "Waiting for Group 2".into(),
                    tone: Tone::Muted,
                },
            );
            third.dimmed = true;
            (
                "Stacking 3 groups",
                "1 of 3 done · Group 2 checking frames",
                0.46,
                Tone::Accent,
                vec![stacked_row(1, 5, 5), second, third],
                vec![
                    button(FooterAction::Minimize, "Minimize", true, Emphasis::Normal),
                    button(FooterAction::Cancel, "Cancel", true, Emphasis::Destructive),
                ],
                MessageView {
                    text: "Groups in the batch stay locked in the main window until they finish."
                        .into(),
                    tone: Tone::Muted,
                    kind: MessageKind::Busy,
                },
                HeaderAction::Minimize(act("Minimize to progress bar", true)),
            )
        }
        Run::Done | Run::Refusing => {
            let refusing = matches!(run, Run::Refusing);
            let mut first = stacked_row(1, 4, 5);
            first.left_out = Some(left_out(refusing));
            first.check_summary = Some(CheckSummaryView {
                label: Some("Frame check:".into()),
                excluded_text: "1 excluded".into(),
                suspect_text: "1 suspect".into(),
            });
            if refusing {
                first.chip = chip("Re-fusing", Tone::Accent);
                first.phases = vec![
                    phase("Align · reused", D),
                    phase("Check frames", D),
                    phase("Fuse", Current),
                ];
                first.detail = progress("Re-fusing with the saved alignment", "40%", 0.4);
                first.reveal = None;
            }
            let second = stacked_row(2, 5, 5);
            let failed = row(
                3,
                "5 frames in",
                chip("Failed", Tone::Danger),
                [
                    phase("Align", Failed),
                    phase("Check frames", Pending),
                    phase("Fuse", Pending),
                ],
                RunDetail::Failure {
                    reason: "The frames could not be aligned.".into(),
                },
            );
            if refusing {
                (
                    "Stacking 3 groups",
                    "2 stacked · 1 failed · re-fusing Group 1",
                    1.0,
                    Tone::Accent,
                    vec![first, second, failed],
                    vec![button(
                        FooterAction::Close,
                        "Close",
                        true,
                        Emphasis::Primary,
                    )],
                    MessageView {
                        text:
                            "Re-fusing Group 1. You can close; it keeps running in the main window."
                                .into(),
                        tone: Tone::Muted,
                        kind: MessageKind::Busy,
                    },
                    HeaderAction::Close(act("Close", true)),
                )
            } else {
                (
                    "Batch finished",
                    "2 stacked · 1 failed",
                    1.0,
                    Tone::Success,
                    vec![first, second, failed],
                    vec![
                        button(
                            FooterAction::OpenOutputFolder,
                            "Open output folder",
                            true,
                            Emphasis::Normal,
                        ),
                        button(FooterAction::Close, "Close", true, Emphasis::Primary),
                    ],
                    MessageView {
                        text: "2 stacked · 1 failed".into(),
                        tone: Tone::Muted,
                        kind: MessageKind::Info,
                    },
                    HeaderAction::Close(act("Close", true)),
                )
            }
        }
    };
    let finished = matches!(run, Run::Done);
    WizardView {
        title: "Focus stacking".into(),
        subtitle: "3 groups · 15 frames · 16-bit TIFF".into(),
        steps: steps(if finished { 4 } else { 3 }),
        step: WizardStep::Processing,
        minimized: false,
        header_action: header,
        body: WizardBody::Processing(ProcessingView {
            heading: heading.into(),
            summary: summary.into(),
            output_dir: "~/Pictures/Macro/stacked".into(),
            fraction,
            tone,
            rows,
        }),
        footer: FooterView {
            message: Some(message),
            buttons,
        },
    }
}
