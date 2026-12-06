//! Group sections, the Ungrouped section and the floating selection bar
//! (Browser AC 12, 18, 21, 23).

use super::batch::BatchPresenter;
use super::text::{BatchText, BrowserText, Plural, StatusText, WizardText};
use crate::api::ItemId;
use crate::api::shell::{Shell, StackedOutput};
use crate::api::view::*;
use crate::library::{Group, Item, ItemState, Library};
use crate::session::Session;
use crate::stack::batch::GroupRunState;

/// Builds the group sections, the Ungrouped section and the floating selection bar.
pub struct SectionsPresenter;

impl SectionsPresenter {
    /// Every group section in order, then the Ungrouped section when it has anything to show.
    pub(in crate::api) fn sections(session: &Session, shell: &Shell) -> Vec<SectionView> {
        let library = session.library();
        let mut sections: Vec<SectionView> = library
            .groups()
            .iter()
            .map(|group| {
                let run = session
                    .wizard()
                    .and_then(|wizard| wizard.batch())
                    .and_then(|batch| {
                        batch
                            .groups
                            .iter()
                            .find(|group_run| group_run.group == group.id)
                    })
                    .map(|group_run| &group_run.state);
                Self::group_section(library, shell, group, run)
            })
            .collect();
        if let Some(ungrouped) = Self::ungrouped_section(library) {
            sections.push(ungrouped);
        }
        sections
    }

    /// The section of a group, with its header actions and tiles; `run` is the group's state in the
    /// batch, if it is in one.
    fn group_section(
        library: &Library,
        shell: &Shell,
        group: &Group,
        run: Option<&GroupRunState>,
    ) -> SectionView {
        let name_of = |id: &ItemId| {
            library
                .item(*id)
                .map(|found_item| found_item.file_name.as_str())
        };
        let range_text = match (group.members.first(), group.members.last()) {
            (Some(first), Some(last)) => name_of(first)
                .zip(name_of(last))
                .map(|(first_name, last_name)| BrowserText::range(first_name, last_name)),
            _ => None,
        };
        let output = shell.outputs.get(&group.id);
        let stacked = output.is_some() && !group.locked;
        SectionView {
            key: SectionKey::Group(group.id),
            title: group.name.clone(),
            count_text: Plural::frames(group.members.len()),
            range_text,
            check: Some(CheckView {
                checked: group.selected,
                enabled: !group.locked,
                label: BrowserText::select_group(&group.name),
            }),
            chip: match run {
                Some(state) => BatchPresenter::run_chip(state),
                None => stacked.then(|| ChipView {
                    label: BatchText::CHIP_STACKED.into(),
                    tone: Tone::Success,
                }),
            },
            lock_note: group.locked.then(|| BrowserText::LOCKED_NOTE.to_owned()),
            reveal: Self::reveal_action(output.filter(|_| stacked)),
            delete: Some(Self::delete_action(group)),
            loading: None,
            accepts_drop: !group.locked,
            tiles: group
                .members
                .iter()
                .filter_map(|&id| library.item(id))
                .map(|item| Self::tile(library, item, group.locked))
                .collect(),
        }
    }

    /// The `Show <file>` action of a stacked group; `None` while there is no output to show.
    fn reveal_action(output: Option<&StackedOutput>) -> Option<ActionView> {
        output.map(|output| ActionView {
            label: BrowserText::show_file(
                &output
                    .path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            ),
            enabled: true,
            tooltip: None,
        })
    }

    /// The delete action of a group header; locked while the group is in a batch.
    fn delete_action(group: &Group) -> ActionView {
        ActionView {
            label: BrowserText::DELETE_GROUP.into(),
            enabled: !group.locked,
            tooltip: Some(
                if group.locked {
                    BrowserText::LOCKED_DELETE_TOOLTIP
                } else {
                    BrowserText::DELETE_GROUP_TOOLTIP
                }
                .to_owned(),
            ),
        }
    }

    /// The section of the items that belong to no group, with the loading progress of the previews;
    /// `None` when there is nothing to show.
    fn ungrouped_section(library: &Library) -> Option<SectionView> {
        let items: Vec<&Item> = library
            .items()
            .iter()
            .filter(|item| item.group.is_none())
            .collect();
        let total = library.items().len();
        let ready = library
            .items()
            .iter()
            .filter(|item| !matches!(item.state, ItemState::Pending))
            .count();
        let loading = (ready < total).then(|| ProgressView {
            label: BrowserText::LOADING_PREVIEWS.into(),
            value_text: BrowserText::counter(ready, total),
            fraction: ready as f32 / total as f32,
        });
        if items.is_empty() && loading.is_none() {
            return None;
        }
        Some(SectionView {
            key: SectionKey::Ungrouped,
            title: BrowserText::UNGROUPED.into(),
            count_text: Plural::photos(items.len()),
            range_text: None,
            check: None,
            chip: None,
            lock_note: None,
            reveal: None,
            delete: None,
            loading,
            accepts_drop: false,
            tiles: items
                .iter()
                .map(|item| Self::tile(library, item, false))
                .collect(),
        })
    }

    /// The tile of `item`; `locked` when its group is in the batch.
    fn tile(library: &Library, item: &Item, locked: bool) -> TileView {
        let state = match &item.state {
            ItemState::Pending => TileState::Loading,
            ItemState::Ready(_) => TileState::Ready,
            ItemState::Error(message) => TileState::Error {
                badge: WizardText::CANNOT_DECODE.into(),
                title: BrowserText::could_not_decode(&item.file_name),
                message: message.clone(),
            },
        };
        let accessible_label = match &state {
            TileState::Error { title, .. } => title.clone(),
            _ => item.file_name.clone(),
        };
        TileView {
            item: item.id,
            name: item.file_name.clone(),
            state,
            selected: library.selected_items().contains(&item.id),
            interactive: !locked,
            accessible_label,
        }
    }

    /// The floating bar; hidden while a dialog or the wizard is open.
    pub(in crate::api) fn selection(session: &Session, shell: &Shell) -> Option<SelectionView> {
        let library = session.library();
        let selected = library.selected_items();
        let wizard_open = session.wizard().is_some() && !shell.wizard_minimized;
        if selected.is_empty() || shell.confirmation.is_some() || wizard_open {
            return None;
        }
        let any_grouped = selected
            .iter()
            .any(|&id| library.item(id).is_some_and(|item| item.group.is_some()));
        // Frames selected before their group joined a batch stay selected, but
        // the editing actions refuse them.
        let any_locked = selected.iter().any(|&id| {
            library
                .item(id)
                .and_then(|item| item.group)
                .and_then(|group| library.group(group))
                .is_some_and(|group| group.locked)
        });
        let action = |label: &str, enabled: bool| ActionView {
            label: label.to_owned(),
            enabled,
            tooltip: None,
        };
        Some(SelectionView {
            text: StatusText::frames_selected(selected.len()),
            new_group: action(BrowserText::NEW_GROUP_FROM_SELECTION, !any_locked),
            remove: action(BrowserText::REMOVE_FROM_GROUP, any_grouped && !any_locked),
            clear: action(BrowserText::CLEAR_SELECTION, true),
        })
    }
}
