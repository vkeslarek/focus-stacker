//! `GroupSection`: a section header over a grid of image tiles; a drop target
//! for dragged tiles, and the locked and finished states of a group (SCRB-01
//! to SCRB-03, Browser AC 7, 8, 12, 18, 23).

use crate::dispatch::{Dispatch, Images, ToneMap};
use gpui_kit::{
    App, AppContext as _, DragMoveEvent, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, Point, Render, RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, div, px,
};
use stacker_core::api::{
    self, ActionView, Command, GroupId, ItemId, SectionKey, SectionView, SelectMode,
};
use std::rc::Rc;
use ui_kit::components::layout::{TILE_GAP_X, TILE_GAP_Y};
use ui_kit::{
    Button, ButtonSize, ButtonVariant, ImageTile, SectionHeader, Text, TextStyle, TileGrid,
    TileGridState, Tooltip,
};

/// The payload of dragging a tile: a group section accepts it.
#[derive(Clone, Copy, Debug)]
pub struct DraggedTile(pub ItemId);

/// What a drag shows in the gpui drag layer: nothing. The ghost follows the
/// pointer as a `DragGhost` the screen draws, because its caption names the
/// group under the pointer, which the core answers.
struct NoGhost;

impl Render for NoGhost {
    fn render(&mut self, _: &mut Window, _: &mut gpui_kit::Context<Self>) -> impl IntoElement {
        div()
    }
}

/// The callback of a drag over the section: it receives the dragged item, the group and the pointer
/// position.
type HoverHandler = Rc<dyn Fn(ItemId, GroupId, Point<Pixels>, &mut Window, &mut App)>;

/// One section of the browser.
///
/// The owner holds the `TileGridState`, passes the width available to the
/// grid and the thumbnail size (the tile's width). While tiles are dragged it
/// passes the core's `DragPreview` of the group under the pointer with
/// `drag_over`; the section then shows the drop hint and dims the selected
/// tiles. IDs: the section is `("group", id)` or `ungrouped`; its header is
/// `(section, "header")`; a tile is `("item", id)`; `("delete-group", id)`
/// and `("reveal-output", id)` are the header buttons.
#[derive(IntoElement)]
pub struct GroupSection {
    view: SectionView,
    grid: TileGridState,
    width: Pixels,
    tile_width: f32,
    images: Images,
    dispatch: Dispatch,
    drag: Option<api::DragPreview>,
    on_drag_hover: Option<HoverHandler>,
}

impl GroupSection {
    /// A section over `view`.
    pub fn new(
        view: &SectionView,
        grid: &TileGridState,
        width: Pixels,
        tile_width: u32,
        images: Images,
        dispatch: Dispatch,
    ) -> Self {
        Self {
            view: view.clone(),
            grid: grid.clone(),
            width,
            tile_width: tile_width as f32,
            images,
            dispatch,
            drag: None,
            on_drag_hover: None,
        }
    }

    /// The drag in progress over this section: its drop hint is shown when
    /// the section accepts a drop and the preview allows it.
    pub fn drag_over(mut self, preview: Option<&api::DragPreview>) -> Self {
        self.drag = preview.cloned();
        self
    }

    /// Calls `handler` with the dragged tile, this group and the pointer while a
    /// tile is dragged over the section and the section accepts a drop.
    pub fn on_drag_hover(
        mut self,
        handler: impl Fn(ItemId, GroupId, Point<Pixels>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_drag_hover = Some(Rc::new(handler));
        self
    }
}

impl GroupSection {
    /// The height of a thumbnail tile of `width`: the 3:2 image inside the padding
    /// and edge, then the gap, the caption line and the padding below (29 px).
    pub fn tile_height(width: f32) -> f32 {
        (width - 10.0) / 1.5 + 29.0
    }

    /// The tiles a drag lifts: the selected ones, while a drag is on.
    pub fn drag_sources(view: &SectionView, drag: Option<&api::DragPreview>) -> Vec<ItemId> {
        if drag.is_none() {
            return Vec::new();
        }
        view.tiles
            .iter()
            .filter(|tile| tile.selected)
            .map(|tile| tile.item)
            .collect()
    }

    /// The element ID of a section.
    pub fn section_id(key: &SectionKey) -> gpui_kit::ElementId {
        match key {
            SectionKey::Group(group) => ("group", group.0).into(),
            SectionKey::Ungrouped => "ungrouped".into(),
        }
    }

    /// A ghost header button whose tooltip sits on a wrapper.
    fn header_button(
        id: gpui_kit::ElementId,
        action: &ActionView,
        on_click: impl Fn(&mut Window, &mut App) + 'static,
    ) -> impl IntoElement {
        let button = Button::new(id.clone(), action.label.clone())
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::Small)
            .disabled(!action.enabled)
            .on_click(move |_, window, cx| on_click(window, cx));
        // The tooltip sits on a wrapper, so a disabled button still explains itself.
        let mut tip = div().id((id, "tip"));
        if let Some(text) = action.tooltip.clone() {
            tip = tip.tooltip(move |window, cx| Tooltip::text(text.clone()).build(window, cx));
        }
        tip.child(button)
    }

    /// How a click on a tile changes the selection: Shift ranges, Ctrl or Cmd toggles.
    fn select_mode(event: &gpui_kit::ClickEvent, cx: &App) -> SelectMode {
        let modifiers = event.modifiers();
        if modifiers.shift {
            SelectMode::Range
        } else if modifiers.secondary(cx) {
            SelectMode::Toggle
        } else {
            SelectMode::Single
        }
    }

    /// The kit's tile state of the core's.
    fn tile_state(state: &api::TileState) -> ui_kit::TileState {
        match state {
            api::TileState::Loading => ui_kit::TileState::Loading,
            api::TileState::Ready => ui_kit::TileState::Ready,
            api::TileState::Error {
                badge,
                title,
                message,
            } => ui_kit::TileState::Error {
                badge: badge.clone().into(),
                title: title.clone().into(),
                message: message.clone().into(),
            },
        }
    }

    /// The group of the section, if it is one.
    fn group(&self) -> Option<GroupId> {
        match self.view.key {
            SectionKey::Group(group) => Some(group),
            SectionKey::Ungrouped => None,
        }
    }

    /// The section header: title, counts, chip, check, drop hint and the header buttons.
    fn header(&self, section: &gpui_kit::ElementId) -> SectionHeader {
        let (view, dispatch, group) = (&self.view, &self.dispatch, self.group());
        let locked = view.lock_note.is_some();
        let hint = self
            .drag
            .as_ref()
            .filter(|drop_target| drop_target.allowed && view.accepts_drop)
            .map(|drop_target| drop_target.drop_hint.clone());
        let mut header = SectionHeader::new(
            (section.clone(), "header"),
            view.title.clone(),
            view.count_text.clone(),
        )
        .locked(locked);
        if let Some(range) = &view.range_text {
            header = header.details(range.clone());
        }
        if let Some(chip) = &view.chip {
            header = header.chip(chip.label.clone(), ToneMap::of(chip.tone));
        }
        if let Some(note) = &view.lock_note {
            header = header.note(note.clone());
        }
        if let Some(hint) = hint {
            header = header.drop_hint(hint);
        }
        if let (Some(check), Some(group)) = (&view.check, group) {
            header = header
                .checked(check.checked)
                .locked(locked || !check.enabled);
            let dispatch = dispatch.clone();
            header = header.on_check(move |checked, _, window, cx| {
                dispatch(Command::SetGroupChecked { group, checked }, window, cx)
            });
        }
        self.with_actions(header)
    }

    /// `header` with the loading progress, Show output and Delete group buttons.
    fn with_actions(&self, mut header: SectionHeader) -> SectionHeader {
        let (view, dispatch, group) = (&self.view, &self.dispatch, self.group());
        if let Some(loading) = &view.loading {
            header = header.action(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(Text::new(TextStyle::Caption, loading.label.clone()))
                    .child(div().w(px(120.0)).child(ui_kit::ProgressBar::new(
                        "loading-previews",
                        loading.fraction,
                    )))
                    .child(Text::mono(loading.value_text.clone())),
            );
        }
        if let (Some(reveal), Some(group)) = (&view.reveal, group) {
            let dispatch = dispatch.clone();
            header = header.action(Self::header_button(
                ("reveal-output", group.0).into(),
                reveal,
                move |window, cx| dispatch(Command::RevealGroupOutput(group), window, cx),
            ));
        }
        if let (Some(delete), Some(group)) = (&view.delete, group) {
            let dispatch = dispatch.clone();
            header = header.action(Self::header_button(
                ("delete-group", group.0).into(),
                delete,
                move |window, cx| dispatch(Command::DeleteGroup(group), window, cx),
            ));
        }
        header
    }

    /// The tile grid in a box as tall as its rows; `sources` are the tiles a drag lifts.
    fn grid_box(&self, section: &gpui_kit::ElementId, sources: Vec<ItemId>) -> gpui_kit::Div {
        let columns = TileGrid::columns_for(self.width, px(self.tile_width), px(TILE_GAP_X));
        let rows = self.view.tiles.len().div_ceil(columns);
        // The grid shares the width out, so a tile is a little wider than the minimum.
        let actual_width =
            (f32::from(self.width) - TILE_GAP_X * (columns - 1) as f32) / columns as f32;
        let tile_height = Self::tile_height(actual_width);
        let row_height = tile_height + TILE_GAP_Y;
        let tiles = self.view.tiles.clone();
        let images = self.images.clone();
        let tile_dispatch = self.dispatch.clone();
        let grid = TileGrid::new(
            (section.clone(), "grid"),
            &self.grid,
            tiles.len(),
            self.width,
            px(self.tile_width),
            px(tile_height),
            move |index, _, cx| {
                let tile = &tiles[index];
                let item = tile.item;
                let mut image_tile = ImageTile::new(("item", item.0), tile.name.clone())
                    .state(Self::tile_state(&tile.state))
                    .selected(tile.selected)
                    .disabled(!tile.interactive)
                    .dragging(sources.contains(&item));
                if let Some(image) = images(item, cx) {
                    image_tile = image_tile.image(image);
                }
                let click = tile_dispatch.clone();
                image_tile = image_tile.on_click(move |event, window, cx| {
                    let mode = Self::select_mode(event, cx);
                    click(Command::SelectItem { item, mode }, window, cx)
                });
                let mut wrap = div().id(("tile", item.0)).w_full().child(image_tile);
                if tile.interactive {
                    wrap = wrap.on_drag(DraggedTile(item), |_, _, _, cx| cx.new(|_| NoGhost));
                }
                wrap.into_any_element()
            },
        );
        div()
            .w(self.width)
            .h(px(row_height * rows as f32))
            .child(grid)
    }
}

impl RenderOnce for GroupSection {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let section = Self::section_id(&self.view.key);
        let sources = Self::drag_sources(&self.view, self.drag.as_ref());
        let header = self.header(&section);
        let grid_box = self.grid_box(&section, sources);

        let mut root = div()
            .id(section.clone())
            .test_support()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .w_full()
            .child(header)
            .child(grid_box);
        if let (true, Some(group)) = (self.view.accepts_drop, self.group()) {
            let drop_dispatch = self.dispatch.clone();
            root = root.on_drop::<DraggedTile>(move |dragged, window, cx| {
                drop_dispatch(
                    Command::DropOnGroup {
                        dragged: dragged.0,
                        group,
                    },
                    window,
                    cx,
                )
            });
            if let Some(handler) = self.on_drag_hover {
                root = root.on_drag_move::<DraggedTile>(
                    move |event: &DragMoveEvent<DraggedTile>, window: &mut Window, cx: &mut App| {
                        if event.bounds.contains(&event.event.position) {
                            let dragged = event.drag(cx).0;
                            handler(dragged, group, event.event.position, window, cx);
                        }
                    },
                );
            }
        }
        root
    }
}

/// The ghost that follows the pointer while tiles are dragged: up to three
/// stacked images, the count and the caption of the core's `DragPreview`.
/// IDs: `(id, "layer-i")`, `(id, "count")`, `(id, "caption")`.
#[derive(IntoElement)]
pub struct DragGhost {
    preview: api::DragPreview,
    images: Images,
}

impl DragGhost {
    /// A ghost of `preview`.
    pub fn new(preview: &api::DragPreview, images: Images) -> Self {
        Self {
            preview: preview.clone(),
            images,
        }
    }
}

impl RenderOnce for DragGhost {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let caption: SharedString = self.preview.caption.clone().into();
        let mut ghost = ui_kit::DragPreview::new("drag-ghost", self.preview.count, caption);
        for item in self.preview.images.iter().take(3) {
            if let Some(image) = (self.images)(*item, cx) {
                ghost = ghost.image(image);
            }
        }
        ghost
    }
}
