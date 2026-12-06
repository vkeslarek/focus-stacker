//! The browser window: toolbar, folder tiles, cards, empty state and status
//! bar (Browser AC 3, 4, 6, 19, 27). Group sections and the selection bar
//! come from `sections`.

use super::sections::SectionsPresenter;
use super::text::{BrowserText, StatusText};
use crate::api::shell::{Shell, THUMBNAIL_MAXIMUM, THUMBNAIL_MINIMUM, THUMBNAIL_STEP};
use crate::api::view::*;
use crate::session::Session;
use std::path::Path;

/// Builds the browser window view: toolbar, folder tiles, cards, empty state and status bar.
pub struct BrowserPresenter;

impl BrowserPresenter {
    /// The view of the whole browser window for the current session and shell state.
    pub(in crate::api) fn browser(
        session: &Session,
        shell: &Shell,
        home: Option<&Path>,
    ) -> BrowserView {
        let library = session.library();
        let photos = library.items().len();
        BrowserView {
            toolbar: Self::toolbar(session, home),
            alert: shell.alert.clone(),
            callout: Self::callout(session),
            folders: library
                .subdirectories()
                .iter()
                .map(|name| FolderTileView {
                    name: name.clone(),
                    details: BrowserText::folder_details(
                        shell.folder_photos.get(name).copied().flatten(),
                    ),
                })
                .collect(),
            empty: (photos == 0 && session.current_directory().is_some()).then(|| EmptyView {
                title: BrowserText::EMPTY_TITLE.into(),
                body: BrowserText::EMPTY_BODY.into(),
                action_label: StatusText::OPEN_FOLDER.into(),
            }),
            sections: SectionsPresenter::sections(session, shell),
            selection: SectionsPresenter::selection(session, shell),
            status: Self::status(session, shell),
        }
    }

    /// The toolbar: the path crumbs, Up, the Group Automatically button and the Focus stacking
    /// action.
    fn toolbar(session: &Session, home: Option<&Path>) -> ToolbarView {
        let library = session.library();
        let directory = session.current_directory();
        let progress = session.grouping_progress().unwrap_or(0.0);
        let group_button = if session.grouping_running() {
            GroupButtonView::Running {
                label: StatusText::GROUPING_BUTTON.into(),
                value_text: StatusText::percent(progress),
                fraction: progress,
            }
        } else {
            GroupButtonView::Idle {
                label: StatusText::GROUP_AUTOMATICALLY.into(),
                emphasized: library.groups().is_empty(),
            }
        };
        // Not while a batch runs, even with unlocked groups checked (Browser AC 27).
        let stack_action =
            (library.stack_action_visible() && !session.batch_running()).then(|| StackActionView {
                label: StatusText::FOCUS_STACKING.into(),
                count: library.selected_groups().len(),
                uncheck_label: StatusText::UNCHECK_ALL.into(),
            });
        ToolbarView {
            crumbs: directory.map_or_else(Vec::new, |current| Self::crumbs(current, home)),
            up: ActionView {
                label: StatusText::UP_ONE_FOLDER.into(),
                enabled: directory.and_then(Path::parent).is_some(),
                tooltip: None,
            },
            open_folder_label: StatusText::OPEN_FOLDER.into(),
            group_button,
            stack_action,
            preferences_label: StatusText::PREFERENCES.into(),
        }
    }

    /// The folders from the top (or from `~`) down to `directory`.
    fn crumbs(directory: &Path, home: Option<&Path>) -> Vec<CrumbView> {
        let under_home = home.filter(|home_path| directory.starts_with(home_path));
        let mut paths: Vec<&Path> = directory.ancestors().collect();
        paths.reverse();
        paths
            .into_iter()
            .filter(|ancestor| under_home.is_none_or(|home_path| ancestor.starts_with(home_path)))
            .map(|ancestor| CrumbView {
                label: if under_home == Some(ancestor) {
                    "~".to_owned()
                } else {
                    ancestor.file_name().map_or_else(
                        || "/".to_owned(),
                        |name| name.to_string_lossy().into_owned(),
                    )
                },
                path: ancestor.to_path_buf(),
                current: ancestor == directory,
            })
            .collect()
    }

    /// The loading card before grouping, the progress card during it.
    fn callout(session: &Session) -> Option<CalloutView> {
        let library = session.library();
        let photos = library.items().len();
        if photos == 0 {
            return None;
        }
        if session.grouping_running() {
            let fraction = session.grouping_progress().unwrap_or(0.0);
            return Some(CalloutView::Progress {
                title: BrowserText::grouping_title(photos),
                body: BrowserText::GROUPING_BODY.into(),
                value_text: StatusText::percent(fraction),
                fraction,
                stop_label: BrowserText::STOP.into(),
            });
        }
        (library.groups().is_empty() && session.grouping_progress().is_none()).then(|| {
            CalloutView::Information {
                title: BrowserText::loading_title(photos),
                body: BrowserText::LOADING_BODY.into(),
            }
        })
    }

    /// The status bar: the summary of the folder, the selection count and the thumbnail slider.
    fn status(session: &Session, shell: &Shell) -> StatusView {
        let library = session.library();
        let photos = library.items().len();
        let summary = if photos == 0 {
            StatusText::status_empty(library.subdirectories().len())
        } else if session.grouping_running() {
            StatusText::status_grouping(photos)
        } else if !library.groups().is_empty() || session.grouping_progress().is_some() {
            StatusText::status_grouped(photos, library.groups().len(), library.ungrouped().len())
        } else {
            StatusText::status_not_grouped(photos)
        };
        let selected = library.selected_items().len();
        StatusView {
            summary,
            selection: (selected > 0).then(|| StatusText::frames_selected(selected)),
            thumbnails_label: StatusText::THUMBNAILS.into(),
            thumbnail_size: shell.thumbnail_size,
            thumbnail_minimum: THUMBNAIL_MINIMUM,
            thumbnail_maximum: THUMBNAIL_MAXIMUM,
            thumbnail_step: THUMBNAIL_STEP,
        }
    }
}
