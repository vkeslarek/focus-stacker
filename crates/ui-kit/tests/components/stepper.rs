//! CMP AC 7: `Stepper` draws done (check, accent fill), current (accent wash
//! and ring, bold) and upcoming steps as in the wizard header, and
//! `PhaseTrack` draws pending, current (dot), done (check) and failed (cross)
//! phases as in `Components.dc.html` "Group row in processing".

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, IntoElement, ParentElement as _, Styled as _, TestAppContext, px, size,
};
use ui_kit::theme::{Mode, Palette};
use ui_kit::{PhaseState, PhaseTrack, StepState, Stepper};
use ui_kit_fixtures::{ColourCode, ProbeWindow};

/// The step and phase colours of the dark theme, from the two sheets.
#[test]
fn stepper_and_phase_track_colours() {
    let palette = Palette::dark();
    let done = StepState::Done.colors(&palette);
    assert_eq!(
        (
            ColourCode::of(done.background),
            ColourCode::of(done.foreground),
            ColourCode::of(done.line)
        ),
        ("#3A62DE".into(), "#FFFFFF".into(), "#3A62DE".into())
    );
    let current = StepState::Current.colors(&palette);
    assert_eq!(
        (
            ColourCode::of(current.background),
            current.background.a > 0.0 && current.background.a < 0.2
        ),
        ("#86A4FF".into(), true)
    );
    assert_eq!(
        (
            ColourCode::of(current.foreground),
            ColourCode::of(current.line)
        ),
        ("#86A4FF".into(), "#86A4FF".into())
    );
    let upcoming = StepState::Upcoming.colors(&palette);
    assert_eq!(upcoming.background.a, 0.0);
    assert_eq!(
        (
            ColourCode::of(upcoming.foreground),
            ColourCode::of(upcoming.line)
        ),
        ("#7F8690".into(), "#272A30".into())
    );
    let ok = PhaseState::Done.colors(&palette);
    assert_eq!(
        (ColourCode::of(ok.foreground), ColourCode::of(ok.line)),
        ("#52C98F".into(), "#52C98F".into())
    );
    let bad = PhaseState::Failed.colors(&palette);
    assert_eq!(
        (ColourCode::of(bad.foreground), ColourCode::of(bad.line)),
        ("#F47A73".into(), "#F47A73".into())
    );
    let now = PhaseState::Current.colors(&palette);
    assert_eq!(ColourCode::of(now.line), "#86A4FF");
    assert_eq!(PhaseState::Pending.colors(&palette).background.a, 0.0);
    assert_eq!(
        ColourCode::of(PhaseState::Failed.label_color(&palette)),
        "#F47A73"
    );
    assert_eq!(
        ColourCode::of(PhaseState::Current.label_color(&palette)),
        "#E9EBEE"
    );
    assert_eq!(
        ColourCode::of(PhaseState::Done.label_color(&palette)),
        "#A7ADB6"
    );
    assert_eq!(
        ColourCode::of(PhaseState::Pending.label_color(&palette)),
        "#7F8690"
    );
}

/// The stepper marks its steps done, current and upcoming with 24 px dots, and the phase track
/// follows each phase state with 14 px dots.
#[gpui_kit::test]
fn stepper_and_phase_track_states(cx: &mut TestAppContext) {
    cx.update(|cx| ui_kit::Theme::install(cx, Mode::Dark));
    let (window, _) = ProbeWindow::open_probe(cx, size(px(700.0), px(200.0)), |_, _| {
        gpui_kit::div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                Stepper::new("wiz", ["Frames", "Method", "Processing"])
                    .current(1)
                    .done([0]),
            )
            .child(
                Stepper::new("fin", ["Frames", "Method", "Processing"])
                    .current(2)
                    .done([0, 1, 2]),
            )
            .child(PhaseTrack::new(
                "failed-row",
                [
                    ("Align", PhaseState::Failed),
                    ("Check frames", PhaseState::Pending),
                    ("Fuse", PhaseState::Pending),
                ],
            ))
            .child(PhaseTrack::new(
                "run-row",
                [
                    ("Align", PhaseState::Done),
                    ("Check frames", PhaseState::Current),
                    ("Fuse", PhaseState::Pending),
                ],
            ))
            .into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        // Stepper: step 0 done, 1 current, 2 upcoming.
        for (id, label, state, selected) in [
            ("step-0", "Frames", "done", false),
            ("step-1", "Method", "current", true),
            ("step-2", "Processing", "upcoming", false),
        ] {
            let step = window.find(ProbeWindow::at_text("wiz", id));
            assert_eq!(step.label(), Some(label), "{id}");
            assert_eq!(step.value(), Some(state), "{id}");
            assert_eq!(step.selected(), Some(selected), "{id}");
        }
        for index in 0..3 {
            let dot = window
                .find(ProbeWindow::at_text("wiz", &format!("dot-{index}")))
                .bounds()
                .size;
            assert_eq!(
                (dot.width, dot.height),
                (px(24.0), px(24.0)),
                "stepper dot {index}"
            );
        }
        // A finished run: the last step is done too, none is current.
        assert_eq!(
            window.find(ProbeWindow::at_text("fin", "step-2")).value(),
            Some("done")
        );
        // PhaseTrack: the failed Align phase is crossed, the rest pending.
        for (id, label, state) in [
            ("phase-0", "Align", "failed"),
            ("phase-1", "Check frames", "pending"),
            ("phase-2", "Fuse", "pending"),
        ] {
            let phase = window.find(ProbeWindow::at_text("failed-row", id));
            assert_eq!(phase.label(), Some(label), "{id}");
            assert_eq!(phase.value(), Some(state), "{id}");
        }
        for (id, state) in [
            ("phase-0", "done"),
            ("phase-1", "current"),
            ("phase-2", "pending"),
        ] {
            assert_eq!(
                window.find(ProbeWindow::at_text("run-row", id)).value(),
                Some(state),
                "{id}"
            );
        }
        let dot = window
            .find(ProbeWindow::at_text("run-row", "dot-1"))
            .bounds()
            .size;
        assert_eq!((dot.width, dot.height), (px(14.0), px(14.0)), "track dot");
    })
    .unwrap();
}
