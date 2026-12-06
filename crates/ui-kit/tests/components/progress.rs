//! CMP AC 10 and DS AC 6: the `ProgressBar` follows its fraction without
//! easing, and the "Controls" sheet of `Components.dc.html` draws as listed:
//! the buttons, a checkbox off and on, a switch on and off, a 4 px progress bar
//! with its percentage and a slider with its value tag.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::slider::SliderState;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, IntoElement, ParentElement as _, Styled as _, TestAppContext, px, size,
};
use ui_kit::theme::{Mode, Motion};
use ui_kit::{
    Button, ButtonVariant, Checkbox, IconButton, IconName, ProgressBar, ProgressSize, Skeleton,
    SliderField, Spinner, Switch,
};
use ui_kit_fixtures::ProbeWindow;

/// Measurements of the parts of a progress bar.
struct BarMeasure;

impl BarMeasure {
    /// The drawn width of the part `name` of the element `id`.
    fn width(window: &gpui_kit::Window, id: &'static str, name: &'static str) -> f32 {
        f32::from(window.find(ProbeWindow::at(id, name)).bounds().size.width)
    }
}

/// A progress bar draws without easing, keeps its track heights by size, and follows its fraction
/// when it changes.
#[gpui_kit::test]
fn progress_bar_updates_without_animation(cx: &mut TestAppContext) {
    assert!(!Motion::standard().progress_eased, "the design: no easing");
    cx.update(|cx| ui_kit::Theme::install(cx, Mode::Dark));
    let fraction = Rc::new(Cell::new(0.62_f32));
    let fraction_clone = fraction.clone();
    let (window, _) = ProbeWindow::open_probe(cx, size(px(400.0), px(120.0)), move |_, _| {
        gpui_kit::div()
            .w(px(400.0))
            .child(ProgressBar::new("bar", fraction_clone.get()).label_row("Progress", "62%"))
            .child(ProgressBar::new("thin", 1.0).size(ProgressSize::Small))
            .child(ProgressBar::new("thick", 0.0).size(ProgressSize::Large))
            .into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let track = BarMeasure::width(window, "bar", "track");
        assert_eq!(track, 400.0);
        assert!((BarMeasure::width(window, "bar", "fill") - 0.62 * track).abs() < 0.5);
        assert_eq!(
            window
                .find(ProbeWindow::at("bar", "track"))
                .bounds()
                .size
                .height,
            px(4.0)
        );
        assert_eq!(
            window
                .find(ProbeWindow::at("thin", "track"))
                .bounds()
                .size
                .height,
            px(2.0)
        );
        assert_eq!(
            window
                .find(ProbeWindow::at("thick", "track"))
                .bounds()
                .size
                .height,
            px(6.0)
        );
        assert_eq!(
            BarMeasure::width(window, "thin", "fill"),
            400.0,
            "100% fills the track"
        );
        assert_eq!(
            BarMeasure::width(window, "thick", "fill"),
            0.0,
            "0% is empty"
        );
        assert_eq!(
            window.find(ProbeWindow::at("bar", "label")).label(),
            Some("Progress")
        );
        assert_eq!(
            window.find(ProbeWindow::at("bar", "value")).label(),
            Some("62%")
        );
    })
    .unwrap();

    // The very next frame after the change shows the new width: no easing.
    fraction.set(0.8);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let track = BarMeasure::width(window, "bar", "track");
        assert!(
            (BarMeasure::width(window, "bar", "fill") - 0.8 * track).abs() < 0.5,
            "the fill jumped to 80% in one frame, got {}",
            BarMeasure::width(window, "bar", "fill")
        );
    })
    .unwrap();
}

/// The Controls sheet: every control in the state it draws.
#[gpui_kit::test]
fn controls_states(cx: &mut TestAppContext) {
    let part = ProbeWindow::at;
    cx.update(|cx| ui_kit::Theme::install(cx, Mode::Dark));
    let slider = cx.update(|cx| {
        cx.new(|_| {
            SliderState::new()
                .min(2.0)
                .max(64.0)
                .step(1.0)
                .default_value(16.0)
        })
    });
    let (window, _) = ProbeWindow::open_probe(cx, size(px(700.0), px(420.0)), move |_, _| {
        gpui_kit::div()
            .w(px(500.0))
            .flex()
            .flex_col()
            .gap_4()
            .child(
                gpui_kit::div()
                    .flex()
                    .items_start()
                    .gap_2()
                    .child(
                        Button::new("b-primary", "Focus stacking").variant(ButtonVariant::Primary),
                    )
                    .child(Button::new("b-secondary", "Open folder…"))
                    .child(Button::new("b-ghost", "Delete group").variant(ButtonVariant::Ghost))
                    .child(Button::new("b-danger", "Regroup").variant(ButtonVariant::Danger))
                    .child(Button::new("b-next", "Next").disabled(true))
                    .child(IconButton::new("b-up", IconName::ArrowUp, "Up one folder")),
            )
            .child(
                gpui_kit::div()
                    .flex()
                    .items_start()
                    .gap_4()
                    .child(Checkbox::new("c-off").label("Checkbox"))
                    .child(Checkbox::new("c-on").checked(true).label("Checked"))
                    .child(Switch::new("s-on").checked(true).label("Switch on"))
                    .child(Switch::new("s-off").label("Switch off")),
            )
            .child(ProgressBar::new("p", 0.62).label_row("Progress", "62%"))
            .child(SliderField::new("sl", &slider, "Slider", "16 px"))
            .child(Spinner::new())
            .child(Skeleton::line("sk-line").width(px(100.0)))
            .child(Skeleton::block("sk-block", px(80.0)))
            .into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        for (id, label) in [
            ("b-primary", "Focus stacking"),
            ("b-secondary", "Open folder…"),
            ("b-ghost", "Delete group"),
            ("b-danger", "Regroup"),
            ("b-next", "Next"),
            ("b-up", "Up one folder"),
        ] {
            let button_element = window.find(id);
            assert!(button_element.visible(), "{id}");
            assert_eq!(button_element.label(), Some(label));
        }
        assert_eq!(window.find("b-next").disabled(), Some(true));
        assert_eq!(window.find("b-up").bounds().size.width, px(32.0));

        assert_eq!(window.find("c-off").checked(), Some(false));
        assert_eq!(window.find("c-on").checked(), Some(true));
        assert_eq!(window.find("s-on").checked(), Some(true));
        assert_eq!(window.find("s-off").checked(), Some(false));
        assert_eq!(window.find("c-off").bounds().size.height, px(18.0));
        assert_eq!(window.find("s-off").bounds().size.height, px(18.0));

        assert_eq!(
            window.find(part("p", "track")).bounds().size.height,
            px(4.0)
        );
        assert_eq!(window.find(part("p", "value")).label(), Some("62%"));
        assert_eq!(window.find(part("sl", "value")).label(), Some("16 px"));
        assert_eq!(window.find(part("sl", "label")).label(), Some("Slider"));

        // Placeholders: a 9 px line and a block, both labelled "Loading".
        let line = window.find("sk-line");
        assert_eq!(line.label(), Some("Loading"));
        assert_eq!(line.bounds().size.height, px(9.0));
        assert_eq!(line.bounds().size.width, px(100.0));
        assert_eq!(window.find("sk-block").bounds().size.height, px(80.0));
    })
    .unwrap();
}
