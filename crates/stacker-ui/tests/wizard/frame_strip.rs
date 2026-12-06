//! T57: the frame strip of a group panel (SCRW-01, Wizard AC 2, 3, 6).
#![cfg(feature = "fixtures")]

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext as _, Entity, IntoElement as _, TestAppContext};
use stacker_core::api::{Command, FramesOperation, GroupId, ItemId};
use stacker_ui::fixtures::Artboard;
use stacker_ui::widgets::FrameStrip;
use stacker_ui_fixtures::{CommandRecorder, Core, SyntheticFolder, TemporaryFolder, WidgetProbe};
use std::cell::RefCell;
use std::rc::Rc;

/// The frame groups of the artboards.
struct FrameStripFixture;

impl FrameStripFixture {
    /// The first frame group of the Frames step of `artboard`.
    fn group(artboard: Artboard) -> stacker_core::api::FrameGroupView {
        let wizard = artboard.fixture().wizard.expect("a wizard");
        let stacker_core::api::WizardBody::Frames(frames) = wizard.body else {
            panic!("the Frames step");
        };
        frames.groups[0].clone()
    }
}

/// The quick actions of a frame strip send their commands: all on, all off and invert.
#[gpui_kit::test]
fn frame_strip_quick_actions_dispatch(cx: &mut TestAppContext) {
    let view = FrameStripFixture::group(Artboard::WizardFrames);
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
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find(("frames-title", group.0)).label(),
            Some("Group 1")
        );
        assert_eq!(
            window.find(("frames-all-on", group.0)).label(),
            Some("All on")
        );
        assert_eq!(
            window.find(("frames-all-off", group.0)).label(),
            Some("All off")
        );
        assert_eq!(
            window.find(("frames-invert", group.0)).label(),
            Some("Invert")
        );
        window.click(("frames-all-on", group.0), cx);
        window.click(("frames-all-off", group.0), cx);
        window.click(("frames-invert", group.0), cx);
    })
    .unwrap();
    let frames_command = |operation| Command::SetGroupFrames { group, operation };
    assert_eq!(
        *log.borrow(),
        vec![
            frames_command(FramesOperation::AllOn),
            frames_command(FramesOperation::AllOff),
            frames_command(FramesOperation::Invert)
        ]
    );
}

/// Switching a frame off dims its card and updates the counts of the strip.
#[gpui_kit::test]
fn frame_switch_off_marks_the_card_dimmed_and_updates_counts(cx: &mut TestAppContext) {
    // A real core over four frames in one group; the strip reads its view.
    let folder = TemporaryFolder::create("frame_strip_switch");
    SyntheticFolder::write_bracket(&folder, "f", 4, 1_000);
    let core = Core::open(&folder);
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
        strip.update(cx, |frame_strip, cx| frame_strip.set_view(&view, cx));
        strip.into_any_element()
    });
    let switch = |item: ItemId| (gpui_kit::ElementId::from(("frame", item.0)), "switch");
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find(switch(ItemId(1))).checked(), Some(true));
        // Switching frame 1 off turns its switch off and the core recounts.
        window.click(switch(ItemId(1)), cx);
        window.render_frame(cx);
        assert_eq!(window.find(switch(ItemId(1))).checked(), Some(false));
        assert_eq!(window.find(switch(ItemId(0))).checked(), Some(true));
    })
    .unwrap();
    let after = core.frames().groups[0].clone();
    assert_eq!(after.summary, "4 frames · 3 on");
    assert!(!after.frames[1].on);
    assert_eq!(after.group, GroupId(1));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find(("frames-summary", 1u32)).label(),
            Some("4 frames · 3 on")
        );
    })
    .unwrap();
}
