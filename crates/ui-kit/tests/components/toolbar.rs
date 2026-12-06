//! CMP AC 2 and SCRB AC 26: the toolbar keeps its leading and trailing
//! controls at the minimum window width and clips the breadcrumb first; the
//! status bar and the divider draw as the design shows.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, IntoElement, ParentElement as _, Styled as _, TestAppContext, div, px, size,
};
use ui_kit::theme::Mode;
use ui_kit::{
    Breadcrumb, Button, ButtonVariant, Divider, IconButton, IconName, StatusBar, Toolbar,
};
use ui_kit_fixtures::ProbeWindow;

/// The folders of the breadcrumb.
const CRUMBS: [&str; 6] = [
    "Pictures",
    "2026",
    "Spring workshop with the long folder name",
    "Day 2",
    "Macro bench",
    "Group 1 originals",
];

/// The toolbar sheet of the main screen.
struct ToolbarSheet;

impl ToolbarSheet {
    /// The toolbar of the main screen: Up, the breadcrumb, and four actions. A breadcrumb
    /// navigation pushes its index on `clicked`.
    fn bar(clicked: Rc<RefCell<Vec<usize>>>) -> impl IntoElement {
        Toolbar::new("bar")
            .leading(Divider::vertical())
            .leading(IconButton::new("up", IconName::ArrowUp, "Up one folder"))
            .center(
                Breadcrumb::new("path", CRUMBS)
                    .on_navigate(move |index, _, _| clicked.borrow_mut().push(index)),
            )
            .trailing(Button::new("open", "Open folder…"))
            .trailing(Button::new("group", "Group Automatically"))
            .trailing(
                Button::new("go", "Focus stacking")
                    .variant(ButtonVariant::Primary)
                    .badge(3),
            )
            .trailing(IconButton::new("prefs", IconName::Sliders, "Preferences"))
    }
}

/// The bar is 52 px high with every control whole, the breadcrumb is what gives way in a narrow
/// window, a wide window shows the whole path, and the status bar keeps its slots.
#[gpui_kit::test]
fn toolbar_clips_breadcrumb_first(cx: &mut TestAppContext) {
    let at = |root: &'static str, name: &'static str| ProbeWindow::at_shared(root, name);
    cx.update(|cx| ui_kit::Theme::install(cx, Mode::Dark));
    let clicked: Rc<RefCell<Vec<usize>>> = Rc::default();
    let log = clicked.clone();
    let (window, _) = ProbeWindow::open_probe(cx, size(px(1024.0), px(200.0)), move |_, _| {
        div()
            .flex()
            .flex_col()
            .w_full()
            .child(ToolbarSheet::bar(log.clone()))
            .child(
                StatusBar::new("status")
                    .left("12 images")
                    .left("3 selected")
                    .right("Thumbnails"),
            )
            .into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        // The bar is 52 px high and the status bar 28 px.
        assert_eq!(window.find("bar").bounds().size.height, px(52.0));
        assert_eq!(window.find("status").bounds().size.height, px(28.0));
        let width = window.find("bar").bounds().size.width;
        assert_eq!(width, px(1024.0));

        // Every leading and trailing control is whole inside the window.
        for id in ["up", "open", "group", "go", "prefs"] {
            let control_bounds = window.find(id).bounds();
            assert!(
                control_bounds.left() >= px(0.0) && control_bounds.right() <= width,
                "{id} is cut off: {control_bounds:?}"
            );
        }
        // The controls keep their natural width: the buttons are wider than 60 px.
        assert!(window.find("go").bounds().size.width > px(100.0));

        // The breadcrumb is what gave way: the centre ends where the trailing slot starts,
        // and the path inside it runs past the centre's right edge.
        let center = window.find(at("bar", "center")).bounds();
        let trailing = window.find(at("bar", "trailing")).bounds();
        assert!(
            center.right() <= trailing.left(),
            "the centre never overlaps the controls"
        );
        let current = window.find(at("path", "current")).bounds();
        assert!(
            current.right() > center.right(),
            "the last crumb is clipped at 1024 px"
        );
        // The first crumb is still visible.
        let first = window.find(at("path", "crumb-0")).bounds();
        assert!(first.right() <= center.right());
    })
    .unwrap();

    // A wide window shows the whole path.
    cx.simulate_window_resize(window, size(px(2400.0), px(200.0)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let center = window.find(at("bar", "center")).bounds();
        let current = window.find(at("path", "current")).bounds();
        assert!(
            current.right() <= center.right(),
            "nothing is clipped at 2400 px"
        );
        assert_eq!(
            window.find(at("path", "current")).label(),
            Some("Group 1 originals")
        );
        // A crumb before the last navigates by index; the current one is not a button.
        window.click(at("path", "crumb-1"), cx);
        window.click(at("path", "crumb-4"), cx);
        assert!(window.try_find(at("path", "crumb-5")).is_none());
    })
    .unwrap();
    assert_eq!(*clicked.borrow(), vec![1, 4]);

    // Status bar slots and the divider.
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window.find(at("status", "left")).bounds().left()
                < window.find(at("status", "right")).bounds().left()
        );
        let wide = window.find(at("status", "right")).bounds().right();
        assert!(
            wide <= px(2400.0) - px(14.0) + px(0.5),
            "the right slot keeps 14 px of padding"
        );
    })
    .unwrap();
}
