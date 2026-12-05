//! Domain widgets of the browser: `ui-kit` components over the core's
//! view-data. Each takes its view-data and a `Dispatch`; none reads
//! `CoreHandle` internals.

pub mod app_toolbar;
pub mod folder_grid;

pub use app_toolbar::{AppToolbar, pick_folder};
pub use folder_grid::FolderGrid;
