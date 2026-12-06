//! CMP AC 2: hovering an element shows the inverted `Tooltip` with its title
//! and body (`Components.dc.html` "Error tooltip"), in the tooltip colours.

use std::time::Duration;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, TestAppContext, TestSupportExt as _, div, px,
    size,
};
use ui_kit::Tooltip;
use ui_kit::components::tooltip::{TOOLTIP_BODY_ID, TOOLTIP_TITLE_ID};
use ui_kit::theme::Mode;
use ui_kit_fixtures::{ColourCode, ProbeWindow};

/// A tooltip is hidden until hovered, then shows its title and body; a text-only tooltip has no
/// title.
#[gpui_kit::test]
fn tooltip_shows_title_and_body(cx: &mut TestAppContext) {
    cx.update(|cx| ui_kit::Theme::install(cx, Mode::Dark));
    let (window, _) = ProbeWindow::open_probe(cx, size(px(500.0), px(300.0)), |_, _| {
        div()
            .child(
                div()
                    .id("broken")
                    .test_support()
                    .size(px(60.0))
                    .tooltip(|window, cx| {
                        Tooltip::titled(
                            "Couldn't decode DSC04819.ARW",
                            "Unexpected end of data. The file may be truncated.",
                        )
                        .build(window, cx)
                    }),
            )
            .child(
                div()
                    .id("plain")
                    .test_support()
                    .size(px(60.0))
                    .tooltip(|window, cx| Tooltip::text("Up one folder").build(window, cx)),
            )
            .into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(
            window.try_find(TOOLTIP_TITLE_ID).is_none(),
            "hidden until hovered"
        );
        window.hover("broken", cx);
    })
    .unwrap();
    cx.executor().advance_clock(Duration::from_millis(900));
    cx.run_until_parked();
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
        window.hover("plain", cx);
    })
    .unwrap();
    cx.executor().advance_clock(Duration::from_millis(900));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find(TOOLTIP_BODY_ID).label(), Some("Up one folder"));
        assert!(
            window.try_find(TOOLTIP_TITLE_ID).is_none(),
            "a text-only tooltip has no title"
        );
    })
    .unwrap();
}

/// The tooltip is inverted: its surface and ink are the palette's tooltip tokens.
#[test]
fn tooltip_tokens_are_inverted_in_both_themes() {
    use ui_kit::theme::Palette;
    let (dark, light) = (Palette::dark(), Palette::light());
    assert_eq!(
        (
            ColourCode::of(dark.tooltip),
            ColourCode::of(dark.tooltip_text)
        ),
        ("#EDEFF2".into(), "#111317".into())
    );
    assert_eq!(
        (
            ColourCode::of(light.tooltip),
            ColourCode::of(light.tooltip_text)
        ),
        ("#1B1D22".into(), "#F2F3F5".into())
    );
}
