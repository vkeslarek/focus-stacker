//! T63: the Method step inside the wizard (SCRW-02, Wizard AC 7-10). Ported:
//! same names, now through `ApplicationShell`.
#![cfg(feature = "fixtures")]

use gpui_kit::test::{TestQueryExt, TestWindowExt};
use gpui_kit::{AnyWindowHandle, Entity, Role, ScrollDelta, TestAppContext, point, px};
use stacker_core::api::{FusionChoice, MethodView, ParameterKey, ParameterView, TransformChoice};
use stacker_ui::application::ApplicationShell;
use stacker_ui_fixtures::{ProbeWindow, ShellHarness, WizardHarness};

/// The five alignment modes, by element name.
const MODES: [(&str, TransformChoice); 5] = [
    ("Auto", TransformChoice::Auto),
    ("Reposition", TransformChoice::Reposition),
    ("ScaleTranslation", TransformChoice::ScaleTranslation),
    ("Similarity", TransformChoice::Similarity),
    ("Perspective", TransformChoice::Perspective),
];

/// Reads and drives the Method step of the wizard in a shell.
struct MethodWizard;

impl MethodWizard {
    /// The position of the selected option of `group`.
    fn selected<K: Copy>(group: &stacker_core::api::ChoiceGroupView<K>) -> usize {
        group
            .options
            .iter()
            .position(|option| option.selected)
            .unwrap()
    }

    /// The text and value of the slider of `view` with the key `key`, if it has one.
    fn slider_value(view: &MethodView, key: ParameterKey) -> Option<(String, f64)> {
        view.parameters
            .iter()
            .find_map(|parameter| match parameter {
                ParameterView::Slider {
                    key: candidate_key,
                    value_text,
                    value,
                    ..
                } if *candidate_key == key => Some((value_text.clone(), *value)),
                _ => None,
            })
    }

    /// The value of the selected option of the segmented control of `view`.
    fn segment(view: &MethodView) -> f64 {
        eprintln!("{:?}", view.parameters);
        view.parameters
            .iter()
            .find_map(|parameter| match parameter {
                ParameterView::Segmented { options, .. } => options
                    .iter()
                    .find(|option| option.selected)
                    .map(|option| option.value),
                _ => None,
            })
            .expect("a selected segment")
    }

    /// Opens the wizard on one group of three frames and moves to the Method step.
    fn to_method_step(
        cx: &mut TestAppContext,
        name: &str,
    ) -> (
        AnyWindowHandle,
        Entity<ApplicationShell>,
        stacker_core::api::GroupId,
    ) {
        let (window, shell, _dir, ids) = ShellHarness::with_groups(cx, name, 1, 3);
        WizardHarness::open(cx, window, &shell, &ids);
        WizardHarness::switch_all_frames_on(cx, &shell);
        ShellHarness::with_window(cx, window, |window, cx| window.click("wizard-next", cx));
        (window, shell, ids[0])
    }

    /// The bounds of the first slider.
    fn slider_bounds(window: &mut gpui_kit::Window) -> gpui_kit::Bounds<gpui_kit::Pixels> {
        window
            .find_all_by_role(Role::Slider)
            .into_iter()
            .next()
            .expect("a slider")
            .bounds()
    }

    /// Drags the first slider to its right end.
    fn slide_to_maximum(cx: &mut TestAppContext, window: AnyWindowHandle) {
        ShellHarness::with_window(cx, window, |window, cx| {
            // Scroll the slider into the body first.
            for _ in 0..40 {
                let (track, body) = (
                    MethodWizard::slider_bounds(window),
                    window.find("wizard-body").bounds(),
                );
                let delta_y = if track.origin.y < body.origin.y {
                    px(120.0)
                } else if track.origin.y + track.size.height > body.origin.y + body.size.height {
                    px(-120.0)
                } else {
                    break;
                };
                window.scroll(
                    "wizard-body",
                    ScrollDelta::Pixels(point(px(0.0), delta_y)),
                    cx,
                );
            }
            let track = MethodWizard::slider_bounds(window);
            let y = track.origin.y + track.size.height / 2.0;
            window.drag(
                point(track.origin.x + px(2.0), y),
                point(track.origin.x + track.size.width, y),
                cx,
            );
        });
    }
}

/// The Method step shows the alignment modes, the fusion methods and the parameters of the selected method.
#[gpui_kit::test]
async fn method_step_shows_modes_methods_and_parameters(cx: &mut TestAppContext) {
    let at = ProbeWindow::at_element;
    let (window, shell, _) = MethodWizard::to_method_step(cx, "wiz_method_shows");
    let view = WizardHarness::method_view(cx, &shell);
    assert_eq!(
        view.alignment.options[MethodWizard::selected(&view.alignment)].key,
        TransformChoice::Auto
    );
    assert_eq!(
        view.fusion.options[MethodWizard::selected(&view.fusion)].key,
        FusionChoice::DepthMap
    );

    ShellHarness::with_window(cx, window, |window, _| {
        // The five modes, Auto selected.
        for (name, mode) in MODES {
            let element = window.find(at("alignment", name));
            assert_eq!(
                element.checked(),
                Some(mode == TransformChoice::Auto),
                "{name}"
            );
        }
        // Both methods, Depth map selected.
        assert_eq!(window.find(at("fusion", "DepthMap")).checked(), Some(true));
        assert_eq!(window.find(at("fusion", "Pyramid")).checked(), Some(false));
        // The Depth map parameters at their defaults, not the Pyramid ones.
        assert_eq!(
            window.find(at("param-smoothing-radius", "label")).label(),
            Some("Smoothing radius")
        );
        assert_eq!(
            window.find(at("param-smoothing-radius", "value")).label(),
            Some("16 px")
        );
        assert_eq!(
            window.find(at("param-transition-width", "label")).label(),
            Some("Transition width")
        );
        assert_eq!(
            window.find(at("param-transition-width", "value")).label(),
            Some("1.0 frame")
        );
        assert!(
            window
                .try_find(at("param-pyramid-levels", "label"))
                .is_none()
        );
        assert!(window.try_find(at("param-activity-window", "3")).is_none());
    });

    // Switching to Pyramid swaps the parameters.
    ShellHarness::with_window(cx, window, |window, cx| {
        WizardHarness::body_click(window, at("fusion", "Pyramid"), cx)
    });
    let view = WizardHarness::method_view(cx, &shell);
    assert_eq!(
        view.fusion.options[MethodWizard::selected(&view.fusion)].key,
        FusionChoice::Pyramid
    );
    ShellHarness::with_window(cx, window, |window, _| {
        assert_eq!(window.find(at("fusion", "Pyramid")).checked(), Some(true));
        assert_eq!(window.find(at("fusion", "DepthMap")).checked(), Some(false));
        assert_eq!(
            window.find(at("param-pyramid-levels", "label")).label(),
            Some("Levels")
        );
        assert_eq!(
            window.find(at("param-pyramid-levels", "value")).label(),
            Some("6 levels")
        );
        assert_eq!(
            window.find(at("param-activity-window", "3")).checked(),
            Some(true)
        );
        assert!(
            window
                .try_find(at("param-smoothing-radius", "label"))
                .is_none()
        );
        assert!(
            window
                .try_find(at("param-transition-width", "label"))
                .is_none()
        );
    });
}

/// The Reset button restores the method defaults.
#[gpui_kit::test]
async fn reset_button_restores_method_defaults(cx: &mut TestAppContext) {
    let at = ProbeWindow::at_element;
    let (window, shell, _) = MethodWizard::to_method_step(cx, "wiz_method_reset");
    let defaults = WizardHarness::method_view(cx, &shell);
    assert!(!defaults.reset.enabled);
    let radius0 = MethodWizard::slider_value(&defaults, ParameterKey::SmoothingRadius)
        .unwrap()
        .1;

    // Move the radius with the slider and pick another mode.
    MethodWizard::slide_to_maximum(cx, window);
    ShellHarness::with_window(cx, window, |window, cx| {
        WizardHarness::body_click(window, at("alignment", "Similarity"), cx)
    });
    let changed = WizardHarness::method_view(cx, &shell);
    let (text, radius) =
        MethodWizard::slider_value(&changed, ParameterKey::SmoothingRadius).unwrap();
    assert!(radius > radius0, "the slider moved the radius to {radius}");
    ShellHarness::with_window(cx, window, |window, _| {
        assert_eq!(
            window.find(at("param-smoothing-radius", "value")).label(),
            Some(text.as_str())
        );
    });
    ShellHarness::with_window(cx, window, |window, cx| {
        WizardHarness::body_click(window, at("fusion", "Pyramid"), cx)
    });
    MethodWizard::slide_to_maximum(cx, window);
    ShellHarness::with_window(cx, window, |window, cx| {
        WizardHarness::body_click(window, at("param-activity-window", "7"), cx)
    });
    let changed = WizardHarness::method_view(cx, &shell);
    assert_eq!(MethodWizard::segment(&changed), 7.0);
    assert!(changed.reset.enabled);

    ShellHarness::with_window(cx, window, |window, cx| {
        WizardHarness::body_click(window, "reset-defaults", cx)
    });
    // Reset restores the whole screen (the core's rule now: the mode and the
    // method choice go back too), so the Depth map parameters show at their defaults.
    let after = WizardHarness::method_view(cx, &shell);
    assert_eq!(after, defaults);
    ShellHarness::with_window(cx, window, |window, _| {
        assert_eq!(window.find(at("alignment", "Auto")).checked(), Some(true));
        assert_eq!(window.find(at("fusion", "DepthMap")).checked(), Some(true));
        assert_eq!(
            window.find(at("param-smoothing-radius", "value")).label(),
            Some("16 px")
        );
        assert_eq!(
            window.find(at("param-transition-width", "value")).label(),
            Some("1.0 frame")
        );
    });
    ShellHarness::with_window(cx, window, |window, cx| {
        WizardHarness::body_click(window, at("fusion", "Pyramid"), cx)
    });
    let pyramid = WizardHarness::method_view(cx, &shell);
    assert_eq!(MethodWizard::segment(&pyramid), 3.0);
    assert_eq!(
        MethodWizard::slider_value(&pyramid, ParameterKey::PyramidLevels)
            .unwrap()
            .0,
        "6 levels"
    );
    ShellHarness::with_window(cx, window, |window, _| {
        assert_eq!(
            window.find(at("param-pyramid-levels", "value")).label(),
            Some("6 levels")
        );
        assert_eq!(
            window.find(at("param-activity-window", "3")).checked(),
            Some(true)
        );
    });
}

/// Going back from the Method step keeps the frame toggles and the method choices.
#[gpui_kit::test]
async fn back_from_method_keeps_frame_toggles_and_choices(cx: &mut TestAppContext) {
    let (window, shell, _) = MethodWizard::to_method_step(cx, "wiz_method_back");
    let defaults = WizardHarness::method_view(cx, &shell);

    ShellHarness::with_window(cx, window, |window, cx| {
        WizardHarness::body_click(
            window,
            ProbeWindow::at_element("alignment", "Perspective"),
            cx,
        );
        WizardHarness::body_click(window, ProbeWindow::at_element("fusion", "Pyramid"), cx);
        WizardHarness::body_click(
            window,
            ProbeWindow::at_element("param-activity-window", "5"),
            cx,
        );
    });
    let chosen = WizardHarness::method_view(cx, &shell);
    assert_eq!(
        chosen.alignment.options[MethodWizard::selected(&chosen.alignment)].key,
        TransformChoice::Perspective
    );
    assert_eq!(
        chosen.fusion.options[MethodWizard::selected(&chosen.fusion)].key,
        FusionChoice::Pyramid
    );
    assert_eq!(MethodWizard::segment(&chosen), 5.0);
    assert_ne!(chosen, defaults);

    // Back to Frames: the toggles are as they were, the choices are kept.
    // (Switch frame 3 off first, from the Frames step.)
    ShellHarness::with_window(cx, window, |window, cx| window.click("wizard-back", cx));
    let (_, cards) = WizardHarness::first_group_frames(cx, &shell);
    ShellHarness::with_window(cx, window, |window, cx| {
        window.click(WizardHarness::frame_switch(cards[2].item), cx)
    });
    ShellHarness::with_window(cx, window, |window, _| {
        assert_eq!(
            window
                .find(WizardHarness::frame_switch(cards[2].item))
                .checked(),
            Some(false)
        );
        assert_eq!(
            window
                .find(WizardHarness::frame_switch(cards[0].item))
                .checked(),
            Some(true)
        );
    });

    ShellHarness::with_window(cx, window, |window, cx| window.click("wizard-next", cx));
    assert_eq!(WizardHarness::method_view(cx, &shell), chosen);
    ShellHarness::with_window(cx, window, |window, _| {
        assert_eq!(
            window
                .find(ProbeWindow::at_element("alignment", "Perspective"))
                .checked(),
            Some(true)
        );
        assert_eq!(
            window
                .find(ProbeWindow::at_element("alignment", "Auto"))
                .checked(),
            Some(false)
        );
        assert_eq!(
            window
                .find(ProbeWindow::at_element("fusion", "Pyramid"))
                .checked(),
            Some(true)
        );
        assert_eq!(
            window
                .find(ProbeWindow::at_element("param-activity-window", "5"))
                .checked(),
            Some(true)
        );
    });
    ShellHarness::with_window(cx, window, |window, cx| window.click("wizard-back", cx));
    let (_, cards) = WizardHarness::first_group_frames(cx, &shell);
    assert_eq!(
        cards.iter().map(|card| card.on).collect::<Vec<_>>(),
        [true, true, false]
    );
}

/// Going back keeps the frame switches and the method choices.
#[gpui_kit::test]
async fn back_keeps_switches_and_choices(cx: &mut TestAppContext) {
    // Frames to Method to Frames to Method: nothing the user set is lost.
    let (window, shell, _) = MethodWizard::to_method_step(cx, "wiz_back_keeps");
    ShellHarness::with_window(cx, window, |window, cx| {
        WizardHarness::body_click(
            window,
            ProbeWindow::at_element("alignment", "Reposition"),
            cx,
        )
    });
    ShellHarness::with_window(cx, window, |window, cx| window.click("wizard-back", cx));
    let (_, cards) = WizardHarness::first_group_frames(cx, &shell);
    ShellHarness::with_window(cx, window, |window, cx| {
        window.click(WizardHarness::frame_switch(cards[0].item), cx)
    });
    ShellHarness::with_window(cx, window, |window, cx| window.click("wizard-next", cx));
    ShellHarness::with_window(cx, window, |window, _| {
        assert_eq!(
            window
                .find(ProbeWindow::at_element("alignment", "Reposition"))
                .checked(),
            Some(true)
        );
    });
    ShellHarness::with_window(cx, window, |window, cx| window.click("wizard-back", cx));
    let (_, cards) = WizardHarness::first_group_frames(cx, &shell);
    assert_eq!(
        cards.iter().map(|card| card.on).collect::<Vec<_>>(),
        [false, true, true]
    );
}
