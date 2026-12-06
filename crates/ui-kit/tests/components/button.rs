//! CMP AC 3, 4, 11: `Button` draws the variants of `Components.dc.html`
//! "Controls", `IconButton` is 32 x 32, and a disabled button reports it and
//! ignores clicks.

use std::cell::{Cell, RefCell};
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
use ui_kit_fixtures::{ColourCode, ProbeWindow};

/// Fill, border and text of each variant, as `Components.dc.html` "Controls"
/// draws them in the dark theme.
#[test]
fn button_variant_colours_match_the_controls_sheet() {
    let palette = Palette::dark();
    let colours_of = |variant: ButtonVariant| variant.colors(&palette, false);
    // "Focus stacking": #3A62DE, white text.
    assert_eq!(
        ColourCode::of(colours_of(ButtonVariant::Primary).background),
        "#3A62DE"
    );
    assert_eq!(
        ColourCode::of(colours_of(ButtonVariant::Primary).foreground),
        "#FFFFFF"
    );
    // "Open folder…": #1B1D21 with a #272A30 border, #E9EBEE text.
    let secondary = colours_of(ButtonVariant::Secondary);
    assert_eq!(ColourCode::of(secondary.background), "#1B1D21");
    assert_eq!(ColourCode::of(secondary.border), "#272A30");
    assert_eq!(ColourCode::of(secondary.foreground), "#E9EBEE");
    // "Delete group": transparent, #A7ADB6 text.
    let ghost = colours_of(ButtonVariant::Ghost);
    assert_eq!(ghost.background.a, 0.0);
    assert_eq!(ColourCode::of(ghost.foreground), "#A7ADB6");
    // "Regroup": #C43D36, white text.
    assert_eq!(
        ColourCode::of(colours_of(ButtonVariant::Danger).background),
        "#C43D36"
    );
    assert_eq!(
        ColourCode::of(colours_of(ButtonVariant::Danger).foreground),
        "#FFFFFF"
    );
    // Danger text: transparent with the danger colour.
    assert_eq!(colours_of(ButtonVariant::DangerText).background.a, 0.0);
    assert_eq!(
        ColourCode::of(colours_of(ButtonVariant::DangerText).foreground),
        "#F47A73"
    );
    // "Next" disabled: #23262B, #272A30 border, #7F8690 text.
    let off = ButtonVariant::Primary.colors(&palette, true);
    assert_eq!(ColourCode::of(off.background), "#23262B");
    assert_eq!(ColourCode::of(off.border), "#272A30");
    assert_eq!(ColourCode::of(off.foreground), "#7F8690");
}

/// Every button variant is drawn, labelled and as tall as its size says; a disabled one reports it.
#[gpui_kit::test]
fn button_draws_each_variant(cx: &mut TestAppContext) {
    cx.update(|cx| ui_kit::Theme::install(cx, Mode::Dark));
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
                    .size(ButtonSize::Small),
            )
            .child(Button::new("danger", "Regroup").variant(ButtonVariant::Danger))
            .child(Button::new("danger-text", "Remove").variant(ButtonVariant::DangerText))
            .child(Button::new("large", "Big").size(ButtonSize::Large))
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
        for (id, label, expected_height) in [
            ("primary", "Focus stacking", 32.0),
            ("secondary", "Open folder…", 32.0),
            ("ghost", "Delete group", 28.0),
            ("danger", "Regroup", 32.0),
            ("danger-text", "Remove", 32.0),
            ("large", "Big", 34.0),
            ("next", "Next", 32.0),
            ("grouping", "Grouping…", 32.0),
        ] {
            let element = window.find(id);
            assert!(element.visible(), "{id} is drawn");
            assert_eq!(element.label(), Some(label), "{id} label");
            assert_eq!(height(id), expected_height, "{id} height");
        }
        assert_eq!(window.find("next").disabled(), Some(true));
        assert_ne!(window.find("primary").disabled(), Some(true));
    })
    .unwrap();
}

/// An icon button is 32 px square and carries its accessible label.
#[gpui_kit::test]
fn icon_button_is_32_square(cx: &mut TestAppContext) {
    cx.update(|cx| ui_kit::Theme::install(cx, Mode::Dark));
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

/// A disabled button and a disabled icon button report it and never call their handler; an
/// enabled button calls it once.
#[gpui_kit::test]
fn disabled_components_report_disabled_and_ignore_clicks(cx: &mut TestAppContext) {
    cx.update(|cx| ui_kit::Theme::install(cx, Mode::Dark));
    let on = Rc::new(Cell::new(0));
    let off = Rc::new(Cell::new(0));
    let icon_off = Rc::new(Cell::new(0));
    let (on_clone, off_clone, icon_off_clone) = (on.clone(), off.clone(), icon_off.clone());
    let (window, _) = ProbeWindow::open_probe(cx, size(px(400.0), px(80.0)), move |_, _| {
        let (on_clone, off_clone, icon_off_clone) =
            (on_clone.clone(), off_clone.clone(), icon_off_clone.clone());
        gpui_kit::div()
            .flex()
            .gap_2()
            .child(
                Button::new("on", "On").on_click(move |_, _, _| on_clone.set(on_clone.get() + 1)),
            )
            .child(
                Button::new("off", "Off")
                    .disabled(true)
                    .on_click(move |_, _, _| off_clone.set(off_clone.get() + 1)),
            )
            .child(
                IconButton::new("icon-off", IconName::Close, "Close")
                    .disabled(true)
                    .on_click(move |_, _, _| icon_off_clone.set(icon_off_clone.get() + 1)),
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

/// The interactive components with a `disabled` prop, each drawn disabled once, plus an enabled
/// switch, all logging their handler calls.
struct DisabledColumn;

impl DisabledColumn {
    /// The handler of the component `name`: it pushes `name` on `log` when called.
    fn handler(log: &Rc<RefCell<Vec<&'static str>>>, name: &'static str) -> impl Fn() + 'static {
        let log = log.clone();
        move || log.borrow_mut().push(name)
    }

    /// A disabled checkbox and a disabled switch.
    fn toggles(log: &Rc<RefCell<Vec<&'static str>>>) -> (impl IntoElement, impl IntoElement) {
        let (checkbox, switch) = (Self::handler(log, "cb"), Self::handler(log, "sw"));
        (
            Checkbox::new("cb-off")
                .accessibility_label("Off")
                .disabled(true)
                .on_change(move |_, _, _, _| checkbox()),
            Switch::new("sw-off")
                .accessibility_label("Off")
                .disabled(true)
                .on_change(move |_, _, _, _| switch()),
        )
    }

    /// A disabled image tile and a disabled review row.
    fn tile_and_row(log: &Rc<RefCell<Vec<&'static str>>>) -> (impl IntoElement, impl IntoElement) {
        let (tile, row) = (Self::handler(log, "tile"), Self::handler(log, "row"));
        (
            ImageTile::new("tile-off", "A.ARW")
                .disabled(true)
                .on_click(move |_, _, _| tile()),
            ReviewRow::new("row-off", "B.ARW", "Excluded", Tone::Danger)
                .toggle_label("Use", false)
                .on(false)
                .disabled(true)
                .on_toggle(move |_, _, _, _| row()),
        )
    }

    /// A disabled segmented control and a disabled radio card group.
    fn choices(log: &Rc<RefCell<Vec<&'static str>>>) -> (impl IntoElement, impl IntoElement) {
        let (segmented, radio) = (Self::handler(log, "seg"), Self::handler(log, "radio"));
        (
            SegmentedControl::new("seg-off")
                .options([Segment::new("a", "A"), Segment::new("b", "B")])
                .selected("a")
                .disabled(true)
                .on_change(move |_, _, _| segmented()),
            RadioCardGroup::new("radio-off")
                .options([
                    ChoiceOption::new("x", "X", "x"),
                    ChoiceOption::new("y", "Y", "y"),
                ])
                .selected("x")
                .disabled(true)
                .on_change(move |_, _, _| radio()),
        )
    }

    /// The whole column: every disabled component, a disabled slider bound to `slider`, and an
    /// enabled switch.
    fn element(
        log: &Rc<RefCell<Vec<&'static str>>>,
        slider: &gpui_kit::Entity<SliderState>,
    ) -> gpui_kit::AnyElement {
        let (checkbox, switch) = Self::toggles(log);
        let (tile, row) = Self::tile_and_row(log);
        let (segmented, radio) = Self::choices(log);
        let enabled = Self::handler(log, "sw-on");
        gpui_kit::div()
            .flex()
            .flex_col()
            .gap_2()
            .child(checkbox)
            .child(switch)
            .child(tile)
            .child(segmented)
            .child(row)
            .child(radio)
            .child(Slider::new(slider, "Radius").disabled(true))
            .child(
                Switch::new("sw-on")
                    .accessibility_label("On")
                    .on_change(move |_, _, _, _| enabled()),
            )
            .into_any_element()
    }
}

/// CMP AC 11 for every other interactive component with a `disabled` prop: it reports disabled and
/// its handler never runs, while an enabled twin in the same window does run.
#[gpui_kit::test]
fn disabled_toggles_choices_tiles_and_rows_ignore_clicks(cx: &mut TestAppContext) {
    cx.update(|cx| ui_kit::Theme::install(cx, Mode::Dark));
    let log: Rc<RefCell<Vec<&'static str>>> = Rc::default();
    let slider =
        cx.update(|cx| cx.new(|_| SliderState::new().min(0.0).max(10.0).default_value(5.0)));
    let (log_clone, slider_clone) = (log.clone(), slider.clone());
    let (window, _) = ProbeWindow::open_probe(cx, size(px(900.0), px(1600.0)), move |_, _| {
        DisabledColumn::element(&log_clone, &slider_clone)
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        for id in ["cb-off", "sw-off", "tile-off"] {
            assert_eq!(window.find(id).disabled(), Some(true), "{id}");
        }
        let second_segment: ElementId = (ElementId::from("seg-off"), "b").into();
        assert_eq!(window.find(second_segment.clone()).disabled(), Some(true));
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
        window.click(second_segment, cx);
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
