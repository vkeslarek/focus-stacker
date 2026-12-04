//! The directory listing: subfolder tiles, the "Ungrouped" section and the
//! thumbnail tiles shared with the group sections (BROW-01..03).

use super::navigation::open_dir_guarded;
use crate::bridge::CoreBridge;
use gpui_kit::component::skeleton::Skeleton;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, AppContext, Context, Entity, InteractiveElement, IntoElement, ObjectFit,
    ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, StyledImage,
    TestSupportExt, Window, div, img, px,
};
use stacker_core::library::{Item, ItemId, ItemState, SelectMode};

/// Edge of a thumbnail tile.
const TILE_WIDTH: f32 = 160.0;
const TILE_IMAGE_HEIGHT: f32 = 110.0;

/// The payload of dragging a tile: the group sections accept it.
#[derive(Clone, Copy, Debug)]
pub struct DraggedTile(pub ItemId);

struct DragPreview(SharedString);

impl Render for DragPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2()
            .py_1()
            .rounded_md()
            .bg(cx.theme().accent)
            .text_color(cx.theme().accent_foreground)
            .child(self.0.clone())
    }
}

/// One thumbnail tile `item-<id>` labelled with the file name: the image once
/// ready, a placeholder while pending, a badge carrying the decoder's message
/// on error. Clicking selects (Ctrl toggles, Shift extends); dragging offers
/// the item to a group section.
pub fn item_tile(bridge: &Entity<CoreBridge>, item: &Item, cx: &mut App) -> AnyElement {
    let id = item.id;
    let n = id.0;
    let name: SharedString = item.file_name.clone().into();
    let selected = bridge.read(cx).library().selected_items().contains(&id);

    let picture = match &item.state {
        ItemState::Ready(thumb) => {
            let image = bridge.update(cx, |b, _| b.thumb_image(id, thumb));
            div()
                .id(("thumb", n))
                .test_support()
                .size_full()
                .child(img(image).object_fit(ObjectFit::Contain).size_full())
                .into_any_element()
        }
        ItemState::Pending => div()
            .id(("placeholder", n))
            .test_support()
            .size_full()
            .child(Skeleton::new().h_full())
            .into_any_element(),
        ItemState::Error(message) => {
            let message: SharedString = message.clone().into();
            let tip = message.clone();
            div()
                .id(("error", n))
                .test_support()
                .aria_label(message)
                .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(cx.theme().danger)
                .text_color(cx.theme().danger_foreground)
                .child("Error")
                .into_any_element()
        }
    };

    let click_bridge = bridge.clone();
    let drag_name = name.clone();
    v_flex()
        .id(("item", n))
        .test_support()
        .aria_label(name.clone())
        .aria_selected(selected)
        .w(px(TILE_WIDTH))
        .p_1()
        .gap_1()
        .rounded_md()
        .border_1()
        .border_color(if selected {
            cx.theme().primary
        } else {
            cx.theme().border
        })
        .cursor_pointer()
        .on_click(move |event, _, cx| {
            let m = event.modifiers();
            let mode = if m.shift {
                SelectMode::Range
            } else if m.secondary(cx) {
                SelectMode::Toggle
            } else {
                SelectMode::Single
            };
            click_bridge.update(cx, |b, cx| b.select_item(id, mode, cx));
        })
        .on_drag(DraggedTile(id), move |_, _, _, cx| {
            cx.new(|_| DragPreview(drag_name.clone()))
        })
        .child(div().w_full().h(px(TILE_IMAGE_HEIGHT)).child(picture))
        .child(div().text_xs().truncate().child(name))
        .into_any_element()
}

/// Subfolder tiles, the empty message and the ungrouped items of the current
/// directory.
pub struct BrowserView {
    bridge: Entity<CoreBridge>,
}

impl BrowserView {
    pub fn new(bridge: Entity<CoreBridge>, cx: &mut Context<Self>) -> Self {
        cx.observe(&bridge, |_, _, cx| cx.notify()).detach();
        BrowserView { bridge }
    }
}

impl Render for BrowserView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bridge = self.bridge.clone();
        let (subdirs, empty, ungrouped, has_groups) = {
            let lib = bridge.read(cx).library();
            (
                lib.subdirs().to_vec(),
                lib.empty_message(),
                lib.ungrouped(),
                !lib.groups().is_empty(),
            )
        };

        let border = cx.theme().border;
        let subdir_tiles = subdirs.into_iter().map(|name| {
            let target = bridge.clone();
            let dir_name = name.clone();
            div()
                .id(SharedString::from(format!("subdir-{name}")))
                .test_support()
                .aria_label(SharedString::from(name.clone()))
                .px_3()
                .py_2()
                .rounded_md()
                .border_1()
                .border_color(border)
                .cursor_pointer()
                .on_click(move |_, window, cx| {
                    let dir = target
                        .read(cx)
                        .session()
                        .current_dir()
                        .map(|d| d.join(&dir_name));
                    if let Some(dir) = dir {
                        open_dir_guarded(target.clone(), dir, window, cx);
                    }
                })
                .child(SharedString::from(format!("{name}/")))
        });

        let items: Vec<Item> = {
            let lib = bridge.read(cx).library();
            ungrouped
                .iter()
                .filter_map(|&id| lib.item(id).cloned())
                .collect()
        };
        let tiles: Vec<AnyElement> = items
            .iter()
            .map(|item| item_tile(&bridge, item, cx))
            .collect();

        v_flex()
            .id("browser")
            .test_support()
            .gap_3()
            .p_3()
            .child(h_flex().flex_wrap().gap_2().children(subdir_tiles))
            .when_some(empty, |this, message| {
                this.child(
                    div()
                        .id("empty-message")
                        .test_support()
                        .aria_label(message)
                        .child(message),
                )
            })
            .when(!tiles.is_empty() || has_groups, |this| {
                this.child(
                    v_flex()
                        .id("ungrouped")
                        .test_support()
                        .gap_2()
                        .child(
                            div()
                                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                                .child("Ungrouped"),
                        )
                        .child(h_flex().flex_wrap().gap_2().children(tiles)),
                )
            })
    }
}
