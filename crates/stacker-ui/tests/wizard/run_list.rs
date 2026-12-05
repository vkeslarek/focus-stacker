//! T60: the processing run list (SCRW-03, Wizard AC 11, 12, 18).
#![cfg(feature = "fixtures")]

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext as _, IntoElement as _, TestAppContext, Window};
use stacker_core::api::{self, Command, Outcome, PhaseState, RunDetail, RunRowView, WizardBody};
use stacker_ui::dispatch::{Dispatch, route_effect};
use stacker_ui::fixtures::{Artboard, fixture};
use stacker_ui::widgets::RunList;
use stacker_ui_fixtures::{CommandRecorder, Core, ProbeWindow, TemporaryFolder, WidgetProbe};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

fn rows_of(artboard: Artboard) -> Vec<RunRowView> {
    let WizardBody::Processing(p) = fixture(artboard).wizard.expect("a wizard").body else {
        panic!("the Processing step");
    };
    p.rows
}

fn state_name(state: PhaseState) -> &'static str {
    match state {
        PhaseState::Pending => ui_kit::PhaseState::Pending,
        PhaseState::Current => ui_kit::PhaseState::Current,
        PhaseState::Done => ui_kit::PhaseState::Done,
        PhaseState::Failed => ui_kit::PhaseState::Failed,
    }
    .name()
}

#[gpui_kit::test]
fn run_list_rows_and_phase_track(cx: &mut TestAppContext) {
    // WizProcessing: a done row, one checking frames, one queued.
    let rows = rows_of(Artboard::WizProcessing);
    let (dispatch, _log) = CommandRecorder::recording();
    let shown = rows.clone();
    let (window, _) = WidgetProbe::open(cx, 1280.0, 700.0, move |_, _| {
        RunList::new(&shown, Rc::new(|_, _| None), dispatch.clone()).into_any_element()
    });
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        for row in &rows {
            let g = row.group.0;
            assert_eq!(
                w.find(ProbeWindow::at_element(("run", g), "title")).label(),
                Some(row.title.as_str())
            );
            assert_eq!(
                w.find(ProbeWindow::at_element(("run", g), "subtitle"))
                    .label(),
                Some(row.frames_text.as_str())
            );
            assert_eq!(
                w.find(ProbeWindow::at_element(("run", g), "status"))
                    .label(),
                Some(row.chip.label.as_str())
            );
            // The track: each phase with its label and its state.
            for (i, phase) in row.phases.iter().enumerate() {
                let part: &'static str = Box::leak(format!("phase-{i}").into_boxed_str());
                let found = w.find(ProbeWindow::at_element(("phases", g), part));
                assert_eq!(found.label(), Some(phase.label.as_str()));
                assert_eq!(found.value(), Some(state_name(phase.state)));
            }
            // The detail of the current state.
            match &row.detail {
                RunDetail::Progress(p) => {
                    assert_eq!(
                        w.find(ProbeWindow::at_element(("run-progress", g), "label"))
                            .label(),
                        Some(p.label.as_str())
                    );
                    assert_eq!(
                        w.find(ProbeWindow::at_element(("run-progress", g), "value"))
                            .label(),
                        Some(p.value_text.as_str())
                    );
                }
                RunDetail::Text { text, .. } => {
                    assert_eq!(w.find(("run-text", g)).label(), Some(text.as_str()))
                }
                RunDetail::Output { path_text } => {
                    assert_eq!(w.find(("run-output", g)).label(), Some(path_text.as_str()))
                }
                RunDetail::Failure { reason } => {
                    assert_eq!(w.find(("run-failure", g)).label(), Some(reason.as_str()))
                }
            }
            // Show in folder only where the output exists.
            assert_eq!(
                w.try_find(("show-in-folder", g)).is_some(),
                row.reveal.is_some()
            );
        }
        // The frame check line of the row that is checking.
        assert_eq!(
            w.find(("run-check", 2u32)).label(),
            Some("Frame check: 2 excluded · 1 suspect")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn show_in_folder_runs_effect(cx: &mut TestAppContext) {
    // A real core stacks one group of four frames.
    let dir = TemporaryFolder::create("run_list_reveal");
    for i in 0..4 {
        let path = dir.join(format!("f{i}.png"));
        stacker_core::testkit::files::write_scene(&path, 7, 480, 320).unwrap();
        stacker_core::testkit::files::set_mtime(&path, 1_000 + i64::from(i)).unwrap();
    }
    let core = Core::open(&dir);
    core.settle_thumbnails();
    core.open_wizard(&[(0, 3)]);
    core.run(Command::Next).unwrap();
    core.run(Command::StartStacking).unwrap();
    let rows = |s: &api::Stacker| match s.wizard().map(|w| w.body) {
        Some(WizardBody::Processing(p)) => p.rows,
        _ => Vec::new(),
    };
    core.settle("the batch writes its output", |s| {
        rows(s).first().is_some_and(|r| r.reveal.is_some())
    });

    // Pressing the button asks the core, which answers with an effect the
    // platform runs: the dispatch routes it to the recorders.
    let revealed: Rc<RefCell<Vec<PathBuf>>> = Rc::default();
    let opened: Rc<RefCell<Vec<PathBuf>>> = Rc::default();
    let (stacker, reveal_log, open_log) = (core.0.clone(), revealed.clone(), opened.clone());
    let dispatch: Dispatch = Rc::new(move |command, _: &mut Window, _| {
        if let Ok(Outcome::Effect(effect)) = stacker.borrow_mut().execute(command) {
            route_effect(
                &effect,
                |p| reveal_log.borrow_mut().push(p.to_path_buf()),
                |p| open_log.borrow_mut().push(p.to_path_buf()),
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
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(
            w.find(("show-in-folder", 1u32)).label(),
            Some("Show in folder")
        );
        w.click(("show-in-folder", 1u32), cx);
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
    assert!(revealed[0].starts_with(&dir));
}
