//! The picture-list states: browse, loading, grouping and empty (the locked state is `Fixture::lock`).

use super::shared::ViewParts;
use stacker_core::api::*;
use std::path::PathBuf;

/// Builders of the picture-list artboards.
pub(super) struct BrowserFixtures;

impl BrowserFixtures {
    /// The photo count of a folder tile.
    fn photos_text(number: usize) -> String {
        format!("{number} photos")
    }

    /// The toolbar over `group_button`, with a stacking action for `stack` frames when set.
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
            up: ViewParts::action("Up one folder", true),
            open_folder_label: "Open folder…".into(),
            group_button,
            stack_action: stack.map(|count| StackActionView {
                label: "Focus stacking".into(),
                count,
                uncheck_label: "Uncheck all".into(),
            }),
            preferences_label: "Preferences".into(),
        }
    }

    /// The idle Group Automatically button.
    fn idle(emphasized: bool) -> GroupButtonView {
        GroupButtonView::Idle {
            label: "Group Automatically".into(),
            emphasized,
        }
    }

    /// The tile of frame `number`.
    fn tile(number: u32, selected: bool, state: TileState, interactive: bool) -> TileView {
        let name = ViewParts::file_name(number);
        TileView {
            item: ItemId(number),
            accessible_label: name.clone(),
            name,
            state,
            selected,
            interactive,
        }
    }

    /// The status bar with `summary` and an optional selection text.
    fn status(summary: &str, selection: Option<&str>) -> StatusView {
        StatusView {
            summary: summary.into(),
            selection: selection.map(Into::into),
            thumbnails_label: "Thumbnails".into(),
            thumbnail_size: 132,
            thumbnail_minimum: 96,
            thumbnail_maximum: 200,
            thumbnail_step: 4,
        }
    }

    /// A section with no chip, check, lock or loading state.
    fn base_section(key: SectionKey, title: &str, tiles: Vec<TileView>) -> SectionView {
        SectionView {
            key,
            title: title.into(),
            count_text: ViewParts::frames_text(tiles.len()),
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
            .map(|number| Self::tile(number, false, TileState::Ready, true))
            .collect();
        let title = format!("Group {id}");
        let mut section = Self::base_section(SectionKey::Group(GroupId(id)), &title, tiles);
        section.range_text = Some(format!(
            "{} – {}",
            ViewParts::file_name(first),
            ViewParts::file_name(first + count - 1)
        ));
        section.check = Some(CheckView {
            checked,
            enabled: true,
            label: format!("Select {title}"),
        });
        section.delete = Some(ActionView {
            label: "Delete group".into(),
            enabled: true,
            tooltip: Some("Delete group (frames go back to Ungrouped)".into()),
        });
        section
    }

    /// A browser with a toolbar and a status bar and nothing in it.
    fn nothing_empty() -> BrowserView {
        BrowserView {
            toolbar: Self::toolbar(Self::idle(true), None),
            alert: None,
            callout: None,
            folders: Vec::new(),
            empty: None,
            sections: Vec::new(),
            selection: None,
            status: Self::status("", None),
        }
    }

    /// Browse: three groups of five, six ungrouped frames, two groups checked,
    /// two frames selected and one that cannot be decoded.
    pub(super) fn browse() -> BrowserView {
        let mut ungrouped: Vec<TileView> = (16..21)
            .map(|number| Self::tile(number, number == 17 || number == 18, TileState::Ready, true))
            .collect();
        ungrouped.push(Self::tile(
            21,
            false,
            TileState::Error {
                badge: "!".into(),
                title: "Couldn't decode IMG_0021.CR3".into(),
                message: "The file is damaged or not a supported RAW.".into(),
            },
            false,
        ));
        let mut ungrouped = Self::base_section(SectionKey::Ungrouped, "Ungrouped", ungrouped);
        ungrouped.accepts_drop = false;
        BrowserView {
            toolbar: Self::toolbar(Self::idle(false), Some(2)),
            folders: vec![FolderTileView {
                name: "stacked".into(),
                details: Self::photos_text(3),
            }],
            sections: vec![
                Self::group_section(1, 1, 5, true),
                Self::group_section(2, 6, 5, true),
                Self::group_section(3, 11, 5, false),
                ungrouped,
            ],
            selection: Some(SelectionView {
                text: "2 frames selected".into(),
                new_group: ViewParts::action("New group from selection", true),
                remove: ViewParts::action("Remove from group", false),
                clear: ViewParts::action("Clear selection", true),
            }),
            status: Self::status(
                "21 photos · 3 groups · 6 ungrouped",
                Some("2 frames selected"),
            ),
            ..Self::nothing_empty()
        }
    }

    /// A folder just opened: every frame ungrouped, previews still loading.
    pub(super) fn loading() -> BrowserView {
        let tiles = (1..=21u32)
            .map(|number| {
                let state = if number <= 9 {
                    TileState::Ready
                } else {
                    TileState::Loading
                };
                Self::tile(number, false, state, number <= 9)
            })
            .collect();
        let mut section = Self::base_section(SectionKey::Ungrouped, "Ungrouped", tiles);
        section.loading = Some(ProgressView {
            label: "Loading previews".into(),
            value_text: "9 / 21".into(),
            fraction: 9.0 / 21.0,
        });
        BrowserView {
            toolbar: Self::toolbar(Self::idle(true), None),
            callout: Some(CalloutView::Information {
                title: "21 photos, nothing grouped yet".into(),
                body: "Group Automatically finds the focus brackets in this folder. You can fix any group by hand afterwards.".into(),
            }),
            sections: vec![section],
            status: Self::status("21 photos · not grouped yet", None),
            ..Self::nothing_empty()
        }
    }

    /// A folder being grouped: every frame ungrouped, the grouping card at 46%.
    pub(super) fn grouping() -> BrowserView {
        let tiles = (1..=21u32)
            .map(|number| Self::tile(number, false, TileState::Ready, true))
            .collect();
        BrowserView {
            toolbar: Self::toolbar(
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
            sections: vec![Self::base_section(SectionKey::Ungrouped, "Ungrouped", tiles)],
            status: Self::status("21 photos · grouping…", None),
            ..Self::nothing_empty()
        }
    }

    /// A folder with no images, only a subfolder.
    pub(super) fn empty() -> BrowserView {
        BrowserView {
            toolbar: Self::toolbar(Self::idle(false), None),
            folders: vec![FolderTileView {
                name: "RAW".into(),
                details: Self::photos_text(48),
            }],
            empty: Some(EmptyView {
                title: "No images in this folder".into(),
                body: "Focus Stacker shows the RAW photos in the folder you open. Open the subfolder above, or choose another folder.".into(),
                action_label: "Open folder…".into(),
            }),
            status: Self::status("No images · 1 folder", None),
            ..Self::nothing_empty()
        }
    }
}
