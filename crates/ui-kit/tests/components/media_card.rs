//! CMP AC 8 and edge case 1: `MediaCard` draws the three states of
//! `Components.dc.html` "Frame card with toggle": on, switched off by hand
//! (thumbnail at 38%), and can't decode (dashed placeholder, "Can't decode",
//! switch off and disabled); a card whose image is missing shows a skeleton.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, IntoElement, ParentElement as _, Styled as _, TestAppContext, div, px, size,
};
use ui_kit::components::media_card::OFF_THUMBNAIL_OPACITY;
use ui_kit::theme::Mode;
use ui_kit::theme::Tone;
use ui_kit::{ImageTile, ListRow, MediaCard};
use ui_kit_fixtures::ProbeWindow;

/// A media card dims its thumbnail unless it is on or still loading, shows its index, name and
/// switch, flags a broken image, and reports the next value when its switch is clicked.
#[gpui_kit::test]
fn media_card_states(cx: &mut TestAppContext) {
    assert_eq!(OFF_THUMBNAIL_OPACITY, 0.38);
    assert_eq!(MediaCard::thumbnail_opacity(true, false), 1.0);
    assert_eq!(MediaCard::thumbnail_opacity(false, false), 0.38);
    assert_eq!(MediaCard::thumbnail_opacity(false, true), 1.0);

    cx.update(|cx| ui_kit::Theme::install(cx, Mode::Dark));
    let toggles: Rc<RefCell<Vec<(&'static str, bool)>>> = Rc::default();
    let log = toggles.clone();
    let (window, _) = ProbeWindow::open_probe(cx, size(px(600.0), px(200.0)), move |_, _| {
        let card = |id: &'static str, name: &'static str, index: usize| {
            let log = log.clone();
            MediaCard::new(id, name, index)
                .on_toggle(move |next, _, _, _| log.borrow_mut().push((id, next)))
        };
        div()
            .flex()
            .gap_3()
            .child(card("on", "DSC04817", 6).on(true))
            .child(card("off", "DSC04818", 7).on(false))
            .child(card("broken", "DSC04819", 8).on(false).broken(true))
            .into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        for (id, name, index) in [
            ("on", "DSC04817", "#06"),
            ("off", "DSC04818", "#07"),
            ("broken", "DSC04819", "#08"),
        ] {
            let card = window.find(id).bounds().size;
            assert_eq!(card.width, px(124.0), "{id} width");
            let thumbnail = window.find(ProbeWindow::at(id, "thumb")).bounds().size;
            assert_eq!(thumbnail.height, px(80.0), "{id} image height");
            assert_eq!(
                window.find(ProbeWindow::at(id, "index")).label(),
                Some(index)
            );
            assert_eq!(window.find(ProbeWindow::at(id, "name")).label(), Some(name));
            assert_eq!(
                window.find(ProbeWindow::at(id, "switch")).label(),
                Some(format!("Use {name}").as_str())
            );
        }
        // On: switch on. Off by hand: switch off, still usable.
        assert_eq!(
            window.find(ProbeWindow::at("on", "switch")).checked(),
            Some(true)
        );
        assert_eq!(
            window.find(ProbeWindow::at("off", "switch")).checked(),
            Some(false)
        );
        assert_ne!(
            window.find(ProbeWindow::at("off", "switch")).disabled(),
            Some(true)
        );
        assert!(window.try_find(ProbeWindow::at("on", "note")).is_none());
        // Can't decode: the danger line, the switch off and disabled.
        assert_eq!(
            window.find(ProbeWindow::at("broken", "note")).label(),
            Some("Can't decode")
        );
        assert_eq!(
            window.find(ProbeWindow::at("broken", "switch")).checked(),
            Some(false)
        );
        assert_eq!(
            window.find(ProbeWindow::at("broken", "switch")).disabled(),
            Some(true)
        );
        // The placeholder is not a skeleton.
        assert!(
            window
                .try_find(ProbeWindow::at("broken", "skeleton"))
                .is_none()
        );

        // The switch flips the card: each enabled one reports its next value.
        window.click(ProbeWindow::at("on", "switch"), cx);
        window.click(ProbeWindow::at("off", "switch"), cx);
        window.click(ProbeWindow::at("broken", "switch"), cx);
    })
    .unwrap();
    assert_eq!(*toggles.borrow(), vec![("on", false), ("off", true)]);
}

/// A card, a tile and a processing row whose image is missing draw a skeleton labelled Loading.
#[gpui_kit::test]
fn missing_image_shows_skeleton(cx: &mut TestAppContext) {
    cx.update(|cx| ui_kit::Theme::install(cx, Mode::Dark));
    let (window, _) = ProbeWindow::open_probe(cx, size(px(300.0), px(400.0)), |_, _| {
        div()
            .child(MediaCard::new("pending", "DSC04820", 9))
            .child(
                div()
                    .w(px(140.0))
                    .child(ImageTile::new("tile", "DSC04821.ARW")),
            )
            .child(ListRow::new("run", "Group 1", "Queued", Tone::Muted).subtitle("4 frames in"))
            .into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let skeleton = window.find(ProbeWindow::at("pending", "skeleton"));
        assert_eq!(skeleton.label(), Some("Loading"));
        assert_eq!(skeleton.bounds().size.height, px(80.0));
        // The card is still complete: name, index and a usable switch.
        assert_eq!(
            window.find(ProbeWindow::at("pending", "name")).label(),
            Some("DSC04820")
        );
        assert_eq!(
            window.find(ProbeWindow::at("pending", "switch")).checked(),
            Some(true)
        );

        // Edge case 1 names three slots: a tile and a processing row show it too.
        let tile = window.find(ProbeWindow::at("tile", "image-skeleton"));
        assert_eq!(tile.label(), Some("Loading"));
        assert!(tile.bounds().size.width > px(0.0) && tile.bounds().size.height > px(0.0));
        let row = window.find(ProbeWindow::at("run", "skeleton"));
        assert_eq!(row.label(), Some("Loading"));
        assert_eq!(row.bounds().size.width, px(64.0));
        assert_eq!(row.bounds().size.height, px(42.0));
    })
    .unwrap();
}
