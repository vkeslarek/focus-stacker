//! `FolderGrid`: the subfolders of the open folder as a grid of tiles
//! (SCRB-01, Browser AC 1 and 24).

use crate::dispatch::Dispatch;
use gpui_kit::{
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, RenderOnce, Styled as _, div,
    px,
};
use stacker_core::api::{Command, FolderTileView};
use ui_kit::components::layout::{TILE_GAP_X, TILE_GAP_Y};
use ui_kit::{ActionTile, IconName, TileGrid, TileGridState};

/// The narrowest folder tile, as the design's `minmax(208px, 1fr)` sets it.
pub const FOLDER_TILE_MINIMUM: f32 = 208.0;
/// The height of a folder tile.
pub const FOLDER_TILE_HEIGHT: f32 = 52.0;

/// The subfolder tiles. The owner holds the `TileGridState` and passes the
/// width available to the grid. IDs: the grid is `folders`, a tile is
/// `("folder", i)` and is labelled with the folder's name.
#[derive(IntoElement)]
pub struct FolderGrid {
    folders: Vec<FolderTileView>,
    state: TileGridState,
    width: Pixels,
    dispatch: Dispatch,
}

impl FolderGrid {
    /// A grid of `folders` in `width`.
    pub fn new(
        folders: &[FolderTileView],
        state: &TileGridState,
        width: Pixels,
        dispatch: Dispatch,
    ) -> Self {
        Self {
            folders: folders.to_vec(),
            state: state.clone(),
            width,
            dispatch,
        }
    }
}

impl RenderOnce for FolderGrid {
    fn render(self, _: &mut gpui_kit::Window, _: &mut gpui_kit::App) -> impl IntoElement {
        let columns = TileGrid::columns_for(self.width, px(FOLDER_TILE_MINIMUM), px(TILE_GAP_X));
        let rows = self.folders.len().div_ceil(columns);
        let height = px((FOLDER_TILE_HEIGHT + TILE_GAP_Y) * rows as f32);
        let (folders, dispatch) = (self.folders, self.dispatch);
        let count = folders.len();
        div()
            .id("folders")
            .w(self.width)
            .h(height)
            .child(TileGrid::new(
                "folder-grid",
                &self.state,
                count,
                self.width,
                px(FOLDER_TILE_MINIMUM),
                px(FOLDER_TILE_HEIGHT),
                move |index, _, _| {
                    let folder = &folders[index];
                    let name = folder.name.clone();
                    let dispatch = dispatch.clone();
                    ActionTile::new(
                        ("folder", index),
                        IconName::Folder,
                        folder.name.clone(),
                        folder.details.clone(),
                    )
                    .on_click(move |_, window, cx| {
                        dispatch(Command::OpenSubfolder(name.clone()), window, cx)
                    })
                    .into_any_element()
                },
            ))
    }
}
