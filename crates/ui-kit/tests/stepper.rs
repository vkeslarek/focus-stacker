//! CMP AC 7: `Stepper` draws done (check, accent fill), current (accent wash
//! and ring, bold) and upcoming steps as in the wizard header, and
//! `PhaseTrack` draws pending, current (dot), done (check) and failed (cross)
//! phases as in `Components.dc.html` "Group row in processing".

mod common;

use common::{hex, open_probe};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, IntoElement, ParentElement as _, Styled as _, TestAppContext, px, size,
};
use ui_kit::theme::{Mode, Palette};
use ui_kit::{PhaseState, PhaseTrack, StepState, Stepper};

/// The ID of the part `name` of the component `root`.
fn at(root: &'static str, name: &str) -> gpui_kit::ElementId {
    (gpui_kit::ElementId::from(root), name.to_string()).into()
}

#[gpui_kit::test]
fn stepper_and_phase_track_states(cx: &mut TestAppContext) {
    // Colours, dark theme, from the two sheets.
    let p = Palette::dark();
    let done = StepState::Done.colors(&p);
    assert_eq!(
        (hex(done.bg), hex(done.fg), hex(done.line)),
        ("#3A62DE".into(), "#FFFFFF".into(), "#3A62DE".into())
    );
    let current = StepState::Current.colors(&p);
    assert_eq!(
        (hex(current.bg), current.bg.a > 0.0 && current.bg.a < 0.2),
        ("#86A4FF".into(), true)
    );
    assert_eq!(
        (hex(current.fg), hex(current.line)),
        ("#86A4FF".into(), "#86A4FF".into())
    );
    let upcoming = StepState::Upcoming.colors(&p);
    assert_eq!(upcoming.bg.a, 0.0);
    assert_eq!(
        (hex(upcoming.fg), hex(upcoming.line)),
        ("#7F8690".into(), "#272A30".into())
    );
    let ok = PhaseState::Done.colors(&p);
    assert_eq!(
        (hex(ok.fg), hex(ok.line)),
        ("#52C98F".into(), "#52C98F".into())
    );
    let bad = PhaseState::Failed.colors(&p);
    assert_eq!(
        (hex(bad.fg), hex(bad.line)),
        ("#F47A73".into(), "#F47A73".into())
    );
    let now = PhaseState::Current.colors(&p);
    assert_eq!(hex(now.line), "#86A4FF");
    assert_eq!(PhaseState::Pending.colors(&p).bg.a, 0.0);
    assert_eq!(hex(PhaseState::Failed.label_color(&p)), "#F47A73");
    assert_eq!(hex(PhaseState::Current.label_color(&p)), "#E9EBEE");
    assert_eq!(hex(PhaseState::Done.label_color(&p)), "#A7ADB6");
    assert_eq!(hex(PhaseState::Pending.label_color(&p)), "#7F8690");

    cx.update(|cx| ui_kit::init(cx, Mode::Dark));
    let (window, _) = open_probe(cx, size(px(700.0), px(200.0)), |_, _| {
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
            let step = window.find(at("wiz", id));
            assert_eq!(step.label(), Some(label), "{id}");
            assert_eq!(step.value(), Some(state), "{id}");
            assert_eq!(step.selected(), Some(selected), "{id}");
        }
        for i in 0..3 {
            let dot = window.find(at("wiz", &format!("dot-{i}"))).bounds().size;
            assert_eq!(
                (dot.width, dot.height),
                (px(24.0), px(24.0)),
                "stepper dot {i}"
            );
        }
        // A finished run: the last step is done too, none is current.
        assert_eq!(window.find(at("fin", "step-2")).value(), Some("done"));
        // PhaseTrack: the failed Align phase is crossed, the rest pending.
        for (id, label, state) in [
            ("phase-0", "Align", "failed"),
            ("phase-1", "Check frames", "pending"),
            ("phase-2", "Fuse", "pending"),
        ] {
            let ph = window.find(at("failed-row", id));
            assert_eq!(ph.label(), Some(label), "{id}");
            assert_eq!(ph.value(), Some(state), "{id}");
        }
        for (id, state) in [
            ("phase-0", "done"),
            ("phase-1", "current"),
            ("phase-2", "pending"),
        ] {
            assert_eq!(window.find(at("run-row", id)).value(), Some(state), "{id}");
        }
        let dot = window.find(at("run-row", "dot-1")).bounds().size;
        assert_eq!((dot.width, dot.height), (px(14.0), px(14.0)), "track dot");
    })
    .unwrap();
}
