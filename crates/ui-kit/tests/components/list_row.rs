//! CMP AC 7: `ListRow` with its `PhaseTrack` draws the eight states of
//! `Components.dc.html` "Group row in processing": queued, aligning, checking
//! frames, fusing, done, failed, cancelled and re-fusing.

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, ElementId, IntoElement, ParentElement as _, Styled as _, TestAppContext, div,
    px, size,
};
use ui_kit::PhaseState::{Current, Done, Failed, Pending};
use ui_kit::components::list_row::DIMMED_MEDIA_OPACITY;
use ui_kit::theme::{Mode, Tone};
use ui_kit::{
    Button, ButtonSize, Disclosure, ListRow, PhaseState, PhaseTrack, ProgressBar, Text, TextStyle,
};
use ui_kit_fixtures::ProbeWindow;

/// The eight group rows of `Components.dc.html` "Group row in processing", drawn in one column.
struct ProcessingRows;

impl ProcessingRows {
    /// The phase track of the row `id`: `align` names the first phase, `states` are the states of
    /// the three phases.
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

    /// The id of phase `index` of the track of the row `row`.
    fn phase_id(row: &'static str, index: usize) -> ElementId {
        let track: ElementId = (ElementId::from(row), "t").into();
        (track, format!("phase-{index}")).into()
    }

    /// A progress bar called `id` with a label row, filled to `fraction`.
    fn bar(
        id: &'static str,
        label: &'static str,
        value: &'static str,
        fraction: f32,
    ) -> ProgressBar {
        ProgressBar::new(id, fraction).label_row(label, value)
    }

    /// A caption called `id` in the colour of `tone`.
    fn note(id: &'static str, text: &'static str, tone: Tone) -> Text {
        Text::new(TextStyle::Caption, text).tone(tone).id(id)
    }

    /// The queued, aligning and checking rows.
    fn first_three() -> (ListRow, ListRow, ListRow) {
        (
            ListRow::new("queued", "Group 2", "Queued", Tone::Muted)
                .subtitle("32 frames in")
                .dimmed(true)
                .first(true)
                .track(Self::track("queued", "Align", [Pending, Pending, Pending]))
                .body(Self::note(
                    "queued-note",
                    "Waiting for Group 1",
                    Tone::Muted,
                )),
            ListRow::new("aligning", "Group 2", "Aligning", Tone::Accent)
                .subtitle("32 frames in")
                .track(Self::track(
                    "aligning",
                    "Align",
                    [Current, Pending, Pending],
                ))
                .body(Self::bar(
                    "aligning-bar",
                    "Aligning frames",
                    "14 / 32",
                    0.44,
                )),
            ListRow::new("checking", "Group 2", "Checking frames", Tone::Accent)
                .subtitle("32 frames in")
                .track(Self::track("checking", "Align", [Done, Current, Pending]))
                .body(Self::bar(
                    "checking-bar",
                    "Checking frames for outliers",
                    "14 / 31",
                    0.45,
                )),
        )
    }

    /// The fusing and done rows.
    fn fusing_pair() -> (ListRow, ListRow) {
        (
            ListRow::new("fusing", "Group 2", "Fusing", Tone::Accent)
                .subtitle("32 frames in")
                .track(Self::track("fusing", "Align", [Done, Done, Current]))
                .body(
                    div()
                        .child(Self::bar(
                            "fusing-bar",
                            "Fusing with the depth map",
                            "62%",
                            0.62,
                        ))
                        .child(Self::note(
                            "fusing-sum",
                            "Frame check: 1 excluded · 2 suspect",
                            Tone::Muted,
                        )),
                ),
            ListRow::new("done", "Group 2", "Done", Tone::Success)
                .subtitle("31 of 32 fused")
                .track(Self::track("done", "Align", [Done, Done, Done]))
                .body(
                    div()
                        .child(Self::note("done-path", "stacked/Group 2.tif", Tone::Muted))
                        .child(
                            Disclosure::new("done-left", "Frames left out")
                                .trailing("1 excluded · 2 suspect"),
                        ),
                )
                .action(Button::new("done-show", "Show in folder").size(ButtonSize::Small)),
        )
    }

    /// The failed, cancelled and re-fusing rows.
    fn last_three() -> (ListRow, ListRow, ListRow) {
        (
            ListRow::new("failed", "Group 3", "Failed", Tone::Danger)
                .subtitle("4 frames in")
                .dimmed(true)
                .track(Self::track("failed", "Align", [Failed, Pending, Pending]))
                .body(Self::note(
                    "failed-note",
                    "Could not be aligned: frame #04 overlaps #03 by less than 60%.",
                    Tone::Danger,
                )),
            ListRow::new("cancelled", "Group 2", "Cancelled", Tone::Muted)
                .subtitle("32 frames in")
                .dimmed(true)
                .track(Self::track("cancelled", "Align", [Done, Pending, Pending]))
                .body(Self::note(
                    "cancelled-note",
                    "Cancelled. Nothing was written.",
                    Tone::Muted,
                )),
            ListRow::new("refusing", "Group 1", "Re-fusing", Tone::Accent)
                .subtitle("22 of 23 fused")
                .track(Self::track(
                    "refusing",
                    "Align · reused",
                    [Done, Done, Current],
                ))
                .body(Self::bar(
                    "refusing-bar",
                    "Re-fusing with the saved alignment",
                    "40%",
                    0.4,
                )),
        )
    }

    /// The whole column of eight rows.
    fn element() -> gpui_kit::AnyElement {
        let (queued, aligning, checking) = Self::first_three();
        let (fusing, done) = Self::fusing_pair();
        let (failed, cancelled, refusing) = Self::last_three();
        div()
            .flex()
            .flex_col()
            .child(queued)
            .child(aligning)
            .child(checking)
            .child(fusing)
            .child(done)
            .child(failed)
            .child(cancelled)
            .child(refusing)
            .into_any_element()
    }

    /// Opens the window that draws the eight rows.
    fn open(cx: &mut TestAppContext) -> gpui_kit::AnyWindowHandle {
        cx.update(|cx| ui_kit::Theme::install(cx, Mode::Dark));
        let (window, _) =
            ProbeWindow::open_probe(cx, size(px(1100.0), px(760.0)), move |_, _| Self::element());
        window
    }
}

/// Queued, failed and cancelled rows dim their media to 45%; every row names its group, its
/// frame count and its state, and the phase track follows each state.
#[gpui_kit::test]
fn list_row_states_name_each_group_and_follow_the_phase_track(cx: &mut TestAppContext) {
    assert_eq!(DIMMED_MEDIA_OPACITY, 0.45);
    assert_eq!(ListRow::media_opacity(true), 0.45);
    assert_eq!(ListRow::media_opacity(false), 1.0);

    let window = ProcessingRows::open(cx);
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
                .map(|index| {
                    window
                        .find(ProcessingRows::phase_id(row, index))
                        .value()
                        .unwrap()
                        .to_string()
                })
                .collect()
        };
        let named = |names: [&str; 3]| names.map(str::to_string).to_vec();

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
            window.find(ProcessingRows::phase_id("refusing", 0)).label(),
            Some("Align · reused")
        );
    })
    .unwrap();
}

/// Each running row shows its progress with its count, the fusing row its frame-check summary,
/// and the done row its path, its disclosure and its action.
#[gpui_kit::test]
fn list_row_progress_summary_and_done_details(cx: &mut TestAppContext) {
    let window = ProcessingRows::open(cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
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
    })
    .unwrap();
}

/// The queued, failed and cancelled rows show their note; rows with no action draw none, and the
/// media is 64 x 42.
#[gpui_kit::test]
fn list_row_notes_and_media(cx: &mut TestAppContext) {
    let window = ProcessingRows::open(cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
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
