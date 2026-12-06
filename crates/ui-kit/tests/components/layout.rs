//! Edge case 3 and CMP AC 2: resizing reflows the `TileGrid` without losing
//! the selection or the first visible row, and the `Strip` draws only the
//! cards in view.

use std::collections::HashSet;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, ElementId, InteractiveElement as _, IntoElement, ParentElement as _,
    ScrollStrategy, Styled as _, TestAppContext, TestSupportExt as _, div, px, size,
};
use ui_kit::theme::Mode;
use ui_kit::{ImageTile, Strip, TileGrid, TileGridState};
use ui_kit_fixtures::ProbeWindow;

/// The ids of the tiles of the grid.
struct GridTiles;

impl GridTiles {
    /// The id of the tile at `index`.
    fn id(index: usize) -> ElementId {
        ("tile", index).into()
    }
}

/// The grid has as many columns as fit the width at the minimum tile width and gap, and never
/// fewer than one.
#[test]
fn columns_follow_the_width() {
    let (minimum, gap) = (px(140.0), px(14.0));
    assert_eq!(TileGrid::columns_for(px(1000.0), minimum, gap), 6);
    assert_eq!(TileGrid::columns_for(px(600.0), minimum, gap), 3);
    assert_eq!(TileGrid::columns_for(px(1500.0), minimum, gap), 9);
    assert_eq!(
        TileGrid::columns_for(px(100.0), minimum, gap),
        1,
        "never fewer than one"
    );
}

/// Resizing reflows the grid without losing the selection or the first visible row.
#[gpui_kit::test]
fn tile_grid_reflows_on_resize(cx: &mut TestAppContext) {
    cx.update(|cx| ui_kit::Theme::install(cx, Mode::Dark));
    let state = TileGridState::new();
    let selected: HashSet<usize> = [31, 40].into_iter().collect();
    let (grid_state, selection) = (state.clone(), selected.clone());
    let (window, _) = ProbeWindow::open_probe(cx, size(px(1000.0), px(400.0)), move |window, _| {
        let selection = selection.clone();
        let width = window.viewport_size().width;
        div()
            .size_full()
            .child(TileGrid::new(
                "grid",
                &grid_state,
                60,
                width,
                px(140.0),
                px(120.0),
                move |index, _, _| {
                    ImageTile::new(("tile", index), format!("IMG{index:04}"))
                        .selected(selection.contains(&index))
                        .into_any_element()
                },
            ))
            .into_any_element()
    });
    let row_of = |window: &mut gpui_kit::Window, first: usize, count: usize| {
        // How many of tiles first..first+n sit on the same line as `first`.
        let top = window.find(GridTiles::id(first)).bounds().top();
        (first..first + count)
            .filter(|index| {
                window
                    .try_find(GridTiles::id(*index))
                    .is_some_and(|tile_element| tile_element.bounds().top() == top)
            })
            .count()
    };
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(state.columns(), 6);
        assert_eq!(row_of(window, 0, 12), 6, "six tiles on the first line");
        // Equal tiles with 14 px between them.
        let first_tile = window.find(GridTiles::id(0)).bounds();
        let second_tile = window.find(GridTiles::id(1)).bounds();
        assert_eq!(second_tile.left() - first_tile.right(), px(14.0));
    })
    .unwrap();

    // Scroll to row 5 (items 30..36): the selection is visible, 31 selected.
    state.handle().scroll_to_item_strict(5, ScrollStrategy::Top);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(state.first_visible_item(), 30);
        assert_eq!(window.find(GridTiles::id(31)).selected(), Some(true));
        assert_ne!(window.find(GridTiles::id(30)).selected(), Some(true));
    })
    .unwrap();

    // Narrower: 3 per row; item 30 stays in the first visible row, the selection stays.
    cx.simulate_window_resize(window, size(px(600.0), px(400.0)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(state.columns(), 3);
        assert_eq!(state.first_visible_item(), 30, "row 10 starts with item 30");
        assert_eq!(row_of(window, 30, 3), 3);
        assert_eq!(window.find(GridTiles::id(31)).selected(), Some(true));
    })
    .unwrap();

    // Wider: 9 per row; the first visible row still holds item 30.
    cx.simulate_window_resize(window, size(px(1500.0), px(400.0)));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(state.columns(), 9);
        let first = state.first_visible_item();
        assert!(
            first <= 30 && 30 < first + 9,
            "the first visible row {first}.. holds item 30"
        );
        assert_eq!(window.find(GridTiles::id(31)).selected(), Some(true));
        assert_eq!(window.find(GridTiles::id(40)).selected(), Some(true));
    })
    .unwrap();
}

/// The strip draws only the cards in view.
#[gpui_kit::test]
fn strip_draws_only_the_visible_cards(cx: &mut TestAppContext) {
    cx.update(|cx| ui_kit::Theme::install(cx, Mode::Dark));
    let (window, _) = ProbeWindow::open_probe(cx, size(px(600.0), px(200.0)), move |_, cx| {
        let strip = cx.new(|_| {
            Strip::new("strip", 200, px(124.0), px(150.0), |index, _, _| {
                div()
                    .id(("card", index))
                    .test_support()
                    .size_full()
                    .into_any_element()
            })
        });
        div().w_full().child(strip).into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let first = window.find(("card", 0usize));
        assert_eq!(first.bounds().size.width, px(124.0));
        assert_eq!(
            window.find(("card", 1usize)).bounds().left() - first.bounds().right(),
            px(10.0)
        );
        assert!(window.try_find(("card", 3usize)).is_some());
        assert!(
            window.try_find(("card", 100usize)).is_none(),
            "a card far out of view is not drawn"
        );
    })
    .unwrap();
}
