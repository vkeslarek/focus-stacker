//! `ListRow`: a row with media, a title, a status and a body slot.

use gpui_kit::base::ObservedElement;
use gpui_kit::{
    AnyElement, App, Div, ElementId, FontWeight, ImageSource, InteractiveElement as _, IntoElement,
    ObjectFit, ParentElement as _, RenderOnce, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, TestSupportExt as _, Window,
    div, img, px,
};

use crate::components::{Tag, TagSize};
use crate::theme::{Palette, Tokens, Tone};

/// How much of a row's media stays visible when the row is dimmed.
pub const DIMMED_MEDIA_OPACITY: f32 = 0.45;

/// A list row with media, a status and a body.
///
/// Props: element ID, title, subtitle, a status chip (label and tone), an
/// optional image, `dimmed` (the media at 45%), `first` (no line above), a
/// track slot, a body slot and a trailing action. IDs: `(id, "media")`, `(id, "skeleton")` (inside the media while no image is set),
/// `(id, "title")`, `(id, "subtitle")`, `(id, "status")`, `(id, "track")`,
/// `(id, "body")` and `(id, "action")`; a slot that is not set draws nothing.
#[derive(IntoElement)]
pub struct ListRow {
    id: ElementId,
    title: SharedString,
    subtitle: SharedString,
    status: (SharedString, Tone),
    image: Option<ImageSource>,
    dimmed: bool,
    first: bool,
    track: Option<AnyElement>,
    body: Option<AnyElement>,
    action: Option<AnyElement>,
}

impl ListRow {
    /// A row with a title and a status.
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        status: impl Into<SharedString>,
        tone: Tone,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            subtitle: SharedString::default(),
            status: (status.into(), tone),
            image: None,
            dimmed: false,
            first: false,
            track: None,
            body: None,
            action: None,
        }
    }

    /// Sets the line under the title.
    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = subtitle.into();
        self
    }

    /// Sets the image of the media.
    pub fn image(mut self, image: impl Into<ImageSource>) -> Self {
        self.image = Some(image.into());
        self
    }

    /// Dims the media.
    pub fn dimmed(mut self, dimmed: bool) -> Self {
        self.dimmed = dimmed;
        self
    }

    /// Draws no line above the row (the first of a list).
    pub fn first(mut self, first: bool) -> Self {
        self.first = first;
        self
    }

    /// Sets the track slot, between the status and the body.
    pub fn track(mut self, track: impl IntoElement) -> Self {
        self.track = Some(track.into_any_element());
        self
    }

    /// Sets the body slot: progress, counts, a path, a message or a disclosure.
    pub fn body(mut self, body: impl IntoElement) -> Self {
        self.body = Some(body.into_any_element());
        self
    }

    /// Sets the trailing action.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }

    /// The opacity of a row's media.
    pub fn media_opacity(dimmed: bool) -> f32 {
        if dimmed { DIMMED_MEDIA_OPACITY } else { 1.0 }
    }
}

impl ListRow {
    /// The ID of the part `name` of this row.
    fn part(&self, name: &'static str) -> ElementId {
        (self.id.clone(), name).into()
    }

    /// The 64 x 42 well with the image, or the skeleton while there is none.
    fn media(
        &self,
        image: Option<ImageSource>,
        palette: &Palette,
        tokens: &Tokens,
    ) -> ObservedElement<Stateful<Div>> {
        div()
            .id(self.part("media"))
            .test_support()
            .w(px(64.0))
            .h(px(42.0))
            .flex_shrink_0()
            .rounded(tokens.radius.extra_small)
            .overflow_hidden()
            .bg(if image.is_some() {
                palette.sunken
            } else {
                palette.skeleton
            })
            .opacity(ListRow::media_opacity(self.dimmed))
            .child(match image {
                Some(source) => img(source)
                    .size_full()
                    .object_fit(ObjectFit::Cover)
                    .into_any_element(),
                // A missing thumbnail is the skeleton, never an empty box (edge case 1).
                None => div()
                    .id(self.part("skeleton"))
                    .test_support()
                    .aria_label("Loading")
                    .size_full()
                    .into_any_element(),
            })
    }

    /// The title and subtitle column.
    fn titles(&self, palette: &Palette) -> Div {
        div()
            .flex()
            .flex_col()
            .w(px(128.0))
            .flex_shrink_0()
            .gap(px(1.0))
            .child(
                div()
                    .id(self.part("title"))
                    .test_support()
                    .aria_label(self.title.clone())
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.title.clone()),
            )
            .child(
                div()
                    .id(self.part("subtitle"))
                    .test_support()
                    .aria_label(self.subtitle.clone())
                    .text_size(px(11.5))
                    .text_color(palette.text_tertiary)
                    .child(self.subtitle.clone()),
            )
    }

    /// The column that holds the status chip.
    fn status_column(&self) -> Div {
        div().w(px(132.0)).flex_shrink_0().flex().child(
            Tag::new(self.status.0.clone())
                .tone(self.status.1)
                .dot(true)
                .size(TagSize::Medium)
                .id(self.part("status")),
        )
    }

    /// Adds the track slot, the body slot and the action slot after the status; a slot
    /// that is not set draws nothing, except the body, which is always there.
    fn with_track_body_and_action(
        &mut self,
        mut row: ObservedElement<Stateful<Div>>,
    ) -> ObservedElement<Stateful<Div>> {
        if let Some(track) = self.track.take() {
            row = row.child(
                div()
                    .id(self.part("track"))
                    .test_support()
                    .w(px(300.0))
                    .flex_shrink_0()
                    .child(track),
            );
        }
        row = row.child(
            div()
                .id(self.part("body"))
                .test_support()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(5.0))
                .children(self.body.take()),
        );
        if let Some(action) = self.action.take() {
            row = row.child(
                div()
                    .id(self.part("action"))
                    .test_support()
                    .flex_shrink_0()
                    .child(action),
            );
        }
        row
    }
}

impl RenderOnce for ListRow {
    fn render(mut self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Tokens::active(cx);
        let palette = tokens.palette;
        let image = self.image.take();
        let media = self.media(image, &palette, tokens);
        let row = div()
            .id(self.id.clone())
            .test_support()
            .flex()
            .items_center()
            .gap(px(18.0))
            .px(px(16.0))
            .py(px(12.0))
            .child(media)
            .child(self.titles(&palette))
            .child(self.status_column());
        let row = self.with_track_body_and_action(row);
        if self.first {
            row
        } else {
            row.border_t_1().border_color(palette.line_soft)
        }
    }
}
