//! CMP AC 3, 4, 11: `Button` draws the variants of `Components.dc.html`
//! "Controls", `IconButton` is 32 x 32, and a disabled button reports it and
//! ignores clicks.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::slider::SliderState;
use gpui_kit::test::{TestQueryExt as _, TestWindowExt};
use gpui_kit::{
    AppContext as _, ElementId, IntoElement, ParentElement as _, Role, Styled as _, TestAppContext,
    px, size,
};
use ui_kit::theme::Tone;
use ui_kit::theme::{Mode, Palette};
use ui_kit::{
    Button, ButtonSize, ButtonVariant, Checkbox, ChoiceOption, IconButton, IconName, ImageTile,
    RadioCardGroup, ReviewRow, Segment, SegmentedControl, Slider, Switch,
};
use ui_kit_fixtures::{ColourHex, ProbeWindow};

/// Fill, border and text of each variant, as `Components.dc.html` "Controls"
/// draws them in the dark theme.
#[test]
fn button_variant_colours_match_the_controls_sheet() {
    let p = Palette::dark();
    let c = |v: ButtonVariant| v.colors(&p, false);
    // "Focus stacking": #3A62DE, white text.
    assert_eq!(ColourHex::hex(c(ButtonVariant::Primary).bg), "#3A62DE");
    assert_eq!(ColourHex::hex(c(ButtonVariant::Primary).fg), "#FFFFFF");
    // "Open folder…": #1B1D21 with a #272A30 border, #E9EBEE text.
    let secondary = c(ButtonVariant::Secondary);
    assert_eq!(ColourHex::hex(secondary.bg), "#1B1D21");
    assert_eq!(ColourHex::hex(secondary.border), "#272A30");
    assert_eq!(ColourHex::hex(secondary.fg), "#E9EBEE");
    // "Delete group": transparent, #A7ADB6 text.
    let ghost = c(ButtonVariant::Ghost);
    assert_eq!(ghost.bg.a, 0.0);
    assert_eq!(ColourHex::hex(ghost.fg), "#A7ADB6");
    // "Regroup": #C43D36, white text.
    assert_eq!(ColourHex::hex(c(ButtonVariant::Danger).bg), "#C43D36");
    assert_eq!(ColourHex::hex(c(ButtonVariant::Danger).fg), "#FFFFFF");
    // Danger text: transparent with the danger colour.
    assert_eq!(c(ButtonVariant::DangerText).bg.a, 0.0);
    assert_eq!(ColourHex::hex(c(ButtonVariant::DangerText).fg), "#F47A73");
    // "Next" disabled: #23262B, #272A30 border, #7F8690 text.
    let off = ButtonVariant::Primary.colors(&p, true);
    assert_eq!(ColourHex::hex(off.bg), "#23262B");
    assert_eq!(ColourHex::hex(off.border), "#272A30");
    assert_eq!(ColourHex::hex(off.fg), "#7F8690");
}

#[gpui_kit::test]
fn button_draws_each_variant(cx: &mut TestAppContext) {
    cx.update(|cx| ui_kit::init(cx, Mode::Dark));
    let (window, _) = ProbeWindow::open_probe(cx, size(px(900.0), px(120.0)), |_, _| {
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
    let (window, _) = ProbeWindow::open_probe(cx, size(px(200.0), px(80.0)), |_, _| {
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
    let (window, _) = ProbeWindow::open_probe(cx, size(px(400.0), px(80.0)), move |_, _| {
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

/// CMP AC 11 for every other interactive component with a `disabled` prop: it reports disabled and
/// its handler never runs, while an enabled twin in the same window does run.
#[gpui_kit::test]
fn disabled_toggles_choices_tiles_and_rows_ignore_clicks(cx: &mut TestAppContext) {
    cx.update(|cx| ui_kit::init(cx, Mode::Dark));
    let log: Rc<std::cell::RefCell<Vec<&'static str>>> = Rc::default();
    let slider =
        cx.update(|cx| cx.new(|_| SliderState::new().min(0.0).max(10.0).default_value(5.0)));
    let (l, sl) = (log.clone(), slider.clone());
    let (window, _) = ProbeWindow::open_probe(cx, size(px(900.0), px(1600.0)), move |_, _| {
        let push = |name: &'static str| {
            let l = l.clone();
            move || l.borrow_mut().push(name)
        };
        let (cb, sw, tile, seg, row, radio, on) = (
            push("cb"),
            push("sw"),
            push("tile"),
            push("seg"),
            push("row"),
            push("radio"),
            push("sw-on"),
        );
        gpui_kit::div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                Checkbox::new("cb-off")
                    .accessibility_label("Off")
                    .disabled(true)
                    .on_change(move |_, _, _, _| cb()),
            )
            .child(
                Switch::new("sw-off")
                    .accessibility_label("Off")
                    .disabled(true)
                    .on_change(move |_, _, _, _| sw()),
            )
            .child(
                ImageTile::new("tile-off", "A.ARW")
                    .disabled(true)
                    .on_click(move |_, _, _| tile()),
            )
            .child(
                SegmentedControl::new("seg-off")
                    .options([Segment::new("a", "A"), Segment::new("b", "B")])
                    .selected("a")
                    .disabled(true)
                    .on_change(move |_, _, _| seg()),
            )
            .child(
                ReviewRow::new("row-off", "B.ARW", "Excluded", Tone::Danger)
                    .toggle_label("Use", false)
                    .on(false)
                    .disabled(true)
                    .on_toggle(move |_, _, _, _| row()),
            )
            .child(
                RadioCardGroup::new("radio-off")
                    .options([
                        ChoiceOption::new("x", "X", "x"),
                        ChoiceOption::new("y", "Y", "y"),
                    ])
                    .selected("x")
                    .disabled(true)
                    .on_change(move |_, _, _| radio()),
            )
            .child(Slider::new(&sl, "Radius").disabled(true))
            .child(
                Switch::new("sw-on")
                    .accessibility_label("On")
                    .on_change(move |_, _, _, _| on()),
            )
            .into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        for id in ["cb-off", "sw-off", "tile-off"] {
            assert_eq!(window.find(id).disabled(), Some(true), "{id}");
        }
        let seg_b: ElementId = (ElementId::from("seg-off"), "b").into();
        assert_eq!(window.find(seg_b.clone()).disabled(), Some(true));
        let row: ElementId = (ElementId::from("row-off"), "switch").into();
        assert_eq!(window.find(row.clone()).disabled(), Some(true));
        let radio: ElementId = (ElementId::from("radio-off"), "y").into();
        assert_eq!(window.find(radio.clone()).disabled(), Some(true));
        let sliders = window.find_all_by_role(Role::Slider);
        assert_eq!(sliders.len(), 1);
        assert_eq!(
            sliders[0].disabled(),
            Some(true),
            "a disabled slider reports it"
        );
        assert_ne!(window.find("sw-on").disabled(), Some(true));

        for id in ["cb-off", "sw-off", "tile-off"] {
            window.click(id, cx);
        }
        window.click(seg_b, cx);
        window.click(row, cx);
        window.click(radio, cx);
        window.click("sw-on", cx);
    })
    .unwrap();
    assert_eq!(
        *log.borrow(),
        vec!["sw-on"],
        "only the enabled switch ran its handler"
    );
}
