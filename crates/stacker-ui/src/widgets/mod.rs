//! Domain widgets of the browser: `ui-kit` components over the core's
//! view-data. Each takes its view-data and a `Dispatch`; none reads
//! `CoreHandle` internals.

pub mod app_status_bar;
pub mod app_toolbar;
pub mod batch_bar;
pub mod folder_grid;
pub mod frame_strip;
pub mod group_section;
pub mod grouping_callout;
pub mod left_out_panel;
pub mod run_list;
pub mod selection_bar;

pub use app_status_bar::AppStatusBar;
pub use app_toolbar::{AppToolbar, pick_folder};
pub use batch_bar::BatchBar;
pub use folder_grid::FolderGrid;
pub use frame_strip::FrameStrip;
pub use group_section::{
    DragGhost, DraggedTile, GroupSection, drag_sources, section_id, tile_height,
};
pub use grouping_callout::GroupingCallout;
pub use left_out_panel::LeftOutPanel;
pub use run_list::{RunList, check_summary_text};
pub use selection_bar::SelectionBar;
