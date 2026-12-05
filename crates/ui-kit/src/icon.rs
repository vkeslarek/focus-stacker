//! The design's stroke icons, embedded as SVG.

use gpui_kit::component::Icon as SvgIcon;
use gpui_kit::{App, Hsla, IntoElement, Pixels, RenderOnce, Styled, Window, px};

macro_rules! icons {
    ($($variant:ident => $file:literal),+ $(,)?) => {
        /// Every icon of the set.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum IconName {
            $(
                #[doc = concat!("The `", $file, "` icon.")]
                $variant,
            )+
        }

        impl IconName {
            /// Every name, in declaration order.
            pub const ALL: &'static [IconName] = &[$(IconName::$variant),+];

            /// The embedded SVG source.
            pub fn svg(self) -> &'static [u8] {
                match self {
                    $(IconName::$variant => {
                        include_bytes!(concat!("../assets/icons/", $file, ".svg"))
                    })+
                }
            }

            /// The icon's file name without extension.
            pub fn file_stem(self) -> &'static str {
                match self {
                    $(IconName::$variant => $file,)+
                }
            }
        }
    };
}

icons! {
    Layers => "layers",
    ArrowUp => "arrow-up",
    ChevronRight => "chevron-right",
    Folder => "folder",
    GridAuto => "grid-auto",
    ListQueue => "list-queue",
    Sliders => "sliders",
    Lock => "lock",
    Trash => "trash",
    ArrowDown => "arrow-down",
    Plus => "plus",
    Minus => "minus",
    Close => "close",
    Check => "check",
    AlertCircle => "alert-circle",
    AlertTriangle => "alert-triangle",
    ImageOff => "image-off",
    ImageFrame => "image-frame",
    Reset => "reset",
    MinimizeDown => "minimize-down",
    SplitArrows => "split-arrows",
    Arc => "arc",
}

/// A stroke icon drawn in the current text colour unless `color` is set.
///
/// Props: the icon name, its size (16 px by default) and an optional colour.
#[derive(IntoElement)]
pub struct Icon {
    name: IconName,
    size: Pixels,
    color: Option<Hsla>,
    rotation: Option<f32>,
}

impl Icon {
    /// An icon of the given name at 16 px.
    pub fn new(name: IconName) -> Self {
        Self {
            name,
            size: px(16.0),
            color: None,
            rotation: None,
        }
    }

    /// Turns the icon by `radians`.
    pub fn rotate(mut self, radians: f32) -> Self {
        self.rotation = Some(radians);
        self
    }

    /// Sets the width and height.
    pub fn size(mut self, size: Pixels) -> Self {
        self.size = size;
        self
    }

    /// Sets the stroke colour.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

impl RenderOnce for Icon {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let mut icon = SvgIcon::default().data(self.name.svg()).size(self.size);
        if let Some(radians) = self.rotation {
            icon = icon.rotate(gpui_kit::radians(radians));
        }
        match self.color {
            Some(color) => icon.text_color(color),
            None => icon,
        }
    }
}
