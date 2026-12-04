//! Group sections and the selection actions that edit them (EDIT-01, STK-01).

use super::browser::{DraggedTile, item_tile};
use crate::bridge::CoreBridge;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::{ActiveTheme, Disableable, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Entity, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    SharedString, StatefulInteractiveElement, Styled, TestSupportExt, Window, div,
};
use stacker_core::library::{EditOp, GroupId, ItemId, Library};

/// True when any of `items` sits in a locked group.
fn touches_locked(lib: &Library, items: &[ItemId]) -> bool {
    items.iter().any(|&i| {
        lib.item(i)
            .and_then(|item| item.group)
            .and_then(|g| lib.group(g))
            .is_some_and(|g| g.locked)
    })
}

/// "New group from selection" and "Remove from group", acting on the selected
/// items.
#[derive(IntoElement)]
pub struct SelectionActions {
    bridge: Entity<CoreBridge>,
}

impl SelectionActions {
    pub fn new(bridge: Entity<CoreBridge>) -> Self {
        SelectionActions { bridge }
    }
}

impl RenderOnce for SelectionActions {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let (selected, any_grouped, locked) = {
            let lib = self.bridge.read(cx).library();
            let selected = lib.selected_items().to_vec();
            let any_grouped = selected
                .iter()
                .any(|&i| lib.item(i).is_some_and(|item| item.group.is_some()));
            let locked = touches_locked(lib, &selected);
            (selected, any_grouped, locked)
        };
        let create = {
            let (bridge, items) = (self.bridge.clone(), selected.clone());
            move |_: &_, _: &mut Window, cx: &mut App| {
                let items = items.clone();
                bridge.update(cx, |b, cx| {
                    let _ = b.edit(EditOp::CreateGroup { items }, cx);
                });
            }
        };
        let remove = {
            let (bridge, items) = (self.bridge.clone(), selected.clone());
            move |_: &_, _: &mut Window, cx: &mut App| {
                let items = items.clone();
                bridge.update(cx, |b, cx| {
                    let _ = b.edit(EditOp::RemoveFromGroup { items }, cx);
                });
            }
        };
        h_flex()
            .gap_2()
            .px_3()
            .child(
                Button::new("new-group-from-selection")
                    .label("New group from selection")
                    .disabled(selected.is_empty() || locked)
                    .on_click(create),
            )
            .child(
                Button::new("remove-from-group")
                    .label("Remove from group")
                    .disabled(!any_grouped || locked)
                    .on_click(remove),
            )
    }
}

/// One group: selection checkbox, name, member count, "Delete group", the
/// member tiles, and a drop target for dragged tiles.
#[derive(IntoElement)]
pub struct GroupSection {
    bridge: Entity<CoreBridge>,
    group: GroupId,
}

impl GroupSection {
    pub fn new(bridge: Entity<CoreBridge>, group: GroupId) -> Self {
        GroupSection { bridge, group }
    }
}

impl RenderOnce for GroupSection {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Some(group) = self.bridge.read(cx).library().group(self.group).cloned() else {
            return div().into_any_element();
        };
        let g = group.id.0;
        let name: SharedString = group.name.clone().into();
        let count: SharedString = format!("{} frames", group.members.len()).into();

        let items: Vec<_> = {
            let lib = self.bridge.read(cx).library();
            group
                .members
                .iter()
                .filter_map(|&id| lib.item(id).cloned())
                .collect()
        };
        let tiles: Vec<AnyElement> = items
            .iter()
            .map(|item| item_tile(&self.bridge, item, cx))
            .collect();

        let select = {
            let bridge = self.bridge.clone();
            move |on: &bool, _: &mut Window, cx: &mut App| {
                let on = *on;
                bridge.update(cx, |b, cx| b.select_group(group.id, on, cx));
            }
        };
        let delete = {
            let bridge = self.bridge.clone();
            move |_: &_, _: &mut Window, cx: &mut App| {
                bridge.update(cx, |b, cx| {
                    let _ = b.edit(EditOp::DeleteGroup { group: group.id }, cx);
                });
            }
        };
        let drop_bridge = self.bridge.clone();
        let on_drop = move |dragged: &DraggedTile, _: &mut Window, cx: &mut App| {
            let dragged = dragged.0;
            drop_bridge.update(cx, |b, cx| {
                let selected = b.library().selected_items();
                // Dragging a selected tile moves the whole selection.
                let items = if selected.contains(&dragged) {
                    selected.to_vec()
                } else {
                    vec![dragged]
                };
                let _ = b.edit(
                    EditOp::MoveToGroup {
                        items,
                        group: group.id,
                    },
                    cx,
                );
            });
        };

        v_flex()
            .id(("group", g))
            .test_support()
            .aria_label(name.clone())
            .gap_2()
            .p_3()
            .border_1()
            .border_color(cx.theme().border)
            .drag_over::<DraggedTile>(|style, _, _, cx| style.border_color(cx.theme().primary))
            .on_drop(on_drop)
            .child(
                h_flex()
                    .gap_3()
                    .items_center()
                    .child(
                        Checkbox::new(("group-select", g))
                            .checked(group.selected)
                            .accessibility_label(name.clone())
                            .on_click(select),
                    )
                    .child(
                        div()
                            .id(("group-name", g))
                            .test_support()
                            .aria_label(name.clone())
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .child(name),
                    )
                    .child(
                        div()
                            .id(("group-count", g))
                            .test_support()
                            .aria_label(count.clone())
                            .child(count),
                    )
                    .child(
                        Button::new(("delete-group", g))
                            .label("Delete group")
                            .ghost()
                            .disabled(group.locked)
                            .on_click(delete),
                    ),
            )
            .child(h_flex().flex_wrap().gap_2().children(tiles))
            .into_any_element()
    }
}
