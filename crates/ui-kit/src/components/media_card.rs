//! `MediaCard`: a compact card with an image, an index overlay, a name and an
//! on/off switch.

use std::rc::Rc;

use gpui_kit::base::ObservedElement;
use gpui_kit::{
    App, ClickEvent, Div, ElementId, FontWeight, ImageSource, InteractiveElement as _, IntoElement,
    ObjectFit, ParentElement as _, RenderOnce, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, TestSupportExt as _, Window,
    div, hsla, img, px,
};

use crate::components::{Skeleton, Switch};
use crate::icon::{Icon, IconName};
use crate::theme::{MONO_FAMILY, Palette, Tokens};

/// How much of the image stays visible when the card is switched off by hand.
pub const OFF_THUMBNAIL_OPACITY: f32 = 0.38;
/// The card's width.
pub const MEDIA_CARD_WIDTH: f32 = 124.0;
/// The image area's height.
pub const MEDIA_CARD_IMAGE_HEIGHT: f32 = 80.0;

/// The callback of the card switch: it receives the next on or off value.
type ToggleHandler = Rc<dyn Fn(bool, &ClickEvent, &mut Window, &mut App)>;

/// A card for one item of a strip.
///
/// Props: element ID, name (mono, cut with an ellipsis), the index shown as
/// `#NN` over the image, an optional image, `on`, `broken` (dashed
/// placeholder, a danger "Can't decode" line, the switch off and disabled)
/// and a handler that receives the next value of the switch. With no image
/// and not broken the card draws a skeleton. IDs: `(id, "thumbnail")`,
/// `(id, "index")`, `(id, "name")`, `(id, "note")`, `(id, "skeleton")` and the
/// switch `(id, "switch")`, labelled "Use `<name>`".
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

impl MediaCard {
    /// The ID of the part `name` of this card.
    fn part(&self, name: &'static str) -> ElementId {
        (self.id.clone(), name).into()
    }

    /// The dashed placeholder that stands in for an image that cannot be read.
    fn broken_placeholder(palette: &Palette, tokens: &Tokens) -> Div {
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
            .border_color(palette.line)
            .rounded(tokens.radius.small)
            .child(
                Icon::new(IconName::ImageOff)
                    .size(px(20.0))
                    .color(palette.text_tertiary),
            )
    }

    /// The `#NN` label over the corner of the image.
    fn index_label(&self, palette: &Palette) -> ObservedElement<Stateful<Div>> {
        div()
            .id(self.part("index"))
            .test_support()
            .aria_label(format!("#{:02}", self.index))
            .absolute()
            .left(px(5.0))
            .bottom(px(5.0))
            .px(px(5.0))
            .py(px(2.0))
            .rounded(px(4.0))
            .bg(hsla(0.0, 0.0, 0.0, 0.6))
            .text_color(palette.on_fill)
            .font_family(MONO_FAMILY)
            .text_size(px(10.5))
            .child(format!("#{:02}", self.index))
    }

    /// The image area: the image, the skeleton or the placeholder, with the index over it.
    fn thumbnail(
        &self,
        image: Option<ImageSource>,
        palette: &Palette,
        tokens: &Tokens,
    ) -> ObservedElement<Stateful<Div>> {
        let thumbnail = div()
            .id(self.part("thumb"))
            .test_support()
            .relative()
            .w_full()
            .h(px(MEDIA_CARD_IMAGE_HEIGHT))
            .rounded(tokens.radius.small)
            .overflow_hidden()
            .opacity(MediaCard::thumbnail_opacity(self.on, self.broken));
        let thumbnail = match (self.broken, image) {
            (true, _) => thumbnail
                .bg(palette.sunken)
                .child(Self::broken_placeholder(palette, tokens)),
            (false, Some(source)) => {
                thumbnail.child(img(source).size_full().object_fit(ObjectFit::Cover))
            }
            (false, None) => thumbnail.child(Skeleton::block(
                self.part("skeleton"),
                px(MEDIA_CARD_IMAGE_HEIGHT),
            )),
        };
        thumbnail.child(self.index_label(palette))
    }

    /// The name, and under it the "Can't decode" note of a broken card.
    fn labels(&self, on: bool, palette: &Palette) -> Div {
        let name = div()
            .id(self.part("name"))
            .test_support()
            .aria_label(self.name.clone())
            .font_family(MONO_FAMILY)
            .text_size(px(10.5))
            .text_color(if on {
                palette.text_secondary
            } else {
                palette.text_tertiary
            })
            .whitespace_nowrap()
            .overflow_hidden()
            .text_ellipsis()
            .child(self.name.clone());
        let mut labels = div().flex().flex_col().min_w_0().child(name);
        if self.broken {
            labels = labels.child(
                div()
                    .id(self.part("note"))
                    .test_support()
                    .aria_label("Can't decode")
                    .text_size(px(10.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.danger)
                    .child("Can't decode"),
            );
        }
        labels
    }

    /// The use switch; it reports a change to `on_toggle` unless the card is broken.
    fn use_switch(&self, on: bool, on_toggle: Option<ToggleHandler>) -> Switch {
        let mut switch = Switch::new(self.part("switch"))
            .checked(on)
            .accessibility_label(format!("Use {}", self.name))
            .disabled(self.broken);
        if let Some(handler) = on_toggle.filter(|_| !self.broken) {
            switch =
                switch.on_change(move |next, event, window, cx| handler(next, event, window, cx));
        }
        switch
    }
}

impl RenderOnce for MediaCard {
    fn render(mut self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Tokens::active(cx);
        let palette = tokens.palette;
        let on = self.on && !self.broken;
        let image = self.image.take();
        let thumbnail = self.thumbnail(image, &palette, tokens);
        let on_toggle = self.on_toggle.take();
        let switch = self.use_switch(on, on_toggle);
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
            .rounded(tokens.radius.large)
            .border_1()
            .border_color(palette.line_soft)
            .bg(palette.raised)
            .child(thumbnail)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .child(self.labels(on, &palette))
                    .child(switch),
            )
    }
}
