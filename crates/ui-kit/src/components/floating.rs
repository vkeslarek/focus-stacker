//! `ActionBar`, `ActivityBar` and `DragPreview`: the surfaces that float over
//! or dock to the content.

use gpui_kit::base::ObservedElement;
use gpui_kit::{
    AnyElement, App, Div, ElementId, FontWeight, ImageSource, InteractiveElement as _, IntoElement,
    ObjectFit, ParentElement as _, Pixels, RenderOnce, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, TestSupportExt as _, Window,
    div, img, px,
};

use crate::components::{Divider, ProgressBar, Spinner};
use crate::icon::{Icon, IconName};
use crate::theme::{MONO_FAMILY, Palette, Tokens};

/// A floating bar of contextual actions.
///
/// Props: element ID, a label, the actions (any elements: ghost buttons, an
/// icon button, [`Divider`]s) and the offset from the bottom of the parent
/// (16 px by default). The bar is centred, 12 px round, on the raised
/// surface with a line and the floating shadow. IDs: the bar is `id`, the
/// label `(id, "label")`.
#[derive(IntoElement)]
pub struct ActionBar {
    id: ElementId,
    label: SharedString,
    actions: Vec<AnyElement>,
    bottom: Pixels,
}

impl ActionBar {
    /// A bar with a label.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            actions: Vec::new(),
            bottom: px(16.0),
        }
    }

    /// Adds an action.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }

    /// Adds a vertical divider between actions.
    pub fn divider(self) -> Self {
        self.action(Divider::vertical())
    }

    /// Sets the offset from the bottom of the parent.
    pub fn bottom(mut self, bottom: Pixels) -> Self {
        self.bottom = bottom;
        self
    }
}

impl RenderOnce for ActionBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Tokens::active(cx);
        let palette = tokens.palette;
        let bar = div()
            .id(self.id.clone())
            .test_support()
            .flex()
            .items_center()
            .gap(px(4.0))
            .py(px(6.0))
            .pr(px(6.0))
            .pl(px(14.0))
            .rounded(tokens.radius.extra_large)
            .bg(palette.raised)
            .border_1()
            .border_color(palette.line)
            .shadow(tokens.elevation.floating.clone())
            .child(
                div()
                    .id((self.id.clone(), "label"))
                    .test_support()
                    .aria_label(self.label.clone())
                    .mr(px(8.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .whitespace_nowrap()
                    .child(self.label),
            )
            .children(self.actions);
        div()
            .absolute()
            .left_0()
            .right_0()
            .bottom(self.bottom)
            .flex()
            .justify_center()
            .child(bar)
    }
}

/// A docked strip that reports a running task.
///
/// Props: element ID, a title, a detail text, the fraction done, the value
/// text on the right (mono), `running` (a spinner while it runs, a check
/// once it has finished) and the actions. The strip is 44 px high. IDs: the
/// strip is `id`; `(id, "state")` reports "Running" or "Finished";
/// `(id, "title")`, `(id, "detail")`, the bar `(id, "progress")` with its
/// parts and `(id, "value")`.
#[derive(IntoElement)]
pub struct ActivityBar {
    id: ElementId,
    title: SharedString,
    detail: SharedString,
    fraction: f32,
    value: SharedString,
    running: bool,
    actions: Vec<AnyElement>,
}

impl ActivityBar {
    /// A running strip at 0%.
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            detail: SharedString::default(),
            fraction: 0.0,
            value: SharedString::default(),
            running: true,
            actions: Vec::new(),
        }
    }

    /// Sets the detail text after the title.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = detail.into();
        self
    }

    /// Sets the fraction done.
    pub fn fraction(mut self, fraction: f32) -> Self {
        self.fraction = fraction;
        self
    }

    /// Sets the value text on the right of the bar.
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = value.into();
        self
    }

    /// Sets whether the task still runs.
    pub fn running(mut self, running: bool) -> Self {
        self.running = running;
        self
    }

    /// Adds an action.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }
}

impl RenderOnce for ActivityBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Tokens::active(cx).palette;
        let part = |name: &'static str| -> ElementId { (self.id.clone(), name).into() };
        let state = if self.running { "Running" } else { "Finished" };
        let mark = if self.running {
            Spinner::new().into_any_element()
        } else {
            Icon::new(IconName::Check)
                .size(px(16.0))
                .color(palette.success)
                .into_any_element()
        };
        let text = |name: &'static str, value: SharedString| {
            div()
                .id(part(name))
                .test_support()
                .aria_label(value.clone())
                .whitespace_nowrap()
                .child(value)
        };
        div()
            .id(self.id.clone())
            .test_support()
            .flex()
            .items_center()
            .gap(px(14.0))
            .flex_shrink_0()
            .w_full()
            .h(px(44.0))
            .pl(px(16.0))
            .pr(px(12.0))
            .bg(palette.panel)
            .border_t_1()
            .border_color(palette.line)
            .child(
                div()
                    .id(part("state"))
                    .test_support()
                    .aria_label(state)
                    .flex_shrink_0()
                    .child(mark),
            )
            .child(text("title", self.title).font_weight(FontWeight::SEMIBOLD))
            .child(text("detail", self.detail).text_color(palette.text_secondary))
            .child(
                div()
                    .flex_1()
                    .min_w(px(120.0))
                    .child(ProgressBar::new(part("progress"), self.fraction)),
            )
            .child(
                text("value", self.value)
                    .font_family(MONO_FAMILY)
                    .text_size(px(12.0))
                    .text_color(palette.text_secondary),
            )
            .children(self.actions)
    }
}

/// The offsets of the layers of a drag ghost, front first: right and up.
pub const GHOST_OFFSETS: [(f32, f32); 3] = [(0.0, 0.0), (6.0, -4.0), (12.0, -9.0)];
/// The opacity of the layers of a drag ghost, front first.
pub const GHOST_OPACITY: [f32; 3] = [1.0, 0.9, 0.75];

/// The ghost that follows the pointer while items are dragged.
///
/// Props: element ID, the number of items, a caption and up to three images
/// (front first). The ghost layers `min(count, 3)` layers of 132 x 88 px,
/// offset and not tilted, with a count badge on the top right and the caption
/// under the pile. IDs: `(id, "layer-i")`, `(id, "count")`, `(id, "caption")`.
#[derive(IntoElement)]
pub struct DragPreview {
    id: ElementId,
    count: usize,
    caption: SharedString,
    images: Vec<ImageSource>,
}

impl DragPreview {
    /// A ghost of `count` items.
    pub fn new(id: impl Into<ElementId>, count: usize, caption: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            count,
            caption: caption.into(),
            images: Vec::new(),
        }
    }

    /// Adds an image to the pile, after the ones already added.
    pub fn image(mut self, image: impl Into<ImageSource>) -> Self {
        self.images.push(image.into());
        self
    }
}

impl DragPreview {
    /// One layer of the pile: the stand-in well with its image, offset by its index.
    /// The front layer (index 0) carries the accent border and the shadow.
    fn layer(
        &self,
        index: usize,
        image: Option<ImageSource>,
        palette: &Palette,
        tokens: &Tokens,
    ) -> ObservedElement<Stateful<Div>> {
        let (offset_x, offset_y) = GHOST_OFFSETS[index];
        let mut layer = div()
            .id((self.id.clone(), format!("layer-{index}")))
            .test_support()
            .absolute()
            .left(px(offset_x))
            .top(px(offset_y))
            .size_full()
            .rounded(tokens.radius.medium)
            .overflow_hidden()
            .bg(palette.sunken)
            .opacity(GHOST_OPACITY[index]);
        if index == 0 {
            layer = layer
                .border_2()
                .border_color(palette.accent)
                .shadow(tokens.elevation.floating.clone());
        }
        layer.children(image.map(|source| img(source).size_full().object_fit(ObjectFit::Cover)))
    }

    /// The count badge over the corner of the pile.
    fn count_badge(&self, palette: &Palette) -> ObservedElement<Stateful<Div>> {
        let count = self.count.to_string();
        div()
            .id((self.id.clone(), "count"))
            .test_support()
            .aria_label(count.clone())
            .absolute()
            .top(px(-10.0))
            .right(px(-16.0))
            .flex()
            .items_center()
            .justify_center()
            .min_w(px(24.0))
            .h(px(24.0))
            .px(px(7.0))
            .rounded(px(12.0))
            .bg(palette.accent_fill)
            .text_color(palette.on_fill)
            .text_size(px(12.0))
            .font_weight(FontWeight::BOLD)
            .child(count)
    }

    /// The pile of up to three layers with the count badge on top.
    fn pile(&mut self, palette: &Palette, tokens: &Tokens) -> Div {
        let layers = self.count.clamp(1, 3);
        let mut images = std::mem::take(&mut self.images).into_iter();
        let mut sources: Vec<Option<ImageSource>> = (0..layers).map(|_| images.next()).collect();
        let mut pile = div().relative().w(px(132.0)).h(px(88.0));
        // The back layer first, so the front one is painted last.
        for index in (0..layers).rev() {
            pile = pile.child(self.layer(index, sources[index].take(), palette, tokens));
        }
        pile.child(self.count_badge(palette))
    }

    /// The caption chip under the pile.
    fn caption_chip(&self, palette: &Palette, tokens: &Tokens) -> ObservedElement<Stateful<Div>> {
        div()
            .id((self.id.clone(), "caption"))
            .test_support()
            .aria_label(self.caption.clone())
            .mt(px(14.0))
            .px(px(9.0))
            .py(px(5.0))
            .rounded(tokens.radius.small)
            .bg(palette.tooltip)
            .text_color(palette.tooltip_text)
            .text_size(px(12.0))
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap()
            .child(self.caption.clone())
    }
}

impl RenderOnce for DragPreview {
    fn render(mut self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Tokens::active(cx);
        let palette = tokens.palette;
        let pile = self.pile(&palette, tokens);
        div()
            .id(self.id.clone())
            .test_support()
            .flex()
            .flex_col()
            .items_start()
            .child(pile)
            .child(self.caption_chip(&palette, tokens))
    }
}
