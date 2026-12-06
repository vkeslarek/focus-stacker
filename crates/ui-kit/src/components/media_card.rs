//! `MediaCard`: a compact card with an image, an index overlay, a name and an
//! on/off switch.

use std::rc::Rc;

use gpui_kit::{
    App, ClickEvent, ElementId, FontWeight, ImageSource, InteractiveElement as _, IntoElement,
    ObjectFit, ParentElement as _, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, StyledImage as _, TestSupportExt as _, Window, div, hsla, img, px,
};

use crate::components::{Skeleton, Switch};
use crate::icon::{Icon, IconName};
use crate::theme::{MONO_FAMILY, Tokens};

/// How much of the image stays visible when the card is switched off by hand.
pub const OFF_THUMBNAIL_OPACITY: f32 = 0.38;
/// The card's width.
pub const MEDIA_CARD_WIDTH: f32 = 124.0;
/// The image area's height.
pub const MEDIA_CARD_IMAGE_HEIGHT: f32 = 80.0;

type ToggleHandler = Rc<dyn Fn(bool, &ClickEvent, &mut Window, &mut App)>;

/// A card for one item of a strip.
///
/// Props: element ID, name (mono, cut with an ellipsis), the index shown as
/// `#NN` over the image, an optional image, `on`, `broken` (dashed
/// placeholder, a danger "Can't decode" line, the switch off and disabled)
/// and a handler that receives the next value of the switch. With no image
/// and not broken the card draws a skeleton. IDs: `(id, "thumb")`,
/// `(id, "index")`, `(id, "name")`, `(id, "note")`, `(id, "skeleton")` and the
/// switch `(id, "switch")`, labelled "Use <name>".
#[derive(IntoElement)]
pub struct MediaCard {
    id: ElementId,
    name: SharedString,
    index: usize,
    image: Option<ImageSource>,
    on: bool,
    broken: bool,
    on_toggle: Option<ToggleHandler>,
}

impl MediaCard {
    /// An "on" card with no image yet.
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>, index: usize) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            index,
            image: None,
            on: true,
            broken: false,
            on_toggle: None,
        }
    }

    /// Sets the image.
    pub fn image(mut self, image: impl Into<ImageSource>) -> Self {
        self.image = Some(image.into());
        self
    }

    /// Sets the switch.
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    /// Marks the item as unreadable.
    pub fn broken(mut self, broken: bool) -> Self {
        self.broken = broken;
        self
    }

    /// Calls `handler` with the next value when the user flips the switch.
    pub fn on_toggle(
        mut self,
        handler: impl Fn(bool, &ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_toggle = Some(Rc::new(handler));
        self
    }

    /// The opacity of the image area: dimmed when the card is off by hand, whole
    /// otherwise (a card that cannot be read shows a placeholder, not a dimmed
    /// image).
    pub fn thumbnail_opacity(on: bool, broken: bool) -> f32 {
        if on || broken {
            1.0
        } else {
            OFF_THUMBNAIL_OPACITY
        }
    }
}

impl RenderOnce for MediaCard {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Tokens::active(cx);
        let p = tokens.palette;
        let part = |name: &'static str| -> ElementId { (self.id.clone(), name).into() };
        let on = self.on && !self.broken;

        let mut thumb = div()
            .id(part("thumb"))
            .test_support()
            .relative()
            .w_full()
            .h(px(MEDIA_CARD_IMAGE_HEIGHT))
            .rounded(tokens.radius.sm)
            .overflow_hidden()
            .opacity(MediaCard::thumbnail_opacity(self.on, self.broken));
        thumb = match (self.broken, self.image) {
            (true, _) => thumb.bg(p.sunken).child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .border_1()
                    .border_dashed()
                    .border_color(p.line)
                    .rounded(tokens.radius.sm)
                    .child(
                        Icon::new(IconName::ImageOff)
                            .size(px(20.0))
                            .color(p.text_tertiary),
                    ),
            ),
            (false, Some(source)) => {
                thumb.child(img(source).size_full().object_fit(ObjectFit::Cover))
            }
            (false, None) => thumb.child(Skeleton::block(
                part("skeleton"),
                px(MEDIA_CARD_IMAGE_HEIGHT),
            )),
        };
        thumb = thumb.child(
            div()
                .id(part("index"))
                .test_support()
                .aria_label(format!("#{:02}", self.index))
                .absolute()
                .left(px(5.0))
                .bottom(px(5.0))
                .px(px(5.0))
                .py(px(2.0))
                .rounded(px(4.0))
                .bg(hsla(0.0, 0.0, 0.0, 0.6))
                .text_color(p.on_fill)
                .font_family(MONO_FAMILY)
                .text_size(px(10.5))
                .child(format!("#{:02}", self.index)),
        );

        let name = div()
            .id(part("name"))
            .test_support()
            .aria_label(self.name.clone())
            .font_family(MONO_FAMILY)
            .text_size(px(10.5))
            .text_color(if on {
                p.text_secondary
            } else {
                p.text_tertiary
            })
            .whitespace_nowrap()
            .overflow_hidden()
            .text_ellipsis()
            .child(self.name.clone());
        let mut labels = div().flex().flex_col().min_w_0().child(name);
        if self.broken {
            labels = labels.child(
                div()
                    .id(part("note"))
                    .test_support()
                    .aria_label("Can't decode")
                    .text_size(px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.danger)
                    .child("Can't decode"),
            );
        }
        let mut switch = Switch::new(part("switch"))
            .checked(on)
            .accessibility_label(format!("Use {}", self.name))
            .disabled(self.broken);
        if let Some(handler) = self.on_toggle.filter(|_| !self.broken) {
            switch =
                switch.on_change(move |next, event, window, cx| handler(next, event, window, cx));
        }

        div()
            .id(self.id.clone())
            .test_support()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .w(px(MEDIA_CARD_WIDTH))
            .px(px(6.0))
            .pt(px(6.0))
            .pb(px(8.0))
            .rounded(tokens.radius.lg)
            .border_1()
            .border_color(p.line_soft)
            .bg(p.raised)
            .child(thumb)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .child(labels)
                    .child(switch),
            )
    }
}
