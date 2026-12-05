//! T58: the Frames step (SCRW-01, Wizard AC 2, 4, 5).
#![cfg(feature = "fixtures")]

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext as _, Entity, IntoElement as _, TestAppContext};
use stacker_core::api::{FramesView, WizardBody};
use stacker_ui::fixtures::{Artboard, fixture};
use stacker_ui::screens::FramesStep;
use stacker_ui_fixtures::{CommandRecorder, WidgetProbe};
use std::cell::RefCell;
use std::rc::Rc;

fn frames_of(artboard: Artboard) -> FramesView {
    let WizardBody::Frames(frames) = fixture(artboard).wizard.expect("a wizard").body else {
        panic!("the Frames step");
    };
    frames
}

fn open(cx: &mut TestAppContext, view: FramesView) -> gpui_kit::AnyWindowHandle {
    let (dispatch, _log) = CommandRecorder::recording();
    let slot: Rc<RefCell<Option<Entity<FramesStep>>>> = Rc::default();
    WidgetProbe::open(cx, 1280.0, 800.0, move |_, cx| {
        let step = slot
            .borrow_mut()
            .get_or_insert_with(|| {
                let step = cx.new(|_| FramesStep::new(Rc::new(|_, _| None), dispatch.clone()));
                step.update(cx, |s, cx| s.set_view(&view, cx));
                step
            })
            .clone();
        step.into_any_element()
    })
    .0
}

#[gpui_kit::test]
fn frames_step_renders_groups_from_view(cx: &mut TestAppContext) {
    // WizFrames: the intro and three panels with every frame on.
    let view = frames_of(Artboard::WizFrames);
    let window = open(cx, view.clone());
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("frames-intro").label(), Some(view.intro.as_str()));
        for group in &view.groups {
            let g = group.group.0;
            assert!(
                w.try_find(("frames-card", g)).is_some(),
                "card of group {g}"
            );
            assert_eq!(
                w.find(("frames-title", g)).label(),
                Some(group.title.as_str())
            );
            assert_eq!(
                w.find(("frames-summary", g)).label(),
                Some(group.summary.as_str())
            );
            assert!(w.try_find(("frames-error", g)).is_none());
        }
        // The first frame of the first group is drawn with its switch on.
        let first = view.groups[0].frames[0].item.0;
        assert_eq!(
            w.find((gpui_kit::ElementId::from(("frame", first)), "switch"))
                .checked(),
            Some(true)
        );
    })
    .unwrap();

    // WizError: the group with one frame shows its error and an outline.
    let view = frames_of(Artboard::WizError);
    let bad = view
        .groups
        .iter()
        .find(|g| g.error.is_some())
        .expect("a group with an error")
        .clone();
    let window = open(cx, view.clone());
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(
            w.find(("frames-error", bad.group.0)).label(),
            bad.error.as_deref()
        );
        for group in view.groups.iter().filter(|g| g.group != bad.group) {
            assert!(w.try_find(("frames-error", group.group.0)).is_none());
        }
    })
    .unwrap();
}
