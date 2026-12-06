//! A design system for gpui desktop apps.
//!
//! Design tokens, a theme, icons and generic components. It depends on
//! `gpui-kit` only and knows nothing about any application's domain.
#![deny(missing_docs)]

pub mod components;
pub mod icon;
pub mod theme;

pub use components::{
    ActionBar, ActionTile, ActivityBar, Alert, Badge, BadgeSize, BadgeTone, Breadcrumb, Button,
    ButtonSize, ButtonVariant, Callout, Card, Checkbox, ChoiceCardGroup, ChoiceCards, ChoiceOption,
    Dialog, Disclosure, Divider, DotColors, DragPreview, EmptyState, IconButton, ImageTile,
    Indicator, ListRow, MediaCard, Modal, PhaseState, PhaseTrack, ProgressBar, ProgressSize,
    RadioCardGroup, ReviewRow, SectionHeader, Segment, SegmentedControl, Skeleton, SkeletonShape,
    Slider, SliderField, Spinner, StatusBar, StepState, Stepper, Strip, Switch, Tag, TagColors,
    TagSize, Text, TextStyle, TileGrid, TileGridState, TileState, Toolbar, Tooltip,
};
pub use icon::{Icon, IconName};
pub use theme::{init, set_mode};
