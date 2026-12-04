//! Generic components.

pub mod button;
pub mod segmented;
pub mod slider;
pub mod text;
pub mod toggle;

pub use button::{Button, ButtonColors, ButtonSize, ButtonVariant, IconButton};
pub use segmented::{Segment, SegmentedControl};
pub use slider::{Slider, SliderField};
pub use text::{Text, TextStyle};
pub use toggle::{Checkbox, Switch};
