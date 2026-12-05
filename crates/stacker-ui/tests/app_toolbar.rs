//! T48: the app toolbar (SCRB-01, Browser AC 24 and 27).
#![cfg(feature = "fixtures")]

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, ElementId, IntoElement, ParentElement as _, TestAppContext, div, px,
};
use stacker_core::api::{Command, ToolbarView};
use stacker_ui::fixtures::{Artboard, fixture};
use stacker_ui::widgets::{AppToolbar, FolderGrid};
use stacker_ui_fixtures::{CommandRecorder, WidgetProbe};
use std::path::PathBuf;
use ui_kit::TileGridState;

fn at(root: &'static str, name: &'static str) -> ElementId {
    (ElementId::from(root), name).into()
}

fn toolbar_of(artboard: Artboard) -> ToolbarView {
    fixture(artboard).browser.toolbar
}

#[gpui_kit::test]
fn up_breadcrumb_and_folder_tile_open_folder(cx: &mut TestAppContext) {
    let (dispatch, log) = CommandRecorder::recording();
    let view = toolbar_of(Artboard::Main);
    let folders = fixture(Artboard::Main).browser.folders;
    let state = TileGridState::new();
    let (window, _) = WidgetProbe::open(cx, 1440.0, 200.0, move |_, _| {
        div()
            .child(AppToolbar::new(&view, dispatch.clone()))
            .child(FolderGrid::new(
                &folders,
                &state,
                px(1384.0),
                dispatch.clone(),
            ))
            .into_any_element()
    });
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        // Up, a crumb before the last, and Group Automatically each send their command.
        assert_eq!(w.find("up").label(), Some("Up one folder"));
        assert_ne!(w.find("up").disabled(), Some(true));
        w.click("up", cx);
        w.click(at("path", "crumb-1"), cx);
        w.click("group-automatically", cx);
        // A folder tile opens its subfolder.
        w.click(("folder", 0usize), cx);
        // The current crumb is not a button.
        assert!(w.try_find(at("path", "crumb-2")).is_none());
        assert_eq!(w.find(at("path", "current")).label(), Some("Macro"));
    })
    .unwrap();
    assert_eq!(
        *log.borrow(),
        vec![
            Command::OpenParent,
            Command::OpenFolder(PathBuf::from("/home/ana/Pictures")),
            Command::GroupAutomatically,
            Command::OpenSubfolder("stacked".into()),
        ]
    );
}

#[gpui_kit::test]
fn toolbar_hides_focus_stacking_during_batch(cx: &mut TestAppContext) {
    // Main: two groups are checked, so the button shows with its badge and opens the wizard.
    let (dispatch, log) = CommandRecorder::recording();
    let view = toolbar_of(Artboard::Main);
    assert!(view.stack_action.is_some());
    let (window, _) = WidgetProbe::open(cx, 1440.0, 120.0, move |_, _| {
        AppToolbar::new(&view, dispatch.clone()).into_any_element()
    });
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("focus-stacking").label(), Some("Focus stacking"));
        w.click("focus-stacking", cx);
    })
    .unwrap();
    assert_eq!(*log.borrow(), vec![Command::OpenWizard]);

    // Locked: a batch runs, so the core hands over no action and the button is gone.
    let (dispatch, _) = CommandRecorder::recording();
    let view = toolbar_of(Artboard::Locked);
    assert!(view.stack_action.is_none());
    let (window, _) = WidgetProbe::open(cx, 1440.0, 120.0, move |_, _| {
        AppToolbar::new(&view, dispatch.clone()).into_any_element()
    });
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("focus-stacking").is_none());
        assert!(w.try_find("group-automatically").is_some());
        assert!(w.try_find("preferences").is_some());
    })
    .unwrap();
}
