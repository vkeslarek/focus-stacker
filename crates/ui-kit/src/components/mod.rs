//! Generic components.

pub mod bars;
pub mod button;
pub mod card;
pub mod choice_cards;
pub mod image_tile;
pub mod list_row;
pub mod media_card;
pub mod modal;
pub mod progress;
pub mod review;
pub mod section_header;
pub mod segmented;
pub mod slider;
pub mod stepper;
pub mod tag;
pub mod text;
pub mod toggle;
pub mod tooltip;

pub use bars::{Breadcrumb, Divider, StatusBar, Toolbar};
pub use button::{Button, ButtonColors, ButtonSize, ButtonVariant, IconButton};
pub use card::{Alert, Callout, Card, EmptyState, card_border};
pub use choice_cards::{ChoiceCardGroup, ChoiceOption, RadioCardGroup};
pub use image_tile::{ActionTile, ImageTile, TileState, tile_opacity};
pub use list_row::{ListRow, media_opacity};
pub use media_card::{MediaCard, thumbnail_opacity};
pub use modal::{Dialog, Modal};
pub use progress::{ProgressBar, ProgressSize, Skeleton, SkeletonShape, Spinner};
pub use review::{Disclosure, ReviewRow, toggle_label_color};
pub use section_header::{HeaderSurface, SectionHeader};
pub use segmented::{Segment, SegmentedControl};
pub use slider::{Slider, SliderField};
pub use stepper::{DotColors, PhaseState, PhaseTrack, StepState, Stepper};
pub use tag::{Badge, BadgeSize, BadgeTone, Indicator, Tag, TagColors, TagSize};
pub use text::{Text, TextStyle};
pub use toggle::{Checkbox, Switch};
pub use tooltip::Tooltip;
