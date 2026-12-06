//! `ProgressBar`, `Spinner` and `Skeleton`: determinate progress, indeterminate
//! activity and loading placeholders.

use gpui_kit::component::spinner::Spinner as BaseSpinner;
use gpui_kit::component::{
    Icon as SvgIcon, Sizable as _, Size, skeleton::Skeleton as BaseSkeleton,
};
use gpui_kit::{
    App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, RenderOnce,
    SharedString, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, div,
    px, relative,
};

use crate::components::{Text, TextStyle};
use crate::icon::IconName;
use crate::theme::{Tokens, Tone};

/// The three heights of a [`ProgressBar`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProgressSize {
    /// 2 px.
    Small,
    /// 4 px.
    #[default]
    Medium,
    /// 6 px.
    Large,
}

impl ProgressSize {
    /// The track's height.
    pub fn height(self) -> Pixels {
        match self {
            ProgressSize::Small => px(2.0),
            ProgressSize::Medium => px(4.0),
            ProgressSize::Large => px(6.0),
        }
    }
}

/// A determinate progress bar.
///
/// Props: element ID, the fraction done (`0.0..=1.0`), a height (2, 4 or 6
/// px), a tone (accent by default) and an optional label row with the label
/// on the left and the value text on the right in mono. The fill follows the
/// fraction at once, without easing. The track has the ID `(id, "track")`, the
/// fill `(id, "fill")`, and the label row's texts `(id, "label")` and
/// `(id, "value")`.
#[derive(IntoElement)]
pub struct ProgressBar {
    id: ElementId,
    fraction: f32,
    size: ProgressSize,
    tone: Tone,
    label: Option<SharedString>,
    value_text: Option<SharedString>,
}

impl ProgressBar {
    /// A 4 px accent bar at `fraction`.
    pub fn new(id: impl Into<ElementId>, fraction: f32) -> Self {
        Self {
            id: id.into(),
            fraction: fraction.clamp(0.0, 1.0),
            size: ProgressSize::Medium,
            tone: Tone::Accent,
            label: None,
            value_text: None,
        }
    }

    /// Sets the height.
    pub fn size(mut self, size: ProgressSize) -> Self {
        self.size = size;
        self
    }

    /// Sets the tone of the fill.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Adds the label row: `label` on the left, `value` on the right.
    pub fn label_row(
        mut self,
        label: impl Into<SharedString>,
        value: impl Into<SharedString>,
    ) -> Self {
        self.label = Some(label.into());
        self.value_text = Some(value.into());
        self
    }
}

impl RenderOnce for ProgressBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Tokens::active(cx).palette;
        let height = self.size.height();
        let part = |name: &'static str| -> ElementId { (self.id.clone(), name).into() };
        let row = self
            .label
            .clone()
            .zip(self.value_text.clone())
            .map(|(label, value)| {
                div()
                    .flex()
                    .justify_between()
                    .gap(px(10.0))
                    .child(
                        Text::new(TextStyle::Label, label)
                            .tone(Tone::Muted)
                            .id(part("label")),
                    )
                    .child(Text::mono(value).tone(Tone::Muted).id(part("value")))
            });
        div().flex().flex_col().gap(px(8.0)).children(row).child(
            div()
                .id(part("track"))
                .test_support()
                .w_full()
                .h(height)
                .rounded(height / 2.0)
                .bg(palette.hover)
                .overflow_hidden()
                .child(
                    div()
                        .id(part("fill"))
                        .test_support()
                        .h_full()
                        .w(relative(self.fraction))
                        .bg(palette.tone(self.tone)),
                ),
        )
    }
}

/// An indeterminate spinner: a three-quarter arc that turns.
///
/// Props: the size (16 px by default) and a tone (accent by default).
#[derive(IntoElement)]
pub struct Spinner {
    size: Pixels,
    tone: Tone,
}

impl Spinner {
    /// A 16 px accent spinner.
    pub fn new() -> Self {
        Self {
            size: px(16.0),
            tone: Tone::Accent,
        }
    }

    /// Sets the width and height.
    pub fn size(mut self, size: Pixels) -> Self {
        self.size = size;
        self
    }

    /// Sets the tone.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }
}

impl Default for Spinner {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderOnce for Spinner {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = Tokens::active(cx).palette.tone(self.tone);
        BaseSpinner::new()
            .icon(SvgIcon::default().data(IconName::Arc.svg()))
            .color(color)
            .with_size(Size::Size(self.size))
    }
}

/// The shape of a [`Skeleton`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SkeletonShape {
    /// A block of any size with 6 px corners, such as an image.
    #[default]
    Block,
    /// A 9 px text line with 4 px corners.
    Line,
}

/// A loading placeholder.
///
/// Props: element ID, shape and width (the whole width by default); a block
/// also takes a height. It reports the label "Loading".
#[derive(IntoElement)]
pub struct Skeleton {
    id: ElementId,
    shape: SkeletonShape,
    width: Option<Pixels>,
    height: Pixels,
}

impl Skeleton {
    /// A 9 px line as wide as its parent.
    pub fn line(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            shape: SkeletonShape::Line,
            width: None,
            height: px(9.0),
        }
    }

    /// A block of `height`, as wide as its parent.
    pub fn block(id: impl Into<ElementId>, height: Pixels) -> Self {
        Self {
            id: id.into(),
            shape: SkeletonShape::Block,
            width: None,
            height,
        }
    }

    /// Sets a fixed width.
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }
}

impl RenderOnce for Skeleton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let radius = match self.shape {
            SkeletonShape::Block => Tokens::active(cx).radius.small,
            SkeletonShape::Line => px(4.0),
        };
        let frame = div()
            .id(self.id)
            .test_support()
            .aria_label("Loading")
            .h(self.height)
            .overflow_hidden()
            .rounded(radius);
        let frame = match self.width {
            Some(width) => frame.w(width),
            None => frame.w_full(),
        };
        frame.child(BaseSkeleton::new().size_full().rounded(radius))
    }
}
