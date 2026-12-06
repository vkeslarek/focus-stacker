//! CMP AC 5: `ImageTile` draws the seven states of `Components.dc.html`
//! "Thumbnail tile" (loading, ready, hover, selected, decode error with its
//! tooltip, being dragged, locked), and `ActionTile` is the clickable folder
//! tile of `Main.dc.html`.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, IntoElement, ParentElement as _, Styled as _, TestAppContext, div, px, size,
};
use ui_kit::components::image_tile::{DRAGGING_OPACITY, LOCKED_OPACITY};
use ui_kit::components::tooltip::{TOOLTIP_BODY_ID, TOOLTIP_TITLE_ID};
use ui_kit::theme::Mode;
use ui_kit::{ActionTile, IconName, ImageTile, TileState};
use ui_kit_fixtures::ProbeWindow;

/// The row of image tiles in each state, drawn side by side.
struct TileRow;

impl TileRow {
    /// One 140 px cell per state: loading, ready, hover, selected, error, dragging and locked.
    /// Every tile pushes its id on `log` when clicked.
    fn element(log: &Rc<RefCell<Vec<&'static str>>>) -> gpui_kit::AnyElement {
        let tile = |id: &'static str| {
            let log = log.clone();
            ImageTile::new(id, "DSC04815.ARW").on_click(move |_, _, _| log.borrow_mut().push(id))
        };
        let cell = |image_tile: ImageTile| div().w(px(140.0)).child(image_tile);
        div()
            .flex()
            .gap_3()
            .child(cell(tile("loading").state(TileState::Loading)))
            .child(cell(tile("ready")))
            .child(cell(tile("hover")))
            .child(cell(tile("selected").selected(true)))
            .child(cell(tile("error").state(TileState::Error {
                badge: "Can't decode".into(),
                title: "Couldn't decode DSC04819.ARW".into(),
                message: "Unexpected end of data. The file may be truncated.".into(),
            })))
            .child(cell(tile("dragging").dragging(true)))
            .child(cell(tile("locked").disabled(true)))
            .into_any_element()
    }
}

/// A tile dims when dragged or locked, draws its image area at 3:2, and shows its state: skeleton,
/// caption, check, error badge and tooltip. Only unlocked tiles report clicks.
#[gpui_kit::test]
fn image_tile_states(cx: &mut TestAppContext) {
    // Dimming: the source of a drag at 38%, a locked tile at 50%.
    assert_eq!((DRAGGING_OPACITY, LOCKED_OPACITY), (0.38, 0.5));
    assert_eq!(ImageTile::opacity(false, false), 1.0);
    assert_eq!(ImageTile::opacity(true, false), 0.38);
    assert_eq!(ImageTile::opacity(false, true), 0.5);

    cx.update(|cx| ui_kit::Theme::install(cx, Mode::Dark));
    let clicks: Rc<RefCell<Vec<&'static str>>> = Rc::default();
    let log = clicks.clone();
    let (window, _) = ProbeWindow::open_probe(cx, size(px(1200.0), px(240.0)), move |_, _| {
        TileRow::element(&log)
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        // The image area is 3:2 inside the 4 px padding and 1 px edge of a 140 px tile.
        for id in ["ready", "selected", "error", "loading"] {
            let area = window.find(ProbeWindow::at(id, "image")).bounds().size;
            assert_eq!(area.width, px(130.0), "{id} image width");
            let ratio = f32::from(area.width) / f32::from(area.height);
            assert!((ratio - 1.5).abs() < 0.01, "{id} image ratio {ratio}");
        }
        // Loading: a skeleton line, no caption.
        assert_eq!(
            window.find(ProbeWindow::at("loading", "skeleton")).label(),
            Some("Loading")
        );
        assert!(
            window
                .try_find(ProbeWindow::at("loading", "caption"))
                .is_none()
        );
        // Ready: the caption in mono, no check, no badge.
        assert_eq!(
            window.find(ProbeWindow::at("ready", "caption")).label(),
            Some("DSC04815.ARW")
        );
        assert!(window.try_find(ProbeWindow::at("ready", "check")).is_none());
        assert!(window.try_find(ProbeWindow::at("ready", "badge")).is_none());
        assert!(
            window
                .try_find(ProbeWindow::at("ready", "skeleton"))
                .is_none()
        );
        // Selected: reported selected, with a 20 px check.
        assert_eq!(window.find("selected").selected(), Some(true));
        assert_ne!(window.find("ready").selected(), Some(true));
        let check = window
            .find(ProbeWindow::at("selected", "check"))
            .bounds()
            .size;
        assert_eq!((check.width, check.height), (px(20.0), px(20.0)));
        // Error: the badge names the failure.
        assert_eq!(
            window.find(ProbeWindow::at("error", "badge")).label(),
            Some("Can't decode")
        );
        // Locked: reported disabled; the rest are not.
        assert_eq!(window.find("locked").disabled(), Some(true));
        assert_ne!(window.find("ready").disabled(), Some(true));

        // Hover: a soft fill and no movement.
        let before = window.find("hover").bounds();
        window.hover("hover", cx);
        window.render_frame(cx);
        assert_eq!(
            window.find("hover").bounds(),
            before,
            "hover does not move the tile"
        );

        // Click: every tile but the locked one reports its click.
        for id in ["ready", "selected", "dragging", "locked"] {
            window.click(id, cx);
        }
    })
    .unwrap();
    assert_eq!(*clicks.borrow(), vec!["ready", "selected", "dragging"]);

    // The error tile's tooltip shows the reason on hover.
    cx.update_window(window, |_, window, cx| {
        window.hover("error", cx);
    })
    .unwrap();
    cx.executor().advance_clock(Duration::from_millis(800));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find(TOOLTIP_TITLE_ID).label(),
            Some("Couldn't decode DSC04819.ARW")
        );
        assert_eq!(
            window.find(TOOLTIP_BODY_ID).label(),
            Some("Unexpected end of data. The file may be truncated.")
        );
    })
    .unwrap();
}

/// An action tile is 52 px high with a 32 px icon, its title and its meta line, and reports its
/// click.
#[gpui_kit::test]
fn action_tile_opens(cx: &mut TestAppContext) {
    cx.update(|cx| ui_kit::Theme::install(cx, Mode::Dark));
    let opened: Rc<RefCell<Vec<&'static str>>> = Rc::default();
    let log = opened.clone();
    let (window, _) = ProbeWindow::open_probe(cx, size(px(500.0), px(120.0)), move |_, _| {
        let log = log.clone();
        div()
            .w(px(240.0))
            .child(
                ActionTile::new("folder", IconName::Folder, "Day 2", "93 photos")
                    .on_click(move |_, _, _| log.borrow_mut().push("folder")),
            )
            .into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let tile = window.find("folder");
        assert_eq!(tile.label(), Some("Day 2"));
        assert_eq!(tile.bounds().size.height, px(52.0));
        let icon = window.find(ProbeWindow::at("folder", "icon")).bounds().size;
        assert_eq!((icon.width, icon.height), (px(32.0), px(32.0)));
        assert_eq!(
            window.find(ProbeWindow::at("folder", "title")).label(),
            Some("Day 2")
        );
        assert_eq!(
            window.find(ProbeWindow::at("folder", "meta")).label(),
            Some("93 photos")
        );
        window.click("folder", cx);
    })
    .unwrap();
    assert_eq!(*opened.borrow(), vec!["folder"]);
}
