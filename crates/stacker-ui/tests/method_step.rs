//! T59: the Method step (SCRW-02, Wizard AC 7-10).
#![cfg(feature = "fixtures")]

use gpui_kit::test::{TestQueryExt, TestWindowExt};
use gpui_kit::{AppContext as _, Entity, IntoElement as _, Role, TestAppContext, point, px};
use stacker_core::api::{Command, FusionChoice, MethodView, ParamKey, TransformChoice, WizardBody};
use stacker_ui::fixtures::{Artboard, fixture};
use stacker_ui::screens::MethodStep;
use stacker_ui_fixtures::{CommandLog, CommandRecorder, ProbeWindow, WidgetProbe};
use std::cell::RefCell;
use std::rc::Rc;

fn method_of(artboard: Artboard) -> MethodView {
    let WizardBody::Method(method) = fixture(artboard).wizard.expect("a wizard").body else {
        panic!("the Method step");
    };
    method
}

fn open(cx: &mut TestAppContext, view: MethodView) -> (gpui_kit::AnyWindowHandle, CommandLog) {
    let (dispatch, log) = CommandRecorder::recording();
    let slot: Rc<RefCell<Option<Entity<MethodStep>>>> = Rc::default();
    let (window, _) = WidgetProbe::open(cx, 1280.0, 1400.0, move |window, cx| {
        let step = slot
            .borrow_mut()
            .get_or_insert_with(|| cx.new(|_| MethodStep::new(dispatch.clone())))
            .clone();
        step.update(cx, |s, cx| s.set_view(&view, window, cx));
        step.into_any_element()
    });
    (window, log)
}

#[gpui_kit::test]
fn method_step_dispatches_choices_and_params(cx: &mut TestAppContext) {
    // WizMethod at defaults: Reset is disabled, Auto and Depth map are chosen.
    let mut view = method_of(Artboard::WizMethod);
    assert!(!view.reset.enabled);
    let (window, log) = open(cx, view.clone());
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("reset-defaults").label(), Some("Reset to defaults"));
        assert_eq!(w.find("reset-defaults").disabled(), Some(true));
        // A click on the disabled Reset sends nothing.
        w.click("reset-defaults", cx);
        assert_eq!(
            w.find(ProbeWindow::at("alignment", "Auto")).checked(),
            Some(true)
        );
        assert_eq!(
            w.find(ProbeWindow::at("fusion", "DepthMap")).checked(),
            Some(true)
        );
        // The depth-map parameters show, not the pyramid ones.
        assert_eq!(
            w.find(ProbeWindow::at("param-smoothing-radius", "label"))
                .label(),
            Some("Smoothing radius")
        );
        assert!(
            w.try_find(ProbeWindow::at("param-pyramid-levels", "label"))
                .is_none()
        );

        w.click(ProbeWindow::at("alignment", "Similarity"), cx);
        w.click(ProbeWindow::at("fusion", "Pyramid"), cx);
        // A drag along the radius slider raises it above its 16 px.
        let slider = w
            .find_all_by_role(Role::Slider)
            .into_iter()
            .next()
            .expect("a slider");
        let b = slider.bounds();
        let y = b.origin.y + b.size.height / 2.0;
        w.drag(
            point(b.origin.x + px(2.0), y),
            point(b.origin.x + b.size.width, y),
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
    let Some(Command::SetParam { key, value }) = commands.last().cloned() else {
        panic!("the slider sent SetParam: {commands:?}");
    };
    assert_eq!(key, ParamKey::SmoothingRadius);
    assert!(value > 16.0, "the radius rose to {value}");

    // With a changed parameter Reset is enabled and sends ResetParams.
    view.reset.enabled = true;
    let (window, log) = open(cx, view);
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        w.click("reset-defaults", cx);
    })
    .unwrap();
    assert_eq!(*log.borrow(), vec![Command::ResetParams]);

    // Pyramid: its levels slider, and the activity window as a segmented control.
    let view = method_of(Artboard::WizPyramid);
    let (window, log) = open(cx, view);
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(
            w.find(ProbeWindow::at("param-pyramid-levels", "label"))
                .label(),
            Some("Levels")
        );
        assert_eq!(
            w.find(ProbeWindow::at("param-activity-window", "5"))
                .checked(),
            Some(true)
        );
        w.click(ProbeWindow::at("param-activity-window", "7"), cx);
    })
    .unwrap();
    assert_eq!(
        *log.borrow(),
        vec![Command::SetParam {
            key: ParamKey::ActivityWindow,
            value: 7.0
        }]
    );
}
