//! CMP AC 2 and edge case 5: `Modal` draws the design's chrome (72 px header,
//! 68 px footer) and shrinks to the window minus 24 px on each side; `Dialog`
//! starts with focus on Cancel and Escape acts as Cancel.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext as _, IntoElement, TestAppContext, px, size};
use ui_kit::theme::Mode;
use ui_kit::{Dialog, Modal};
use ui_kit_fixtures::ProbeWindow;

/// The modal of the wizard, with a header, a body and a footer.
struct WizardModal;

impl WizardModal {
    /// The modal as a window content element.
    fn element() -> gpui_kit::AnyElement {
        Modal::new("wiz")
            .label("Focus stacking")
            .header("Header")
            .body("Body")
            .footer("Footer")
            .into_any_element()
    }
}

/// The modal is 1040 x 720 in a roomy window and shrinks to the window minus 24 px each side in a
/// small one.
#[gpui_kit::test]
fn modal_shrinks_to_small_window(cx: &mut TestAppContext) {
    cx.update(|cx| ui_kit::Theme::install(cx, Mode::Dark));
    // A roomy window: the design's 1040 x 720.
    let (big, _) = ProbeWindow::open_probe(cx, size(px(1400.0), px(900.0)), |_, _| {
        WizardModal::element()
    });
    cx.update_window(big, |_, window, cx| {
        window.render_frame(cx);
        let panel = window.find(ProbeWindow::at("wiz", "panel")).bounds().size;
        assert_eq!((panel.width, panel.height), (px(1040.0), px(720.0)));
        assert_eq!(window.find("wiz").label(), Some("Focus stacking"));
        let scrim = window.find("wiz").bounds().size;
        assert_eq!((scrim.width, scrim.height), (px(1400.0), px(900.0)));
        assert_eq!(
            window
                .find(ProbeWindow::at("wiz", "header"))
                .bounds()
                .size
                .height,
            px(72.0)
        );
        assert_eq!(
            window
                .find(ProbeWindow::at("wiz", "footer"))
                .bounds()
                .size
                .height,
            px(68.0)
        );
    })
    .unwrap();
    // 1024 x 700: the window minus 24 px each side, 976 x 652.
    let (small, _) = ProbeWindow::open_probe(cx, size(px(1024.0), px(700.0)), |_, _| {
        WizardModal::element()
    });
    cx.update_window(small, |_, window, cx| {
        window.render_frame(cx);
        let panel = window.find(ProbeWindow::at("wiz", "panel")).bounds();
        assert_eq!(
            (panel.size.width, panel.size.height),
            (px(976.0), px(652.0))
        );
        assert_eq!((panel.origin.x, panel.origin.y), (px(24.0), px(24.0)));
        assert_eq!(
            window
                .find(ProbeWindow::at("wiz", "header"))
                .bounds()
                .size
                .height,
            px(72.0)
        );
        assert_eq!(
            window
                .find(ProbeWindow::at("wiz", "footer"))
                .bounds()
                .size
                .height,
            px(68.0)
        );
    })
    .unwrap();
}

/// A destructive dialog gives the keyboard to Cancel, Escape acts as Cancel and never confirms,
/// and the buttons work by click.
#[gpui_kit::test]
fn dialog_escape_acts_as_cancel(cx: &mut TestAppContext) {
    cx.update(|cx| ui_kit::Theme::install(cx, Mode::Dark));
    let cancelled = Rc::new(Cell::new(0));
    let confirmed = Rc::new(Cell::new(0));
    let (cancelled_clone, confirmed_clone) = (cancelled.clone(), confirmed.clone());
    let cancel_handle = cx.update(|cx| cx.focus_handle());
    let handle = cancel_handle.clone();
    let (window, _) = ProbeWindow::open_probe(cx, size(px(900.0), px(600.0)), move |_, _| {
        let (cancelled_clone, confirmed_clone) = (cancelled_clone.clone(), confirmed_clone.clone());
        Dialog::new(
            "regroup",
            "Regroup this folder?",
            "Your groups will be replaced.",
        )
        .labels("Keep groups", "Regroup")
        .destructive(true)
        .cancel_handle(&handle)
        .on_cancel(move |_, _| cancelled_clone.set(cancelled_clone.get() + 1))
        .on_confirm(move |_, _| confirmed_clone.set(confirmed_clone.get() + 1))
        .into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        // The owner gives the keyboard to Cancel when it opens the dialog.
        cancel_handle.focus(window, cx);
        window.render_frame(cx);
        let panel = window
            .find(ProbeWindow::at("regroup", "panel"))
            .bounds()
            .size;
        assert_eq!(panel.width, px(452.0));
        assert_eq!(
            window.find(ProbeWindow::at("regroup", "cancel")).label(),
            Some("Keep groups")
        );
        assert_eq!(
            window.find(ProbeWindow::at("regroup", "confirm")).label(),
            Some("Regroup")
        );
        // Cancel holds the keyboard.
        assert_eq!(
            window.find(ProbeWindow::at("regroup", "cancel")).focused(),
            Some(true)
        );
        // Escape acts as Cancel and never confirms.
        window.press("escape", cx);
        assert_eq!((cancelled.get(), confirmed.get()), (1, 0));
        // The buttons work by click.
        window.click(ProbeWindow::at("regroup", "confirm"), cx);
        assert_eq!((cancelled.get(), confirmed.get()), (1, 1));
        window.click(ProbeWindow::at("regroup", "cancel"), cx);
        assert_eq!((cancelled.get(), confirmed.get()), (2, 1));
    })
    .unwrap();
}
