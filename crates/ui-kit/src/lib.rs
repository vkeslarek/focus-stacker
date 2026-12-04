//! A design system for gpui desktop apps.
//!
//! Design tokens, a theme, icons and generic components. It depends on
//! `gpui-kit` only and knows nothing about any application's domain.
#![deny(missing_docs)]

pub mod components;
pub mod icon;
pub mod theme;

pub use components::{
    Button, ButtonSize, ButtonVariant, Checkbox, ChoiceCardGroup, ChoiceOption, IconButton,
    RadioCardGroup, Segment, SegmentedControl, Slider, SliderField, Switch, Text, TextStyle,
};
pub use icon::{Icon, IconName};
pub use theme::{init, set_mode};
