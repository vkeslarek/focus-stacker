//! T58: the Frames step (SCRW-01, Wizard AC 2, 4, 5).
#![cfg(feature = "fixtures")]

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext as _, Entity, IntoElement as _, TestAppContext};
use stacker_core::api::{FramesView, WizardBody};
use stacker_ui::fixtures::Artboard;
use stacker_ui::screens::FramesStep;
use stacker_ui_fixtures::{CommandRecorder, WidgetProbe};
use std::cell::RefCell;
use std::rc::Rc;

/// Draws the Frames step from view-data.
struct FramesStepProbe;

impl FramesStepProbe {
    /// The Frames step view-data of `artboard`.
    fn view_of(artboard: Artboard) -> FramesView {
        let WizardBody::Frames(frames) = artboard.fixture().wizard.expect("a wizard").body else {
            panic!("the Frames step");
        };
        frames
    }

    /// Opens a headless window that draws the Frames step from `view`.
    fn open(cx: &mut TestAppContext, view: FramesView) -> gpui_kit::AnyWindowHandle {
        let (dispatch, _log) = CommandRecorder::recording();
        let slot: Rc<RefCell<Option<Entity<FramesStep>>>> = Rc::default();
        WidgetProbe::open(cx, 1280.0, 800.0, move |_, cx| {
            let step = slot
                .borrow_mut()
                .get_or_insert_with(|| {
                    let step = cx.new(|_| FramesStep::new(Rc::new(|_, _| None), dispatch.clone()));
                    step.update(cx, |frames_step, cx| frames_step.set_view(&view, cx));
                    step
                })
                .clone();
            step.into_any_element()
        })
        .0
    }
}

/// The Frames step renders each group of its view-data: card, title, summary and error.
#[gpui_kit::test]
fn frames_step_renders_groups_from_view(cx: &mut TestAppContext) {
    // WizardFrames: the intro and three panels with every frame on.
    let view = FramesStepProbe::view_of(Artboard::WizardFrames);
    let window = FramesStepProbe::open(cx, view.clone());
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("frames-intro").label(),
            Some(view.introduction.as_str())
        );
        for group in &view.groups {
            let group_number = group.group.0;
            assert!(
                window.try_find(("frames-card", group_number)).is_some(),
                "card of group {group_number}"
            );
            assert_eq!(
                window.find(("frames-title", group_number)).label(),
                Some(group.title.as_str())
            );
            assert_eq!(
                window.find(("frames-summary", group_number)).label(),
                Some(group.summary.as_str())
            );
            assert!(window.try_find(("frames-error", group_number)).is_none());
        }
        // The first frame of the first group is drawn with its switch on.
        let first = view.groups[0].frames[0].item.0;
        assert_eq!(
            window
                .find((gpui_kit::ElementId::from(("frame", first)), "switch"))
                .checked(),
            Some(true)
        );
    })
    .unwrap();

    // WizardError: the group with one frame shows its error and an outline.
    let view = FramesStepProbe::view_of(Artboard::WizardError);
    let bad = view
        .groups
        .iter()
        .find(|group_view| group_view.error.is_some())
        .expect("a group with an error")
        .clone();
    let window = FramesStepProbe::open(cx, view.clone());
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find(("frames-error", bad.group.0)).label(),
            bad.error.as_deref()
        );
        for group in view
            .groups
            .iter()
            .filter(|group_view| group_view.group != bad.group)
        {
            assert!(window.try_find(("frames-error", group.group.0)).is_none());
        }
    })
    .unwrap();
}
