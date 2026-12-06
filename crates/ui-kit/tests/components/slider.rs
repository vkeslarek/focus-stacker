//! CMP AC 10: `SliderField` draws the label, the mono value tag, the modified
//! dot, the range captions and the help of `Components.dc.html` "Controls"
//! and the Method step; dragging the slider changes its state.

use gpui_kit::component::slider::{SliderState, SliderValue};
use gpui_kit::test::{TestQueryExt, TestWindowExt};
use gpui_kit::{AppContext as _, ElementId, Entity, IntoElement, TestAppContext, point, px, size};
use ui_kit::SliderField;
use ui_kit::theme::Mode;
use ui_kit_fixtures::ProbeWindow;

/// The ids of the parts of the radius field, and its slider value.
struct RadiusField;

impl RadiusField {
    /// The ID of a part of the field `radius`.
    fn part(name: &'static str) -> ElementId {
        (ElementId::from("radius"), name).into()
    }

    /// The current value of the slider `state`; the end of a range.
    fn value_of(state: &Entity<SliderState>, cx: &mut TestAppContext) -> f32 {
        cx.read_entity(state, |slider_state, _| match slider_state.value() {
            SliderValue::Single(value) => value,
            SliderValue::Range(_, end) => end,
        })
    }
}

/// The field shows its label, value, range and help; a dot appears once the value differs from
/// the default; a drag toward the end raises the value.
#[gpui_kit::test]
fn slider_field_value_tag_and_modified_dot(cx: &mut TestAppContext) {
    cx.update(|cx| ui_kit::Theme::install(cx, Mode::Dark));
    let state = cx.update(|cx| {
        cx.new(|_| {
            SliderState::new()
                .min(2.0)
                .max(64.0)
                .step(1.0)
                .default_value(16.0)
        })
    });
    let modified = std::rc::Rc::new(std::cell::Cell::new(false));
    let flag = modified.clone();
    let state_clone = state.clone();
    let (window, _) = ProbeWindow::open_probe(cx, size(px(400.0), px(200.0)), move |_, _| {
        SliderField::new("radius", &state_clone, "Smoothing radius", "16 px")
            .modified(flag.get())
            .range("2 px", "64 px")
            .help("Evens out the depth map.")
            .into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find(RadiusField::part("label")).label(),
            Some("Smoothing radius")
        );
        assert_eq!(
            window.find(RadiusField::part("value")).label(),
            Some("16 px")
        );
        assert_eq!(window.find(RadiusField::part("min")).label(), Some("2 px"));
        assert_eq!(window.find(RadiusField::part("max")).label(), Some("64 px"));
        assert_eq!(
            window.find(RadiusField::part("help")).label(),
            Some("Evens out the depth map.")
        );
        assert!(
            window.try_find(RadiusField::part("modified")).is_none(),
            "no dot while the value is the default"
        );
    })
    .unwrap();

    // The dot shows once the value differs from the default.
    modified.set(true);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let dot = window.find(RadiusField::part("modified"));
        assert_eq!(dot.label(), Some("Changed from default"));
        assert_eq!(dot.bounds().size.width, px(6.0));
        assert_eq!(dot.bounds().size.height, px(6.0));

        // The slider is findable by its accessible name and a drag moves it.
        let slider = window
            .find_all_by_role(gpui_kit::Role::Slider)
            .into_iter()
            .next()
            .expect("the slider reports the slider role");
        assert_eq!(slider.label(), Some("Smoothing radius"));
        assert!(!slider.disabled().unwrap_or(false));
        let bounds = slider.bounds();
        let y = bounds.origin.y + bounds.size.height / 2.0;
        window.drag(
            point(bounds.origin.x + px(2.0), y),
            point(bounds.origin.x + bounds.size.width, y),
            cx,
        );
    })
    .unwrap();
    assert!(
        RadiusField::value_of(&state, cx) > 16.0,
        "dragging toward the end raised the value from 16, got {}",
        RadiusField::value_of(&state, cx)
    );
}
