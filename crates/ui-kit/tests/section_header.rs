//! CMP AC 6: `SectionHeader` draws the six states of `Components.dc.html`
//! "Group header": default, selected, drop target, waiting in the batch,
//! processing in the batch and done.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, IntoElement, ParentElement as _, Styled as _, TestAppContext, div, px, size,
};
use ui_kit::components::HeaderSurface;
use ui_kit::theme::{Mode, Palette, Tone};
use ui_kit::{Button, ButtonSize, ButtonVariant, IconName, SectionHeader};
use ui_kit_fixtures::{ColourHex, ProbeWindow};

#[gpui_kit::test]
fn section_header_states(cx: &mut TestAppContext) {
    // The surface: the panel with a soft line, or the accent wash with a dashed accent line.
    let p = Palette::dark();
    let normal = HeaderSurface::of(false, &p);
    assert_eq!(
        (
            ColourHex::hex(normal.bg),
            ColourHex::hex(normal.line),
            normal.dashed
        ),
        ("#141518".to_string(), "#1E2125".to_string(), false)
    );
    let drop = HeaderSurface::of(true, &p);
    assert_eq!(ColourHex::hex(drop.bg), "#86A4FF");
    assert!((drop.bg.a - 0.13).abs() < 0.001, "the wash is 13%");
    assert!((drop.line.a - 0.6).abs() < 0.001, "the dashed line is 60%");
    assert!(drop.dashed);

    cx.update(|cx| ui_kit::init(cx, Mode::Dark));
    let checks: Rc<RefCell<Vec<(&'static str, bool)>>> = Rc::default();
    let deleted = Rc::new(RefCell::new(0));
    let (c, d) = (checks.clone(), deleted.clone());
    let (window, _) = ProbeWindow::open_probe(cx, size(px(900.0), px(420.0)), move |_, _| {
        let delete = |id: &'static str, d: &Rc<RefCell<i32>>| {
            let d = d.clone();
            Button::new(id, "Delete group")
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::Sm)
                .icon(IconName::Trash)
                .on_click(move |_, _, _| *d.borrow_mut() += 1)
        };
        let log = |name: &'static str| {
            let c = c.clone();
            move |next: bool, _: &_, _: &mut _, _: &mut _| c.borrow_mut().push((name, next))
        };
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                SectionHeader::new("default", "Group 3", "4 frames")
                    .on_check(log("default"))
                    .action(delete("del-default", &d)),
            )
            .child(
                SectionHeader::new("selected", "Group 3", "4 frames")
                    .checked(true)
                    .action(delete("del-selected", &d)),
            )
            .child(
                SectionHeader::new("drop", "Group 4", "26 frames")
                    .drop_hint("Drop to add 3 frames")
                    .action(delete("del-drop", &d)),
            )
            .child(
                SectionHeader::new("waiting", "Group 3", "4 frames")
                    .chip("Queued", Tone::Muted)
                    .note("Locked while stacking")
                    .locked(true)
                    .on_check(log("waiting"))
                    .action(delete("del-waiting", &d)),
            )
            .child(
                SectionHeader::new("processing", "Group 2", "32 frames")
                    .chip("Checking frames", Tone::Accent)
                    .note("Locked while stacking")
                    .locked(true)
                    .action(delete("del-processing", &d)),
            )
            .child(
                SectionHeader::new("done", "Group 1", "24 frames")
                    .meta("stacked/Group 1.tif")
                    .chip("Stacked", Tone::Success)
                    .action(delete("del-done", &d)),
            )
            .into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        // Every header is at least 44 px high.
        for id in [
            "default",
            "selected",
            "drop",
            "waiting",
            "processing",
            "done",
        ] {
            assert!(window.find(id).bounds().size.height >= px(44.0), "{id}");
        }
        // Default: title, count, an unchecked box named for the group, no chip, note or hint.
        assert_eq!(
            window.find(ProbeWindow::at("default", "title")).label(),
            Some("Group 3")
        );
        assert_eq!(
            window.find(ProbeWindow::at("default", "count")).label(),
            Some("4 frames")
        );
        assert_eq!(
            window.find(ProbeWindow::at("default", "checkbox")).label(),
            Some("Select Group 3")
        );
        assert_eq!(
            window
                .find(ProbeWindow::at("default", "checkbox"))
                .checked(),
            Some(false)
        );
        for part in ["chip", "note", "drop-hint", "meta"] {
            assert!(
                window.try_find(ProbeWindow::at("default", part)).is_none(),
                "{part}"
            );
        }
        // Selected: the box is checked.
        assert_eq!(
            window
                .find(ProbeWindow::at("selected", "checkbox"))
                .checked(),
            Some(true)
        );
        // Drop target: the hint names what the drop adds.
        assert_eq!(
            window.find(ProbeWindow::at("drop", "drop-hint")).label(),
            Some("Drop to add 3 frames")
        );
        assert_eq!(
            window.find(ProbeWindow::at("drop", "count")).label(),
            Some("26 frames")
        );
        // Waiting: "Queued" with the lock note, the box disabled.
        assert_eq!(
            window.find(ProbeWindow::at("waiting", "chip")).label(),
            Some("Queued")
        );
        assert_eq!(
            window.find(ProbeWindow::at("waiting", "note")).label(),
            Some("Locked while stacking")
        );
        assert_eq!(
            window
                .find(ProbeWindow::at("waiting", "checkbox"))
                .disabled(),
            Some(true)
        );
        // Processing: "Checking frames", locked.
        assert_eq!(
            window.find(ProbeWindow::at("processing", "chip")).label(),
            Some("Checking frames")
        );
        assert_eq!(
            window.find(ProbeWindow::at("processing", "title")).label(),
            Some("Group 2")
        );
        assert_eq!(
            window
                .find(ProbeWindow::at("processing", "checkbox"))
                .disabled(),
            Some(true)
        );
        // Done: "Stacked", unlocked again: no note, the box enabled.
        assert_eq!(
            window.find(ProbeWindow::at("done", "chip")).label(),
            Some("Stacked")
        );
        assert!(window.try_find(ProbeWindow::at("done", "note")).is_none());
        assert_ne!(
            window.find(ProbeWindow::at("done", "checkbox")).disabled(),
            Some(true)
        );
        assert_eq!(
            window.find(ProbeWindow::at("done", "meta")).label(),
            Some("stacked/Group 1.tif")
        );

        // Gestures: the box flips an open header and not a locked one; the action fires.
        window.click(ProbeWindow::at("default", "checkbox"), cx);
        window.click(ProbeWindow::at("waiting", "checkbox"), cx);
        window.click("del-done", cx);
    })
    .unwrap();
    assert_eq!(
        *checks.borrow(),
        vec![("default", true)],
        "a locked header ignores its checkbox"
    );
    assert_eq!(*deleted.borrow(), 1);
}
