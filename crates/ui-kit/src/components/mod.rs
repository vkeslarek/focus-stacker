//! Generic components.

pub mod button;
pub mod text;
pub mod toggle;

pub use button::{Button, ButtonColors, ButtonSize, ButtonVariant, IconButton};
pub use text::{Text, TextStyle};
pub use toggle::{Checkbox, Switch};
