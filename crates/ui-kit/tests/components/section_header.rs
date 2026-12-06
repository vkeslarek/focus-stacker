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
use ui_kit_fixtures::{ColourCode, ProbeWindow};

/// The state of the section headers of the sheet: what their checkboxes and delete buttons did.
struct HeaderLog {
    checks: Rc<RefCell<Vec<(&'static str, bool)>>>,
    deleted: Rc<RefCell<i32>>,
}

impl HeaderLog {
    /// An empty log.
    fn new() -> HeaderLog {
        HeaderLog {
            checks: Rc::default(),
            deleted: Rc::new(RefCell::new(0)),
        }
    }

    /// A Delete group button called `id` that counts its clicks in `deleted`.
    fn delete_button(&self, id: &'static str) -> Button {
        let deleted = self.deleted.clone();
        Button::new(id, "Delete group")
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::Small)
            .icon(IconName::Trash)
            .on_click(move |_, _, _| *deleted.borrow_mut() += 1)
    }

    /// The check handler of the header called `name`: it pushes `(name, next)` on `checks`.
    fn check_handler(
        &self,
        name: &'static str,
    ) -> impl Fn(bool, &gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static
    {
        let checks = self.checks.clone();
        move |next: bool, _: &_, _: &mut _, _: &mut _| checks.borrow_mut().push((name, next))
    }

    /// The first three headers: default, selected and drop target.
    fn open_headers(&self) -> (SectionHeader, SectionHeader, SectionHeader) {
        (
            SectionHeader::new("default", "Group 3", "4 frames")
                .on_check(self.check_handler("default"))
                .action(self.delete_button("del-default")),
            SectionHeader::new("selected", "Group 3", "4 frames")
                .checked(true)
                .action(self.delete_button("del-selected")),
            SectionHeader::new("drop", "Group 4", "26 frames")
                .drop_hint("Drop to add 3 frames")
                .action(self.delete_button("del-drop")),
        )
    }

    /// The last three headers: waiting, processing and done.
    fn locked_headers(&self) -> (SectionHeader, SectionHeader, SectionHeader) {
        (
            SectionHeader::new("waiting", "Group 3", "4 frames")
                .chip("Queued", Tone::Muted)
                .note("Locked while stacking")
                .locked(true)
                .on_check(self.check_handler("waiting"))
                .action(self.delete_button("del-waiting")),
            SectionHeader::new("processing", "Group 2", "32 frames")
                .chip("Checking frames", Tone::Accent)
                .note("Locked while stacking")
                .locked(true)
                .action(self.delete_button("del-processing")),
            SectionHeader::new("done", "Group 1", "24 frames")
                .details("stacked/Group 1.tif")
                .chip("Stacked", Tone::Success)
                .action(self.delete_button("del-done")),
        )
    }

    /// The column of the six headers.
    fn element(&self) -> gpui_kit::AnyElement {
        let (default, selected, drop) = self.open_headers();
        let (waiting, processing, done) = self.locked_headers();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(default)
            .child(selected)
            .child(drop)
            .child(waiting)
            .child(processing)
            .child(done)
            .into_any_element()
    }

    /// Opens the window that draws the six headers.
    fn open(&self, cx: &mut TestAppContext) -> gpui_kit::AnyWindowHandle {
        cx.update(|cx| ui_kit::Theme::install(cx, Mode::Dark));
        let log = HeaderLog {
            checks: self.checks.clone(),
            deleted: self.deleted.clone(),
        };
        let (window, _) =
            ProbeWindow::open_probe(cx, size(px(900.0), px(420.0)), move |_, _| log.element());
        window
    }
}

/// The surface of a header: the panel with a soft line, or the accent wash with a dashed accent
/// line.
#[test]
fn section_header_surfaces() {
    let palette = Palette::dark();
    let normal = HeaderSurface::of(false, &palette);
    assert_eq!(
        (
            ColourCode::of(normal.background),
            ColourCode::of(normal.line),
            normal.dashed
        ),
        ("#141518".to_string(), "#1E2125".to_string(), false)
    );
    let drop = HeaderSurface::of(true, &palette);
    assert_eq!(ColourCode::of(drop.background), "#86A4FF");
    assert!((drop.background.a - 0.13).abs() < 0.001, "the wash is 13%");
    assert!((drop.line.a - 0.6).abs() < 0.001, "the dashed line is 60%");
    assert!(drop.dashed);
}

/// Every header is at least 44 px high; the default, selected and drop-target headers show their
/// title, count, checkbox and hint.
#[gpui_kit::test]
fn section_header_default_selected_and_drop_states(cx: &mut TestAppContext) {
    let window = HeaderLog::new().open(cx);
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
    })
    .unwrap();
}

/// The waiting, processing and done headers show their chip, note and lock; the checkbox flips an
/// open header and not a locked one, and the action fires.
#[gpui_kit::test]
fn section_header_locked_states_and_clicks(cx: &mut TestAppContext) {
    let log = HeaderLog::new();
    let window = log.open(cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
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
        *log.checks.borrow(),
        vec![("default", true)],
        "a locked header ignores its checkbox"
    );
    assert_eq!(*log.deleted.borrow(), 1);
}
