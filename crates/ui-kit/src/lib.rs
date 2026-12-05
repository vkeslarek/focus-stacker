//! A design system for gpui desktop apps.
//!
//! Design tokens, a theme, icons and generic components. It depends on
//! `gpui-kit` only and knows nothing about any application's domain.
#![deny(missing_docs)]

pub mod components;
pub mod icon;
pub mod theme;

pub use components::{
    ActionTile, Alert, Badge, BadgeSize, BadgeTone, Button, ButtonSize, ButtonVariant, Callout,
    Card, Checkbox, ChoiceCardGroup, ChoiceOption, Dialog, Disclosure, DotColors, EmptyState,
    IconButton, ImageTile, Indicator, ListRow, MediaCard, Modal, PhaseState, PhaseTrack,
    ProgressBar, ProgressSize, RadioCardGroup, ReviewRow, SectionHeader, Segment, SegmentedControl,
    Skeleton, SkeletonShape, Slider, SliderField, Spinner, StepState, Stepper, Switch, Tag,
    TagColors, TagSize, Text, TextStyle, TileState, Tooltip,
};
pub use icon::{Icon, IconName};
pub use theme::{init, set_mode};
