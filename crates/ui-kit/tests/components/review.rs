//! CMP AC 9: `Disclosure` with its `ReviewRow` list draws the three states of
//! `Components.dc.html` "Frames left out" panel: collapsed; expanded with one
//! change ("Changes ready.", the action enabled, the changed label in the
//! accent); and busy (switches disabled, "Re-fusing…").

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, IntoElement, ParentElement as _, Styled as _, TestAppContext, div, px, size,
};
use ui_kit::components::toggle_label_color;
use ui_kit::theme::{Mode, Palette, Tone};
use ui_kit::{Button, ButtonSize, ButtonVariant, Disclosure, ReviewRow};
use ui_kit_fixtures::{ColourHex, ProbeWindow};

/// The three "Frames left out" sections of the review sheet: collapsed, changed and busy.
struct LeftOutSections;

impl LeftOutSections {
    /// Two review rows, an excluded one and a suspect one, with ids prefixed by `prefix`. `busy`
    /// disables them. Their toggles push `("a" or "b", next)` on `log`.
    fn rows(
        prefix: &'static str,
        busy: bool,
        log: &Rc<RefCell<Vec<(&'static str, bool)>>>,
    ) -> impl IntoElement {
        let first_log = log.clone();
        let second_log = log.clone();
        div()
            .child(
                ReviewRow::new(
                    (prefix.to_string() + "-a").leak() as &'static str,
                    "DSC04816.ARW",
                    "Excluded",
                    Tone::Danger,
                )
                .subtitle("#05")
                .reason("Too much movement between frames")
                .detail("shift 14.2 px · overlap 61%")
                .toggle_label("Use in fusion", true)
                .on(true)
                .disabled(busy)
                .first(true)
                .on_toggle(move |next, _, _, _| first_log.borrow_mut().push(("a", next))),
            )
            .child(
                ReviewRow::new(
                    (prefix.to_string() + "-b").leak() as &'static str,
                    "DSC04820.ARW",
                    "Suspect",
                    Tone::Warning,
                )
                .subtitle("#09")
                .reason("Sharpness differs from its neighbours")
                .warning("Used in the fusion. Check this area in the result.")
                .detail("sharpness 0.41 · expected 0.78")
                .toggle_label("Used", false)
                .on(true)
                .disabled(busy)
                .on_toggle(move |next, _, _, _| second_log.borrow_mut().push(("b", next))),
            )
    }

    /// The column of the three sections. A click on the first one pushes its next state on
    /// `opened`; a toggle pushes on `log`; the Re-fuse button adds one to `refused`.
    fn element(
        log: &Rc<RefCell<Vec<(&'static str, bool)>>>,
        opened: &Rc<RefCell<Vec<bool>>>,
        refused: &Rc<RefCell<i32>>,
    ) -> gpui_kit::AnyElement {
        let (opened, refused) = (opened.clone(), refused.clone());
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                Disclosure::new("normal", "Frames left out")
                    .trailing("2 excluded · 1 suspect")
                    .body(Self::rows("n", false, log))
                    .on_toggle(move |next, _, _, _| opened.borrow_mut().push(next)),
            )
            .child(
                Disclosure::new("changed", "Frames left out")
                    .expanded(true)
                    .body(Self::rows("c", false, log))
                    .footer(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child("Changes ready.")
                            .child(
                                Button::new("go", "Re-fuse group")
                                    .variant(ButtonVariant::Primary)
                                    .size(ButtonSize::Sm)
                                    .on_click(move |_, _, _| *refused.borrow_mut() += 1),
                            ),
                    ),
            )
            .child(
                Disclosure::new("busy", "Frames left out")
                    .expanded(true)
                    .body(Self::rows("b", true, log))
                    .footer(
                        Button::new("busy-go", "Re-fusing…")
                            .variant(ButtonVariant::Primary)
                            .size(ButtonSize::Sm)
                            .disabled(true),
                    ),
            )
            .into_any_element()
    }
}

/// The state the three sections write to: toggles, opened states and Re-fuse clicks.
struct SectionLog {
    log: Rc<RefCell<Vec<(&'static str, bool)>>>,
    opened: Rc<RefCell<Vec<bool>>>,
    refused: Rc<RefCell<i32>>,
}

impl SectionLog {
    /// An empty log.
    fn new() -> SectionLog {
        SectionLog {
            log: Rc::default(),
            opened: Rc::default(),
            refused: Rc::new(RefCell::new(0)),
        }
    }

    /// Opens the window that draws the three sections.
    fn open(&self, cx: &mut TestAppContext) -> gpui_kit::AnyWindowHandle {
        cx.update(|cx| ui_kit::Theme::install(cx, Mode::Dark));
        let (log_clone, opened_clone, refused_clone) =
            (self.log.clone(), self.opened.clone(), self.refused.clone());
        let (window, _) = ProbeWindow::open_probe(cx, size(px(900.0), px(700.0)), move |_, _| {
            LeftOutSections::element(&log_clone, &opened_clone, &refused_clone)
        });
        window
    }
}

/// A collapsed section draws no panel, an expanded one shows its rows and footer, and the changed
/// label is drawn in the accent.
#[gpui_kit::test]
fn disclosure_review_row_content(cx: &mut TestAppContext) {
    let palette = Palette::dark();
    assert_eq!(
        ColourHex::hex(toggle_label_color(true, &palette)),
        "#86A4FF"
    );
    assert_eq!(
        ColourHex::hex(toggle_label_color(false, &palette)),
        "#A7ADB6"
    );

    let window = SectionLog::new().open(cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        // Collapsed: the header says so, no panel and no rows.
        assert_eq!(window.find("normal").label(), Some("Frames left out"));
        assert_eq!(window.find("normal").expanded(), Some(false));
        assert!(window.try_find(ProbeWindow::at("normal", "body")).is_none());
        assert!(window.try_find(ProbeWindow::at("n-a", "title")).is_none());
        // Expanded: panel, both rows, footer.
        assert_eq!(window.find("changed").expanded(), Some(true));
        assert!(window.find(ProbeWindow::at("changed", "body")).visible());
        assert!(window.find(ProbeWindow::at("changed", "footer")).visible());
        // Row content.
        assert_eq!(
            window.find(ProbeWindow::at("c-a", "title")).label(),
            Some("DSC04816.ARW")
        );
        assert_eq!(
            window.find(ProbeWindow::at("c-a", "subtitle")).label(),
            Some("#05")
        );
        assert_eq!(
            window.find(ProbeWindow::at("c-a", "badge")).label(),
            Some("Excluded")
        );
        assert_eq!(
            window.find(ProbeWindow::at("c-a", "reason")).label(),
            Some("Too much movement between frames")
        );
        assert_eq!(
            window.find(ProbeWindow::at("c-a", "detail")).label(),
            Some("shift 14.2 px · overlap 61%")
        );
        assert_eq!(
            window.find(ProbeWindow::at("c-a", "toggle-label")).label(),
            Some("Use in fusion")
        );
        assert!(
            window.try_find(ProbeWindow::at("c-a", "warning")).is_none(),
            "only a suspect row warns"
        );
        assert_eq!(
            window.find(ProbeWindow::at("c-b", "badge")).label(),
            Some("Suspect")
        );
        assert_eq!(
            window.find(ProbeWindow::at("c-b", "warning")).label(),
            Some("Used in the fusion. Check this area in the result.")
        );
        assert_eq!(
            window.find(ProbeWindow::at("c-a", "switch")).label(),
            Some("Use DSC04816.ARW")
        );
        assert_eq!(
            window.find(ProbeWindow::at("c-a", "switch")).checked(),
            Some(true)
        );
    })
    .unwrap();
}

/// A busy section disables its switches and its action; the gestures reach their handlers and a
/// busy row ignores clicks.
#[gpui_kit::test]
fn disclosure_review_row_busy_and_clicks(cx: &mut TestAppContext) {
    let sections = SectionLog::new();
    let window = sections.open(cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        // Busy: switches and the action are disabled.
        for id in ["b-a", "b-b"] {
            assert_eq!(
                window.find(ProbeWindow::at(id, "switch")).disabled(),
                Some(true),
                "{id}"
            );
        }
        assert_eq!(window.find("busy-go").label(), Some("Re-fusing…"));
        assert_eq!(window.find("busy-go").disabled(), Some(true));
        assert_ne!(
            window.find("go").disabled(),
            Some(true),
            "Re-fuse is enabled"
        );

        // Gestures.
        window.click("normal", cx);
        window.click(ProbeWindow::at("c-a", "switch"), cx);
        window.click(ProbeWindow::at("b-a", "switch"), cx);
        window.click("go", cx);
    })
    .unwrap();
    assert_eq!(
        *sections.opened.borrow(),
        vec![true],
        "a click opens a collapsed section"
    );
    assert_eq!(
        *sections.log.borrow(),
        vec![("a", false)],
        "a busy row ignores clicks"
    );
    assert_eq!(*sections.refused.borrow(), 1);
}
