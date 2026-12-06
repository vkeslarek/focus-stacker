//! `ActionTile` and `ImageTile`: the clickable folder tile and the thumbnail
//! tile with its seven states.

use std::rc::Rc;

use gpui_kit::base::Button as BaseButton;
use gpui_kit::base::ObservedElement;
use gpui_kit::{
    AnyElement, App, BoxShadow, ClickEvent, Div, ElementId, FontWeight, ImageSource,
    InteractiveElement as _, IntoElement, ObjectFit, ParentElement as _, RenderOnce, SharedString,
    Stateful, StatefulInteractiveElement as _, Styled as _, StyledImage as _, TestSupportExt as _,
    Window, div, img, point, px,
};

use crate::components::{Skeleton, Tag, Text, Tooltip};
use crate::icon::{Icon, IconName};
use crate::theme::{Palette, Tokens, Tone};

/// How much of a tile being dragged stays visible: the source dims while the
/// ghost follows the pointer.
pub const DRAGGING_OPACITY: f32 = 0.38;
/// How much of a locked tile stays visible.
pub const LOCKED_OPACITY: f32 = 0.5;

/// The callback of a click on a tile.
type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A clickable tile with an icon, a title and a meta line.
///
/// Props: element ID, icon, title, meta text and a click handler. The tile is
/// 52 px high with a 32 px icon well; its title is the accessibility label.
/// IDs: `(id, "title")`, `(id, "meta")`, `(id, "icon")`.
#[derive(IntoElement)]
pub struct ActionTile {
    id: ElementId,
    icon: IconName,
    title: SharedString,
    details: SharedString,
    on_click: Option<ClickHandler>,
}

impl ActionTile {
    /// A tile.
    pub fn new(
        id: impl Into<ElementId>,
        icon: IconName,
        title: impl Into<SharedString>,
        details: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            icon,
            title: title.into(),
            details: details.into(),
            on_click: None,
        }
    }

    /// Sets the click handler.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for ActionTile {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Tokens::active(cx);
        let palette = tokens.palette;
        let part = |name: &'static str| -> ElementId { (self.id.clone(), name).into() };
        let row = div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(12.0))
            .child(
                div()
                    .id(part("icon"))
                    .test_support()
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_shrink_0()
                    .size(px(32.0))
                    .rounded(tokens.radius.medium)
                    .bg(palette.hover)
                    .child(Icon::new(self.icon).color(palette.text_secondary)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(
                        Text::new(crate::components::TextStyle::Body, self.title.clone())
                            .truncate()
                            .id(part("title")),
                    )
                    .child(
                        div()
                            .id(part("meta"))
                            .test_support()
                            .aria_label(self.details.clone())
                            .text_size(px(12.0))
                            .text_color(palette.text_tertiary)
                            .child(self.details),
                    ),
            );
        let mut tile = BaseButton::new(self.id.clone())
            .accessibility_label(self.title.clone())
            .h(px(52.0))
            .pl(px(10.0))
            .pr(px(14.0))
            .rounded(tokens.radius.large)
            .border_1()
            .border_color(palette.line_soft)
            .bg(palette.panel)
            .hover(|style| style.bg(palette.hover))
            .child(row);
        if let Some(handler) = self.on_click {
            tile = tile.on_click(move |event, window, cx| handler(event, window, cx));
        }
        tile
    }
}

/// What a thumbnail tile shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TileState {
    /// A skeleton until the preview is ready.
    Loading,
    /// The image and its caption.
    Ready,
    /// The image could not be read: a dashed placeholder, a badge and a
    /// tooltip with the reason.
    Error {
        /// The badge text.
        badge: SharedString,
        /// The tooltip title.
        title: SharedString,
        /// The tooltip body.
        message: SharedString,
    },
}

/// An image with a caption.
///
/// Props: element ID, caption (mono), the state, an optional image, `selected`
/// (accent wash, 2 px ring and a check), `dragging` (dimmed, dashed accent
/// outline), `disabled` (locked: dimmed, no clicks) and a click handler. The
/// image area is 3:2. IDs: `(id, "image")`, `(id, "caption")`,
/// `(id, "skeleton")`, `(id, "image-skeleton")` (the image area while no thumbnail is set), `(id, "badge")` and `(id, "check")`.
#[derive(IntoElement)]
pub struct ImageTile {
    id: ElementId,
    caption: SharedString,
    state: TileState,
    image: Option<ImageSource>,
    selected: bool,
    dragging: bool,
    disabled: bool,
    on_click: Option<ClickHandler>,
}

impl ImageTile {
    /// A ready tile without an image.
    pub fn new(id: impl Into<ElementId>, caption: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            caption: caption.into(),
            state: TileState::Ready,
            image: None,
            selected: false,
            dragging: false,
            disabled: false,
            on_click: None,
        }
    }

    /// Sets the state.
    pub fn state(mut self, state: TileState) -> Self {
        self.state = state;
        self
    }

    /// Sets the image.
    pub fn image(mut self, image: impl Into<ImageSource>) -> Self {
        self.image = Some(image.into());
        self
    }

    /// Marks the tile selected.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Marks the tile as being dragged.
    pub fn dragging(mut self, dragging: bool) -> Self {
        self.dragging = dragging;
        self
    }

    /// Locks the tile.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the click handler.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// The opacity of a tile: dimmed while it is dragged, dimmer while locked.
    pub fn opacity(dragging: bool, locked: bool) -> f32 {
        if locked {
            LOCKED_OPACITY
        } else if dragging {
            DRAGGING_OPACITY
        } else {
            1.0
        }
    }
}

impl ImageTile {
    /// The ID of the part `name` of this tile.
    fn part(&self, name: &'static str) -> ElementId {
        (self.id.clone(), name).into()
    }

    /// The image area with the content its state draws: the thumbnail, or the
    /// skeleton or sunken well that stands in for it.
    fn image_area(
        &self,
        image: Option<ImageSource>,
        palette: &Palette,
        tokens: &Tokens,
    ) -> ObservedElement<Stateful<Div>> {
        let area = div()
            .id(self.part("image"))
            .test_support()
            .relative()
            .w_full()
            .aspect_ratio(1.5)
            .rounded(tokens.radius.small)
            .overflow_hidden();
        match (&self.state, image) {
            (TileState::Loading, _) => area.bg(palette.skeleton),
            (TileState::Error { .. }, _) => area.bg(palette.sunken),
            (TileState::Ready, Some(source)) => {
                area.child(img(source).size_full().object_fit(ObjectFit::Cover))
            }
            // A missing thumbnail is the skeleton, never an empty box (edge case 1).
            (TileState::Ready, None) => area.bg(palette.skeleton).child(
                div()
                    .id(self.part("image-skeleton"))
                    .test_support()
                    .aria_label("Loading")
                    .size_full(),
            ),
        }
    }

    /// Adds the dashed placeholder and the badge of a tile that could not be read.
    fn with_error_placeholder(
        &self,
        area: ObservedElement<Stateful<Div>>,
        badge: &SharedString,
        palette: &Palette,
        tokens: &Tokens,
    ) -> ObservedElement<Stateful<Div>> {
        area.child(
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
                        .size(px(22.0))
                        .color(palette.text_tertiary),
                ),
        )
        .child(
            div().absolute().top(px(6.0)).left(px(6.0)).child(
                Tag::new(badge.clone())
                    .tone(Tone::Danger)
                    .id(self.part("badge")),
            ),
        )
    }

    /// The round check mark over the corner of a selected tile.
    fn selection_check(&self, palette: &Palette) -> ObservedElement<Stateful<Div>> {
        div()
            .id(self.part("check"))
            .test_support()
            .absolute()
            .top(px(6.0))
            .right(px(6.0))
            .flex()
            .items_center()
            .justify_center()
            .size(px(20.0))
            .rounded(px(10.0))
            .bg(palette.accent_fill)
            .child(
                Icon::new(IconName::Check)
                    .size(px(12.0))
                    .color(palette.on_fill),
            )
    }

    /// The line under the image: a skeleton while loading, the caption otherwise.
    fn caption_line(&self) -> AnyElement {
        if self.state == TileState::Loading {
            div()
                .w(gpui_kit::relative(0.62))
                .mx(px(2.0))
                .my(px(3.0))
                .child(Skeleton::line(self.part("skeleton")))
                .into_any_element()
        } else {
            div()
                .w_full()
                .px(px(2.0))
                .pb(px(2.0))
                .child(
                    Text::mono(self.caption.clone())
                        .tone(if self.selected {
                            Tone::Neutral
                        } else {
                            Tone::Muted
                        })
                        .truncate()
                        .id(self.part("caption")),
                )
                .into_any_element()
        }
    }

    /// The tile's button with its geometry, opacity and the image area and caption inside.
    fn button(&self, area: ObservedElement<Stateful<Div>>, tokens: &Tokens) -> BaseButton {
        BaseButton::new(self.id.clone())
            .accessibility_label(self.caption.clone())
            .selected(self.selected)
            .aria_selected(self.selected)
            .disabled(self.disabled)
            .flex()
            .flex_col()
            .gap(px(6.0))
            .p(px(4.0))
            .rounded(tokens.radius.large)
            .border_1()
            .border_color(gpui_kit::transparent_black())
            .opacity(ImageTile::opacity(self.dragging, self.disabled))
            .font_weight(FontWeight::NORMAL)
            .child(area)
            .child(self.caption_line())
    }

    /// Adds the selection, hover and drag looks of the tile's button.
    fn with_state_style(&self, mut tile: BaseButton, palette: &Palette) -> BaseButton {
        let ring = BoxShadow {
            color: palette.accent,
            offset: point(px(0.0), px(0.0)),
            blur_radius: px(0.0),
            spread_radius: px(2.0),
            inset: false,
        };
        if self.selected {
            tile = tile.bg(palette.accent_soft).shadow(vec![ring]);
        } else if !self.disabled {
            let hover = palette.hover;
            tile = tile.hover(move |style| style.bg(hover));
        }
        if self.dragging {
            tile = tile.border_dashed().border_color(palette.accent_line);
        }
        tile
    }
}

impl RenderOnce for ImageTile {
    fn render(mut self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Tokens::active(cx);
        let palette = tokens.palette;
        let image = self.image.take();
        let mut area = self.image_area(image, &palette, tokens);
        let mut tooltip = None;
        if let TileState::Error {
            badge,
            title,
            message,
        } = &self.state
        {
            tooltip = Some((title.clone(), message.clone()));
            area = self.with_error_placeholder(area, badge, &palette, tokens);
        }
        if self.selected {
            area = area.child(self.selection_check(&palette));
        }

        let button = self.button(area, tokens);
        let mut tile = self.with_state_style(button, &palette);
        if let Some((title, message)) = tooltip {
            tile = tile.tooltip(move |window, cx| {
                Tooltip::titled(title.clone(), message.clone()).build(window, cx)
            });
        }
        if let Some(handler) = self.on_click.filter(|_| !self.disabled) {
            tile = tile.on_click(move |event, window, cx| handler(event, window, cx));
        }
        tile
    }
}
