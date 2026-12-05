//! T57: the frame strip of a group panel (SCRW-01, Wizard AC 2, 3, 6).
#![cfg(feature = "fixtures")]

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext as _, Entity, IntoElement as _, TestAppContext};
use stacker_core::api::{Command, FramesOp, GroupId, ItemId};
use stacker_ui::fixtures::{Artboard, fixture};
use stacker_ui::widgets::FrameStrip;
use stacker_ui_fixtures::{CommandRecorder, Core, SyntheticFolder, TemporaryFolder, WidgetProbe};
use std::cell::RefCell;
use std::rc::Rc;

fn frame_group(artboard: Artboard) -> stacker_core::api::FrameGroupView {
    let wizard = fixture(artboard).wizard.expect("a wizard");
    let stacker_core::api::WizardBody::Frames(frames) = wizard.body else {
        panic!("the Frames step");
    };
    frames.groups[0].clone()
}

#[gpui_kit::test]
fn frame_strip_quick_actions_dispatch(cx: &mut TestAppContext) {
    let view = frame_group(Artboard::WizFrames);
    let group = view.group;
    let (dispatch, log) = CommandRecorder::recording();
    let slot: Rc<RefCell<Option<Entity<FrameStrip>>>> = Rc::default();
    let (window, _) = WidgetProbe::open(cx, 1280.0, 300.0, move |_, cx| {
        let strip = slot
            .borrow_mut()
            .get_or_insert_with(|| {
                cx.new(|cx| FrameStrip::new(&view, Rc::new(|_, _| None), dispatch.clone(), cx))
            })
            .clone();
        strip.into_any_element()
    });
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find(("frames-title", group.0)).label(), Some("Group 1"));
        assert_eq!(w.find(("frames-all-on", group.0)).label(), Some("All on"));
        assert_eq!(w.find(("frames-all-off", group.0)).label(), Some("All off"));
        assert_eq!(w.find(("frames-invert", group.0)).label(), Some("Invert"));
        w.click(("frames-all-on", group.0), cx);
        w.click(("frames-all-off", group.0), cx);
        w.click(("frames-invert", group.0), cx);
    })
    .unwrap();
    let act = |op| Command::SetGroupFrames { group, op };
    assert_eq!(
        *log.borrow(),
        vec![
            act(FramesOp::AllOn),
            act(FramesOp::AllOff),
            act(FramesOp::Invert)
        ]
    );
}

#[gpui_kit::test]
fn frame_switch_off_dims_and_updates_counts(cx: &mut TestAppContext) {
    // A real core over four frames in one group; the strip reads its view.
    let dir = TemporaryFolder::create("frame_strip_switch");
    SyntheticFolder::write_bracket(&dir, "f", 4, 1_000);
    let core = Core::open(&dir);
    core.settle_thumbnails();
    core.open_wizard(&[(0, 3)]);
    let first = core.frames().groups[0].clone();
    assert_eq!(first.summary, "4 frames · 4 on");

    let dispatch = core.dispatch();
    let slot: Rc<RefCell<Option<Entity<FrameStrip>>>> = Rc::default();
    let shown = core.clone();
    let (window, _) = WidgetProbe::open(cx, 1280.0, 300.0, move |_, cx| {
        let view = shown.frames().groups[0].clone();
        let strip = slot
            .borrow_mut()
            .get_or_insert_with(|| {
                cx.new(|cx| FrameStrip::new(&view, Rc::new(|_, _| None), dispatch.clone(), cx))
            })
            .clone();
        strip.update(cx, |s, cx| s.set_view(&view, cx));
        strip.into_any_element()
    });
    let switch = |item: ItemId| (gpui_kit::ElementId::from(("frame", item.0)), "switch");
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find(switch(ItemId(1))).checked(), Some(true));
        // Switching frame 1 off turns its switch off and the core recounts.
        w.click(switch(ItemId(1)), cx);
        w.render_frame(cx);
        assert_eq!(w.find(switch(ItemId(1))).checked(), Some(false));
        assert_eq!(w.find(switch(ItemId(0))).checked(), Some(true));
    })
    .unwrap();
    let after = core.frames().groups[0].clone();
    assert_eq!(after.summary, "4 frames · 3 on");
    assert!(!after.frames[1].on);
    assert_eq!(after.group, GroupId(1));
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(
            w.find(("frames-summary", 1u32)).label(),
            Some("4 frames · 3 on")
        );
    })
    .unwrap();
}
