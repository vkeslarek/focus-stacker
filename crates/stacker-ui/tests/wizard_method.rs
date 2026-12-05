//! T63: the Method step inside the wizard (SCRW-02, Wizard AC 7-10). Ported:
//! same names, now through `AppShell`.
#![cfg(feature = "fixtures")]

use gpui_kit::test::{TestQueryExt, TestWindowExt};
use gpui_kit::{AnyWindowHandle, Entity, Role, ScrollDelta, TestAppContext, point, px};
use stacker_core::api::{
    FusionChoice, MethodView, ParamKey, ParamView, TransformChoice, WizardBody, WizardView,
};
use stacker_ui::app::AppShell;
use stacker_ui_fixtures::{ProbeWindow, ShellHarness, WizardHarness};

const MODES: [(&str, TransformChoice); 5] = [
    ("Auto", TransformChoice::Auto),
    ("Reposition", TransformChoice::Reposition),
    ("ScaleTranslation", TransformChoice::ScaleTranslation),
    ("Similarity", TransformChoice::Similarity),
    ("Perspective", TransformChoice::Perspective),
];

fn method(cx: &mut TestAppContext, shell: &Entity<AppShell>) -> MethodView {
    let Some(WizardView {
        body: WizardBody::Method(m),
        ..
    }) = WizardHarness::view(cx, shell)
    else {
        panic!("the Method step");
    };
    m
}

fn selected<K: Copy>(group: &stacker_core::api::ChoiceGroupView<K>) -> usize {
    group.options.iter().position(|o| o.selected).unwrap()
}

fn slider_value(view: &MethodView, key: ParamKey) -> Option<(String, f64)> {
    view.params.iter().find_map(|p| match p {
        ParamView::Slider {
            key: k,
            value_text,
            value,
            ..
        } if *k == key => Some((value_text.clone(), *value)),
        _ => None,
    })
}

fn segment(view: &MethodView) -> f64 {
    eprintln!("{:?}", view.params);
    view.params
        .iter()
        .find_map(|p| match p {
            ParamView::Segmented { options, .. } => {
                options.iter().find(|o| o.selected).map(|o| o.value)
            }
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
    Entity<AppShell>,
    stacker_core::api::GroupId,
) {
    let (window, shell, _dir, ids) = ShellHarness::with_groups(cx, name, 1, 3);
    WizardHarness::open(cx, window, &shell, &ids);
    WizardHarness::switch_all_frames_on(cx, &shell);
    ShellHarness::with_window(cx, window, |w, cx| w.click("wizard-next", cx));
    (window, shell, ids[0])
}

/// Drags the first slider to its right end.
fn slide_to_max(cx: &mut TestAppContext, window: AnyWindowHandle) {
    ShellHarness::with_window(cx, window, |w, cx| {
        fn slider(w: &mut gpui_kit::Window) -> gpui_kit::Bounds<gpui_kit::Pixels> {
            w.find_all_by_role(Role::Slider)
                .into_iter()
                .next()
                .expect("a slider")
                .bounds()
        }
        // Scroll the slider into the body first.
        for _ in 0..40 {
            let (b, body) = (slider(w), w.find("wizard-body").bounds());
            let dy = if b.origin.y < body.origin.y {
                px(120.0)
            } else if b.origin.y + b.size.height > body.origin.y + body.size.height {
                px(-120.0)
            } else {
                break;
            };
            w.scroll("wizard-body", ScrollDelta::Pixels(point(px(0.0), dy)), cx);
        }
        let b = slider(w);
        let y = b.origin.y + b.size.height / 2.0;
        w.drag(
            point(b.origin.x + px(2.0), y),
            point(b.origin.x + b.size.width, y),
            cx,
        );
    });
}

#[gpui_kit::test]
async fn method_step_shows_modes_methods_and_params(cx: &mut TestAppContext) {
    let at = ProbeWindow::at_element;
    let (window, shell, _) = to_method_step(cx, "wiz_method_shows");
    let view = method(cx, &shell);
    assert_eq!(
        view.alignment.options[selected(&view.alignment)].key,
        TransformChoice::Auto
    );
    assert_eq!(
        view.fusion.options[selected(&view.fusion)].key,
        FusionChoice::DepthMap
    );

    ShellHarness::with_window(cx, window, |w, _| {
        // The five modes, Auto selected.
        for (name, mode) in MODES {
            let e = w.find(at("alignment", name));
            assert_eq!(e.checked(), Some(mode == TransformChoice::Auto), "{name}");
        }
        // Both methods, Depth map selected.
        assert_eq!(w.find(at("fusion", "DepthMap")).checked(), Some(true));
        assert_eq!(w.find(at("fusion", "Pyramid")).checked(), Some(false));
        // The Depth map parameters at their defaults, not the Pyramid ones.
        assert_eq!(
            w.find(at("param-smoothing-radius", "label")).label(),
            Some("Smoothing radius")
        );
        assert_eq!(
            w.find(at("param-smoothing-radius", "value")).label(),
            Some("16 px")
        );
        assert_eq!(
            w.find(at("param-transition-width", "label")).label(),
            Some("Transition width")
        );
        assert_eq!(
            w.find(at("param-transition-width", "value")).label(),
            Some("1.0 frame")
        );
        assert!(w.try_find(at("param-pyramid-levels", "label")).is_none());
        assert!(w.try_find(at("param-activity-window", "3")).is_none());
    });

    // Switching to Pyramid swaps the parameters.
    ShellHarness::with_window(cx, window, |w, cx| {
        WizardHarness::body_click(w, at("fusion", "Pyramid"), cx)
    });
    let view = method(cx, &shell);
    assert_eq!(
        view.fusion.options[selected(&view.fusion)].key,
        FusionChoice::Pyramid
    );
    ShellHarness::with_window(cx, window, |w, _| {
        assert_eq!(w.find(at("fusion", "Pyramid")).checked(), Some(true));
        assert_eq!(w.find(at("fusion", "DepthMap")).checked(), Some(false));
        assert_eq!(
            w.find(at("param-pyramid-levels", "label")).label(),
            Some("Levels")
        );
        assert_eq!(
            w.find(at("param-pyramid-levels", "value")).label(),
            Some("6 levels")
        );
        assert_eq!(
            w.find(at("param-activity-window", "3")).checked(),
            Some(true)
        );
        assert!(w.try_find(at("param-smoothing-radius", "label")).is_none());
        assert!(w.try_find(at("param-transition-width", "label")).is_none());
    });
}

#[gpui_kit::test]
async fn reset_button_restores_method_defaults(cx: &mut TestAppContext) {
    let (window, shell, _) = to_method_step(cx, "wiz_method_reset");
    let defaults = method(cx, &shell);
    assert!(!defaults.reset.enabled);
    let radius0 = slider_value(&defaults, ParamKey::SmoothingRadius)
        .unwrap()
        .1;

    // Move the radius with the slider and pick another mode.
    slide_to_max(cx, window);
    ShellHarness::with_window(cx, window, |w, cx| {
        WizardHarness::body_click(w, ProbeWindow::at_element("alignment", "Similarity"), cx)
    });
    let changed = method(cx, &shell);
    let (text, radius) = slider_value(&changed, ParamKey::SmoothingRadius).unwrap();
    assert!(radius > radius0, "the slider moved the radius to {radius}");
    ShellHarness::with_window(cx, window, |w, _| {
        assert_eq!(
            w.find(ProbeWindow::at_element("param-smoothing-radius", "value"))
                .label(),
            Some(text.as_str())
        );
    });
    ShellHarness::with_window(cx, window, |w, cx| {
        WizardHarness::body_click(w, ProbeWindow::at_element("fusion", "Pyramid"), cx)
    });
    slide_to_max(cx, window);
    ShellHarness::with_window(cx, window, |w, cx| {
        WizardHarness::body_click(w, ProbeWindow::at_element("param-activity-window", "7"), cx)
    });
    let changed = method(cx, &shell);
    assert_eq!(segment(&changed), 7.0);
    assert!(changed.reset.enabled);

    ShellHarness::with_window(cx, window, |w, cx| {
        WizardHarness::body_click(w, "reset-defaults", cx)
    });
    // Reset restores the whole screen (the core's rule now: the mode and the
    // method choice go back too), so the Depth map parameters show at their defaults.
    let after = method(cx, &shell);
    assert_eq!(after, defaults);
    ShellHarness::with_window(cx, window, |w, _| {
        assert_eq!(
            w.find(ProbeWindow::at_element("alignment", "Auto"))
                .checked(),
            Some(true)
        );
        assert_eq!(
            w.find(ProbeWindow::at_element("fusion", "DepthMap"))
                .checked(),
            Some(true)
        );
        assert_eq!(
            w.find(ProbeWindow::at_element("param-smoothing-radius", "value"))
                .label(),
            Some("16 px")
        );
        assert_eq!(
            w.find(ProbeWindow::at_element("param-transition-width", "value"))
                .label(),
            Some("1.0 frame")
        );
    });
    ShellHarness::with_window(cx, window, |w, cx| {
        WizardHarness::body_click(w, ProbeWindow::at_element("fusion", "Pyramid"), cx)
    });
    let pyramid = method(cx, &shell);
    assert_eq!(segment(&pyramid), 3.0);
    assert_eq!(
        slider_value(&pyramid, ParamKey::PyramidLevels).unwrap().0,
        "6 levels"
    );
    ShellHarness::with_window(cx, window, |w, _| {
        assert_eq!(
            w.find(ProbeWindow::at_element("param-pyramid-levels", "value"))
                .label(),
            Some("6 levels")
        );
        assert_eq!(
            w.find(ProbeWindow::at_element("param-activity-window", "3"))
                .checked(),
            Some(true)
        );
    });
}

#[gpui_kit::test]
async fn back_from_method_keeps_frame_toggles_and_choices(cx: &mut TestAppContext) {
    let (window, shell, _) = to_method_step(cx, "wiz_method_back");
    let defaults = method(cx, &shell);

    ShellHarness::with_window(cx, window, |w, cx| {
        WizardHarness::body_click(w, ProbeWindow::at_element("alignment", "Perspective"), cx);
        WizardHarness::body_click(w, ProbeWindow::at_element("fusion", "Pyramid"), cx);
        WizardHarness::body_click(w, ProbeWindow::at_element("param-activity-window", "5"), cx);
    });
    let chosen = method(cx, &shell);
    assert_eq!(
        chosen.alignment.options[selected(&chosen.alignment)].key,
        TransformChoice::Perspective
    );
    assert_eq!(
        chosen.fusion.options[selected(&chosen.fusion)].key,
        FusionChoice::Pyramid
    );
    assert_eq!(segment(&chosen), 5.0);
    assert_ne!(chosen, defaults);

    // Back to Frames: the toggles are as they were, the choices are kept.
    // (Switch frame 3 off first, from the Frames step.)
    ShellHarness::with_window(cx, window, |w, cx| w.click("wizard-back", cx));
    let (_, cards) = WizardHarness::first_group_frames(cx, &shell);
    ShellHarness::with_window(cx, window, |w, cx| {
        w.click(WizardHarness::frame_switch(cards[2].item), cx)
    });
    ShellHarness::with_window(cx, window, |w, _| {
        assert_eq!(
            w.find(WizardHarness::frame_switch(cards[2].item)).checked(),
            Some(false)
        );
        assert_eq!(
            w.find(WizardHarness::frame_switch(cards[0].item)).checked(),
            Some(true)
        );
    });

    ShellHarness::with_window(cx, window, |w, cx| w.click("wizard-next", cx));
    assert_eq!(method(cx, &shell), chosen);
    ShellHarness::with_window(cx, window, |w, _| {
        assert_eq!(
            w.find(ProbeWindow::at_element("alignment", "Perspective"))
                .checked(),
            Some(true)
        );
        assert_eq!(
            w.find(ProbeWindow::at_element("alignment", "Auto"))
                .checked(),
            Some(false)
        );
        assert_eq!(
            w.find(ProbeWindow::at_element("fusion", "Pyramid"))
                .checked(),
            Some(true)
        );
        assert_eq!(
            w.find(ProbeWindow::at_element("param-activity-window", "5"))
                .checked(),
            Some(true)
        );
    });
    ShellHarness::with_window(cx, window, |w, cx| w.click("wizard-back", cx));
    let (_, cards) = WizardHarness::first_group_frames(cx, &shell);
    assert_eq!(
        cards.iter().map(|c| c.on).collect::<Vec<_>>(),
        [true, true, false]
    );
}

#[gpui_kit::test]
async fn back_keeps_switches_and_choices(cx: &mut TestAppContext) {
    // Frames to Method to Frames to Method: nothing the user set is lost.
    let (window, shell, _) = to_method_step(cx, "wiz_back_keeps");
    ShellHarness::with_window(cx, window, |w, cx| {
        WizardHarness::body_click(w, ProbeWindow::at_element("alignment", "Reposition"), cx)
    });
    ShellHarness::with_window(cx, window, |w, cx| w.click("wizard-back", cx));
    let (_, cards) = WizardHarness::first_group_frames(cx, &shell);
    ShellHarness::with_window(cx, window, |w, cx| {
        w.click(WizardHarness::frame_switch(cards[0].item), cx)
    });
    ShellHarness::with_window(cx, window, |w, cx| w.click("wizard-next", cx));
    ShellHarness::with_window(cx, window, |w, _| {
        assert_eq!(
            w.find(ProbeWindow::at_element("alignment", "Reposition"))
                .checked(),
            Some(true)
        );
    });
    ShellHarness::with_window(cx, window, |w, cx| w.click("wizard-back", cx));
    let (_, cards) = WizardHarness::first_group_frames(cx, &shell);
    assert_eq!(
        cards.iter().map(|c| c.on).collect::<Vec<_>>(),
        [false, true, true]
    );
}
