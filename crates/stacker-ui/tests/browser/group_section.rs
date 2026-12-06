//! T51: group sections (SCRB-01 to SCRB-03, Browser AC 7, 8, 12, 18, 23).
#![cfg(feature = "fixtures")]

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, IntoElement, ParentElement as _, Styled as _, TestAppContext, div, px,
};
use stacker_core::api::{
    ActionView, ChipView, Command, GroupId, ItemId, SectionKey, SectionView, Tone,
};
use stacker_ui::dispatch::Images;
use stacker_ui::fixtures::Artboard;
use stacker_ui::widgets::{DragGhost, GroupSection};
use stacker_ui_fixtures::{CommandRecorder, ProbeWindow, WidgetProbe};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;
use ui_kit::TileGridState;
use ui_kit::components::tooltip::TOOLTIP_BODY_ID;

/// The width in pixels of the grid the sections are drawn in.
const WIDTH: f32 = 1384.0;

/// Sections drawn from view-data.
struct SectionFixture;

impl SectionFixture {
    /// An image source that has no image for any item.
    fn no_images() -> Images {
        Rc::new(|_, _| None)
    }

    /// The section `key` of the fixture of `artboard`.
    fn of(artboard: Artboard, key: SectionKey) -> SectionView {
        artboard
            .fixture()
            .browser
            .sections
            .into_iter()
            .find(|section| section.key == key)
            .expect("a section")
    }
}

/// A drag shows its ghost and the drop hint on the target group, and dropping sends the move command.
#[gpui_kit::test]
fn drag_shows_ghost_and_drop_hint(cx: &mut TestAppContext) {
    let at = |root: gpui_kit::ElementId, name: &'static str| ProbeWindow::at_element(root, name);
    let drag_fixture = Artboard::Drag.fixture();
    let preview = drag_fixture.drag.expect("a drag ghost");
    let target = SectionFixture::of(Artboard::Drag, SectionKey::Group(GroupId(2)));
    let other = SectionFixture::of(Artboard::Drag, SectionKey::Group(GroupId(1)));
    let ungrouped = SectionFixture::of(Artboard::Drag, SectionKey::Ungrouped);
    assert!(target.accepts_drop && other.accepts_drop && !ungrouped.accepts_drop);

    // The selected tiles are what the drag lifts, and only while it lasts.
    assert_eq!(
        GroupSection::drag_sources(&ungrouped, Some(&preview)),
        vec![ItemId(17), ItemId(18)]
    );
    assert!(GroupSection::drag_sources(&ungrouped, None).is_empty());

    let (dispatch, log) = CommandRecorder::recording();
    let hovered: Rc<RefCell<Vec<(ItemId, GroupId)>>> = Rc::default();
    let hover_log = hovered.clone();
    let grid = TileGridState::new();
    let shown = preview.clone();
    let (window, _) = WidgetProbe::open(cx, 1440.0, 1100.0, move |_, _| {
        let hover_log = hover_log.clone();
        let section = |view: &SectionView, over: Option<&_>| {
            let hover_log = hover_log.clone();
            GroupSection::new(
                view,
                &grid,
                px(WIDTH),
                140,
                SectionFixture::no_images(),
                dispatch.clone(),
            )
            .drag_over(over)
            .on_drag_hover(move |item, group, _, _, _| hover_log.borrow_mut().push((item, group)))
        };
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(section(&other, None))
            .child(section(&target, Some(&shown)))
            .child(section(&ungrouped, Some(&shown)))
            .child(DragGhost::new(&shown, SectionFixture::no_images()))
            .into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        // The target header is dashed with the hint; the others show none.
        assert_eq!(
            window
                .find(at(at(("group", 2u32).into(), "header"), "drop-hint"))
                .label(),
            Some("Drop to add 2 frames to Group 2")
        );
        assert!(
            window
                .try_find(at(at(("group", 1u32).into(), "header"), "drop-hint"))
                .is_none()
        );
        // The ungrouped section takes no drop, so it shows no hint.
        assert!(
            window
                .try_find(at(at("ungrouped".into(), "header"), "drop-hint"))
                .is_none()
        );
        // The ghost: a count badge and the caption.
        assert_eq!(
            window.find(at("drag-ghost".into(), "count")).label(),
            Some("2")
        );
        assert_eq!(
            window.find(at("drag-ghost".into(), "caption")).label(),
            Some("Move 2 frames to Group 2")
        );
        // A tile is as tall as `tile_height` says.
        let tile = window.find(("item", 1u32)).bounds().size;
        // The grid shares the row out, so a tile is a little wider than 140 px.
        assert!(tile.width >= px(140.0) && tile.width < px(160.0));
        assert!(
            (f32::from(tile.height) - GroupSection::tile_height(f32::from(tile.width))).abs() < 1.0,
            "{tile:?}"
        );

        // Dropping tile 17 on Group 2 asks the core to move it there.
        window.drag_to(("item", 17u32), ("group", 2u32), cx);
    })
    .unwrap();
    assert_eq!(
        *log.borrow(),
        vec![Command::DropOnGroup {
            dragged: ItemId(17),
            group: GroupId(2)
        }]
    );
    assert!(hovered.borrow().contains(&(ItemId(17), GroupId(2))));
}

/// A locked group refuses selection and shows its tooltip.
#[gpui_kit::test]
fn locked_group_refuses_selection_and_shows_tooltip(cx: &mut TestAppContext) {
    let mut locked = SectionFixture::of(Artboard::Locked, SectionKey::Group(GroupId(1)));
    let mut target = SectionFixture::of(Artboard::Locked, SectionKey::Group(GroupId(3)));
    // The target would take a drop; only the lock on the source refuses the drag.
    target.accepts_drop = true;
    for tile in &mut target.tiles {
        tile.interactive = true;
    }
    target.lock_note = None;
    assert!(locked.lock_note.is_some() && !locked.tiles[0].interactive);
    locked.accepts_drop = false;

    let (dispatch, log) = CommandRecorder::recording();
    let grid = TileGridState::new();
    let (window, _) = WidgetProbe::open(cx, 1440.0, 700.0, move |_, _| {
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(GroupSection::new(
                &locked,
                &grid,
                px(WIDTH),
                140,
                SectionFixture::no_images(),
                dispatch.clone(),
            ))
            .child(GroupSection::new(
                &target,
                &TileGridState::new(),
                px(WIDTH),
                140,
                SectionFixture::no_images(),
                dispatch.clone(),
            ))
            .into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let header = ProbeWindow::at_element(("group", 1u32), "header");
        assert_eq!(
            window
                .find(ProbeWindow::at_element(header.clone(), "note"))
                .label(),
            Some("Locked while stacking")
        );
        // Selecting, the header checkbox and Delete group are refused.
        assert_eq!(window.find(("item", 1u32)).disabled(), Some(true));
        assert_eq!(
            window
                .find(ProbeWindow::at_element(header.clone(), "checkbox"))
                .disabled(),
            Some(true)
        );
        assert_eq!(window.find(("delete-group", 1u32)).disabled(), Some(true));
        window.click(("item", 1u32), cx);
        window.click(ProbeWindow::at_element(header, "checkbox"), cx);
        window.click(("delete-group", 1u32), cx);
        // Dragging a locked tile onto a group that takes drops moves nothing.
        window.drag_to(("item", 1u32), ("group", 3u32), cx);
        // An unlocked group's tile selects.
        window.click(("item", 11u32), cx);

        window.hover(("delete-group", 1u32), cx);
    })
    .unwrap();
    cx.executor().advance_clock(Duration::from_millis(800));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find(TOOLTIP_BODY_ID).label(),
            Some("Locked while this group is in the stacking batch")
        );
    })
    .unwrap();
    use stacker_core::api::SelectMode;
    assert_eq!(
        *log.borrow(),
        vec![Command::SelectItem {
            item: ItemId(11),
            mode: SelectMode::Single
        }]
    );
}

/// The Show action of a finished group sends the command that reveals its output file.
#[gpui_kit::test]
fn show_output_reveals_file(cx: &mut TestAppContext) {
    let mut done = SectionFixture::of(Artboard::Main, SectionKey::Group(GroupId(1)));
    done.chip = Some(ChipView {
        label: "Stacked".into(),
        tone: Tone::Success,
    });
    done.reveal = Some(ActionView {
        label: "Show IMG_9712_stack.tif".into(),
        enabled: true,
        tooltip: None,
    });
    let plain = SectionFixture::of(Artboard::Main, SectionKey::Group(GroupId(2)));
    assert!(plain.reveal.is_none());

    let (dispatch, log) = CommandRecorder::recording();
    let grid = TileGridState::new();
    let (window, _) = WidgetProbe::open(cx, 1440.0, 700.0, move |_, _| {
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(GroupSection::new(
                &done,
                &grid,
                px(WIDTH),
                140,
                SectionFixture::no_images(),
                dispatch.clone(),
            ))
            .child(GroupSection::new(
                &plain,
                &TileGridState::new(),
                px(WIDTH),
                140,
                SectionFixture::no_images(),
                dispatch.clone(),
            ))
            .into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let header = ProbeWindow::at_element(("group", 1u32), "header");
        // The header reads checkbox, name, count, first – last, chip.
        assert_eq!(
            window
                .find(ProbeWindow::at_element(header.clone(), "title"))
                .label(),
            Some("Group 1")
        );
        assert_eq!(
            window
                .find(ProbeWindow::at_element(header.clone(), "count"))
                .label(),
            Some("5 frames")
        );
        assert_eq!(
            window
                .find(ProbeWindow::at_element(header.clone(), "meta"))
                .label(),
            Some("IMG_0001.CR3 – IMG_0005.CR3")
        );
        assert_eq!(
            window
                .find(ProbeWindow::at_element(header.clone(), "chip"))
                .label(),
            Some("Stacked")
        );
        assert_eq!(
            window.find(("reveal-output", 1u32)).label(),
            Some("Show IMG_9712_stack.tif")
        );
        assert!(window.try_find(("reveal-output", 2u32)).is_none());
        window.click(("reveal-output", 1u32), cx);
        window.click(("delete-group", 2u32), cx);
        // Group 2 is checked in Main; its box unchecks.
        window.click(
            ProbeWindow::at_element(
                ProbeWindow::at_element(("group", 2u32), "header"),
                "checkbox",
            ),
            cx,
        );
    })
    .unwrap();
    assert_eq!(
        *log.borrow(),
        vec![
            Command::RevealGroupOutput(GroupId(1)),
            Command::DeleteGroup(GroupId(2)),
            Command::SetGroupChecked {
                group: GroupId(2),
                checked: false
            },
        ]
    );
}
