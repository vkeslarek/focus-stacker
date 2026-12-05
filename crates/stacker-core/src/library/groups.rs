//! Groups of items and the manual edit operations.

use super::{GroupId, ItemId, ItemState, Library};

#[derive(Clone, Debug)]
pub struct Group {
    pub id: GroupId,
    /// `Group N`.
    pub name: String,
    /// Always sorted by capture time.
    pub members: Vec<ItemId>,
    pub selected: bool,
    /// Queued or processing in a batch.
    pub locked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditOp {
    MoveToGroup {
        /// The items to move.
        items: Vec<ItemId>,
        /// The group they join.
        group: GroupId,
    },
    RemoveFromGroup {
        /// The items to take out of their groups.
        items: Vec<ItemId>,
    },
    CreateGroup {
        /// The items of the new group.
        items: Vec<ItemId>,
    },
    DeleteGroup {
        /// The group to delete.
        group: GroupId,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditError {
    /// An item in the error state cannot join a group.
    ItemNotDecodable(ItemId),
    UnknownItem(ItemId),
    UnknownGroup(GroupId),
    /// `CreateGroup` without items.
    NoItems,
    /// The group is queued or processing in a batch.
    GroupLocked(GroupId),
}

impl std::fmt::Display for EditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EditError::ItemNotDecodable(_) => write!(f, "an undecodable file cannot be grouped"),
            EditError::UnknownItem(_) => write!(f, "unknown item"),
            EditError::UnknownGroup(_) => write!(f, "unknown group"),
            EditError::NoItems => write!(f, "no items selected"),
            EditError::GroupLocked(_) => write!(f, "the group is being processed"),
        }
    }
}

impl std::error::Error for EditError {}

impl Library {
    pub fn manually_edited(&self) -> bool {
        self.manually_edited
    }

    pub fn group(&self, id: GroupId) -> Option<&Group> {
        self.groups.iter().find(|g| g.id == id)
    }

    /// Applies one edit. A refused edit changes nothing.
    pub fn apply(&mut self, op: EditOp) -> Result<(), EditError> {
        match op {
            EditOp::MoveToGroup { items, group } => {
                self.group(group).ok_or(EditError::UnknownGroup(group))?;
                self.check_items(&items)?;
                self.check_unlocked(&items)?;
                self.check_group_unlocked(group)?;
                self.ungroup_items(&items);
                self.add_to_group(group, &items);
            }
            EditOp::RemoveFromGroup { items } => {
                self.check_items(&items)?;
                self.check_unlocked(&items)?;
                self.ungroup_items(&items);
            }
            EditOp::CreateGroup { items } => {
                if items.is_empty() {
                    return Err(EditError::NoItems);
                }
                self.check_items(&items)?;
                self.check_unlocked(&items)?;
                self.ungroup_items(&items);
                let id = self.new_group();
                self.add_to_group(id, &items);
            }
            EditOp::DeleteGroup { group } => {
                self.group(group).ok_or(EditError::UnknownGroup(group))?;
                self.check_group_unlocked(group)?;
                let members = self.group(group).map(|g| g.members.clone());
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
                        .is_some_and(|i| !matches!(i.state, ItemState::Error(_)))
                })
                .collect();
            if !ok.is_empty() {
                let id = self.new_group();
                self.add_to_group(id, &ok);
            }
        }
        self.manually_edited = false;
    }

    fn check_items(&self, items: &[ItemId]) -> Result<(), EditError> {
        for &id in items {
            match self.item(id) {
                None => return Err(EditError::UnknownItem(id)),
                Some(i) if matches!(i.state, ItemState::Error(_)) => {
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
            if let Some(g) = self.item(id).and_then(|i| i.group) {
                self.check_group_unlocked(g)?;
            }
        }
        Ok(())
    }

    fn check_group_unlocked(&self, id: GroupId) -> Result<(), EditError> {
        match self.group(id) {
            Some(g) if g.locked => Err(EditError::GroupLocked(id)),
            _ => Ok(()),
        }
    }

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

    fn add_to_group(&mut self, group: GroupId, items: &[ItemId]) {
        for &id in items {
            self.items[id.0 as usize].group = Some(group);
        }
        let mut members: Vec<ItemId> = self
            .items
            .iter()
            .filter(|i| i.group == Some(group))
            .map(|i| i.id)
            .collect();
        members.sort_by_key(|&id| (self.items[id.0 as usize].sort_time, id));
        if let Some(g) = self.groups.iter_mut().find(|g| g.id == group) {
            g.members = members;
        }
    }

    /// Removes the items from their groups and drops groups left empty.
    pub(super) fn ungroup_items(&mut self, items: &[ItemId]) {
        for &id in items {
            let Some(item) = self.items.get_mut(id.0 as usize) else {
                continue;
            };
            if let Some(g) = item.group.take()
                && let Some(group) = self.groups.iter_mut().find(|x| x.id == g)
            {
                group.members.retain(|&m| m != id);
            }
        }
        self.groups.retain(|g| !g.members.is_empty());
    }
}
