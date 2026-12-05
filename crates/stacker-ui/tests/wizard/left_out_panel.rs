//! T61: the frames-left-out panel (SCRW-03, Wizard AC 16, 17).
#![cfg(feature = "fixtures")]

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext as _, ElementId, IntoElement as _, TestAppContext};
use stacker_core::api::{Command, GroupId, ItemId, LeftOutView, WizardBody};
use stacker_ui::fixtures::{Artboard, fixture};
use stacker_ui::widgets::LeftOutPanel;
use stacker_ui_fixtures::{CommandRecorder, ProbeWindow, WidgetProbe};
use std::cell::RefCell;
use std::rc::Rc;

/// The left-out panels of the artboards.
struct LeftOutFixture;

impl LeftOutFixture {
    /// The left-out panel of the first run of `artboard` that has one.
    fn panel_of(artboard: Artboard) -> LeftOutView {
        let WizardBody::Processing(processing) = fixture(artboard).wizard.expect("a wizard").body
        else {
            panic!("the Processing step");
        };
        processing
            .rows
            .into_iter()
            .find_map(|run| run.left_out)
            .expect("a row with frames left out")
    }
}

/// The disclosure and frame switches of the left-out panel send their commands, a suspect frame and a disabled Re-fuse send nothing, and an enabled Re-fuse sends Refuse.
#[gpui_kit::test]
fn left_out_panel_toggle_and_refuse(cx: &mut TestAppContext) {
    let at = ProbeWindow::at_element;
    // WizDone: Group 1 has an excluded frame (switchable) and a suspect one (on, locked).
    let mut view = LeftOutFixture::panel_of(Artboard::WizDone);
    assert!(view.expanded);
    assert!(!view.refuse.enabled);
    let (dispatch, log) = CommandRecorder::recording();
    let shown = Rc::new(RefCell::new(view.clone()));
    let source = shown.clone();
    let (window, _) = WidgetProbe::open(cx, 1280.0, 700.0, move |_, _| {
        LeftOutPanel::new(
            GroupId(1),
            &source.borrow(),
            Rc::new(|_, _| None),
            dispatch.clone(),
        )
        .into_any_element()
    });
    let header = ElementId::from(("left-out", 1u32));
    let row = |item: u32| ElementId::from(("left-out-row", item));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find(header.clone()).label(), Some("Frames left out"));
        assert_eq!(
            window.find(at(header.clone(), "summary")).label(),
            Some("1 excluded · 1 suspect")
        );
        // Each row names its frame, verdict and reason.
        for panel_row in &view.rows {
            assert_eq!(
                window.find(at(row(panel_row.item.0), "title")).label(),
                Some(panel_row.name.as_str())
            );
            assert_eq!(
                window.find(at(row(panel_row.item.0), "badge")).label(),
                Some(panel_row.badge.label.as_str())
            );
            assert_eq!(
                window.find(at(row(panel_row.item.0), "reason")).label(),
                Some(panel_row.reason.as_str())
            );
        }
        assert_eq!(window.find(at(row(8), "switch")).checked(), Some(false));
        assert_eq!(window.find(at(row(9), "switch")).checked(), Some(true));
        assert_eq!(window.find(at(row(9), "switch")).disabled(), Some(true));
        assert_eq!(window.find(("refuse", 1u32)).label(), Some("Re-fuse group"));
        assert_eq!(window.find(("refuse", 1u32)).disabled(), Some(true));

        // The disclosure toggles; the excluded frame switches on; the suspect
        // frame and the disabled Re-fuse send nothing.
        window.click(header.clone(), cx);
        window.click(at(row(8), "switch"), cx);
        window.click(at(row(9), "switch"), cx);
        window.click(("refuse", 1u32), cx);
    })
    .unwrap();
    assert_eq!(
        *log.borrow(),
        vec![
            Command::ToggleLeftOut(GroupId(1)),
            Command::SetFrameUsed {
                group: GroupId(1),
                item: ItemId(8),
                used: true
            },
        ]
    );

    // Once a switch differs the core enables Re-fuse, which sends Refuse.
    view.refuse.enabled = true;
    view.rows[0].used = true;
    view.rows[0].changed = true;
    *shown.borrow_mut() = view;
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find(at(row(8), "switch")).checked(), Some(true));
        window.click(("refuse", 1u32), cx);
    })
    .unwrap();
    assert_eq!(log.borrow().last(), Some(&Command::Refuse(GroupId(1))));

    // A collapsed panel draws no rows.
    let mut collapsed = LeftOutFixture::panel_of(Artboard::WizDone);
    collapsed.expanded = false;
    *shown.borrow_mut() = collapsed;
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find(at(row(8), "title")).is_none());
        assert!(window.try_find(("refuse", 1u32)).is_none());
    })
    .unwrap();
}
