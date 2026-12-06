//! `FramesStep`: the intro and one card per group with its frame strip
//! (SCRW-01, Wizard AC 2, 4, 5).

use crate::dispatch::{Dispatch, Images};
use crate::widgets::FrameStrip;
use gpui_kit::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, Styled as _, Window, div, px,
};
use stacker_core::api::{FramesView, GroupId};
use ui_kit::theme::Tone;
use ui_kit::{Card, Text, TextStyle};

/// The Frames step. A view the wizard holds and feeds with `set_view`, because
/// each group's strip is an entity. IDs: `frames-step`, `("frames-card", group)`
/// and `("frames-error", group)`; the strips keep their own.
pub struct FramesStep {
    view: Option<FramesView>,
    strips: Vec<(GroupId, Entity<FrameStrip>)>,
    images: Images,
    dispatch: Dispatch,
}

impl FramesStep {
    /// An empty step; `set_view` fills it.
    pub fn new(images: Images, dispatch: Dispatch) -> Self {
        Self {
            view: None,
            strips: Vec::new(),
            images,
            dispatch,
        }
    }

    /// Shows `view`.
    pub fn set_view(&mut self, view: &FramesView, cx: &mut Context<Self>) {
        for group in &view.groups {
            match self.strips.iter().find(|(id, _)| *id == group.group) {
                Some((_, strip)) => strip.update(cx, |strip, cx| strip.set_view(group, cx)),
                None => {
                    let (images, dispatch) = (self.images.clone(), self.dispatch.clone());
                    let strip = cx.new(|cx| FrameStrip::new(group, images, dispatch, cx));
                    self.strips.push((group.group, strip));
                }
            }
        }
        self.strips.retain(|(id, _)| {
            view.groups
                .iter()
                .any(|frames_group| frames_group.group == *id)
        });
        if self.view.as_ref() != Some(view) {
            self.view = Some(view.clone());
            cx.notify();
        }
    }
}

impl Render for FramesStep {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mut step = div()
            .id("frames-step")
            .flex()
            .flex_col()
            .gap(px(16.0))
            .p(px(24.0));
        let Some(view) = &self.view else {
            return step;
        };
        step = step.child(
            Text::new(TextStyle::Body, view.introduction.clone())
                .tone(Tone::Muted)
                .id("frames-intro"),
        );
        for group in &view.groups {
            let mut card = Card::new(("frames-card", group.group.0));
            if group.error.is_some() {
                card = card.outline(Tone::Danger);
            }
            let strip = self
                .strips
                .iter()
                .find(|(id, _)| *id == group.group)
                .map(|(_, strip)| strip.clone());
            let mut body = div().flex().flex_col().gap(px(10.0));
            if let Some(strip) = strip {
                body = body.child(strip);
            }
            if let Some(error) = &group.error {
                body = body.child(
                    Text::new(TextStyle::Label, error.clone())
                        .tone(Tone::Danger)
                        .id(("frames-error", group.group.0)),
                );
            }
            step = step.child(card.child(body));
        }
        step
    }
}
