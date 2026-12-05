//! T52: the floating selection bar (SCRB-01, Browser AC 21 and 22).
#![cfg(feature = "fixtures")]

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext as _, IntoElement, TestAppContext, Window};
use stacker_core::api::{Command, ItemId, SelectMode, Stacker};
use stacker_ui::dispatch::Dispatch;
use stacker_ui::fixtures::{Artboard, fixture};
use stacker_ui::widgets::SelectionBar;
use stacker_ui_fixtures::{
    CommandRecorder, ProbeWindow, SyntheticFolder, TemporaryFolder, WidgetProbe,
};
use std::cell::RefCell;
use std::rc::Rc;

/// The actions of the selection bar send their commands.
#[gpui_kit::test]
fn selection_bar_actions(cx: &mut TestAppContext) {
    // Main: two frames selected, none of them grouped.
    let mut view = fixture(Artboard::Main)
        .browser
        .selection
        .expect("a selection");
    assert!(view.new_group.enabled && !view.remove.enabled);
    let (dispatch, log) = CommandRecorder::recording();
    let shown = Rc::new(RefCell::new(view.clone()));
    let source = shown.clone();
    let (window, _) = WidgetProbe::open(cx, 1440.0, 400.0, move |_, _| {
        SelectionBar::new(&source.borrow(), dispatch.clone()).into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            window
                .find(ProbeWindow::at("selection-bar", "label"))
                .label(),
            Some("2 frames selected")
        );
        assert_eq!(
            window.find("new-group-from-selection").label(),
            Some("New group from selection")
        );
        assert_eq!(
            window.find("remove-from-group").label(),
            Some("Remove from group")
        );
        assert_eq!(
            window.find("clear-selection").label(),
            Some("Clear selection")
        );
        // Remove is disabled while no selected item is grouped, and ignores clicks.
        assert_eq!(window.find("remove-from-group").disabled(), Some(true));
        assert_ne!(
            window.find("new-group-from-selection").disabled(),
            Some(true)
        );
        window.click("remove-from-group", cx);
        window.click("new-group-from-selection", cx);
    })
    .unwrap();
    assert_eq!(*log.borrow(), vec![Command::NewGroupFromSelection]);

    // With a grouped item selected, Remove is enabled and sends its command.
    view.remove.enabled = true;
    *shown.borrow_mut() = view;
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_ne!(window.find("remove-from-group").disabled(), Some(true));
        window.click("remove-from-group", cx);
    })
    .unwrap();
    assert_eq!(
        *log.borrow(),
        vec![
            Command::NewGroupFromSelection,
            Command::RemoveSelectionFromGroup
        ]
    );
}

/// Clearing the selection hides the selection bar.
#[gpui_kit::test]
fn clear_selection_hides_bar(cx: &mut TestAppContext) {
    // A real core over three frames: the bar is drawn from its selection view.
    let folder = TemporaryFolder::create("selection_bar_clear");
    SyntheticFolder::write_bracket(&folder, "f", 3, 1_000);
    let mut stacker = Stacker::new(std::sync::Arc::new(|| {}));
    stacker.execute(Command::OpenFolder(folder)).unwrap();
    for (item, mode) in [(0, SelectMode::Single), (1, SelectMode::Toggle)] {
        stacker
            .execute(Command::SelectItem {
                item: ItemId(item),
                mode,
            })
            .unwrap();
    }
    let selection = stacker.browser().selection.expect("a selection");
    assert_eq!(selection.text, "2 frames selected");
    let stacker = Rc::new(RefCell::new(stacker));

    let core = stacker.clone();
    let dispatch: Dispatch = Rc::new(move |command, _: &mut Window, _| {
        core.borrow_mut().execute(command).unwrap();
    });
    let core = stacker.clone();
    let (window, _) = WidgetProbe::open(cx, 1440.0, 400.0, move |_, _| {
        match core.borrow().browser().selection {
            Some(view) => SelectionBar::new(&view, dispatch.clone()).into_any_element(),
            None => gpui_kit::div().into_any_element(),
        }
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.try_find("selection-bar").is_some());
        window.click("clear-selection", cx);
        window.render_frame(cx);
        // Nothing stays selected and the bar is gone.
        assert!(window.try_find("selection-bar").is_none());
    })
    .unwrap();
    assert!(stacker.borrow().browser().selection.is_none());
    assert!(
        stacker
            .borrow()
            .browser()
            .sections
            .iter()
            .flat_map(|section| &section.tiles)
            .all(|tile| !tile.selected)
    );
}
