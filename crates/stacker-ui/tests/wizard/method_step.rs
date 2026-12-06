//! T59: the Method step (SCRW-02, Wizard AC 7-10).
#![cfg(feature = "fixtures")]

use gpui_kit::test::{TestQueryExt, TestWindowExt};
use gpui_kit::{AppContext as _, Entity, IntoElement as _, Role, TestAppContext, point, px};
use stacker_core::api::{
    Command, FusionChoice, MethodView, ParameterKey, TransformChoice, WizardBody,
};
use stacker_ui::fixtures::Artboard;
use stacker_ui::screens::MethodStep;
use stacker_ui_fixtures::{CommandLog, CommandRecorder, ProbeWindow, WidgetProbe};
use std::cell::RefCell;
use std::rc::Rc;

/// Draws the Method step from view-data.
struct MethodStepProbe;

impl MethodStepProbe {
    /// The Method step view-data of `artboard`.
    fn view_of(artboard: Artboard) -> MethodView {
        let WizardBody::Method(method) = artboard.fixture().wizard.expect("a wizard").body else {
            panic!("the Method step");
        };
        method
    }

    /// Opens a headless window that draws the Method step from `view`, and returns the commands it sends.
    fn open(cx: &mut TestAppContext, view: MethodView) -> (gpui_kit::AnyWindowHandle, CommandLog) {
        let (dispatch, log) = CommandRecorder::recording();
        let slot: Rc<RefCell<Option<Entity<MethodStep>>>> = Rc::default();
        let (window, _) = WidgetProbe::open(cx, 1280.0, 1400.0, move |window, cx| {
            let step = slot
                .borrow_mut()
                .get_or_insert_with(|| cx.new(|_| MethodStep::new(dispatch.clone())))
                .clone();
            step.update(cx, |method_step, cx| {
                method_step.set_view(&view, window, cx)
            });
            step.into_any_element()
        });
        (window, log)
    }
}

/// The Method step shows the choices and parameters of its view and sends a command for each change.
#[gpui_kit::test]
fn method_step_dispatches_choices_and_parameters(cx: &mut TestAppContext) {
    let at = ProbeWindow::at;
    // WizardMethod at defaults: Reset is disabled, Auto and Depth map are chosen.
    let mut view = MethodStepProbe::view_of(Artboard::WizardMethod);
    assert!(!view.reset.enabled);
    let (window, log) = MethodStepProbe::open(cx, view.clone());
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("reset-defaults").label(),
            Some("Reset to defaults")
        );
        assert_eq!(window.find("reset-defaults").disabled(), Some(true));
        // A click on the disabled Reset sends nothing.
        window.click("reset-defaults", cx);
        assert_eq!(window.find(at("alignment", "Auto")).checked(), Some(true));
        assert_eq!(window.find(at("fusion", "DepthMap")).checked(), Some(true));
        // The depth-map parameters show, not the pyramid ones.
        assert_eq!(
            window.find(at("param-smoothing-radius", "label")).label(),
            Some("Smoothing radius")
        );
        assert!(
            window
                .try_find(at("param-pyramid-levels", "label"))
                .is_none()
        );

        window.click(at("alignment", "Similarity"), cx);
        window.click(at("fusion", "Pyramid"), cx);
        // A drag along the radius slider raises it above its 16 px.
        let slider = window
            .find_all_by_role(Role::Slider)
            .into_iter()
            .next()
            .expect("a slider");
        let track = slider.bounds();
        let y = track.origin.y + track.size.height / 2.0;
        window.drag(
            point(track.origin.x + px(2.0), y),
            point(track.origin.x + track.size.width, y),
            cx,
        );
    })
    .unwrap();
    let commands = log.borrow().clone();
    assert_eq!(
        commands[0],
        Command::SetTransform(TransformChoice::Similarity)
    );
    assert_eq!(commands[1], Command::SetFusion(FusionChoice::Pyramid));
    let Some(Command::SetParameter { key, value }) = commands.last().cloned() else {
        panic!("the slider sent SetParam: {commands:?}");
    };
    assert_eq!(key, ParameterKey::SmoothingRadius);
    assert!(value > 16.0, "the radius rose to {value}");

    // With a changed parameter Reset is enabled and sends ResetParameters.
    view.reset.enabled = true;
    let (window, log) = MethodStepProbe::open(cx, view);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.click("reset-defaults", cx);
    })
    .unwrap();
    assert_eq!(*log.borrow(), vec![Command::ResetParameters]);

    // Pyramid: its levels slider, and the activity window as a segmented control.
    let view = MethodStepProbe::view_of(Artboard::WizardPyramid);
    let (window, log) = MethodStepProbe::open(cx, view);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find(at("param-pyramid-levels", "label")).label(),
            Some("Levels")
        );
        assert_eq!(
            window.find(at("param-activity-window", "5")).checked(),
            Some(true)
        );
        window.click(at("param-activity-window", "7"), cx);
    })
    .unwrap();
    assert_eq!(
        *log.borrow(),
        vec![Command::SetParameter {
            key: ParameterKey::ActivityWindow,
            value: 7.0
        }]
    );
}
