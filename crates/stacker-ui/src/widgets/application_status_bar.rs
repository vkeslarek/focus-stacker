//! `ApplicationStatusBar`: the status text and the Thumbnails slider (SCRB-01,
//! Browser AC 19 and 20). The slider needs an entity, so the bar is a view the
//! screen holds and feeds with `set_view`.

use crate::dispatch::Dispatch;
use gpui_kit::component::slider::{SliderEvent, SliderState, SliderValue};
use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, Window, div, px,
};
use stacker_core::api::{Command, StatusView};
use ui_kit::{Slider, StatusBar, Text, TextStyle};

/// The bottom bar. IDs: `status` (slots `(status, "left")` and
/// `(status, "right")`), `status-summary`, `status-selection`,
/// `thumbnails-label`, and the slider named by the label.
pub struct ApplicationStatusBar {
    view: StatusView,
    slider: Entity<SliderState>,
    _subscription: Subscription,
}

impl ApplicationStatusBar {
    /// The slider state for `view`: its range, step and current size.
    fn slider_state(view: &StatusView) -> SliderState {
        SliderState::new()
            .min(view.thumbnail_minimum as f32)
            .max(view.thumbnail_maximum as f32)
            .step(view.thumbnail_step as f32)
            .default_value(view.thumbnail_size as f32)
    }

    /// A bar over `view`; moving the slider dispatches `SetThumbnailSize`.
    pub fn new(
        view: &StatusView,
        dispatch: Dispatch,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let slider = cx.new(|_| Self::slider_state(view));
        let subscription = cx.subscribe_in(
            &slider,
            window,
            move |_: &mut Self, _, event: &SliderEvent, window, cx| {
                if let SliderEvent::Change(value) = event {
                    let size = match value {
                        SliderValue::Single(slider_size) => *slider_size,
                        SliderValue::Range(_, end) => *end,
                    };
                    dispatch(Command::SetThumbnailSize(size.round() as u32), window, cx);
                }
            },
        );
        Self {
            view: view.clone(),
            slider,
            _subscription: subscription,
        }
    }

    /// Shows `view`: the text, and the slider at the size the core settled on.
    pub fn set_view(&mut self, view: &StatusView, window: &mut Window, cx: &mut Context<Self>) {
        if &self.view != view {
            let size = view.thumbnail_size as f32;
            self.slider
                .update(cx, |slider, cx| slider.set_value(size, window, cx));
            self.view = view.clone();
            cx.notify();
        }
    }
}

impl Render for ApplicationStatusBar {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let view = &self.view;
        let mut bar = StatusBar::new("status")
            .left(Text::new(TextStyle::Caption, view.summary.clone()).id("status-summary"));
        if let Some(selection) = &view.selection {
            bar = bar.left(Text::new(TextStyle::Caption, selection.clone()).id("status-selection"));
        }
        bar.right(
            Text::new(TextStyle::Caption, view.thumbnails_label.clone()).id("thumbnails-label"),
        )
        .right(
            div()
                .w(px(140.0))
                .child(Slider::new(&self.slider, view.thumbnails_label.clone())),
        )
    }
}
