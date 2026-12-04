//! Generic components.

pub mod button;
pub mod choice_cards;
pub mod segmented;
pub mod slider;
pub mod tag;
pub mod text;
pub mod toggle;
pub mod tooltip;

pub use button::{Button, ButtonColors, ButtonSize, ButtonVariant, IconButton};
pub use choice_cards::{ChoiceCardGroup, ChoiceOption, RadioCardGroup};
pub use segmented::{Segment, SegmentedControl};
pub use slider::{Slider, SliderField};
pub use tag::{Badge, BadgeSize, BadgeTone, Indicator, Tag, TagColors, TagSize};
pub use text::{Text, TextStyle};
pub use toggle::{Checkbox, Switch};
pub use tooltip::Tooltip;
