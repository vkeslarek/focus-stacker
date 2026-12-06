//! T48: the application toolbar (SCRB-01, Browser AC 24 and 27).
#![cfg(feature = "fixtures")]

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext as _, IntoElement, ParentElement as _, TestAppContext, div, px};
use stacker_core::api::{Command, ToolbarView};
use stacker_ui::fixtures::Artboard;
use stacker_ui::widgets::{ApplicationToolbar, FolderGrid};
use stacker_ui_fixtures::{CommandRecorder, ProbeWindow, WidgetProbe};
use std::path::PathBuf;
use ui_kit::TileGridState;

/// The toolbar view-data of the artboards.
struct ArtboardToolbar;

impl ArtboardToolbar {
    /// The toolbar `artboard` shows.
    fn of(artboard: Artboard) -> ToolbarView {
        artboard.fixture().browser.toolbar
    }
}

/// The up button, a breadcrumb and a folder tile each send the command that opens their folder.
#[gpui_kit::test]
fn up_breadcrumb_and_folder_tile_open_folder(cx: &mut TestAppContext) {
    let (dispatch, log) = CommandRecorder::recording();
    let view = ArtboardToolbar::of(Artboard::Main);
    let folders = Artboard::Main.fixture().browser.folders;
    let state = TileGridState::new();
    let (window, _) = WidgetProbe::open(cx, 1440.0, 200.0, move |_, _| {
        div()
            .child(ApplicationToolbar::new(&view, dispatch.clone()))
            .child(FolderGrid::new(
                &folders,
                &state,
                px(1384.0),
                dispatch.clone(),
            ))
            .into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        // Up, a crumb before the last, and Group Automatically each send their command.
        assert_eq!(window.find("up").label(), Some("Up one folder"));
        assert_ne!(window.find("up").disabled(), Some(true));
        window.click("up", cx);
        window.click(ProbeWindow::at("path", "crumb-1"), cx);
        window.click("group-automatically", cx);
        // A folder tile opens its subfolder.
        window.click(("folder", 0usize), cx);
        // The current crumb is not a button.
        assert!(
            window
                .try_find(ProbeWindow::at("path", "crumb-2"))
                .is_none()
        );
        assert_eq!(
            window.find(ProbeWindow::at("path", "current")).label(),
            Some("Macro")
        );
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

/// The toolbar hides the Focus stacking button while a batch runs.
#[gpui_kit::test]
fn toolbar_hides_focus_stacking_during_batch(cx: &mut TestAppContext) {
    // Main: two groups are checked, so the button shows with its badge and opens the wizard.
    let (dispatch, log) = CommandRecorder::recording();
    let view = ArtboardToolbar::of(Artboard::Main);
    assert!(view.stack_action.is_some());
    let (window, _) = WidgetProbe::open(cx, 1440.0, 120.0, move |_, _| {
        ApplicationToolbar::new(&view, dispatch.clone()).into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("focus-stacking").label(),
            Some("Focus stacking")
        );
        window.click("focus-stacking", cx);
    })
    .unwrap();
    assert_eq!(*log.borrow(), vec![Command::OpenWizard]);

    // Locked: a batch runs, so the core hands over no action and the button is gone.
    let (dispatch, _) = CommandRecorder::recording();
    let view = ArtboardToolbar::of(Artboard::Locked);
    assert!(view.stack_action.is_none());
    let (window, _) = WidgetProbe::open(cx, 1440.0, 120.0, move |_, _| {
        ApplicationToolbar::new(&view, dispatch.clone()).into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("focus-stacking").is_none());
        assert!(window.try_find("group-automatically").is_some());
        assert!(window.try_find("preferences").is_some());
    })
    .unwrap();
}

/// The Uncheck all button next to Focus stacking dispatches `UncheckAllGroups`.
#[gpui_kit::test]
fn toolbar_uncheck_all_dispatches_the_command(cx: &mut TestAppContext) {
    let (dispatch, log) = CommandRecorder::recording();
    let view = ArtboardToolbar::of(Artboard::Main);
    let (window, _) = WidgetProbe::open(cx, 1440.0, 120.0, move |_, _| {
        ApplicationToolbar::new(&view, dispatch.clone()).into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window.find("uncheck-all-groups").label(),
            Some("Uncheck all")
        );
        window.click("uncheck-all-groups", cx);
    })
    .unwrap();
    assert_eq!(*log.borrow(), vec![Command::UncheckAllGroups]);
}
