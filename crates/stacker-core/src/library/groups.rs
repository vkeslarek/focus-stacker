//! Groups of items and the manual edit operations.

use super::{GroupId, ItemId, ItemState, Library};

/// A group of items that form one focus bracket.
#[derive(Clone, Debug)]
pub struct Group {
    /// The id of the group.
    pub id: GroupId,
    /// `Group N`.
    pub name: String,
    /// Always sorted by capture time.
    pub members: Vec<ItemId>,
    /// Whether the group is selected for stacking.
    pub selected: bool,
    /// Queued or processing in a batch.
    pub locked: bool,
}

/// A manual change to the groups.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditOperation {
    /// Moves items into an existing group.
    MoveToGroup {
        /// The items to move.
        items: Vec<ItemId>,
        /// The group they join.
        group: GroupId,
    },
    /// Takes items out of their groups.
    RemoveFromGroup {
        /// The items to take out of their groups.
        items: Vec<ItemId>,
    },
    /// Makes a new group of the given items.
    CreateGroup {
        /// The items of the new group.
        items: Vec<ItemId>,
    },
    /// Deletes a group; its items become ungrouped.
    DeleteGroup {
        /// The group to delete.
        group: GroupId,
    },
}

/// Why an edit was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditError {
    /// An item in the error state cannot join a group.
    ItemNotDecodable(ItemId),
    /// The item does not exist.
    UnknownItem(ItemId),
    /// The group does not exist.
    UnknownGroup(GroupId),
    /// `CreateGroup` without items.
    NoItems,
    /// The group is queued or processing in a batch.
    GroupLocked(GroupId),
}

impl std::fmt::Display for EditError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EditError::ItemNotDecodable(_) => {
                write!(formatter, "an undecodable file cannot be grouped")
            }
            EditError::UnknownItem(_) => write!(formatter, "unknown item"),
            EditError::UnknownGroup(_) => write!(formatter, "unknown group"),
            EditError::NoItems => write!(formatter, "no items selected"),
            EditError::GroupLocked(_) => write!(formatter, "the group is being processed"),
        }
    }
}

impl std::error::Error for EditError {}

impl Library {
    /// Whether the user changed the groups by hand since the last automatic grouping.
    pub fn manually_edited(&self) -> bool {
        self.manually_edited
    }

    /// The group with `id`, if it exists.
    pub fn group(&self, id: GroupId) -> Option<&Group> {
        self.groups.iter().find(|candidate| candidate.id == id)
    }

    /// Applies one edit. A refused edit changes nothing.
    pub fn apply(&mut self, operation: EditOperation) -> Result<(), EditError> {
        match operation {
            EditOperation::MoveToGroup { items, group } => {
                self.group(group).ok_or(EditError::UnknownGroup(group))?;
                self.check_items(&items)?;
                self.check_unlocked(&items)?;
                self.check_group_unlocked(group)?;
                self.ungroup_items(&items);
                self.add_to_group(group, &items);
            }
            EditOperation::RemoveFromGroup { items } => {
                self.check_items(&items)?;
                self.check_unlocked(&items)?;
                self.ungroup_items(&items);
            }
            EditOperation::CreateGroup { items } => {
                if items.is_empty() {
                    return Err(EditError::NoItems);
                }
                self.check_items(&items)?;
                self.check_unlocked(&items)?;
                self.ungroup_items(&items);
                let id = self.new_group();
                self.add_to_group(id, &items);
            }
            EditOperation::DeleteGroup { group } => {
                self.group(group).ok_or(EditError::UnknownGroup(group))?;
                self.check_group_unlocked(group)?;
                let members = self
                    .group(group)
                    .map(|group_entry| group_entry.members.clone());
                self.ungroup_items(&members.unwrap_or_default());
            }
        }
        self.manually_edited = true;
        Ok(())
    }

    /// Installs the result of automatic grouping. Items in the error state are
    /// skipped; a group left empty is dropped. Clears `manually_edited`.
    pub fn replace_groups(&mut self, groups: Vec<Vec<ItemId>>) {
        for item in &mut self.items {
            item.group = None;
        }
        self.groups.clear();
        for members in groups {
            let ok: Vec<ItemId> = members
                .into_iter()
                .filter(|&id| {
                    self.item(id)
                        .is_some_and(|entry| !matches!(entry.state, ItemState::Error(_)))
                })
                .collect();
            if !ok.is_empty() {
                let id = self.new_group();
                self.add_to_group(id, &ok);
            }
        }
        self.manually_edited = false;
    }

    /// Refuses an unknown item or an item in the error state.
    fn check_items(&self, items: &[ItemId]) -> Result<(), EditError> {
        for &id in items {
            match self.item(id) {
                None => return Err(EditError::UnknownItem(id)),
                Some(item) if matches!(item.state, ItemState::Error(_)) => {
                    return Err(EditError::ItemNotDecodable(id));
                }
                Some(_) => {}
            }
        }
        Ok(())
    }

    /// Refuses when any item currently sits in a locked group.
    fn check_unlocked(&self, items: &[ItemId]) -> Result<(), EditError> {
        for &id in items {
            if let Some(group) = self.item(id).and_then(|item| item.group) {
                self.check_group_unlocked(group)?;
            }
        }
        Ok(())
    }

    /// Refuses when the group is locked.
    fn check_group_unlocked(&self, id: GroupId) -> Result<(), EditError> {
        match self.group(id) {
            Some(group_entry) if group_entry.locked => Err(EditError::GroupLocked(id)),
            _ => Ok(()),
        }
    }

    /// Adds an empty group named `Group N` and returns its id.
    fn new_group(&mut self) -> GroupId {
        let id = GroupId(self.next_group);
        self.groups.push(Group {
            id,
            name: format!("Group {}", self.next_group),
            members: Vec::new(),
            selected: false,
            locked: false,
        });
        self.next_group += 1;
        id
    }

    /// Puts the items in the group and sorts its members by capture time.
    fn add_to_group(&mut self, group: GroupId, items: &[ItemId]) {
        for &id in items {
            self.items[id.0 as usize].group = Some(group);
        }
        let mut members: Vec<ItemId> = self
            .items
            .iter()
            .filter(|item| item.group == Some(group))
            .map(|item| item.id)
            .collect();
        members.sort_by_key(|&id| (self.items[id.0 as usize].sort_time, id));
        if let Some(group_entry) = self
            .groups
            .iter_mut()
            .find(|group_entry| group_entry.id == group)
        {
            group_entry.members = members;
        }
    }

    /// Removes the items from their groups and drops groups left empty.
    pub(super) fn ungroup_items(&mut self, items: &[ItemId]) {
        for &id in items {
            let Some(item) = self.items.get_mut(id.0 as usize) else {
                continue;
            };
            if let Some(group_id) = item.group.take()
                && let Some(group) = self.groups.iter_mut().find(|x| x.id == group_id)
            {
                group.members.retain(|&member| member != id);
            }
        }
        self.groups.retain(|group_id| !group_id.members.is_empty());
    }
}
