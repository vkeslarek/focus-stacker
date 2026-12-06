//! The picture-list states: browse, loading, grouping, empty and locked.

use super::Fixture;
use super::shared::{act, file, frames_text};
use stacker_core::api::*;
use std::path::PathBuf;

fn photos_text(n: usize) -> String {
    format!("{n} photos")
}

fn toolbar(group_button: GroupButtonView, stack: Option<usize>) -> ToolbarView {
    let crumb = |label: &str, path: &str, current| CrumbView {
        label: label.into(),
        path: PathBuf::from(path),
        current,
    };
    ToolbarView {
        crumbs: vec![
            crumb("~", "/home/ana", false),
            crumb("Pictures", "/home/ana/Pictures", false),
            crumb("Macro", "/home/ana/Pictures/Macro", true),
        ],
        up: act("Up one folder", true),
        open_folder_label: "Open folder…".into(),
        group_button,
        stack_action: stack.map(|count| StackActionView {
            label: "Focus stacking".into(),
            count,
        }),
        preferences_label: "Preferences".into(),
    }
}

fn idle(emphasized: bool) -> GroupButtonView {
    GroupButtonView::Idle {
        label: "Group Automatically".into(),
        emphasized,
    }
}

fn tile(n: u32, selected: bool, state: TileState, interactive: bool) -> TileView {
    let name = file(n);
    TileView {
        item: ItemId(n),
        accessible_label: name.clone(),
        name,
        state,
        selected,
        interactive,
    }
}

fn status(summary: &str, selection: Option<&str>) -> StatusView {
    StatusView {
        summary: summary.into(),
        selection: selection.map(Into::into),
        thumbnails_label: "Thumbnails".into(),
        thumbnail_size: 132,
        thumbnail_min: 96,
        thumbnail_max: 200,
        thumbnail_step: 4,
    }
}

fn base_section(key: SectionKey, title: &str, tiles: Vec<TileView>) -> SectionView {
    SectionView {
        key,
        title: title.into(),
        count_text: frames_text(tiles.len()),
        range_text: None,
        check: None,
        chip: None,
        lock_note: None,
        reveal: None,
        delete: None,
        loading: None,
        accepts_drop: false,
        tiles,
    }
}

/// A group of `count` frames from `first`, checked or not.
fn group_section(id: u32, first: u32, count: u32, checked: bool) -> SectionView {
    let tiles = (first..first + count)
        .map(|n| tile(n, false, TileState::Ready, true))
        .collect();
    let title = format!("Group {id}");
    let mut s = base_section(SectionKey::Group(GroupId(id)), &title, tiles);
    s.range_text = Some(format!("{} – {}", file(first), file(first + count - 1)));
    s.check = Some(CheckView {
        checked,
        enabled: true,
        label: format!("Select {title}"),
    });
    s.delete = Some(ActionView {
        label: "Delete group".into(),
        enabled: true,
        tooltip: Some("Delete group (frames go back to Ungrouped)".into()),
    });
    s
}

fn nothing_empty() -> BrowserView {
    BrowserView {
        toolbar: toolbar(idle(true), None),
        alert: None,
        callout: None,
        folders: Vec::new(),
        empty: None,
        sections: Vec::new(),
        selection: None,
        status: status("", None),
    }
}

/// Browse: three groups of five, six ungrouped frames, two groups checked,
/// two frames selected and one that cannot be decoded.
pub(super) fn browse() -> BrowserView {
    let mut ungrouped: Vec<TileView> = (16..21)
        .map(|n| tile(n, n == 17 || n == 18, TileState::Ready, true))
        .collect();
    ungrouped.push(tile(
        21,
        false,
        TileState::Error {
            badge: "!".into(),
            title: "Couldn't decode IMG_0021.CR3".into(),
            message: "The file is damaged or not a supported RAW.".into(),
        },
        false,
    ));
    let mut ungrouped = base_section(SectionKey::Ungrouped, "Ungrouped", ungrouped);
    ungrouped.accepts_drop = false;
    BrowserView {
        toolbar: toolbar(idle(false), Some(2)),
        folders: vec![FolderTileView {
            name: "stacked".into(),
            meta: photos_text(3),
        }],
        sections: vec![
            group_section(1, 1, 5, true),
            group_section(2, 6, 5, true),
            group_section(3, 11, 5, false),
            ungrouped,
        ],
        selection: Some(SelectionView {
            text: "2 frames selected".into(),
            new_group: act("New group from selection", true),
            remove: act("Remove from group", false),
            clear: act("Clear selection", true),
        }),
        status: status(
            "21 photos · 3 groups · 6 ungrouped",
            Some("2 frames selected"),
        ),
        ..nothing_empty()
    }
}

/// A folder just opened: every frame ungrouped, previews still loading.
pub(super) fn loading() -> BrowserView {
    let tiles = (1..=21u32)
        .map(|n| {
            let state = if n <= 9 {
                TileState::Ready
            } else {
                TileState::Loading
            };
            tile(n, false, state, n <= 9)
        })
        .collect();
    let mut section = base_section(SectionKey::Ungrouped, "Ungrouped", tiles);
    section.loading = Some(ProgressView {
        label: "Loading previews".into(),
        value_text: "9 / 21".into(),
        fraction: 9.0 / 21.0,
    });
    BrowserView {
        toolbar: toolbar(idle(true), None),
        callout: Some(CalloutView::Info {
            title: "21 photos, nothing grouped yet".into(),
            body: "Group Automatically finds the focus brackets in this folder. You can fix any group by hand afterwards.".into(),
        }),
        sections: vec![section],
        status: status("21 photos · not grouped yet", None),
        ..nothing_empty()
    }
}

pub(super) fn grouping() -> BrowserView {
    let tiles = (1..=21u32)
        .map(|n| tile(n, false, TileState::Ready, true))
        .collect();
    BrowserView {
        toolbar: toolbar(
            GroupButtonView::Running {
                label: "Grouping…".into(),
                value_text: "46%".into(),
                fraction: 0.46,
            },
            None,
        ),
        callout: Some(CalloutView::Progress {
            title: "Grouping 21 photos…".into(),
            body: "Comparing capture times and framing. Keep browsing while the folder is grouped."
                .into(),
            value_text: "46%".into(),
            fraction: 0.46,
            stop_label: "Stop".into(),
        }),
        sections: vec![base_section(SectionKey::Ungrouped, "Ungrouped", tiles)],
        status: status("21 photos · grouping…", None),
        ..nothing_empty()
    }
}

pub(super) fn empty() -> BrowserView {
    BrowserView {
        toolbar: toolbar(idle(false), None),
        folders: vec![FolderTileView {
            name: "RAW".into(),
            meta: photos_text(48),
        }],
        empty: Some(EmptyView {
            title: "No images in this folder".into(),
            body: "Focus Stacker shows the RAW photos in the folder you open. Open the subfolder above, or choose another folder.".into(),
            action_label: "Open folder…".into(),
        }),
        status: status("No images · 1 folder", None),
        ..nothing_empty()
    }
}

/// A batch is running: Group 1 to 3 are locked and the wizard is minimized.
pub(super) fn locked(f: &mut Fixture) {
    let mut b = browse();
    b.toolbar.stack_action = None;
    b.selection = None;
    b.status.selection = None;
    for s in b.sections.iter_mut().take(3) {
        s.lock_note = Some("Locked while stacking".into());
        if let Some(check) = &mut s.check {
            check.enabled = false;
        }
        if let Some(delete) = &mut s.delete {
            delete.enabled = false;
            delete.tooltip = Some("Locked while this group is in the stacking batch".into());
        }
        for t in &mut s.tiles {
            t.interactive = false;
        }
    }
    f.browser = b;
    f.batch_bar = Some(BatchBarView {
        title: "Focus stacking".into(),
        detail: "Group 2 · Checking frames… 14 / 31".into(),
        fraction: 0.46,
        done_text: "1 of 3 done".into(),
        running: true,
        show: act("Show", true),
        cancel: Some(act("Cancel", true)),
    });
}
