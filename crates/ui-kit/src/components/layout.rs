//! `TileGrid` and `Strip`: layouts of many equal items.

use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::component::h_virtual_list;
use gpui_kit::{
    AnyElement, App, Context, ElementId, IntoElement, ParentElement as _, Pixels, Render,
    RenderOnce, ScrollStrategy, Styled as _, UniformListScrollHandle, Window, div, px, size,
    uniform_list,
};

/// The gap between tiles of a [`TileGrid`] in a row.
pub const TILE_GAP_X: f32 = 14.0;
/// The gap between the rows of a [`TileGrid`].
pub const TILE_GAP_Y: f32 = 12.0;

/// The scroll and reflow memory of a [`TileGrid`]; the owner keeps one per
/// grid and hands a clone to every render.
#[derive(Clone, Default)]
pub struct TileGridState {
    handle: UniformListScrollHandle,
    columns: Rc<Cell<usize>>,
    first_item: Rc<Cell<usize>>,
}

impl TileGridState {
    /// A grid state scrolled to the top.
    pub fn new() -> Self {
        Self::default()
    }

    /// The scroll handle of the list, to scroll to a row.
    pub fn handle(&self) -> &UniformListScrollHandle {
        &self.handle
    }

    /// The tiles per row of the last render.
    pub fn columns(&self) -> usize {
        self.columns.get()
    }

    /// The index of the first tile of the first visible row.
    pub fn first_visible_item(&self) -> usize {
        self.first_item.get()
    }
}

/// Builds the tile at an index of a `TileGrid`.
type ItemBuilder = Rc<dyn Fn(usize, &mut Window, &mut App) -> AnyElement>;

/// A wrapping grid of equal tiles drawn as a virtual list of rows.
///
/// Props: element ID, the state, the item count, the width available to the
/// grid, the minimum tile width, the height of a tile and a builder of the
/// tile at an index. A row holds `TileGrid::columns_for(width)` tiles of equal width
/// with 14 px between them; rows are 12 px apart. When the width changes the
/// number of columns is recomputed and the grid scrolls so that the first
/// tile that was visible stays in the first visible row.
#[derive(IntoElement)]
pub struct TileGrid {
    id: ElementId,
    state: TileGridState,
    count: usize,
    width: Pixels,
    minimum_tile: Pixels,
    tile_height: Pixels,
    item: ItemBuilder,
}

impl TileGrid {
    /// A grid of `count` tiles.
    pub fn new(
        id: impl Into<ElementId>,
        state: &TileGridState,
        count: usize,
        width: Pixels,
        minimum_tile: Pixels,
        tile_height: Pixels,
        item: impl Fn(usize, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            state: state.clone(),
            count,
            width,
            minimum_tile,
            tile_height,
            item: Rc::new(item),
        }
    }

    /// How many tiles of at least `minimum_tile` fit a row of `width` with `gap`
    /// between them: at least one.
    pub fn columns_for(width: Pixels, minimum_tile: Pixels, gap: Pixels) -> usize {
        let columns = ((f32::from(width) + f32::from(gap))
            / (f32::from(minimum_tile) + f32::from(gap)))
        .floor();
        (columns as usize).max(1)
    }
}

impl RenderOnce for TileGrid {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let gap = px(TILE_GAP_X);
        let columns = TileGrid::columns_for(self.width, self.minimum_tile, gap);
        let previous = self.state.columns.replace(columns);
        if previous != 0 && previous != columns {
            let row = self.state.first_item.get() / columns;
            self.state
                .handle
                .scroll_to_item_strict(row, ScrollStrategy::Top);
        }
        let rows = self.count.div_ceil(columns);
        let tile_width = (self.width - gap * (columns - 1) as f32) / columns as f32;
        let row_height = self.tile_height + px(TILE_GAP_Y);
        let (count, item, first_item) = (self.count, self.item, self.state.first_item.clone());
        uniform_list(self.id, rows, move |range: Range<usize>, window, cx| {
            if let Some(first) = range.clone().next() {
                first_item.set(first * columns);
            }
            range
                .map(|row| {
                    let start = row * columns;
                    let mut line = div().flex().gap(gap).h(row_height).pb(px(TILE_GAP_Y));
                    for index in start..(start + columns).min(count) {
                        line = line.child(
                            div()
                                .w(tile_width)
                                .flex_shrink_0()
                                .child(item(index, window, cx)),
                        );
                    }
                    line
                })
                .collect()
        })
        .track_scroll(&self.state.handle)
        .size_full()
    }
}

/// A horizontal scroller of fixed-width cards that draws only the visible
/// ones.
///
/// Props: element ID, the item count, the card width, the gap (10 px by
/// default), the card height and a builder of the card at an index. It is a
/// view: hold it in an `Entity` and call [`Strip::set_count`] when the items
/// change.
pub struct Strip {
    id: ElementId,
    count: usize,
    card_width: Pixels,
    gap: Pixels,
    height: Pixels,
    item: ItemBuilder,
}

impl Strip {
    /// A strip of `count` cards.
    pub fn new(
        id: impl Into<ElementId>,
        count: usize,
        card_width: Pixels,
        height: Pixels,
        item: impl Fn(usize, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            count,
            card_width,
            gap: px(10.0),
            height,
            item: Rc::new(item),
        }
    }

    /// Sets the gap between cards.
    pub fn gap(mut self, gap: Pixels) -> Self {
        self.gap = gap;
        self
    }

    /// Sets the number of cards.
    pub fn set_count(&mut self, count: usize, cx: &mut Context<Self>) {
        self.count = count;
        cx.notify();
    }
}

impl Render for Strip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (card, gap, item) = (self.card_width, self.gap, self.item.clone());
        let sizes = Rc::new(vec![size(card + gap, self.height); self.count]);
        h_virtual_list(
            cx.entity(),
            self.id.clone(),
            sizes,
            move |_, range: Range<usize>, window, cx| {
                range
                    .map(|index| {
                        div()
                            .w(card)
                            .h_full()
                            .mr(gap)
                            .child(item(index, window, cx))
                    })
                    .collect()
            },
        )
        .h(self.height)
    }
}
