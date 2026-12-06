//! CMP AC 3, 10: `Checkbox` and `Switch` draw the states of `Components.dc.html`
//! "Controls" (checkbox off and on, switch on and off), report them to the
//! accessibility tree, and a disabled one ignores clicks (35% and 40%).

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, IntoElement, ParentElement as _, Styled as _, TestAppContext, div, px, size,
};
use ui_kit::components::toggle::{CHECKBOX_DISABLED_OPACITY, SWITCH_DISABLED_OPACITY};
use ui_kit::theme::Mode;
use ui_kit::{Checkbox, Switch};
use ui_kit_fixtures::ProbeWindow;

/// A row of checkboxes and switches, enabled and disabled.
struct ToggleRow;

impl ToggleRow {
    /// The change handler of the control `id`: it pushes `(id, next)` on `log`.
    fn handler(
        id: &'static str,
        log: &Rc<RefCell<Vec<(&'static str, bool)>>>,
    ) -> impl Fn(bool, &gpui_kit::ClickEvent, &mut gpui_kit::Window, &mut gpui_kit::App) + 'static
    {
        let log = log.clone();
        move |next: bool, _: &_, _: &mut _, _: &mut _| log.borrow_mut().push((id, next))
    }

    /// Three checkboxes and three switches, each in a different state, wired to `log`.
    fn element(log: &Rc<RefCell<Vec<(&'static str, bool)>>>) -> gpui_kit::AnyElement {
        div()
            .flex()
            .items_start()
            .gap_2()
            .child(Checkbox::new("cb-off").on_change(Self::handler("cb-off", log)))
            .child(
                Checkbox::new("cb-on")
                    .checked(true)
                    .label("Checked")
                    .on_change(Self::handler("cb-on", log)),
            )
            .child(
                Checkbox::new("cb-disabled")
                    .disabled(true)
                    .on_change(Self::handler("cb-disabled", log)),
            )
            .child(
                Switch::new("sw-on")
                    .checked(true)
                    .accessibility_label("Switch on")
                    .on_change(Self::handler("sw-on", log)),
            )
            .child(
                Switch::new("sw-off")
                    .accessibility_label("Switch off")
                    .on_change(Self::handler("sw-off", log)),
            )
            .child(
                Switch::new("sw-disabled")
                    .accessibility_label("Use frame")
                    .disabled(true)
                    .on_change(Self::handler("sw-disabled", log)),
            )
            .into_any_element()
    }
}

/// Checkboxes and switches report their checked and disabled state, keep their geometry, and
/// each enabled one reports its next value on click while a disabled one stays silent.
#[gpui_kit::test]
fn checkbox_and_switch_states(cx: &mut TestAppContext) {
    cx.update(|cx| ui_kit::Theme::install(cx, Mode::Dark));
    // The next value every enabled control reports, by id; a disabled control
    // must never appear here.
    let calls: Rc<RefCell<Vec<(&'static str, bool)>>> = Rc::default();
    let log = calls.clone();
    let (window, _) = ProbeWindow::open_probe(cx, size(px(600.0), px(120.0)), move |_, _| {
        ToggleRow::element(&log)
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        // Accessibility state.
        assert_eq!(window.find("cb-off").checked(), Some(false));
        assert_eq!(window.find("cb-on").checked(), Some(true));
        assert_eq!(window.find("cb-on").label(), Some("Checked"));
        assert_eq!(window.find("sw-on").checked(), Some(true));
        assert_eq!(window.find("sw-off").checked(), Some(false));
        assert_eq!(window.find("sw-on").label(), Some("Switch on"));
        for id in ["cb-disabled", "sw-disabled"] {
            assert_eq!(window.find(id).disabled(), Some(true), "{id}");
        }
        for id in ["cb-off", "cb-on", "sw-on", "sw-off"] {
            assert_ne!(window.find(id).disabled(), Some(true), "{id}");
        }
        // Geometry: an 18 px box, a 32 x 18 track.
        let checkbox_size = window.find("cb-off").bounds().size;
        assert_eq!(
            (checkbox_size.width, checkbox_size.height),
            (px(18.0), px(18.0))
        );
        let switch_size = window.find("sw-off").bounds().size;
        assert_eq!(
            (switch_size.width, switch_size.height),
            (px(32.0), px(18.0))
        );
        assert_eq!(
            (CHECKBOX_DISABLED_OPACITY, SWITCH_DISABLED_OPACITY),
            (0.35, 0.40)
        );

        // Gestures: each click reports the next value; a disabled one is silent.
        for id in [
            "cb-off",
            "cb-on",
            "cb-disabled",
            "sw-on",
            "sw-off",
            "sw-disabled",
        ] {
            window.click(id, cx);
        }
    })
    .unwrap();
    assert_eq!(
        *calls.borrow(),
        vec![
            ("cb-off", true),
            ("cb-on", false),
            ("sw-on", false),
            ("sw-off", true)
        ]
    );
}
