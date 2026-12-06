//! The design's stroke icons, embedded as SVG.

use gpui_kit::component::Icon as SvgIcon;
use gpui_kit::{App, Hsla, IntoElement, Pixels, RenderOnce, Styled, Window, px};

/// Every icon of the set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IconName {
    /// The `layers` icon.
    Layers,
    /// The `arrow-up` icon.
    ArrowUp,
    /// The `chevron-right` icon.
    ChevronRight,
    /// The `folder` icon.
    Folder,
    /// The `grid-auto` icon.
    GridAuto,
    /// The `list-queue` icon.
    ListQueue,
    /// The `sliders` icon.
    Sliders,
    /// The `lock` icon.
    Lock,
    /// The `trash` icon.
    Trash,
    /// The `arrow-down` icon.
    ArrowDown,
    /// The `plus` icon.
    Plus,
    /// The `minus` icon.
    Minus,
    /// The `close` icon.
    Close,
    /// The `check` icon.
    Check,
    /// The `alert-circle` icon.
    AlertCircle,
    /// The `alert-triangle` icon.
    AlertTriangle,
    /// The `image-off` icon.
    ImageOff,
    /// The `image-frame` icon.
    ImageFrame,
    /// The `reset` icon.
    Reset,
    /// The `minimize-down` icon.
    MinimizeDown,
    /// The `split-arrows` icon.
    SplitArrows,
    /// The `arc` icon.
    Arc,
}

/// One row of the icon table: the file stem and its embedded SVG source.
struct IconEntry {
    /// The icon's file name without extension.
    file_stem: &'static str,
    /// The embedded SVG source.
    svg: &'static [u8],
}

impl IconEntry {
    /// A table row for the icon with `file_stem` and SVG source `svg`.
    const fn new(file_stem: &'static str, svg: &'static [u8]) -> Self {
        Self { file_stem, svg }
    }
}

/// The icon table, one row per variant in declaration order; `svg` and `file_stem` read it.
const ICON_TABLE: [IconEntry; 22] = [
    IconEntry::new("layers", include_bytes!("../assets/icons/layers.svg")),
    IconEntry::new("arrow-up", include_bytes!("../assets/icons/arrow-up.svg")),
    IconEntry::new(
        "chevron-right",
        include_bytes!("../assets/icons/chevron-right.svg"),
    ),
    IconEntry::new("folder", include_bytes!("../assets/icons/folder.svg")),
    IconEntry::new("grid-auto", include_bytes!("../assets/icons/grid-auto.svg")),
    IconEntry::new(
        "list-queue",
        include_bytes!("../assets/icons/list-queue.svg"),
    ),
    IconEntry::new("sliders", include_bytes!("../assets/icons/sliders.svg")),
    IconEntry::new("lock", include_bytes!("../assets/icons/lock.svg")),
    IconEntry::new("trash", include_bytes!("../assets/icons/trash.svg")),
    IconEntry::new(
        "arrow-down",
        include_bytes!("../assets/icons/arrow-down.svg"),
    ),
    IconEntry::new("plus", include_bytes!("../assets/icons/plus.svg")),
    IconEntry::new("minus", include_bytes!("../assets/icons/minus.svg")),
    IconEntry::new("close", include_bytes!("../assets/icons/close.svg")),
    IconEntry::new("check", include_bytes!("../assets/icons/check.svg")),
    IconEntry::new(
        "alert-circle",
        include_bytes!("../assets/icons/alert-circle.svg"),
    ),
    IconEntry::new(
        "alert-triangle",
        include_bytes!("../assets/icons/alert-triangle.svg"),
    ),
    IconEntry::new("image-off", include_bytes!("../assets/icons/image-off.svg")),
    IconEntry::new(
        "image-frame",
        include_bytes!("../assets/icons/image-frame.svg"),
    ),
    IconEntry::new("reset", include_bytes!("../assets/icons/reset.svg")),
    IconEntry::new(
        "minimize-down",
        include_bytes!("../assets/icons/minimize-down.svg"),
    ),
    IconEntry::new(
        "split-arrows",
        include_bytes!("../assets/icons/split-arrows.svg"),
    ),
    IconEntry::new("arc", include_bytes!("../assets/icons/arc.svg")),
];

impl IconName {
    /// Every name, in declaration order.
    pub const ALL: &'static [IconName] = &[
        IconName::Layers,
        IconName::ArrowUp,
        IconName::ChevronRight,
        IconName::Folder,
        IconName::GridAuto,
        IconName::ListQueue,
        IconName::Sliders,
        IconName::Lock,
        IconName::Trash,
        IconName::ArrowDown,
        IconName::Plus,
        IconName::Minus,
        IconName::Close,
        IconName::Check,
        IconName::AlertCircle,
        IconName::AlertTriangle,
        IconName::ImageOff,
        IconName::ImageFrame,
        IconName::Reset,
        IconName::MinimizeDown,
        IconName::SplitArrows,
        IconName::Arc,
    ];

    /// The row of this name in the icon table: the table lists the variants in declaration order.
    const fn row(self) -> usize {
        match self {
            IconName::Layers => 0,
            IconName::ArrowUp => 1,
            IconName::ChevronRight => 2,
            IconName::Folder => 3,
            IconName::GridAuto => 4,
            IconName::ListQueue => 5,
            IconName::Sliders => 6,
            IconName::Lock => 7,
            IconName::Trash => 8,
            IconName::ArrowDown => 9,
            IconName::Plus => 10,
            IconName::Minus => 11,
            IconName::Close => 12,
            IconName::Check => 13,
            IconName::AlertCircle => 14,
            IconName::AlertTriangle => 15,
            IconName::ImageOff => 16,
            IconName::ImageFrame => 17,
            IconName::Reset => 18,
            IconName::MinimizeDown => 19,
            IconName::SplitArrows => 20,
            IconName::Arc => 21,
        }
    }

    /// The table row of this name.
    fn entry(self) -> &'static IconEntry {
        &ICON_TABLE[self.row()]
    }

    /// The embedded SVG source.
    pub fn svg(self) -> &'static [u8] {
        self.entry().svg
    }

    /// The icon's file name without extension.
    pub fn file_stem(self) -> &'static str {
        self.entry().file_stem
    }
}

/// A variant cannot drift from its row: the name list and the table have the same length and
/// order.
const _: () = {
    assert!(IconName::ALL.len() == ICON_TABLE.len());
    let mut index = 0;
    while index < IconName::ALL.len() {
        assert!(IconName::ALL[index].row() == index);
        index += 1;
    }
};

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

#[cfg(test)]
mod tests {
    use super::IconName;

    /// Lists each variant once. The match in `is_known` has no wildcard, so a variant added to the
    /// enum stops this from compiling until it gets an arm there; `LISTED`, next to it, must then
    /// gain it too.
    struct Variants;

    impl Variants {
        /// Every variant, written out once.
        const LISTED: [IconName; 22] = [
            IconName::Layers,
            IconName::ArrowUp,
            IconName::ChevronRight,
            IconName::Folder,
            IconName::GridAuto,
            IconName::ListQueue,
            IconName::Sliders,
            IconName::Lock,
            IconName::Trash,
            IconName::ArrowDown,
            IconName::Plus,
            IconName::Minus,
            IconName::Close,
            IconName::Check,
            IconName::AlertCircle,
            IconName::AlertTriangle,
            IconName::ImageOff,
            IconName::ImageFrame,
            IconName::Reset,
            IconName::MinimizeDown,
            IconName::SplitArrows,
            IconName::Arc,
        ];

        /// Whether `name` is one of the variants the match knows; exhaustive on purpose.
        fn is_known(name: IconName) -> bool {
            match name {
                IconName::Layers
                | IconName::ArrowUp
                | IconName::ChevronRight
                | IconName::Folder
                | IconName::GridAuto
                | IconName::ListQueue
                | IconName::Sliders
                | IconName::Lock
                | IconName::Trash
                | IconName::ArrowDown
                | IconName::Plus
                | IconName::Minus
                | IconName::Close
                | IconName::Check
                | IconName::AlertCircle
                | IconName::AlertTriangle
                | IconName::ImageOff
                | IconName::ImageFrame
                | IconName::Reset
                | IconName::MinimizeDown
                | IconName::SplitArrows
                | IconName::Arc => true,
            }
        }
    }

    /// `IconName::ALL` holds the same variants as `LISTED`, and as many of them.
    #[test]
    fn all_lists_every_icon_variant() {
        let counted = Variants::LISTED
            .iter()
            .filter(|name| Variants::is_known(**name))
            .count();
        assert_eq!(counted, IconName::ALL.len());
        assert!(
            Variants::LISTED
                .iter()
                .all(|name| IconName::ALL.contains(name))
        );
    }
}
