//! CMP AC 2: `SegmentedControl` is an exclusive choice; the chosen segment
//! reports `checked`, a click on another one emits its value, a click on the
//! chosen one emits nothing, and a disabled control never emits.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, ElementId, IntoElement, ParentElement as _, TestAppContext, px, size,
};
use ui_kit::theme::Mode;
use ui_kit::{Segment, SegmentedControl};
use ui_kit_fixtures::ProbeWindow;

/// The ids and the control of the segmented window-size sheet.
struct SegmentSheet;

impl SegmentSheet {
    /// The id of the segment `value` of the group `group`.
    fn segment(group: &'static str, value: &'static str) -> ElementId {
        (ElementId::from(group), value).into()
    }

    /// A mono segmented control called `group` with the 3, 5 and 7 window sizes.
    fn windows(group: &'static str) -> SegmentedControl {
        SegmentedControl::new(group)
            .options([
                Segment::new("3", "3 × 3"),
                Segment::new("5", "5 × 5"),
                Segment::new("7", "7 × 7"),
            ])
            .mono(true)
    }
}

/// A segmented control checks exactly its selected segment, emits the value of a clicked segment
/// that is not already chosen, and ignores a disabled control.
#[gpui_kit::test]
fn segmented_control_single_selection(cx: &mut TestAppContext) {
    cx.update(|cx| ui_kit::Theme::install(cx, Mode::Dark));
    let emitted: Rc<RefCell<Vec<String>>> = Rc::default();
    let log = emitted.clone();
    let (window, _) = ProbeWindow::open_probe(cx, size(px(400.0), px(120.0)), move |_, _| {
        let (change_log, disabled_log) = (log.clone(), log.clone());
        gpui_kit::div()
            .child(
                SegmentSheet::windows("win")
                    .selected("5")
                    .on_change(move |value, _, _| change_log.borrow_mut().push(value.to_string())),
            )
            .child(
                SegmentSheet::windows("off")
                    .selected("3")
                    .disabled(true)
                    .on_change(move |value, _, _| {
                        disabled_log.borrow_mut().push(format!("off:{value}"))
                    }),
            )
            .into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        // Exactly the selected segment is checked, each carries its label.
        for (value, label, on) in [
            ("3", "3 × 3", false),
            ("5", "5 × 5", true),
            ("7", "7 × 7", false),
        ] {
            let segment_element = window.find(SegmentSheet::segment("win", value));
            assert_eq!(segment_element.checked(), Some(on), "segment {value}");
            assert_eq!(segment_element.label(), Some(label));
            assert_eq!(segment_element.bounds().size.height, px(28.0));
        }
        assert_eq!(
            window.find(SegmentSheet::segment("off", "3")).disabled(),
            Some(true)
        );

        window.click(SegmentSheet::segment("win", "5"), cx); // the chosen one: nothing
        window.click(SegmentSheet::segment("win", "7"), cx);
        window.click(SegmentSheet::segment("off", "5"), cx); // disabled: nothing
    })
    .unwrap();
    assert_eq!(*emitted.borrow(), vec!["7".to_string()]);
}
