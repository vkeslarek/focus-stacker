//! CMP AC 2: `Card` (default and danger outline), `Callout` (info and
//! progress, with an action), `Alert` and `EmptyState` draw the panels and
//! notices of `Main.dc.html` (grouping and loading cards, empty folder).

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, IntoElement, ParentElement as _, Styled as _, TestAppContext, div, px, size,
};

use ui_kit::theme::{Mode, Palette, Tone};
use ui_kit::{Alert, Button, ButtonVariant, Callout, Card, EmptyState, IconName};
use ui_kit_fixtures::{ColourCode, ProbeWindow};

/// The panels and notices of the card sheet, drawn in one column.
struct CardColumn;

impl CardColumn {
    /// The column: two cards, a callout with progress and a Stop action, a plain callout, an
    /// alert, and an empty state with an Open action. The actions count their clicks in
    /// `stopped` and `opened`.
    fn element(stopped: &Rc<Cell<i32>>, opened: &Rc<Cell<i32>>) -> gpui_kit::AnyElement {
        let (stopped, opened) = (stopped.clone(), opened.clone());
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(Card::new("plain").child("Panel"))
            .child(Card::new("failed").outline(Tone::Danger).child("Failed"))
            .child(
                Callout::new("grouping", IconName::Layers, "Grouping 93 photos…")
                    .body("Comparing capture times and framing.")
                    .progress(0.46, "46%")
                    .action(
                        Button::new("stop", "Stop")
                            .on_click(move |_, _, _| stopped.set(stopped.get() + 1)),
                    ),
            )
            .child(Callout::new("info", IconName::Folder, "Loading previews").body("Please wait."))
            .child(Alert::new(
                "error",
                "Can't open folder",
                "Permission denied.",
            ))
            .child(
                EmptyState::new(
                    "empty",
                    IconName::ImageFrame,
                    "No images in this folder",
                    "Open the subfolder above, or choose another folder.",
                )
                .action(
                    Button::new("open", "Open folder…")
                        .variant(ButtonVariant::Primary)
                        .on_click(move |_, _, _| opened.set(opened.get() + 1)),
                ),
            )
            .into_any_element()
    }
}

/// Card borders, the callout with progress, the alert and the empty state draw the sizes and
/// texts of the sheet, and their actions work by click.
#[gpui_kit::test]
fn card_callout_alert_empty_state(cx: &mut TestAppContext) {
    // Card borders: the soft line, and the danger line for a failed panel.
    let palette = Palette::dark();
    assert_eq!(
        ColourCode::of(Card::border_color(None, &palette)),
        "#1E2125"
    );
    assert_eq!(
        ColourCode::of(Card::border_color(Some(Tone::Danger), &palette)),
        "#F47A73"
    );
    assert_ne!(
        Card::border_color(Some(Tone::Danger), &palette),
        Card::border_color(None, &palette)
    );

    cx.update(|cx| ui_kit::Theme::install(cx, Mode::Dark));
    let stopped = Rc::new(Cell::new(0));
    let opened = Rc::new(Cell::new(0));
    let (stopped_clone, opened_clone) = (stopped.clone(), opened.clone());
    let (window, _) = ProbeWindow::open_probe(cx, size(px(900.0), px(900.0)), move |_, _| {
        CardColumn::element(&stopped_clone, &opened_clone)
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("plain").visible());
        assert!(window.find("failed").visible());

        // Callout with progress: icon tile 36 px, title, value, bar at 46%.
        let tile = window
            .find(ProbeWindow::at("grouping", "icon"))
            .bounds()
            .size;
        assert_eq!((tile.width, tile.height), (px(36.0), px(36.0)));
        assert_eq!(
            window.find(ProbeWindow::at("grouping", "title")).label(),
            Some("Grouping 93 photos…")
        );
        assert_eq!(
            window.find(ProbeWindow::at("grouping", "value")).label(),
            Some("46%")
        );
        assert_eq!(
            window.find(ProbeWindow::at("grouping", "body")).label(),
            Some("Comparing capture times and framing.")
        );
        let track = window
            .find((ProbeWindow::at("grouping", "progress"), "track"))
            .bounds()
            .size;
        let fill = window
            .find((ProbeWindow::at("grouping", "progress"), "fill"))
            .bounds()
            .size;
        assert_eq!(track.height, px(4.0));
        assert!((f32::from(fill.width) / f32::from(track.width) - 0.46).abs() < 0.01);
        // A callout without progress draws no bar.
        assert!(
            window
                .try_find((ProbeWindow::at("info", "progress"), "track"))
                .is_none()
        );
        assert!(window.try_find(ProbeWindow::at("info", "value")).is_none());

        // Alert: title as label, message as description.
        assert_eq!(window.find("error").label(), Some("Can't open folder"));
        assert_eq!(
            window.find("error").description(),
            Some("Permission denied.")
        );

        // Empty state: 64 px icon circle, title, body.
        let icon = window.find(ProbeWindow::at("empty", "icon")).bounds().size;
        assert_eq!((icon.width, icon.height), (px(64.0), px(64.0)));
        assert_eq!(
            window.find(ProbeWindow::at("empty", "title")).label(),
            Some("No images in this folder")
        );
        assert!(
            window
                .find(ProbeWindow::at("empty", "body"))
                .bounds()
                .size
                .width
                <= px(380.0)
        );

        // The actions work by click.
        window.click("stop", cx);
        window.click("open", cx);
    })
    .unwrap();
    assert_eq!((stopped.get(), opened.get()), (1, 1));
}
