//! CMP AC 2 and the Main screen: `ActionBar` floats centred above the bottom
//! with its label and actions, `ActivityBar` docks as a 44 px strip with a
//! progress bar (running and finished), and `DragPreview` stacks up to three
//! offset layers with a count badge and no tilt (AD-017).

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, ElementId, IntoElement, ParentElement as _, Styled as _, TestAppContext, div,
    px, size,
};
use ui_kit::components::floating::{GHOST_OFFSETS, GHOST_OPACITY};
use ui_kit::theme::Mode;
use ui_kit::{ActionBar, ActivityBar, Button, ButtonSize, ButtonVariant, DragPreview, IconName};
use ui_kit_fixtures::ProbeWindow;

fn nested(root: &'static str, mid: &'static str, leaf: &'static str) -> ElementId {
    let inner: ElementId = (ElementId::from(root), mid).into();
    (inner, leaf).into()
}

#[gpui_kit::test]
fn action_and_activity_bars(cx: &mut TestAppContext) {
    cx.update(|cx| ui_kit::init(cx, Mode::Dark));
    let log: Rc<RefCell<Vec<&'static str>>> = Rc::default();
    let (l, finished) = (log.clone(), Rc::new(RefCell::new(false)));
    let done = finished.clone();
    let (window, _) = ProbeWindow::open_probe(cx, size(px(1000.0), px(500.0)), move |_, _| {
        let click = |name: &'static str| {
            let l = l.clone();
            move |_: &_, _: &mut _, _: &mut _| l.borrow_mut().push(name)
        };
        let running = !*done.borrow();
        div()
            .relative()
            .size_full()
            .child(
                ActionBar::new("selection", "3 selected")
                    .bottom(px(60.0))
                    .divider()
                    .action(
                        Button::new("new-group", "New group from selection")
                            .variant(ButtonVariant::Ghost)
                            .icon(IconName::Plus)
                            .on_click(click("new")),
                    )
                    .action(
                        Button::new("remove", "Remove from group")
                            .variant(ButtonVariant::Ghost)
                            .icon(IconName::Minus)
                            .disabled(true)
                            .on_click(click("remove")),
                    )
                    .action(ui_kit::Divider::vertical())
                    .action(
                        ui_kit::IconButton::new("clear", IconName::Close, "Clear selection")
                            .on_click(click("clear")),
                    ),
            )
            .child(
                div().absolute().bottom_0().left_0().right_0().child(
                    ActivityBar::new("batch", "Batch")
                        .detail("Group 2 · Checking frames…")
                        .fraction(0.45)
                        .value("1 of 3 done")
                        .running(running)
                        .action(
                            Button::new("show", "Show")
                                .size(ButtonSize::Sm)
                                .on_click(click("show")),
                        )
                        .action(
                            Button::new("cancel", "Cancel")
                                .variant(ButtonVariant::Ghost)
                                .size(ButtonSize::Sm)
                                .on_click(click("cancel")),
                        ),
                ),
            )
            .into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        // The action bar: label, centred, 60 px above the bottom.
        assert_eq!(
            window.find(ProbeWindow::at("selection", "label")).label(),
            Some("3 selected")
        );
        let bar = window.find("selection").bounds();
        let centre = (bar.left() + bar.right()) / 2.0;
        assert!(
            (f32::from(centre) - 500.0).abs() < 1.0,
            "centred, got {centre:?}"
        );
        assert!(
            (f32::from(bar.bottom()) - 440.0).abs() < 1.0,
            "60 px above the bottom, got {:?}",
            bar.bottom()
        );
        assert_eq!(window.find("remove").disabled(), Some(true));
        assert_eq!(window.find("clear").label(), Some("Clear selection"));

        // The activity bar: 44 px, full width, with title, detail, progress and value.
        let strip = window.find("batch").bounds();
        assert_eq!(
            (strip.size.width, strip.size.height),
            (px(1000.0), px(44.0))
        );
        assert_eq!(
            window.find(ProbeWindow::at("batch", "state")).label(),
            Some("Running")
        );
        assert_eq!(
            window.find(ProbeWindow::at("batch", "title")).label(),
            Some("Batch")
        );
        assert_eq!(
            window.find(ProbeWindow::at("batch", "detail")).label(),
            Some("Group 2 · Checking frames…")
        );
        assert_eq!(
            window.find(ProbeWindow::at("batch", "value")).label(),
            Some("1 of 3 done")
        );
        let track = window
            .find(nested("batch", "progress", "track"))
            .bounds()
            .size
            .width;
        let fill = window
            .find(nested("batch", "progress", "fill"))
            .bounds()
            .size
            .width;
        assert!(track >= px(120.0), "the bar keeps 120 px at least");
        assert!(
            (f32::from(fill) - 0.45 * f32::from(track)).abs() < 0.5,
            "45% filled"
        );

        // Gestures.
        window.click("new-group", cx);
        window.click("remove", cx);
        window.click("clear", cx);
        window.click("show", cx);
        window.click("cancel", cx);
    })
    .unwrap();
    assert_eq!(*log.borrow(), vec!["new", "clear", "show", "cancel"]);

    // Finished: the spinner gives way to a finished mark.
    *finished.borrow_mut() = true;
    cx.update_window(window, |_, window, cx| {
        window.refresh();
        window.render_frame(cx);
        assert_eq!(
            window.find(ProbeWindow::at("batch", "state")).label(),
            Some("Finished")
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn drag_preview_stacks_three_images(cx: &mut TestAppContext) {
    // Offset and dimmed, not tilted: right and up by 6 / 4 and 12 / 9.
    assert_eq!(GHOST_OFFSETS, [(0.0, 0.0), (6.0, -4.0), (12.0, -9.0)]);
    assert_eq!(GHOST_OPACITY, [1.0, 0.9, 0.75]);

    cx.update(|cx| ui_kit::init(cx, Mode::Dark));
    let (window, _) = ProbeWindow::open_probe(cx, size(px(600.0), px(300.0)), move |_, _| {
        div()
            .flex()
            .gap_8()
            .p_8()
            .child(DragPreview::new("three", 3, "Move 3 frames to Group 4"))
            .child(DragPreview::new("one", 1, "Move 1 frame to Group 4"))
            .child(DragPreview::new("many", 25, "Move 25 frames to Group 4"))
            .into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        // Three items: three layers of 132 x 88, each offset from the front one.
        let front = window.find(ProbeWindow::at("three", "layer-0")).bounds();
        assert_eq!((front.size.width, front.size.height), (px(132.0), px(88.0)));
        for (i, (dx, dy)) in GHOST_OFFSETS.iter().enumerate().skip(1) {
            let b = window
                .find(ProbeWindow::at(
                    "three",
                    ["layer-0", "layer-1", "layer-2"][i],
                ))
                .bounds();
            assert_eq!(b.size, front.size, "layer {i} has the same size");
            assert_eq!(b.left() - front.left(), px(*dx), "layer {i} dx");
            assert_eq!(b.top() - front.top(), px(*dy), "layer {i} dy");
        }
        assert_eq!(
            window.find(ProbeWindow::at("three", "count")).label(),
            Some("3")
        );
        assert_eq!(
            window.find(ProbeWindow::at("three", "caption")).label(),
            Some("Move 3 frames to Group 4")
        );
        // The badge sits on the top right corner, 24 px high.
        let badge = window.find(ProbeWindow::at("three", "count")).bounds();
        assert_eq!(badge.size.height, px(24.0));
        assert_eq!(badge.top() - front.top(), px(-10.0));
        assert_eq!(badge.right() - front.right(), px(16.0));
        // The caption sits under the stack.
        assert!(
            window
                .find(ProbeWindow::at("three", "caption"))
                .bounds()
                .top()
                > front.bottom()
        );

        // One item draws one layer; many items still draw three, and the badge says how many.
        assert!(window.try_find(ProbeWindow::at("one", "layer-1")).is_none());
        assert!(
            window
                .try_find(ProbeWindow::at("many", "layer-3"))
                .is_none()
        );
        assert!(
            window
                .try_find(ProbeWindow::at("many", "layer-2"))
                .is_some()
        );
        assert_eq!(
            window.find(ProbeWindow::at("many", "count")).label(),
            Some("25")
        );
    })
    .unwrap();
}
