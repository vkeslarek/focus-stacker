//! The wizard through the facade on synthetic TIFF stacks: from the open
//! folder to the finished batch and the re-fuse (Wizard AC 3-20, API AC 9).

mod common;

use common::{stacked_outputs, temp_dir, write_group_files};
use stacker_core::api::*;
use stacker_core::image::Size;
use stacker_core::testkit::synth::{BandLayout, StackSpec, SynthStack, build_stack};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

fn stack(seed: u64) -> SynthStack {
    build_stack(&StackSpec {
        size: Size {
            width: 800,
            height: 600,
        },
        frames: 4,
        bands: BandLayout::Diagonal,
        blur_sigma_per_step: 1.2,
        transforms: vec![],
        seed,
    })
}

fn stacks() -> &'static (SynthStack, SynthStack) {
    static STACKS: OnceLock<(SynthStack, SynthStack)> = OnceLock::new();
    STACKS.get_or_init(|| (stack(3), stack(4)))
}

fn pump_until(s: &mut Stacker, what: &str, mut done: impl FnMut(&Stacker) -> bool) {
    let start = Instant::now();
    while !done(s) {
        assert!(
            start.elapsed() < Duration::from_secs(180),
            "timeout: {what}"
        );
        s.pump();
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn all_ready(s: &Stacker) -> bool {
    s.browser().sections.iter().all(|sec| {
        sec.tiles
            .iter()
            .all(|t| !matches!(t.state, TileState::Loading))
    })
}

/// Opens `dir`, waits for the thumbnails and makes one group of the items
/// `first..=last`.
fn make_group(s: &mut Stacker, first: u32, last: u32) {
    for (item, mode) in [(first, SelectMode::Single), (last, SelectMode::Range)] {
        s.execute(Command::SelectItem {
            item: ItemId(item),
            mode,
        })
        .unwrap();
    }
    s.execute(Command::NewGroupFromSelection).unwrap();
}

fn open(dir: &Path) -> Stacker {
    let mut s = Stacker::new(Arc::new(|| {}));
    s.execute(Command::OpenFolder(dir.to_path_buf())).unwrap();
    pump_until(&mut s, "thumbnails", all_ready);
    s
}

fn processing(s: &Stacker) -> ProcessingView {
    match s.wizard().expect("the wizard is open").body {
        WizardBody::Processing(p) => p,
        other => panic!("not Processing: {other:?}"),
    }
}

fn frames(s: &Stacker) -> FramesView {
    match s.wizard().expect("the wizard is open").body {
        WizardBody::Frames(f) => f,
        other => panic!("not Frames: {other:?}"),
    }
}

fn method(s: &Stacker) -> MethodView {
    match s.wizard().expect("the wizard is open").body {
        WizardBody::Method(m) => m,
        other => panic!("not Method: {other:?}"),
    }
}

fn batch_over(s: &Stacker) -> bool {
    let p = processing(s);
    p.rows
        .iter()
        .all(|r| matches!(r.chip.label.as_str(), "Done" | "Failed" | "Cancelled"))
}

#[test]
fn api_full_flow_open_to_finish() {
    let dir = temp_dir("apiw_full_flow");
    write_group_files(&stacks().0, &dir, "a_", 1_000);
    write_group_files(&stacks().1, &dir, "b_", 5_000);
    let mut s = open(&dir);
    make_group(&mut s, 0, 3);
    make_group(&mut s, 4, 7);

    // No wizard until a group is checked.
    assert_eq!(s.wizard(), None);
    assert_eq!(
        s.execute(Command::OpenWizard),
        Err(ApiError::NoGroupSelected)
    );
    for g in [1, 2] {
        s.execute(Command::SetGroupChecked {
            group: GroupId(g),
            checked: true,
        })
        .unwrap();
    }
    assert_eq!(s.execute(Command::OpenWizard), Ok(Outcome::Done));
    assert_eq!(s.execute(Command::OpenWizard), Err(ApiError::WizardOpen));
    let view = s.wizard().unwrap();
    assert_eq!(view.subtitle, "2 groups · 8 frames · 16-bit TIFF");
    assert_eq!(frames(&s).groups.len(), 2);

    // Frames: a switch, the quick actions, and a group below two frames.
    s.execute(Command::SetFrameOn {
        group: GroupId(1),
        item: ItemId(1),
        on: false,
    })
    .unwrap();
    assert_eq!(frames(&s).groups[0].summary, "4 frames · 3 on");
    s.execute(Command::SetGroupFrames {
        group: GroupId(2),
        op: FramesOp::AllOff,
    })
    .unwrap();
    assert_eq!(
        s.execute(Command::Next),
        Err(ApiError::Blocked("Group 2 needs at least 2 frames".into()))
    );
    s.execute(Command::SetGroupFrames {
        group: GroupId(2),
        op: FramesOp::Invert,
    })
    .unwrap();
    s.execute(Command::SetGroupFrames {
        group: GroupId(1),
        op: FramesOp::AllOn,
    })
    .unwrap();
    assert_eq!(
        s.wizard().unwrap().footer.message.unwrap().text,
        "8 frames will be stacked."
    );
    assert_eq!(
        s.execute(Command::SetFrameOn {
            group: GroupId(1),
            item: ItemId(6),
            on: true
        }),
        Err(ApiError::UnknownItem(ItemId(6)))
    );
    assert_eq!(
        s.execute(Command::SetParam {
            key: ParamKey::SmoothingRadius,
            value: 20.0
        }),
        Err(ApiError::WrongStep),
        "parameters belong to the Method step"
    );

    // Method: choices, clamped and snapped parameters, Back keeps them, Reset.
    s.execute(Command::Next).unwrap();
    s.execute(Command::SetTransform(TransformChoice::Similarity))
        .unwrap();
    s.execute(Command::SetFusion(FusionChoice::Pyramid))
        .unwrap();
    s.execute(Command::SetParam {
        key: ParamKey::PyramidLevels,
        value: 99.0,
    })
    .unwrap();
    s.execute(Command::SetParam {
        key: ParamKey::ActivityWindow,
        value: 5.6,
    })
    .unwrap();
    let m = method(&s);
    assert!(m.reset.enabled);
    assert!(m.alignment.options[3].selected && m.fusion.options[1].selected);
    let ParamView::Slider { value, .. } = &m.params[0] else {
        panic!("Levels");
    };
    assert_eq!(*value, 8.0, "clamped to the core range");
    let ParamView::Segmented { options, .. } = &m.params[1] else {
        panic!("Activity window");
    };
    assert!(options[1].selected, "5.6 snaps to 5 x 5");
    s.execute(Command::Back).unwrap();
    s.execute(Command::Next).unwrap();
    assert!(
        method(&s).fusion.options[1].selected,
        "Back kept the choices"
    );
    s.execute(Command::ResetParams).unwrap();
    let m = method(&s);
    assert!(!m.reset.enabled);
    assert!(m.alignment.options[0].selected && m.fusion.options[0].selected);
    assert_eq!(m.params.len(), 2);

    // Processing: minimize shows the bar, restore brings the wizard back.
    assert_eq!(
        s.execute(Command::CancelBatch),
        Err(ApiError::WrongStep),
        "nothing runs yet"
    );
    assert_eq!(s.execute(Command::StartStacking), Ok(Outcome::Done));
    assert_eq!(processing(&s).heading, "Stacking 2 groups");
    s.execute(Command::MinimizeWizard).unwrap();
    assert!(s.wizard().unwrap().minimized);
    assert_eq!(s.batch_bar().unwrap().title, "Focus stacking");
    s.execute(Command::RestoreWizard).unwrap();
    assert!(!s.wizard().unwrap().minimized);
    assert_eq!(s.batch_bar(), None);
    assert_eq!(s.execute(Command::CloseWizard), Err(ApiError::BatchRunning));

    pump_until(&mut s, "the batch", batch_over);
    let p = processing(&s);
    assert_eq!(p.heading, "Batch finished");
    assert_eq!(p.summary, "2 stacked · 0 failed");
    assert_eq!(
        stacked_outputs(&dir),
        ["a_00_stack.tif".to_string(), "b_00_stack.tif".to_string()]
    );
    assert_eq!(
        p.rows[0].detail,
        RunDetail::Output {
            path_text: "stacked/a_00_stack.tif".into()
        }
    );

    // Done groups: reveal and open, and no change to re-fuse yet.
    assert_eq!(
        s.execute(Command::RevealOutput(GroupId(1))),
        Ok(Outcome::Effect(Effect::RevealPath(
            dir.join("stacked").join("a_00_stack.tif")
        )))
    );
    assert_eq!(
        s.execute(Command::OpenOutputFolder),
        Ok(Outcome::Effect(Effect::OpenPath(dir.join("stacked"))))
    );
    assert_eq!(
        s.execute(Command::Refuse(GroupId(1))),
        Err(ApiError::NothingToRefuse(GroupId(1)))
    );
    assert!(
        matches!(
            s.execute(Command::SetFrameUsed {
                group: GroupId(1),
                item: ItemId(0),
                used: true
            }),
            Err(ApiError::Blocked(_))
        ),
        "an included frame cannot be switched"
    );

    // Close ends the wizard; the groups show "Stacked" and unlock.
    assert_eq!(s.execute(Command::CloseWizard), Ok(Outcome::Done));
    assert_eq!(s.wizard(), None);
    assert_eq!(s.execute(Command::Next), Err(ApiError::NoWizard));
    let chips: Vec<_> = s
        .browser()
        .sections
        .iter()
        .filter_map(|sec| sec.chip.as_ref().map(|c| c.label.clone()))
        .collect();
    assert_eq!(chips, ["Stacked", "Stacked"]);
}

#[test]
fn api_cancel_batch_command_ends_the_batch() {
    let dir = temp_dir("apiw_cancel");
    write_group_files(&stacks().0, &dir, "a_", 1_000);
    write_group_files(&stacks().1, &dir, "b_", 5_000);
    let mut s = open(&dir);
    make_group(&mut s, 0, 3);
    make_group(&mut s, 4, 7);
    for g in [1, 2] {
        s.execute(Command::SetGroupChecked {
            group: GroupId(g),
            checked: true,
        })
        .unwrap();
    }
    s.execute(Command::OpenWizard).unwrap();
    s.execute(Command::Next).unwrap();
    s.execute(Command::StartStacking).unwrap();
    s.execute(Command::CancelBatch).unwrap();
    pump_until(&mut s, "the cancelled batch", batch_over);

    // Wizard AC 14.
    let p = processing(&s);
    assert_eq!(p.heading, "Batch cancelled");
    assert!(p.summary.ends_with("cancelled"), "{}", p.summary);
    assert!(p.rows.iter().any(|r| r.detail
        == RunDetail::Text {
            text: "Cancelled. Nothing was written.".into(),
            tone: Tone::Muted
        }));
    assert_eq!(
        s.execute(Command::CancelBatch),
        Err(ApiError::WrongStep),
        "the batch is over"
    );
    s.execute(Command::CloseWizard).unwrap();
}

/// Six frames at the analysis scale with a region of frame 3 displaced, so
/// processing leaves it out.
fn bad_frame_stack() -> SynthStack {
    use stacker_core::align::model::Transform;
    let size = Size {
        width: 2000,
        height: 1333,
    };
    let centre = Transform::translation(1000.0, 666.5);
    let transforms = (0..6)
        .map(|k| {
            let f = k as f64 / 5.0;
            Transform::translation(30.0 * f, -24.0 * f)
                .compose(&centre)
                .compose(&Transform::similarity(
                    1.0 + 0.03 * f,
                    (0.6 * f).to_radians(),
                    0.0,
                    0.0,
                ))
                .compose(&centre.inverse())
        })
        .collect();
    let mut s = build_stack(&StackSpec {
        size,
        frames: 6,
        bands: BandLayout::Diagonal,
        blur_sigma_per_step: 0.8,
        transforms,
        seed: 5,
    });
    let moved = stacker_core::testkit::fabricate::displace_region(&s.frames[3].image, 0.10, 40, 0);
    s.frames[3].image = Arc::new(moved);
    s
}

fn output_of(dir: &Path) -> PathBuf {
    dir.join("stacked").join("a_00_stack.tif")
}

#[test]
fn refuse_through_api_reuses_alignment() {
    let dir = temp_dir("apiw_refuse");
    write_group_files(&bad_frame_stack(), &dir, "a_", 1_000);
    let mut s = open(&dir);
    make_group(&mut s, 0, 5);
    s.execute(Command::SetGroupChecked {
        group: GroupId(1),
        checked: true,
    })
    .unwrap();
    s.execute(Command::OpenWizard).unwrap();
    s.execute(Command::Next).unwrap();
    s.execute(Command::StartStacking).unwrap();
    pump_until(&mut s, "the batch", batch_over);

    // The displaced frame was left out; the group shows it, opened.
    let p = processing(&s);
    assert_eq!(p.rows[0].frames_text, "5 of 6 fused");
    let left = p.rows[0].left_out.clone().expect("a frame was left out");
    assert!(left.expanded);
    let excluded: Vec<_> = left
        .rows
        .iter()
        .filter(|r| r.badge.label == "Excluded")
        .collect();
    assert_eq!(excluded.len(), 1);
    assert_eq!(
        (
            excluded[0].item,
            excluded[0].name.as_str(),
            excluded[0].used,
            excluded[0].enabled
        ),
        (ItemId(3), "a_03.tif", false, true)
    );
    assert!(!left.refuse.enabled);
    let before = std::fs::read(output_of(&dir)).unwrap();

    // Put it back: a change that enables "Re-fuse group".
    s.execute(Command::SetFrameUsed {
        group: GroupId(1),
        item: ItemId(3),
        used: true,
    })
    .unwrap();
    let left = processing(&s).rows[0].left_out.clone().unwrap();
    assert!(left.refuse.enabled);
    assert!(left.note.starts_with("Changes ready. "));

    // Re-fuse: the row is "Re-fusing" with the alignment reused; the group
    // never aligns or checks again, and its file is overwritten.
    assert_eq!(s.execute(Command::Refuse(GroupId(1))), Ok(Outcome::Done));
    let row = processing(&s).rows[0].clone();
    assert_eq!(row.chip.label, "Re-fusing");
    assert_eq!(row.phases[0].label, "Align · reused");
    assert_eq!(
        s.execute(Command::Refuse(GroupId(1))),
        Err(ApiError::Blocked(
            "The group has not finished stacking".into()
        )),
        "a second click finds the group busy"
    );
    let mut seen = vec![row.chip.label.clone()];
    pump_until(&mut s, "the re-fuse", |s| {
        let label = processing(s).rows[0].chip.label.clone();
        if seen.last() != Some(&label) {
            seen.push(label.clone());
        }
        label == "Done"
    });
    assert!(
        seen.iter().all(|l| l == "Re-fusing" || l == "Done"),
        "chips seen: {seen:?}"
    );
    let p = processing(&s);
    assert_eq!(p.summary, "1 stacked · 0 failed");
    assert_eq!(p.rows[0].frames_text, "6 of 6 fused");
    assert_ne!(std::fs::read(output_of(&dir)).unwrap(), before);
    assert_eq!(stacked_outputs(&dir), ["a_00_stack.tif".to_string()]);

    // The disclosure the user flipped stays flipped.
    s.execute(Command::ToggleLeftOut(GroupId(1))).unwrap();
    assert!(!processing(&s).rows[0].left_out.as_ref().unwrap().expanded);
    s.execute(Command::CloseWizard).unwrap();
}
