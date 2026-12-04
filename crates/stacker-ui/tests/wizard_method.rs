//! T69: the Method step (WIZ-01 AC 5-6).

mod common;

use common::{all_frames_on, analysed, host_with_groups, open_wizard, settle, with_window};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext, point, px};
use stacker_core::align::model::TransformMode;
use stacker_core::stack::settings::{MethodChoice, StackSettings};
use stacker_ui::bridge::CoreBridge;

const MODES: [(&str, &str, TransformMode); 5] = [
    ("transform-auto", "Auto", TransformMode::Auto),
    (
        "transform-reposition",
        "Reposition",
        TransformMode::Reposition,
    ),
    (
        "transform-scale-translation",
        "Scale + translation",
        TransformMode::ScaleTranslation,
    ),
    (
        "transform-similarity",
        "Similarity",
        TransformMode::Similarity,
    ),
    (
        "transform-perspective",
        "Perspective",
        TransformMode::Perspective,
    ),
];

/// Opens the wizard on one group of three frames and moves to the Method step.
fn to_method_step(
    cx: &mut TestAppContext,
    name: &str,
) -> (
    AnyWindowHandle,
    Entity<CoreBridge>,
    stacker_core::library::GroupId,
) {
    let (window, bridge, _dir, ids) = host_with_groups(cx, name, 1, 3);
    open_wizard(cx, window, &bridge, &ids);
    settle(cx, "analysis", |cx| analysed(cx, &bridge));
    all_frames_on(cx, &bridge);
    with_window(cx, window, |w, cx| w.click("wizard-next", cx));
    (window, bridge, ids[0])
}

fn settings(cx: &mut TestAppContext, bridge: &Entity<CoreBridge>) -> StackSettings {
    bridge.read_with(cx, |b, _| *b.session().wizard().unwrap().settings())
}

#[gpui_kit::test]
async fn method_step_shows_modes_methods_and_params(cx: &mut TestAppContext) {
    let (window, bridge, _) = to_method_step(cx, "wiz_method_shows");
    let defaults = StackSettings::default();
    assert_eq!(settings(cx, &bridge), defaults);
    assert_eq!(defaults.transform, TransformMode::Auto);
    assert_eq!(defaults.method, MethodChoice::DepthMap);

    with_window(cx, window, |w, _| {
        // The five modes, Auto selected.
        for (id, label, mode) in MODES {
            let e = w.find(id);
            assert_eq!(e.label(), Some(label));
            assert_eq!(e.selected(), Some(mode == defaults.transform), "{id}");
        }
        // Both methods, Depth map selected.
        assert_eq!(w.find("method-depth-map").label(), Some("Depth map"));
        assert_eq!(w.find("method-depth-map").selected(), Some(true));
        assert_eq!(w.find("method-pyramid").label(), Some("Pyramid"));
        assert_eq!(w.find("method-pyramid").selected(), Some(false));
        // The Depth map parameters at their defaults, not the Pyramid ones.
        let radius = w.find("param-smoothing-radius");
        assert_eq!(radius.label(), Some("Smoothing radius"));
        assert_eq!(radius.value(), Some("16 px"));
        let width = w.find("param-transition-width");
        assert_eq!(width.label(), Some("Transition width"));
        assert_eq!(width.value(), Some("1.0 frames"));
        assert!(w.try_find("param-pyramid-levels").is_none());
        assert!(w.try_find("param-activity-window").is_none());
    });

    // Switching to Pyramid swaps the parameters.
    with_window(cx, window, |w, cx| w.click("method-pyramid", cx));
    assert_eq!(settings(cx, &bridge).method, MethodChoice::Pyramid);
    with_window(cx, window, |w, _| {
        assert_eq!(w.find("method-pyramid").selected(), Some(true));
        assert_eq!(w.find("method-depth-map").selected(), Some(false));
        let levels = w.find("param-pyramid-levels");
        assert_eq!(levels.label(), Some("Pyramid levels"));
        assert_eq!(levels.value(), Some("6"));
        let window_size = w.find("param-activity-window");
        assert_eq!(window_size.label(), Some("Activity window"));
        assert_eq!(window_size.value(), Some("3 px"));
        assert!(w.try_find("param-smoothing-radius").is_none());
        assert!(w.try_find("param-transition-width").is_none());
    });
}

#[gpui_kit::test]
async fn reset_button_restores_method_defaults(cx: &mut TestAppContext) {
    let (window, bridge, _) = to_method_step(cx, "wiz_method_reset");
    let defaults = StackSettings::default();

    // Move the radius with the slider and pick another mode and window size.
    with_window(cx, window, |w, cx| {
        let size = w.find("slider-smoothing-radius").bounds().size;
        w.click_at(
            "slider-smoothing-radius",
            point(size.width - px(2.), size.height / 2.),
            cx,
        );
        w.click("transform-similarity", cx);
    });
    let changed = settings(cx, &bridge);
    assert!(
        changed.depth_map.smoothing_radius > defaults.depth_map.smoothing_radius,
        "the slider moved the radius to {}",
        changed.depth_map.smoothing_radius
    );
    with_window(cx, window, |w, _| {
        let shown = w.find("param-smoothing-radius").value().unwrap().to_owned();
        assert_eq!(shown, format!("{} px", changed.depth_map.smoothing_radius));
    });
    with_window(cx, window, |w, cx| w.click("method-pyramid", cx));
    with_window(cx, window, |w, cx| {
        let size = w.find("slider-pyramid-levels").bounds().size;
        w.click_at(
            "slider-pyramid-levels",
            point(size.width - px(2.), size.height / 2.),
            cx,
        );
        w.click("activity-window-7", cx);
    });
    let changed = settings(cx, &bridge);
    assert_ne!(changed.pyramid, defaults.pyramid);

    with_window(cx, window, |w, cx| w.click("method-reset", cx));
    let after = settings(cx, &bridge);
    assert_eq!(after.depth_map, defaults.depth_map);
    assert_eq!(after.pyramid, defaults.pyramid);
    // The mode and the method choice are not parameters: they stay.
    assert_eq!(after.transform, TransformMode::Similarity);
    assert_eq!(after.method, MethodChoice::Pyramid);
    with_window(cx, window, |w, _| {
        assert_eq!(w.find("param-pyramid-levels").value(), Some("6"));
        assert_eq!(w.find("param-activity-window").value(), Some("3 px"));
    });
    with_window(cx, window, |w, cx| w.click("method-depth-map", cx));
    with_window(cx, window, |w, _| {
        assert_eq!(w.find("param-smoothing-radius").value(), Some("16 px"));
        assert_eq!(w.find("param-transition-width").value(), Some("1.0 frames"));
    });
}

#[gpui_kit::test]
async fn back_from_method_keeps_frame_toggles_and_choices(cx: &mut TestAppContext) {
    let (window, bridge, group) = to_method_step(cx, "wiz_method_back");
    let defaults = StackSettings::default();

    with_window(cx, window, |w, cx| {
        w.click("transform-perspective", cx);
        w.click("method-pyramid", cx);
        w.click("activity-window-5", cx);
    });
    let chosen = settings(cx, &bridge);
    assert_eq!(chosen.transform, TransformMode::Perspective);
    assert_eq!(chosen.method, MethodChoice::Pyramid);
    assert_eq!(chosen.pyramid.activity_window, 5);
    assert_ne!(chosen, defaults);

    // Back to Frames: the toggles are as they were, the choices are kept.
    // (Switch frame 3 off first, from the Frames step.)
    with_window(cx, window, |w, cx| w.click("wizard-back", cx));
    with_window(cx, window, |w, cx| {
        w.click(format!("frame-toggle-{}-2", group.0), cx)
    });
    with_window(cx, window, |w, _| {
        assert_eq!(
            w.find(format!("frame-toggle-{}-2", group.0)).checked(),
            Some(false)
        );
        assert_eq!(
            w.find(format!("frame-toggle-{}-0", group.0)).checked(),
            Some(true)
        );
    });
    assert_eq!(settings(cx, &bridge), chosen);

    with_window(cx, window, |w, cx| w.click("wizard-next", cx));
    assert_eq!(settings(cx, &bridge), chosen);
    with_window(cx, window, |w, _| {
        assert_eq!(w.find("transform-perspective").selected(), Some(true));
        assert_eq!(w.find("transform-auto").selected(), Some(false));
        assert_eq!(w.find("method-pyramid").selected(), Some(true));
        assert_eq!(w.find("activity-window-5").selected(), Some(true));
    });
    let included: Vec<bool> = bridge.read_with(cx, |b, _| {
        b.session().wizard().unwrap().groups()[0]
            .frames
            .iter()
            .map(|f| f.included)
            .collect()
    });
    assert_eq!(included, [true, true, false]);
}
