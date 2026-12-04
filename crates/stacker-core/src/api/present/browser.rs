//! The browser window: toolbar, folder tiles, cards, empty state and status
//! bar (Browser AC 3, 4, 6, 19, 27). Group sections and the selection bar
//! come from `sections`.

use super::{sections, text};
use crate::api::shell::{Shell, THUMBNAIL_MAX, THUMBNAIL_MIN, THUMBNAIL_STEP};
use crate::api::view::*;
use crate::session::Session;
use std::path::Path;

pub(in crate::api) fn browser(
    session: &Session,
    shell: &Shell,
    home: Option<&Path>,
) -> BrowserView {
    let library = session.library();
    let photos = library.items().len();
    BrowserView {
        toolbar: toolbar(session, home),
        alert: shell.alert.clone(),
        callout: callout(session),
        folders: library
            .subdirs()
            .iter()
            .map(|name| FolderTileView {
                name: name.clone(),
                meta: text::folder_meta(shell.folder_photos.get(name).copied().unwrap_or(0)),
            })
            .collect(),
        empty: (photos == 0 && session.current_dir().is_some()).then(|| EmptyView {
            title: text::EMPTY_TITLE.into(),
            body: text::EMPTY_BODY.into(),
            action_label: text::OPEN_FOLDER.into(),
        }),
        sections: sections::sections(session, shell),
        selection: sections::selection(session, shell),
        status: status(session, shell),
    }
}

fn toolbar(session: &Session, home: Option<&Path>) -> ToolbarView {
    let library = session.library();
    let dir = session.current_dir();
    let progress = session.grouping_progress().unwrap_or(0.0);
    let group_button = if session.grouping_running() {
        GroupButtonView::Running {
            label: text::GROUPING_BUTTON.into(),
            value_text: text::percent(progress),
            fraction: progress,
        }
    } else {
        GroupButtonView::Idle {
            label: text::GROUP_AUTOMATICALLY.into(),
            emphasized: library.groups().is_empty(),
        }
    };
    // Not while a batch runs, even with unlocked groups checked (Browser AC 27).
    let stack_action =
        (library.stack_action_visible() && !session.batch_running()).then(|| StackActionView {
            label: text::FOCUS_STACKING.into(),
            count: library.selected_groups().len(),
        });
    ToolbarView {
        crumbs: dir.map_or_else(Vec::new, |d| crumbs(d, home)),
        up: ActionView {
            label: text::UP_ONE_FOLDER.into(),
            enabled: dir.and_then(Path::parent).is_some(),
            tooltip: None,
        },
        open_folder_label: text::OPEN_FOLDER.into(),
        group_button,
        stack_action,
        preferences_label: text::PREFERENCES.into(),
    }
}

/// The folders from the top (or from `~`) down to `dir`.
fn crumbs(dir: &Path, home: Option<&Path>) -> Vec<CrumbView> {
    let under_home = home.filter(|h| dir.starts_with(h));
    let mut paths: Vec<&Path> = dir.ancestors().collect();
    paths.reverse();
    paths
        .into_iter()
        .filter(|p| under_home.is_none_or(|h| p.starts_with(h)))
        .map(|p| CrumbView {
            label: if under_home == Some(p) {
                "~".to_owned()
            } else {
                p.file_name()
                    .map_or_else(|| "/".to_owned(), |n| n.to_string_lossy().into_owned())
            },
            path: p.to_path_buf(),
            current: p == dir,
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
            title: text::grouping_title(photos),
            body: text::GROUPING_BODY.into(),
            value_text: text::percent(fraction),
            fraction,
            stop_label: text::STOP.into(),
        });
    }
    (library.groups().is_empty() && session.grouping_progress().is_none()).then(|| {
        CalloutView::Info {
            title: text::loading_title(photos),
            body: text::LOADING_BODY.into(),
        }
    })
}

fn status(session: &Session, shell: &Shell) -> StatusView {
    let library = session.library();
    let photos = library.items().len();
    let summary = if photos == 0 {
        text::status_empty(library.subdirs().len())
    } else if session.grouping_running() {
        text::status_grouping(photos)
    } else if !library.groups().is_empty() || session.grouping_progress().is_some() {
        text::status_grouped(photos, library.groups().len(), library.ungrouped().len())
    } else {
        text::status_not_grouped(photos)
    };
    let selected = library.selected_items().len();
    StatusView {
        summary,
        selection: (selected > 0).then(|| text::frames_selected(selected)),
        thumbnails_label: text::THUMBNAILS.into(),
        thumbnail_size: shell.thumbnail_size,
        thumbnail_min: THUMBNAIL_MIN,
        thumbnail_max: THUMBNAIL_MAX,
        thumbnail_step: THUMBNAIL_STEP,
    }
}
