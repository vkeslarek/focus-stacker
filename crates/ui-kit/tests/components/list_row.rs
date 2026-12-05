//! CMP AC 7: `ListRow` with its `PhaseTrack` draws the eight states of
//! `Components.dc.html` "Group row in processing": queued, aligning, checking
//! frames, fusing, done, failed, cancelled and re-fusing.

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, ElementId, IntoElement, ParentElement as _, Styled as _, TestAppContext, div,
    px, size,
};
use ui_kit::components::list_row::{DIMMED_MEDIA_OPACITY, media_opacity};
use ui_kit::theme::{Mode, Tone};
use ui_kit::{
    Button, ButtonSize, Disclosure, ListRow, PhaseState, PhaseTrack, ProgressBar, Text, TextStyle,
};
use ui_kit_fixtures::ProbeWindow;

fn track(id: &'static str, align: &'static str, states: [PhaseState; 3]) -> PhaseTrack {
    PhaseTrack::new(
        (ElementId::from(id), "t"),
        [
            (align, states[0]),
            ("Check frames", states[1]),
            ("Fuse", states[2]),
        ],
    )
}

fn tid(row: &'static str, i: usize) -> ElementId {
    let track: ElementId = (ElementId::from(row), "t").into();
    (track, format!("phase-{i}")).into()
}

#[gpui_kit::test]
fn list_row_states(cx: &mut TestAppContext) {
    // Queued, failed and cancelled rows dim their media to 45%.
    assert_eq!(DIMMED_MEDIA_OPACITY, 0.45);
    assert_eq!(media_opacity(true), 0.45);
    assert_eq!(media_opacity(false), 1.0);

    use PhaseState::{Current as Cur, Done, Failed, Pending as Pend};
    cx.update(|cx| ui_kit::init(cx, Mode::Dark));
    let (window, _) = ProbeWindow::open_probe(cx, size(px(1100.0), px(760.0)), move |_, _| {
        let bar = |id: &'static str, label: &'static str, value: &'static str, f: f32| {
            ProgressBar::new(id, f).label_row(label, value)
        };
        let note = |id: &'static str, text: &'static str, tone: Tone| {
            Text::new(TextStyle::Caption, text).tone(tone).id(id)
        };
        div()
            .flex()
            .flex_col()
            .child(
                ListRow::new("queued", "Group 2", "Queued", Tone::Muted)
                    .subtitle("32 frames in")
                    .dimmed(true)
                    .first(true)
                    .track(track("queued", "Align", [Pend, Pend, Pend]))
                    .body(note("queued-note", "Waiting for Group 1", Tone::Muted)),
            )
            .child(
                ListRow::new("aligning", "Group 2", "Aligning", Tone::Accent)
                    .subtitle("32 frames in")
                    .track(track("aligning", "Align", [Cur, Pend, Pend]))
                    .body(bar("aligning-bar", "Aligning frames", "14 / 32", 0.44)),
            )
            .child(
                ListRow::new("checking", "Group 2", "Checking frames", Tone::Accent)
                    .subtitle("32 frames in")
                    .track(track("checking", "Align", [Done, Cur, Pend]))
                    .body(bar(
                        "checking-bar",
                        "Checking frames for outliers",
                        "14 / 31",
                        0.45,
                    )),
            )
            .child(
                ListRow::new("fusing", "Group 2", "Fusing", Tone::Accent)
                    .subtitle("32 frames in")
                    .track(track("fusing", "Align", [Done, Done, Cur]))
                    .body(
                        div()
                            .child(bar("fusing-bar", "Fusing with the depth map", "62%", 0.62))
                            .child(note(
                                "fusing-sum",
                                "Frame check: 1 excluded · 2 suspect",
                                Tone::Muted,
                            )),
                    ),
            )
            .child(
                ListRow::new("done", "Group 2", "Done", Tone::Success)
                    .subtitle("31 of 32 fused")
                    .track(track("done", "Align", [Done, Done, Done]))
                    .body(
                        div()
                            .child(note("done-path", "stacked/Group 2.tif", Tone::Muted))
                            .child(
                                Disclosure::new("done-left", "Frames left out")
                                    .trailing("1 excluded · 2 suspect"),
                            ),
                    )
                    .action(Button::new("done-show", "Show in folder").size(ButtonSize::Sm)),
            )
            .child(
                ListRow::new("failed", "Group 3", "Failed", Tone::Danger)
                    .subtitle("4 frames in")
                    .dimmed(true)
                    .track(track("failed", "Align", [Failed, Pend, Pend]))
                    .body(note(
                        "failed-note",
                        "Could not be aligned: frame #04 overlaps #03 by less than 60%.",
                        Tone::Danger,
                    )),
            )
            .child(
                ListRow::new("cancelled", "Group 2", "Cancelled", Tone::Muted)
                    .subtitle("32 frames in")
                    .dimmed(true)
                    .track(track("cancelled", "Align", [Done, Pend, Pend]))
                    .body(note(
                        "cancelled-note",
                        "Cancelled. Nothing was written.",
                        Tone::Muted,
                    )),
            )
            .child(
                ListRow::new("refusing", "Group 1", "Re-fusing", Tone::Accent)
                    .subtitle("22 of 23 fused")
                    .track(track("refusing", "Align · reused", [Done, Done, Cur]))
                    .body(bar(
                        "refusing-bar",
                        "Re-fusing with the saved alignment",
                        "40%",
                        0.4,
                    )),
            )
            .into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let status = |window: &mut gpui_kit::Window, row: &'static str| {
            window
                .find(ProbeWindow::at(row, "status"))
                .label()
                .map(str::to_string)
        };
        let phases = |window: &mut gpui_kit::Window, row: &'static str| -> Vec<String> {
            (0..3)
                .map(|i| window.find(tid(row, i)).value().unwrap().to_string())
                .collect()
        };
        let named = |s: [&str; 3]| s.map(str::to_string).to_vec();

        // Every row names its group, its frame count and its state.
        for (row, state) in [
            ("queued", "Queued"),
            ("aligning", "Aligning"),
            ("checking", "Checking frames"),
            ("fusing", "Fusing"),
            ("done", "Done"),
            ("failed", "Failed"),
            ("cancelled", "Cancelled"),
            ("refusing", "Re-fusing"),
        ] {
            assert_eq!(status(window, row).as_deref(), Some(state), "{row}");
            assert!(
                window.find(ProbeWindow::at(row, "title")).label().is_some(),
                "{row}"
            );
        }
        assert_eq!(
            window.find(ProbeWindow::at("queued", "subtitle")).label(),
            Some("32 frames in")
        );
        assert_eq!(
            window.find(ProbeWindow::at("done", "subtitle")).label(),
            Some("31 of 32 fused")
        );

        // The phase track follows each state.
        assert_eq!(
            phases(window, "queued"),
            named(["pending", "pending", "pending"])
        );
        assert_eq!(
            phases(window, "aligning"),
            named(["current", "pending", "pending"])
        );
        assert_eq!(
            phases(window, "checking"),
            named(["done", "current", "pending"])
        );
        assert_eq!(phases(window, "fusing"), named(["done", "done", "current"]));
        assert_eq!(phases(window, "done"), named(["done", "done", "done"]));
        assert_eq!(
            phases(window, "failed"),
            named(["failed", "pending", "pending"])
        );
        assert_eq!(
            phases(window, "cancelled"),
            named(["done", "pending", "pending"])
        );
        assert_eq!(
            phases(window, "refusing"),
            named(["done", "done", "current"])
        );
        assert_eq!(
            window.find(tid("refusing", 0)).label(),
            Some("Align · reused")
        );

        // Progress with its count.
        assert_eq!(
            window
                .find((ElementId::from("aligning-bar"), "label"))
                .label(),
            Some("Aligning frames")
        );
        assert_eq!(
            window
                .find((ElementId::from("aligning-bar"), "value"))
                .label(),
            Some("14 / 32")
        );
        assert_eq!(
            window
                .find((ElementId::from("checking-bar"), "value"))
                .label(),
            Some("14 / 31")
        );
        assert_eq!(
            window
                .find((ElementId::from("fusing-bar"), "value"))
                .label(),
            Some("62%")
        );
        assert_eq!(
            window
                .find((ElementId::from("refusing-bar"), "value"))
                .label(),
            Some("40%")
        );
        assert_eq!(
            window
                .find((ElementId::from("refusing-bar"), "label"))
                .label(),
            Some("Re-fusing with the saved alignment")
        );

        // Fusing shows the frame-check summary; done shows the path, the disclosure and the action.
        assert_eq!(
            window.find("fusing-sum").label(),
            Some("Frame check: 1 excluded · 2 suspect")
        );
        assert_eq!(
            window.find("done-path").label(),
            Some("stacked/Group 2.tif")
        );
        assert_eq!(window.find("done-left").label(), Some("Frames left out"));
        assert!(
            window
                .find(ProbeWindow::at("done", "action"))
                .bounds()
                .size
                .height
                > px(0.0)
        );
        assert_eq!(window.find("done-show").label(), Some("Show in folder"));

        // Text states.
        assert_eq!(
            window.find("queued-note").label(),
            Some("Waiting for Group 1")
        );
        assert_eq!(
            window.find("failed-note").label(),
            Some("Could not be aligned: frame #04 overlaps #03 by less than 60%.")
        );
        assert_eq!(
            window.find("cancelled-note").label(),
            Some("Cancelled. Nothing was written.")
        );
        // Rows with no action draw none; the media is 64 x 42.
        assert!(
            window
                .try_find(ProbeWindow::at("queued", "action"))
                .is_none()
        );
        let media = window
            .find(ProbeWindow::at("queued", "media"))
            .bounds()
            .size;
        assert_eq!((media.width, media.height), (px(64.0), px(42.0)));
    })
    .unwrap();
}
