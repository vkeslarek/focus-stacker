//! CMP AC 3, 4, 11: `Button` draws the variants of `Components.dc.html`
//! "Controls", `IconButton` is 32 x 32, and a disabled button reports it and
//! ignores clicks.

mod common;

use std::cell::Cell;
use std::rc::Rc;

use common::{hex, open_probe};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, IntoElement, ParentElement as _, Styled as _, TestAppContext, px, size,
};
use ui_kit::theme::{Mode, Palette};
use ui_kit::{Button, ButtonSize, ButtonVariant, IconButton, IconName};

/// Fill, border and text of each variant, as `Components.dc.html` "Controls"
/// draws them in the dark theme.
#[test]
fn button_variant_colours_match_the_controls_sheet() {
    let p = Palette::dark();
    let c = |v: ButtonVariant| v.colors(&p, false);
    // "Focus stacking": #3A62DE, white text.
    assert_eq!(hex(c(ButtonVariant::Primary).bg), "#3A62DE");
    assert_eq!(hex(c(ButtonVariant::Primary).fg), "#FFFFFF");
    // "Open folder…": #1B1D21 with a #272A30 border, #E9EBEE text.
    let secondary = c(ButtonVariant::Secondary);
    assert_eq!(hex(secondary.bg), "#1B1D21");
    assert_eq!(hex(secondary.border), "#272A30");
    assert_eq!(hex(secondary.fg), "#E9EBEE");
    // "Delete group": transparent, #A7ADB6 text.
    let ghost = c(ButtonVariant::Ghost);
    assert_eq!(ghost.bg.a, 0.0);
    assert_eq!(hex(ghost.fg), "#A7ADB6");
    // "Regroup": #C43D36, white text.
    assert_eq!(hex(c(ButtonVariant::Danger).bg), "#C43D36");
    assert_eq!(hex(c(ButtonVariant::Danger).fg), "#FFFFFF");
    // Danger text: transparent with the danger colour.
    assert_eq!(c(ButtonVariant::DangerText).bg.a, 0.0);
    assert_eq!(hex(c(ButtonVariant::DangerText).fg), "#F47A73");
    // "Next" disabled: #23262B, #272A30 border, #7F8690 text.
    let off = ButtonVariant::Primary.colors(&p, true);
    assert_eq!(hex(off.bg), "#23262B");
    assert_eq!(hex(off.border), "#272A30");
    assert_eq!(hex(off.fg), "#7F8690");
}

#[gpui_kit::test]
fn button_draws_each_variant(cx: &mut TestAppContext) {
    cx.update(|cx| ui_kit::init(cx, Mode::Dark));
    let (window, _) = open_probe(cx, size(px(900.0), px(120.0)), |_, _| {
        gpui_kit::div()
            .flex()
            .gap_2()
            .child(
                Button::new("primary", "Focus stacking")
                    .variant(ButtonVariant::Primary)
                    .badge(3),
            )
            .child(Button::new("secondary", "Open folder…").icon(IconName::Folder))
            .child(
                Button::new("ghost", "Delete group")
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::Sm),
            )
            .child(Button::new("danger", "Regroup").variant(ButtonVariant::Danger))
            .child(Button::new("danger-text", "Remove").variant(ButtonVariant::DangerText))
            .child(Button::new("large", "Big").size(ButtonSize::Lg))
            .child(
                Button::new("next", "Next")
                    .variant(ButtonVariant::Primary)
                    .disabled(true),
            )
            .child(
                Button::new("grouping", "Grouping…")
                    .disabled(true)
                    .progress(0.46),
            )
            .into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let height = |id: &'static str| f32::from(window.find(id).bounds().size.height);
        for (id, label, h) in [
            ("primary", "Focus stacking", 32.0),
            ("secondary", "Open folder…", 32.0),
            ("ghost", "Delete group", 28.0),
            ("danger", "Regroup", 32.0),
            ("danger-text", "Remove", 32.0),
            ("large", "Big", 34.0),
            ("next", "Next", 32.0),
            ("grouping", "Grouping…", 32.0),
        ] {
            let el = window.find(id);
            assert!(el.visible(), "{id} is drawn");
            assert_eq!(el.label(), Some(label), "{id} label");
            assert_eq!(height(id), h, "{id} height");
        }
        assert_eq!(window.find("next").disabled(), Some(true));
        assert_ne!(window.find("primary").disabled(), Some(true));
    })
    .unwrap();
}

#[gpui_kit::test]
fn icon_button_is_32_square(cx: &mut TestAppContext) {
    cx.update(|cx| ui_kit::init(cx, Mode::Dark));
    let (window, _) = open_probe(cx, size(px(200.0), px(80.0)), |_, _| {
        gpui_kit::div()
            .child(IconButton::new("up", IconName::ArrowUp, "Up one folder"))
            .into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let up = window.find("up");
        assert_eq!(up.bounds().size.width, px(32.0));
        assert_eq!(up.bounds().size.height, px(32.0));
        assert_eq!(up.label(), Some("Up one folder"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn disabled_components_report_disabled_and_ignore_clicks(cx: &mut TestAppContext) {
    cx.update(|cx| ui_kit::init(cx, Mode::Dark));
    let on = Rc::new(Cell::new(0));
    let off = Rc::new(Cell::new(0));
    let icon_off = Rc::new(Cell::new(0));
    let (a, b, c) = (on.clone(), off.clone(), icon_off.clone());
    let (window, _) = open_probe(cx, size(px(400.0), px(80.0)), move |_, _| {
        let (a, b, c) = (a.clone(), b.clone(), c.clone());
        gpui_kit::div()
            .flex()
            .gap_2()
            .child(Button::new("on", "On").on_click(move |_, _, _| a.set(a.get() + 1)))
            .child(
                Button::new("off", "Off")
                    .disabled(true)
                    .on_click(move |_, _, _| b.set(b.get() + 1)),
            )
            .child(
                IconButton::new("icon-off", IconName::Close, "Close")
                    .disabled(true)
                    .on_click(move |_, _, _| c.set(c.get() + 1)),
            )
            .into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("on", cx);
        window.click("off", cx);
        window.click("icon-off", cx);
        assert_eq!(window.find("off").disabled(), Some(true));
        assert_eq!(window.find("icon-off").disabled(), Some(true));
        assert_ne!(window.find("on").disabled(), Some(true));
    })
    .unwrap();
    assert_eq!(on.get(), 1, "an enabled button calls its handler once");
    assert_eq!(off.get(), 0, "a disabled button never calls it");
    assert_eq!(icon_off.get(), 0, "a disabled icon button never calls it");
}
