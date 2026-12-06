//! `FrameStrip`: one group's panel in the Frames step: its name and counts,
//! the quick actions and a strip of frame cards (SCRW-01, Wizard AC 2, 3, 6).

use crate::dispatch::{Dispatch, Images};
use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Window, div, px,
};
use stacker_core::api::{Command, FrameGroupView, FramesOperation, GroupId};
use std::cell::RefCell;
use std::rc::Rc;
use ui_kit::theme::Tone;
use ui_kit::{Button, ButtonSize, ButtonVariant, Strip, Text, TextStyle};

/// The height of a frame card, with room for the "Can't decode" line.
const CARD_HEIGHT: f32 = 146.0;

/// The panel of one group. A view the screen holds (the strip is virtual and
/// needs an entity) and feeds with `set_view`. IDs: `("strip", group)` for the
/// strip, `("frames-all-on", group)`, `("frames-all-off", group)` and
/// `("frames-invert", group)` for the quick actions, `("frame", item)` for a
/// card (parts per `MediaCard`: its switch is `(("frame", item), "switch")`).
pub struct FrameStrip {
    view: Rc<RefCell<FrameGroupView>>,
    strip: Entity<Strip>,
    dispatch: Dispatch,
}

impl FrameStrip {
    /// A panel over `view`.
    pub fn new(
        view: &FrameGroupView,
        images: Images,
        dispatch: Dispatch,
        cx: &mut Context<Self>,
    ) -> Self {
        let shared = Rc::new(RefCell::new(view.clone()));
        let (cards, toggle) = (shared.clone(), dispatch.clone());
        let group = view.group;
        let strip = cx.new(|_| {
            Strip::new(
                ("strip", group.0),
                view.frames.len(),
                px(ui_kit::components::media_card::MEDIA_CARD_WIDTH),
                px(CARD_HEIGHT),
                move |i, _, cx| {
                    let cards = cards.borrow();
                    let Some(card) = cards.frames.get(i) else {
                        return div().into_any_element();
                    };
                    let item = card.item;
                    let toggle = toggle.clone();
                    let index = i + 1;
                    let mut media =
                        ui_kit::MediaCard::new(("frame", item.0), card.name.clone(), index)
                            .on(card.on)
                            .broken(card.broken.is_some());
                    if let Some(image) = images(item, cx) {
                        media = media.image(image);
                    }
                    media
                        .on_toggle(move |on, _, window, cx| {
                            toggle(Command::SetFrameOn { group, item, on }, window, cx)
                        })
                        .into_any_element()
                },
            )
        });
        Self {
            view: shared,
            strip,
            dispatch,
        }
    }

    /// Shows `view`.
    pub fn set_view(&mut self, view: &FrameGroupView, cx: &mut Context<Self>) {
        if *self.view.borrow() != *view {
            *self.view.borrow_mut() = view.clone();
            let count = view.frames.len();
            self.strip
                .update(cx, |strip, cx| strip.set_count(count, cx));
            cx.notify();
        }
    }
}

impl FrameStrip {
    /// The operation and element ID of the quick action named `label`.
    fn op_of(label: &str) -> Option<(FramesOperation, &'static str)> {
        match label {
            "All on" => Some((FramesOperation::AllOn, "frames-all-on")),
            "All off" => Some((FramesOperation::AllOff, "frames-all-off")),
            "Invert" => Some((FramesOperation::Invert, "frames-invert")),
            _ => None,
        }
    }
}

impl Render for FrameStrip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let view = self.view.borrow().clone();
        let group: GroupId = view.group;
        let mut actions = div().flex().items_center().gap(px(6.0));
        for action in &view.quick_actions {
            let Some((op, id)) = Self::op_of(&action.label) else {
                continue;
            };
            let dispatch = self.dispatch.clone();
            actions = actions.child(
                Button::new((id, group.0), action.label.clone())
                    .variant(ButtonVariant::Secondary)
                    .size(ButtonSize::Small)
                    .disabled(!action.enabled)
                    .on_click(move |_, window, cx| {
                        dispatch(
                            Command::SetGroupFrames {
                                group,
                                operation: op,
                            },
                            window,
                            cx,
                        )
                    }),
            );
        }
        let title: SharedString = view.title.clone().into();
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(10.0))
                            .child(
                                Text::new(TextStyle::Section, title).id(("frames-title", group.0)),
                            )
                            .child(
                                Text::new(TextStyle::Caption, view.summary.clone())
                                    .tone(Tone::Muted)
                                    .id(("frames-summary", group.0)),
                            ),
                    )
                    .child(actions),
            )
            .child(self.strip.clone())
    }
}
