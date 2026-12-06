//! The wizard through the facade on synthetic TIFF stacks: from the open
//! folder to the finished batch and the re-fuse (Wizard AC 3-20, API AC 9).

use stacker_core::api::*;
use stacker_core::testkit::synthetic::SyntheticStack;
use stacker_core_fixtures::{SessionDriver, SyntheticBracket, TemporaryFolder};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The facade as the wizard tests open it, and the readings they take from it.
struct WizardFacade;

impl WizardFacade {
    /// Whether every thumbnail of the browser has finished loading.
    fn all_ready(stacker: &Stacker) -> bool {
        stacker.browser().sections.iter().all(|section| {
            section
                .tiles
                .iter()
                .all(|tile| !matches!(tile.state, TileState::Loading))
        })
    }

    /// Makes one group of the items `first..=last`.
    fn make_group(stacker: &mut Stacker, first: u32, last: u32) {
        for (item, mode) in [(first, SelectMode::Single), (last, SelectMode::Range)] {
            stacker
                .execute(Command::SelectItem {
                    item: ItemId(item),
                    mode,
                })
                .unwrap();
        }
        stacker.execute(Command::NewGroupFromSelection).unwrap();
    }

    /// A facade opened on `directory` with the thumbnails ready.
    fn open(directory: &Path) -> Stacker {
        let mut stacker = Stacker::new(Arc::new(|| {}));
        stacker
            .execute(Command::OpenFolder(directory.to_path_buf()))
            .unwrap();
        SessionDriver::pump_stacker_through_batch(&mut stacker, "thumbnails", Self::all_ready);
        stacker
    }

    /// The Processing view of the open wizard; fails when the wizard is on another step.
    fn processing_view(stacker: &Stacker) -> ProcessingView {
        match stacker.wizard().expect("the wizard is open").body {
            WizardBody::Processing(view) => view,
            other => panic!("not Processing: {other:?}"),
        }
    }

    /// The Frames view of the open wizard; fails when the wizard is on another step.
    fn frames_view(stacker: &Stacker) -> FramesView {
        match stacker.wizard().expect("the wizard is open").body {
            WizardBody::Frames(view) => view,
            other => panic!("not Frames: {other:?}"),
        }
    }

    /// The Method view of the open wizard; fails when the wizard is on another step.
    fn method_view(stacker: &Stacker) -> MethodView {
        match stacker.wizard().expect("the wizard is open").body {
            WizardBody::Method(view) => view,
            other => panic!("not Method: {other:?}"),
        }
    }

    /// Whether every row of the Processing view is Done, Failed or Cancelled.
    fn batch_over(stacker: &Stacker) -> bool {
        let view = Self::processing_view(stacker);
        view.rows
            .iter()
            .all(|row| matches!(row.chip.label.as_str(), "Done" | "Failed" | "Cancelled"))
    }

    /// The path of the TIFF that the first bracket `a_` is stacked to in `directory`.
    fn output_of(directory: &Path) -> PathBuf {
        directory.join("stacked").join("a_00_stack.tif")
    }

    /// Asserts that the Processing view of the group with the foreign frame shows it left out:
    /// "5 of 6 fused", the disclosure open, one excluded row for `a_03.tif`, and Re-fuse off.
    fn assert_foreign_frame_left_out(processing_view: &ProcessingView) {
        assert_eq!(processing_view.rows[0].frames_text, "5 of 6 fused");
        let left = processing_view.rows[0]
            .left_out
            .clone()
            .expect("a frame was left out");
        assert!(left.expanded);
        let excluded: Vec<_> = left
            .rows
            .iter()
            .filter(|row| row.badge.label == "Excluded")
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
    }

    /// Pumps the facade until the group is Done again and returns the chip labels seen on the
    /// way, starting with `first_label`.
    fn pump_refuse_chips(stacker: &mut Stacker, first_label: &str) -> Vec<String> {
        let mut seen = vec![first_label.to_owned()];
        SessionDriver::pump_stacker_through_batch(stacker, "the re-fuse", |stacker| {
            let label = Self::processing_view(stacker).rows[0].chip.label.clone();
            if seen.last() != Some(&label) {
                seen.push(label.clone());
            }
            label == "Done"
        });
        seen
    }

    /// A folder with the two brackets `a_` and `b_` of the shared stacks, opened with the
    /// thumbnails ready and each bracket made a group: Group 1 is items 0 to 3, Group 2 items
    /// 4 to 7. Returns the facade and the folder.
    fn open_two_groups(name: &str) -> (Stacker, PathBuf) {
        let directory = TemporaryFolder::create(name);
        TemporaryFolder::write_group_files(
            &SyntheticBracket::two_stacks().0,
            &directory,
            "a_",
            1_000,
        );
        TemporaryFolder::write_group_files(
            &SyntheticBracket::two_stacks().1,
            &directory,
            "b_",
            5_000,
        );
        let mut stacker = Self::open(&directory);
        Self::make_group(&mut stacker, 0, 3);
        Self::make_group(&mut stacker, 4, 7);
        (stacker, directory)
    }

    /// Ticks the check box of Group 1 and Group 2.
    fn check_both_groups(stacker: &mut Stacker) {
        for group_number in [1, 2] {
            stacker
                .execute(Command::SetGroupChecked {
                    group: GroupId(group_number),
                    checked: true,
                })
                .unwrap();
        }
    }
}

/// Through the facade the wizard opens only with a checked group and not twice, the Frames step lists the frames, a switch, All off, Invert and All on change them, and Next is blocked below two frames; the parameters belong to the Method step (Wizard AC 3-20).
#[test]
fn api_wizard_frames_step_switches_and_quick_actions() {
    let (mut stacker, _directory) = WizardFacade::open_two_groups("apiw_frames");

    // No wizard until a group is checked.
    assert_eq!(stacker.wizard(), None);
    assert_eq!(
        stacker.execute(Command::OpenWizard),
        Err(ApiError::NoGroupSelected)
    );
    WizardFacade::check_both_groups(&mut stacker);
    assert_eq!(stacker.execute(Command::OpenWizard), Ok(Outcome::Done));
    assert_eq!(
        stacker.execute(Command::OpenWizard),
        Err(ApiError::WizardOpen)
    );
    let view = stacker.wizard().unwrap();
    assert_eq!(view.subtitle, "2 groups · 8 frames · 16-bit TIFF");
    assert_eq!(WizardFacade::frames_view(&stacker).groups.len(), 2);

    // Frames: a switch, the quick actions, and a group below two frames.
    stacker
        .execute(Command::SetFrameOn {
            group: GroupId(1),
            item: ItemId(1),
            on: false,
        })
        .unwrap();
    assert_eq!(
        WizardFacade::frames_view(&stacker).groups[0].summary,
        "4 frames · 3 on"
    );
    stacker
        .execute(Command::SetGroupFrames {
            group: GroupId(2),
            operation: FramesOperation::AllOff,
        })
        .unwrap();
    assert_eq!(
        stacker.execute(Command::Next),
        Err(ApiError::Blocked("Group 2 needs at least 2 frames".into()))
    );
    stacker
        .execute(Command::SetGroupFrames {
            group: GroupId(2),
            operation: FramesOperation::Invert,
        })
        .unwrap();
    stacker
        .execute(Command::SetGroupFrames {
            group: GroupId(1),
            operation: FramesOperation::AllOn,
        })
        .unwrap();
    assert_eq!(
        stacker.wizard().unwrap().footer.message.unwrap().text,
        "8 frames will be stacked."
    );
    assert_eq!(
        stacker.execute(Command::SetFrameOn {
            group: GroupId(1),
            item: ItemId(6),
            on: true
        }),
        Err(ApiError::UnknownItem(ItemId(6)))
    );
    assert_eq!(
        stacker.execute(Command::SetParameter {
            key: ParameterKey::SmoothingRadius,
            value: 20.0
        }),
        Err(ApiError::WrongStep),
        "parameters belong to the Method step"
    );
}

/// The Method step takes the alignment and fusion choices, clamps and snaps the parameters to the core ranges, Back keeps the choices and Reset restores the defaults (Wizard AC 3-20).
#[test]
fn api_wizard_method_step_choices_parameters_and_back() {
    let (mut stacker, _directory) = WizardFacade::open_two_groups("apiw_method");
    WizardFacade::check_both_groups(&mut stacker);
    stacker.execute(Command::OpenWizard).unwrap();

    // Method: choices, clamped and snapped parameters, Back keeps them, Reset.
    stacker.execute(Command::Next).unwrap();
    stacker
        .execute(Command::SetTransform(TransformChoice::Similarity))
        .unwrap();
    stacker
        .execute(Command::SetFusion(FusionChoice::Pyramid))
        .unwrap();
    stacker
        .execute(Command::SetParameter {
            key: ParameterKey::PyramidLevels,
            value: 99.0,
        })
        .unwrap();
    stacker
        .execute(Command::SetParameter {
            key: ParameterKey::ActivityWindow,
            value: 5.6,
        })
        .unwrap();
    let method_view = WizardFacade::method_view(&stacker);
    assert!(method_view.reset.enabled);
    assert!(method_view.alignment.options[3].selected && method_view.fusion.options[1].selected);
    let ParameterView::Slider { value, .. } = &method_view.parameters[0] else {
        panic!("Levels");
    };
    assert_eq!(*value, 8.0, "clamped to the core range");
    let ParameterView::Segmented { options, .. } = &method_view.parameters[1] else {
        panic!("Activity window");
    };
    assert!(options[1].selected, "5.6 snaps to 5 x 5");
    stacker.execute(Command::Back).unwrap();
    stacker.execute(Command::Next).unwrap();
    assert!(
        WizardFacade::method_view(&stacker).fusion.options[1].selected,
        "Back kept the choices"
    );
    stacker.execute(Command::ResetParameters).unwrap();
    let method_view = WizardFacade::method_view(&stacker);
    assert!(!method_view.reset.enabled);
    assert!(method_view.alignment.options[0].selected && method_view.fusion.options[0].selected);
    assert_eq!(method_view.parameters.len(), 2);
}

/// Stacking two groups through the facade: minimising shows the batch bar and restoring hides it, the wizard cannot close while the batch runs, the finished batch lists its outputs, reveal and open return their effects, and closing leaves the groups stacked (Wizard AC 3-20).
#[test]
fn api_wizard_processing_minimize_finish_reveal_and_close() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let (mut stacker, directory) = WizardFacade::open_two_groups("apiw_full_flow");
    WizardFacade::check_both_groups(&mut stacker);
    stacker.execute(Command::OpenWizard).unwrap();
    stacker.execute(Command::Next).unwrap();

    // Processing: minimize shows the bar, restore brings the wizard back.
    assert_eq!(
        stacker.execute(Command::CancelBatch),
        Err(ApiError::WrongStep),
        "nothing runs yet"
    );
    assert_eq!(stacker.execute(Command::StartStacking), Ok(Outcome::Done));
    assert_eq!(
        WizardFacade::processing_view(&stacker).heading,
        "Stacking 2 groups"
    );
    stacker.execute(Command::MinimizeWizard).unwrap();
    assert!(stacker.wizard().unwrap().minimized);
    assert_eq!(stacker.batch_bar().unwrap().title, "Focus stacking");
    stacker.execute(Command::RestoreWizard).unwrap();
    assert!(!stacker.wizard().unwrap().minimized);
    assert_eq!(stacker.batch_bar(), None);
    assert_eq!(
        stacker.execute(Command::CloseWizard),
        Err(ApiError::BatchRunning)
    );

    SessionDriver::pump_stacker_through_batch(&mut stacker, "the batch", WizardFacade::batch_over);
    let processing_view = WizardFacade::processing_view(&stacker);
    assert_eq!(processing_view.heading, "Batch finished");
    assert_eq!(processing_view.summary, "2 stacked · 0 failed");
    assert_eq!(
        TemporaryFolder::stacked_outputs(&directory),
        ["a_00_stack.tif".to_string(), "b_00_stack.tif".to_string()]
    );
    assert_eq!(
        processing_view.rows[0].detail,
        RunDetail::Output {
            path_text: "stacked/a_00_stack.tif".into()
        }
    );

    // Done groups: reveal and open, and no change to re-fuse yet.
    assert_eq!(
        stacker.execute(Command::RevealOutput(GroupId(1))),
        Ok(Outcome::Effect(Effect::RevealPath(
            directory.join("stacked").join("a_00_stack.tif")
        )))
    );
    assert_eq!(
        stacker.execute(Command::OpenOutputFolder),
        Ok(Outcome::Effect(Effect::OpenPath(directory.join("stacked"))))
    );
    assert_eq!(
        stacker.execute(Command::Refuse(GroupId(1))),
        Err(ApiError::NothingToRefuse(GroupId(1)))
    );
    assert!(
        matches!(
            stacker.execute(Command::SetFrameUsed {
                group: GroupId(1),
                item: ItemId(0),
                used: true
            }),
            Err(ApiError::Blocked(_))
        ),
        "an included frame cannot be switched"
    );

    // Close ends the wizard; the groups show "Stacked" and unlock.
    assert_eq!(stacker.execute(Command::CloseWizard), Ok(Outcome::Done));
    assert_eq!(stacker.wizard(), None);
    assert_eq!(stacker.execute(Command::Next), Err(ApiError::NoWizard));
    let chips: Vec<_> = stacker
        .browser()
        .sections
        .iter()
        .filter_map(|section| section.chip.as_ref().map(|chip| chip.label.clone()))
        .collect();
    assert_eq!(chips, ["Stacked", "Stacked"]);
}

/// Cancelling a running batch ends it with the heading "Batch cancelled", a cancelled row that says nothing was written, and a second cancel is refused (Wizard AC 14).
#[test]
fn api_cancel_batch_command_ends_the_batch() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let (mut stacker, _directory) = WizardFacade::open_two_groups("apiw_cancel");
    WizardFacade::check_both_groups(&mut stacker);
    stacker.execute(Command::OpenWizard).unwrap();
    stacker.execute(Command::Next).unwrap();
    stacker.execute(Command::StartStacking).unwrap();
    stacker.execute(Command::CancelBatch).unwrap();
    SessionDriver::pump_stacker_through_batch(
        &mut stacker,
        "the cancelled batch",
        WizardFacade::batch_over,
    );

    // Wizard AC 14.
    let processing_view = WizardFacade::processing_view(&stacker);
    assert_eq!(processing_view.heading, "Batch cancelled");
    assert!(
        processing_view.summary.ends_with("cancelled"),
        "{}",
        processing_view.summary
    );
    assert!(processing_view.rows.iter().any(|row| row.detail
        == RunDetail::Text {
            text: "Cancelled. Nothing was written.".into(),
            tone: Tone::Muted
        }));
    assert_eq!(
        stacker.execute(Command::CancelBatch),
        Err(ApiError::WrongStep),
        "the batch is over"
    );
    stacker.execute(Command::CloseWizard).unwrap();
}

/// Putting an excluded frame back and re-fusing through the facade reuses the alignment, shows only "Re-fusing" and then "Done", overwrites the output and keeps the left-out disclosure as the user set it (Wizard AC 3-20).
#[test]
fn refuse_through_api_reuses_alignment() {
    let _heavy = stacker_core::testkit::heavy::HeavyTest::begin();
    let directory = TemporaryFolder::create("apiw_refuse");
    TemporaryFolder::write_group_files(
        &SyntheticStack::drifting_with_foreign_frame(),
        &directory,
        "a_",
        1_000,
    );
    let mut stacker = WizardFacade::open(&directory);
    WizardFacade::make_group(&mut stacker, 0, 5);
    stacker
        .execute(Command::SetGroupChecked {
            group: GroupId(1),
            checked: true,
        })
        .unwrap();
    stacker.execute(Command::OpenWizard).unwrap();
    stacker.execute(Command::Next).unwrap();
    stacker.execute(Command::StartStacking).unwrap();
    SessionDriver::pump_stacker_through_batch(&mut stacker, "the batch", WizardFacade::batch_over);

    // The foreign frame was left out; the group shows it, opened.
    WizardFacade::assert_foreign_frame_left_out(&WizardFacade::processing_view(&stacker));
    let before = std::fs::read(WizardFacade::output_of(&directory)).unwrap();

    // Put it back: a change that enables "Re-fuse group".
    stacker
        .execute(Command::SetFrameUsed {
            group: GroupId(1),
            item: ItemId(3),
            used: true,
        })
        .unwrap();
    let left = WizardFacade::processing_view(&stacker).rows[0]
        .left_out
        .clone()
        .unwrap();
    assert!(left.refuse.enabled);
    assert!(left.note.starts_with("Changes ready. "));

    // Re-fuse: the row is "Re-fusing" with the alignment reused; the group
    // never aligns or checks again, and its file is overwritten.
    assert_eq!(
        stacker.execute(Command::Refuse(GroupId(1))),
        Ok(Outcome::Done)
    );
    let row = WizardFacade::processing_view(&stacker).rows[0].clone();
    assert_eq!(row.chip.label, "Re-fusing");
    assert_eq!(row.phases[0].label, "Align · reused");
    assert_eq!(
        stacker.execute(Command::Refuse(GroupId(1))),
        Err(ApiError::Blocked(
            "The group has not finished stacking".into()
        )),
        "a second click finds the group busy"
    );
    let seen = WizardFacade::pump_refuse_chips(&mut stacker, &row.chip.label);
    assert!(
        seen.iter()
            .all(|label| label == "Re-fusing" || label == "Done"),
        "chips seen: {seen:?}"
    );
    let processing_view = WizardFacade::processing_view(&stacker);
    assert_eq!(processing_view.summary, "1 stacked · 0 failed");
    assert_eq!(processing_view.rows[0].frames_text, "6 of 6 fused");
    assert_ne!(
        std::fs::read(WizardFacade::output_of(&directory)).unwrap(),
        before
    );
    assert_eq!(
        TemporaryFolder::stacked_outputs(&directory),
        ["a_00_stack.tif".to_string()]
    );

    // The disclosure the user flipped stays flipped.
    stacker.execute(Command::ToggleLeftOut(GroupId(1))).unwrap();
    assert!(
        !WizardFacade::processing_view(&stacker).rows[0]
            .left_out
            .as_ref()
            .unwrap()
            .expanded
    );
    stacker.execute(Command::CloseWizard).unwrap();
}
