//! T60: the processing run list (SCRW-03, Wizard AC 11, 12, 18).
#![cfg(feature = "fixtures")]

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext as _, IntoElement as _, TestAppContext, Window};
use stacker_core::api::{self, Command, Outcome, PhaseState, RunDetail, RunRowView, WizardBody};
use stacker_ui::dispatch::{Dispatch, EffectRouter};
use stacker_ui::fixtures::{Artboard, fixture};
use stacker_ui::widgets::RunList;
use stacker_ui_fixtures::{CommandRecorder, Core, ProbeWindow, TemporaryFolder, WidgetProbe};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

/// The run rows of the artboards, and the names of their phase states.
struct RunListFixture;

impl RunListFixture {
    /// The run rows of the Processing step of `artboard`.
    fn rows_of(artboard: Artboard) -> Vec<RunRowView> {
        let WizardBody::Processing(processing) = fixture(artboard).wizard.expect("a wizard").body
        else {
            panic!("the Processing step");
        };
        processing.rows
    }

    /// The name the phase track gives to a core phase state.
    fn state_name(state: PhaseState) -> &'static str {
        match state {
            PhaseState::Pending => ui_kit::PhaseState::Pending,
            PhaseState::Current => ui_kit::PhaseState::Current,
            PhaseState::Done => ui_kit::PhaseState::Done,
            PhaseState::Failed => ui_kit::PhaseState::Failed,
        }
        .name()
    }
}

/// The run list renders each row with its chip, phases and detail.
#[gpui_kit::test]
fn run_list_rows_and_phase_track(cx: &mut TestAppContext) {
    // WizProcessing: a done row, one checking frames, one queued.
    let rows = RunListFixture::rows_of(Artboard::WizProcessing);
    let (dispatch, _log) = CommandRecorder::recording();
    let shown = rows.clone();
    let (window, _) = WidgetProbe::open(cx, 1280.0, 700.0, move |_, _| {
        RunList::new(&shown, Rc::new(|_, _| None), dispatch.clone()).into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        for row in &rows {
            let group_number = row.group.0;
            assert_eq!(
                window
                    .find(ProbeWindow::at_element(("run", group_number), "title"))
                    .label(),
                Some(row.title.as_str())
            );
            assert_eq!(
                window
                    .find(ProbeWindow::at_element(("run", group_number), "subtitle"))
                    .label(),
                Some(row.frames_text.as_str())
            );
            assert_eq!(
                window
                    .find(ProbeWindow::at_element(("run", group_number), "status"))
                    .label(),
                Some(row.chip.label.as_str())
            );
            // The track: each phase with its label and its state.
            for (position, phase) in row.phases.iter().enumerate() {
                let part: &'static str = Box::leak(format!("phase-{position}").into_boxed_str());
                let found = window.find(ProbeWindow::at_element(("phases", group_number), part));
                assert_eq!(found.label(), Some(phase.label.as_str()));
                assert_eq!(found.value(), Some(RunListFixture::state_name(phase.state)));
            }
            // The detail of the current state.
            match &row.detail {
                RunDetail::Progress(path) => {
                    assert_eq!(
                        window
                            .find(ProbeWindow::at_element(
                                ("run-progress", group_number),
                                "label"
                            ))
                            .label(),
                        Some(path.label.as_str())
                    );
                    assert_eq!(
                        window
                            .find(ProbeWindow::at_element(
                                ("run-progress", group_number),
                                "value"
                            ))
                            .label(),
                        Some(path.value_text.as_str())
                    );
                }
                RunDetail::Text { text, .. } => {
                    assert_eq!(
                        window.find(("run-text", group_number)).label(),
                        Some(text.as_str())
                    )
                }
                RunDetail::Output { path_text } => {
                    assert_eq!(
                        window.find(("run-output", group_number)).label(),
                        Some(path_text.as_str())
                    )
                }
                RunDetail::Failure { reason } => {
                    assert_eq!(
                        window.find(("run-failure", group_number)).label(),
                        Some(reason.as_str())
                    )
                }
            }
            // Show in folder only where the output exists.
            assert_eq!(
                window.try_find(("show-in-folder", group_number)).is_some(),
                row.reveal.is_some()
            );
        }
        // The frame check line of the row that is checking.
        assert_eq!(
            window.find(("run-check", 2u32)).label(),
            Some("Frame check: 2 excluded · 1 suspect")
        );
    })
    .unwrap();
}

/// The Show in folder action of a run row routes the reveal effect to the platform.
#[gpui_kit::test]
fn show_in_folder_runs_effect(cx: &mut TestAppContext) {
    // A real core stacks one group of four frames.
    let folder = TemporaryFolder::create("run_list_reveal");
    for frame in 0..4 {
        let path = folder.join(format!("f{frame}.png"));
        stacker_core::testkit::files::TestFiles::write_scene(&path, 7, 480, 320).unwrap();
        stacker_core::testkit::files::TestFiles::set_modified_time(&path, 1_000 + i64::from(frame))
            .unwrap();
    }
    let core = Core::open(&folder);
    core.settle_thumbnails();
    core.open_wizard(&[(0, 3)]);
    core.run(Command::Next).unwrap();
    core.run(Command::StartStacking).unwrap();
    let rows = |stacker: &api::Stacker| match stacker.wizard().map(|window| window.body) {
        Some(WizardBody::Processing(path)) => path.rows,
        _ => Vec::new(),
    };
    core.settle("the batch writes its output", |stacker| {
        rows(stacker)
            .first()
            .is_some_and(|row| row.reveal.is_some())
    });

    // Pressing the button asks the core, which answers with an effect the
    // platform runs: the dispatch routes it to the recorders.
    let revealed: Rc<RefCell<Vec<PathBuf>>> = Rc::default();
    let opened: Rc<RefCell<Vec<PathBuf>>> = Rc::default();
    let (stacker, reveal_log, open_log) = (core.0.clone(), revealed.clone(), opened.clone());
    let dispatch: Dispatch = Rc::new(move |command, _: &mut Window, _| {
        if let Ok(Outcome::Effect(effect)) = stacker.borrow_mut().execute(command) {
            EffectRouter::route(
                &effect,
                |path| reveal_log.borrow_mut().push(path.to_path_buf()),
                |path| open_log.borrow_mut().push(path.to_path_buf()),
            );
        }
    });
    let shown = core.clone();
    let (window, _) = WidgetProbe::open(cx, 1280.0, 400.0, move |_, _| {
        RunList::new(
            &rows(&shown.0.borrow()),
            Rc::new(|_, _| None),
            dispatch.clone(),
        )
        .into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find(("show-in-folder", 1u32)).label(),
            Some("Show in folder")
        );
        window.click(("show-in-folder", 1u32), cx);
    })
    .unwrap();
    let revealed = revealed.borrow();
    assert_eq!(revealed.len(), 1, "one reveal");
    assert!(opened.borrow().is_empty());
    let name = revealed[0]
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert!(name.ends_with("_stack.tif"), "the output file: {name}");
    assert!(revealed[0].starts_with(&folder));
}
