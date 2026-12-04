//! Selection of items and groups, the stack action and group locks.

use super::{GroupId, ItemId, Library};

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
    pub fn select_group(&mut self, g: GroupId, on: bool) {
        if let Some(group) = self.groups.iter_mut().find(|x| x.id == g) {
            group.selected = on;
        }
    }

    pub fn selected_groups(&self) -> Vec<GroupId> {
        self.groups
            .iter()
            .filter(|g| g.selected)
            .map(|g| g.id)
            .collect()
    }

    /// The "Focus stacking" action is visible while at least one group is selected.
    pub fn stack_action_visible(&self) -> bool {
        self.groups.iter().any(|g| g.selected)
    }

    pub fn select_item(&mut self, i: ItemId, mode: SelectMode) {
        if self.item(i).is_none() {
            return;
        }
        match mode {
            SelectMode::Single => {
                self.selected_items = vec![i];
                self.anchor = Some(i);
            }
            SelectMode::Toggle => {
                if let Some(pos) = self.selected_items.iter().position(|&x| x == i) {
                    self.selected_items.remove(pos);
                } else {
                    self.selected_items.push(i);
                }
                self.anchor = Some(i);
            }
            SelectMode::Range => {
                let from = self.anchor.unwrap_or(i);
                let (lo, hi) = (from.min(i), from.max(i));
                self.selected_items = (lo.0..=hi.0).map(ItemId).collect();
            }
        }
        self.selected_items.sort();
    }

    /// Selected items in listing order.
    pub fn selected_items(&self) -> &[ItemId] {
        &self.selected_items
    }

    pub fn clear_item_selection(&mut self) {
        self.selected_items.clear();
        self.anchor = None;
    }

    /// Marks groups as queued or processing: membership edits touching them are refused.
    pub fn lock_groups(&mut self, ids: &[GroupId]) {
        for g in self.groups.iter_mut().filter(|g| ids.contains(&g.id)) {
            g.locked = true;
        }
    }

    pub fn unlock_group(&mut self, id: GroupId) {
        if let Some(g) = self.groups.iter_mut().find(|g| g.id == id) {
            g.locked = false;
        }
    }
}
