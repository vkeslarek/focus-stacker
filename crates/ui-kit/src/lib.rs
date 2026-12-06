//! # Purpose
//! A design system for gpui desktop apps: design tokens, a theme, icons and generic components.
//! It depends on `gpui-kit` only and knows nothing about any application's domain.
//!
//! # Module map
//! - `components`: the buttons, cards, bars, dialogs, sliders and the rest of the components.
//! - `icon`: `IconName` and the `Icon` element, drawn from the embedded icon table.
//! - `theme`: the palette, the metrics and the typography, and the gpui theme they map to.
//!
//! # Data path
//! `Theme::install` registers the fonts and maps the tokens → `Tokens::active` hands them to a
//! component → the component's builder methods → an element that gpui renders.

#![deny(missing_docs)]

pub mod components;
pub mod icon;
pub mod theme;

pub use components::{
    ActionBar, ActionTile, ActivityBar, Alert, Badge, BadgeSize, BadgeTone, Breadcrumb, Button,
    ButtonSize, ButtonVariant, Callout, Card, Checkbox, ChoiceCardGroup, ChoiceOption, Dialog,
    Disclosure, Divider, DotColors, DragAutoScroll, DragPreview, EmptyState, IconButton, ImageTile,
    Indicator, ListRow, MediaCard, Modal, PhaseState, PhaseTrack, ProgressBar, ProgressSize,
    RadioCardGroup, ReviewRow, SectionHeader, Segment, SegmentedControl, Skeleton, SkeletonShape,
    Slider, SliderField, Spinner, StatusBar, StepState, Stepper, Strip, Switch, Tag, TagColors,
    TagSize, Text, TextStyle, TileGrid, TileGridState, TileState, Toolbar, Tooltip,
};
pub use icon::{Icon, IconName};
pub use theme::Theme;
