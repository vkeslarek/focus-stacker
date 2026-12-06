//! Selection of items and groups, the stack action and group locks.

use super::{GroupId, ItemId, Library};

/// How a click changes the selection of items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectMode {
    /// Select only this item.
    Single,
    /// Flip this item, keep the others.
    Toggle,
    /// Select every item between the last single or toggled item and this one.
    Range,
}

impl Library {
    /// Sets whether the group `group_id` is selected.
    pub fn select_group(&mut self, group_id: GroupId, on: bool) {
        if let Some(group) = self.groups.iter_mut().find(|x| x.id == group_id) {
            group.selected = on;
        }
    }

    /// Unchecks every group that is not locked, as `SetGroupChecked` refuses locked ones.
    pub fn clear_group_checks(&mut self) {
        for group in self.groups.iter_mut().filter(|group| !group.locked) {
            group.selected = false;
        }
    }

    /// The ids of the selected groups.
    pub fn selected_groups(&self) -> Vec<GroupId> {
        self.groups
            .iter()
            .filter(|group_entry| group_entry.selected)
            .map(|group_entry| group_entry.id)
            .collect()
    }

    /// The "Focus stacking" action is visible while at least one group is selected.
    pub fn stack_action_visible(&self) -> bool {
        self.groups.iter().any(|group_entry| group_entry.selected)
    }

    /// Changes the selection of items by `mode`; an unknown item is ignored.
    pub fn select_item(&mut self, item: ItemId, mode: SelectMode) {
        if self.item(item).is_none() {
            return;
        }
        match mode {
            SelectMode::Single => {
                self.selected_items = vec![item];
                self.anchor = Some(item);
            }
            SelectMode::Toggle => {
                if let Some(position) = self.selected_items.iter().position(|&x| x == item) {
                    self.selected_items.remove(position);
                } else {
                    self.selected_items.push(item);
                }
                self.anchor = Some(item);
            }
            SelectMode::Range => {
                let from = self.anchor.unwrap_or(item);
                let (lowest, highest) = (from.min(item), from.max(item));
                self.selected_items = (lowest.0..=highest.0).map(ItemId).collect();
            }
        }
        self.selected_items.sort();
    }

    /// Selected items in listing order.
    pub fn selected_items(&self) -> &[ItemId] {
        &self.selected_items
    }

    /// Deselects every item and forgets the range anchor.
    pub fn clear_item_selection(&mut self) {
        self.selected_items.clear();
        self.anchor = None;
    }

    /// Marks groups as queued or processing: membership edits touching them are refused.
    pub fn lock_groups(&mut self, ids: &[GroupId]) {
        for group_entry in self
            .groups
            .iter_mut()
            .filter(|group_entry| ids.contains(&group_entry.id))
        {
            group_entry.locked = true;
        }
    }

    /// Lifts the lock of the group `id`.
    pub fn unlock_group(&mut self, id: GroupId) {
        if let Some(group_entry) = self
            .groups
            .iter_mut()
            .find(|group_entry| group_entry.id == id)
        {
            group_entry.locked = false;
        }
    }
}
