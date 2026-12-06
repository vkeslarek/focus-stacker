//! The gallery's content: every component of the kit in every state of the
//! design's component sheet. The example window and the gallery test both
//! draw it.

use gpui_kit::component::slider::SliderState;
use gpui_kit::{
    AnyElement, AppContext as _, Context, ElementId, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, Render, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, div, px,
};
use ui_kit::PhaseState::{Current, Done, Failed, Pending};
use ui_kit::theme::{Mode, Tone};
use ui_kit::{
    ActionBar, ActionTile, ActivityBar, Alert, Badge, BadgeSize, BadgeTone, Breadcrumb, Button,
    ButtonSize, ButtonVariant, Callout, Card, Checkbox, ChoiceCardGroup, ChoiceOption, Dialog,
    Disclosure, Divider, DragPreview, EmptyState, IconButton, IconName, ImageTile, Indicator,
    ListRow, MediaCard, Modal, PhaseState, PhaseTrack, ProgressBar, ProgressSize, RadioCardGroup,
    ReviewRow, SectionHeader, Segment, SegmentedControl, Skeleton, Slider, SliderField, Spinner,
    StatusBar, Stepper, Strip, Switch, Tag, TagSize, Text, TextStyle, TileGrid, TileGridState,
    TileState, Toolbar, Tooltip,
};

/// The gallery window: a header with the theme switch and one section per
/// component.
pub struct Gallery {
    mode: Mode,
    value: Entity<SliderState>,
    grid: TileGridState,
    strip: Entity<Strip>,
}

impl Gallery {
    /// A gallery in `mode`.
    pub fn new(mode: Mode, cx: &mut Context<Self>) -> Self {
        let value = cx.new(|_| {
            SliderState::new()
                .min(2.0)
                .max(64.0)
                .step(1.0)
                .default_value(16.0)
        });
        let strip = cx.new(|_| {
            Strip::new("strip", 40, px(124.0), px(110.0), |index, _, _| {
                MediaCard::new(("strip-card", index), format!("IMG{index:04}"), index + 1)
                    .into_any_element()
            })
        });
        Self {
            mode,
            value,
            grid: TileGridState::new(),
            strip,
        }
    }
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = cx.global::<ui_kit::theme::Tokens>().palette;
        let this = cx.entity();
        let light = self.mode == Mode::Light;
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .child(Text::title("ui-kit gallery"))
            .child(
                Switch::new("theme-switch")
                    .label("Light theme")
                    .checked(light)
                    .on_change(move |next, _, _, cx| {
                        let mode = if next { Mode::Light } else { Mode::Dark };
                        ui_kit::Theme::set_mode(cx, mode);
                        this.update(cx, |gallery, cx| {
                            gallery.mode = mode;
                            cx.notify();
                        });
                    }),
            );
        let width = window.viewport_size().width - px(64.0);
        div()
            .id("gallery")
            .test_support()
            .size_full()
            .overflow_y_scroll()
            .bg(palette.background)
            .text_color(palette.text)
            .p(px(32.0))
            .flex()
            .flex_col()
            .gap(px(32.0))
            .child(header)
            .child(self.foundations())
            .child(self.controls())
            .child(self.indicators())
            .child(Self::surfaces())
            .child(self.tiles_and_cards())
            .child(Self::rows())
            .child(self.bars(width))
    }
}

impl Gallery {
    /// A titled section: its name over its body, with the ID `("section", name)`.
    fn section(name: &'static str, body: impl IntoElement) -> AnyElement {
        div()
            .id((ElementId::from("section"), name))
            .test_support()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(Text::section(name))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap(px(16.0))
                    .child(body),
            )
            .into_any_element()
    }

    /// `child` in a cell of a fixed `width`.
    fn cell(width: f32, child: impl IntoElement) -> AnyElement {
        div().w(px(width)).child(child).into_any_element()
    }

    /// A phase track named `id` of three phases, the first one labelled `first`, in the given states.
    fn track(id: &'static str, first: &'static str, states: [PhaseState; 3]) -> PhaseTrack {
        PhaseTrack::new(
            id,
            [
                (first, states[0]),
                ("Check frames", states[1]),
                ("Finish", states[2]),
            ],
        )
    }

    /// `child` clipped to a frame of `width` by `height`, so an overlay draws inside it.
    fn frame(width: f32, height: f32, child: AnyElement) -> AnyElement {
        div()
            .relative()
            .w(px(width))
            .h(px(height))
            .overflow_hidden()
            .child(child)
            .into_any_element()
    }

    /// An image tile with the ID `id` and a sample file name.
    fn image_tile(id: &'static str) -> ImageTile {
        ImageTile::new(id, "DSC04815.ARW")
    }

    /// A progress bar with a label row.
    fn bar(
        id: &'static str,
        label: &'static str,
        value: &'static str,
        fraction: f32,
    ) -> ProgressBar {
        ProgressBar::new(id, fraction).label_row(label, value)
    }

    /// A caption-sized note in `tone`.
    fn note(text: &'static str, tone: Tone) -> Text {
        Text::new(TextStyle::Caption, text).tone(tone)
    }

    /// A section header with a title and a count.
    fn section_header(id: &'static str, title: &'static str, count: &'static str) -> SectionHeader {
        SectionHeader::new(id, title, count)
    }

    /// The icon set, one 20 px icon each.
    fn icons_content() -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .gap(px(12.0))
            .children(ui_kit::IconName::ALL.iter().map(|name| {
                div()
                    .id((ElementId::from("icon"), name.file_stem()))
                    .test_support()
                    .aria_label(name.file_stem())
                    .child(ui_kit::Icon::new(*name).size(px(20.0)))
            }))
    }

    /// One line of text per step of the type scale.
    fn text_content() -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(Text::title("Title 17"))
            .child(Text::modal_title("Modal title 16"))
            .child(Text::dialog_title("Dialog title 15.5"))
            .child(Text::section("Section 14"))
            .child(Text::body("Body 13"))
            .child(Text::label("Label 12"))
            .child(Text::caption("Caption 11.5"))
            .child(Text::mono("Mono 11 DSC04815.ARW"))
    }

    /// The icons and the type scale.
    fn foundations(&self) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(32.0))
            .child(Self::section("Icon", Self::icons_content()))
            .child(Self::section("Text", Self::text_content()))
            .into_any_element()
    }

    /// Buttons in each variant and state.
    fn buttons_content() -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(
                Button::new("button-primary", "Start")
                    .variant(ButtonVariant::Primary)
                    .badge(3),
            )
            .child(Button::new("button-secondary", "Open folder…"))
            .child(
                Button::new("button-ghost", "Delete group")
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::Small),
            )
            .child(Button::new("button-danger", "Regroup").variant(ButtonVariant::Danger))
            .child(Button::new("button-disabled", "Next").disabled(true))
            .child(
                Button::new("button-progress", "Group Automatically")
                    .icon(IconName::GridAuto)
                    .progress(0.46),
            )
            .child(Button::new("button-loading", "Working").loading(true))
    }

    /// Checkboxes and switches.
    fn checks_content() -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(px(16.0))
            .child(Checkbox::new("checkbox-off").label("Off"))
            .child(Checkbox::new("checkbox-on").checked(true).label("On"))
            .child(
                Checkbox::new("checkbox-disabled")
                    .disabled(true)
                    .label("Disabled"),
            )
            .child(Switch::new("switch-on").checked(true).label("On"))
            .child(Switch::new("switch-off").label("Off"))
            .child(
                Switch::new("switch-disabled")
                    .disabled(true)
                    .label("Disabled"),
            )
    }

    /// Bare sliders, enabled and disabled.
    fn slider_content(&self) -> impl IntoElement {
        div()
            .w(px(360.0))
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(Slider::new(&self.value, "Radius"))
            .child(Slider::new(&self.value, "Radius, disabled").disabled(true))
    }

    /// A slider field with its value tag, range and help.
    fn field_content(&self) -> impl IntoElement {
        div().w(px(360.0)).child(
            SliderField::new("slider-field", &self.value, "Smoothing radius", "16 px")
                .modified(true)
                .range("2 px", "64 px")
                .help("Evens out the depth map."),
        )
    }

    /// A segmented control.
    fn windows_content() -> impl IntoElement {
        SegmentedControl::new("segmented")
            .options([
                Segment::new("3", "3 × 3"),
                Segment::new("5", "5 × 5"),
                Segment::new("7", "7 × 7"),
            ])
            .selected("5")
            .mono(true)
    }

    /// Radio cards.
    fn radios_content() -> impl IntoElement {
        div().w(px(420.0)).child(
            RadioCardGroup::new("radio-cards")
                .options([
                    ChoiceOption::new("auto", "Automatic", "Picks what suits the photos.")
                        .default_label("Default"),
                    ChoiceOption::new("fixed", "Fixed", "Uses the same setting everywhere."),
                ])
                .selected("auto"),
        )
    }

    /// Choice cards.
    fn choices_content() -> impl IntoElement {
        div().w(px(560.0)).child(
            ChoiceCardGroup::new("choice-cards")
                .columns(2)
                .options([
                    ChoiceOption::new("a", "Depth map", "Smooth and fast."),
                    ChoiceOption::new("b", "Pyramid", "Keeps fine detail."),
                ])
                .selected("a"),
        )
    }

    /// The buttons, checks, sliders, segmented control and option cards.
    fn controls(&self) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(32.0))
            .child(Self::section("Button", Self::buttons_content()))
            .child(Self::section(
                "IconButton",
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(IconButton::new(
                        "icon-button",
                        IconName::ArrowUp,
                        "Up one folder",
                    ))
                    .child(
                        IconButton::new("icon-button-disabled", IconName::Sliders, "Preferences")
                            .disabled(true),
                    ),
            ))
            .child(Self::section("Checkbox", Self::checks_content()))
            .child(Self::section(
                "Switch",
                div().child(Text::caption("See the row above.")),
            ))
            .child(Self::section("Slider", self.slider_content()))
            .child(Self::section("SliderField", self.field_content()))
            .child(Self::section("SegmentedControl", Self::windows_content()))
            .child(Self::section("RadioCardGroup", Self::radios_content()))
            .child(Self::section("ChoiceCardGroup", Self::choices_content()))
            .into_any_element()
    }

    /// One tag per tone.
    fn tags_content() -> impl IntoElement {
        div().flex().flex_col().gap(px(8.0)).child(
            div().flex().gap(px(8.0)).children(
                [
                    ("Neutral", Tone::Neutral),
                    ("Muted", Tone::Muted),
                    ("Accent", Tone::Accent),
                    ("Success", Tone::Success),
                    ("Warning", Tone::Warning),
                    ("Danger", Tone::Danger),
                ]
                .map(|(label, tone)| Tag::new(label).tone(tone).dot(true).size(TagSize::Medium)),
            ),
        )
    }

    /// Count badges.
    fn badges_content() -> impl IntoElement {
        div()
            .flex()
            .gap(px(8.0))
            .child(Badge::new(3))
            .child(Badge::new(12).tone(BadgeTone::Neutral))
            .child(Badge::new(7).size(BadgeSize::Medium))
    }

    /// Progress bars in each size and tone.
    fn bars_content() -> impl IntoElement {
        div()
            .w(px(420.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(ProgressBar::new("progress-62", 0.62).label_row("Progress", "62%"))
            .child(ProgressBar::new("progress-thin", 0.3).size(ProgressSize::Small))
            .child(
                ProgressBar::new("progress-thick", 0.8)
                    .size(ProgressSize::Large)
                    .tone(Tone::Success),
            )
    }

    /// A tooltip on hover.
    fn tooltips_content() -> impl IntoElement {
        div()
            .flex()
            .gap(px(12.0))
            .child(
                div()
                    .id("tooltip-hover")
                    .test_support()
                    .tooltip(|window, cx| {
                        Tooltip::titled(
                            "Couldn't decode DSC04819.ARW",
                            "Unexpected end of data. The file may be truncated.",
                        )
                        .build(window, cx)
                    })
                    .child(Tag::new("Hover for a tooltip")),
            )
            .child(Text::caption("Shown on hover or from the keyboard."))
    }

    /// Steppers in two states.
    fn steps_content() -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(Stepper::new(
                "stepper-first",
                ["Frames", "Method", "Processing"],
            ))
            .child(
                Stepper::new("stepper-second", ["Frames", "Method", "Processing"])
                    .current(1)
                    .done([0]),
            )
    }

    /// The tags, badges, indicators, tooltips, progress, spinners and steppers.
    fn indicators(&self) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(32.0))
            .child(Self::section("Badge", Self::badges_content()))
            .child(Self::section("Tag", Self::tags_content()))
            .child(Self::section(
                "Indicator",
                div()
                    .flex()
                    .gap(px(12.0))
                    .child(Indicator::new("2 excluded").tone(Tone::Danger))
                    .child(Indicator::new("1 suspect").tone(Tone::Warning)),
            ))
            .child(Self::section("Tooltip", Self::tooltips_content()))
            .child(Self::section("ProgressBar", Self::bars_content()))
            .child(Self::section(
                "Spinner",
                div()
                    .flex()
                    .gap(px(12.0))
                    .child(Spinner::new())
                    .child(Spinner::new().size(px(24.0)).tone(Tone::Success)),
            ))
            .child(Self::section(
                "Skeleton",
                div()
                    .w(px(220.0))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(Skeleton::block("skeleton-block", px(60.0)))
                    .child(Skeleton::line("skeleton-line").width(px(120.0))),
            ))
            .child(Self::section("Stepper", Self::steps_content()))
            .into_any_element()
    }

    /// A modal in a frame.
    fn modal_content() -> AnyElement {
        Self::frame(
            560.0,
            220.0,
            Modal::new("modal")
                .label("Example modal")
                .size(px(480.0), Some(px(180.0)))
                .header(Text::modal_title("Modal title"))
                .body(
                    div()
                        .p(px(16.0))
                        .child(Text::body("The body of the modal.")),
                )
                .footer(Button::new("modal-ok", "Done").variant(ButtonVariant::Primary))
                .into_any_element(),
        )
    }

    /// A confirmation dialog in a frame.
    fn dialog_content() -> AnyElement {
        Self::frame(
            560.0,
            240.0,
            Dialog::new(
                "dialog",
                "Regroup the photos?",
                "The groups you made will be replaced.",
            )
            .labels("Cancel", "Regroup")
            .destructive(true)
            .into_any_element(),
        )
    }

    /// A plain card and a failed one.
    fn cards_content() -> impl IntoElement {
        div()
            .flex()
            .gap(px(16.0))
            .child(Self::cell(
                240.0,
                Card::new("card").child(Text::body("A card")),
            ))
            .child(Self::cell(
                240.0,
                Card::new("card-error")
                    .outline(Tone::Danger)
                    .child(Text::body("A failed card")),
            ))
    }

    /// Two callouts.
    fn callouts_content() -> impl IntoElement {
        div()
            .w(px(520.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                Callout::new("callout", IconName::Layers, "Grouping 93 photos…")
                    .body("Comparing capture times and framing.")
                    .progress(0.46, "46%")
                    .action(Button::new("callout-stop", "Stop")),
            )
            .child(
                Callout::new("callout-info", IconName::Folder, "Loading previews")
                    .body("Please wait."),
            )
    }

    /// The modal, dialog, cards, callouts, alert and empty state.
    fn surfaces() -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(32.0))
            .child(Self::section("Modal", Self::modal_content()))
            .child(Self::section("Dialog", Self::dialog_content()))
            .child(Self::section("Card", Self::cards_content()))
            .child(Self::section("Callout", Self::callouts_content()))
            .child(Self::section(
                "Alert",
                div().w(px(520.0)).child(Alert::new(
                    "alert",
                    "Couldn't open the folder",
                    "Permission denied.",
                )),
            ))
            .child(Self::section(
                "EmptyState",
                div().w(px(520.0)).child(
                    EmptyState::new(
                        "empty",
                        IconName::Folder,
                        "No photos here",
                        "Open another folder.",
                    )
                    .action(Button::new("empty-open", "Open folder…")),
                ),
            ))
            .into_any_element()
    }

    /// Image tiles in each state.
    fn tiles_content() -> impl IntoElement {
        div()
            .flex()
            .gap(px(12.0))
            .child(Self::cell(
                140.0,
                Self::image_tile("tile-loading").state(TileState::Loading),
            ))
            .child(Self::cell(140.0, Self::image_tile("tile-ready")))
            .child(Self::cell(
                140.0,
                Self::image_tile("tile-selected").selected(true),
            ))
            .child(Self::cell(
                140.0,
                Self::image_tile("tile-error").state(TileState::Error {
                    badge: "Can't decode".into(),
                    title: "Couldn't decode DSC04819.ARW".into(),
                    message: "Unexpected end of data. The file may be truncated.".into(),
                }),
            ))
            .child(Self::cell(
                140.0,
                Self::image_tile("tile-dragging").dragging(true),
            ))
            .child(Self::cell(
                140.0,
                Self::image_tile("tile-locked").disabled(true),
            ))
    }

    /// Media cards: on, off and broken.
    fn media_cards_content() -> impl IntoElement {
        div()
            .flex()
            .gap(px(14.0))
            .child(Self::cell(124.0, MediaCard::new("card-on", "DSC04817", 6)))
            .child(Self::cell(
                124.0,
                MediaCard::new("card-off", "DSC04818", 7).on(false),
            ))
            .child(Self::cell(
                124.0,
                MediaCard::new("card-broken", "DSC04819", 8).broken(true),
            ))
    }

    /// The tile grid over a copy of the gallery's grid state.
    fn tile_grid_content(&self) -> impl IntoElement {
        let grid = self.grid.clone();
        div().w(px(620.0)).h(px(300.0)).child(TileGrid::new(
            "tile-grid",
            &grid,
            24,
            px(620.0),
            px(140.0),
            px(120.0),
            |index, _, _| {
                ImageTile::new(("grid-tile", index), format!("IMG{index:04}")).into_any_element()
            },
        ))
    }

    /// The action tile, image tiles, media cards, tile grid and strip.
    fn tiles_and_cards(&self) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(32.0))
            .child(Self::section(
                "ActionTile",
                div().w(px(260.0)).child(ActionTile::new(
                    "action-tile",
                    IconName::Folder,
                    "Spring workshop",
                    "42 photos",
                )),
            ))
            .child(Self::section("ImageTile", Self::tiles_content()))
            .child(Self::section("MediaCard", Self::media_cards_content()))
            .child(Self::section("TileGrid", self.tile_grid_content()))
            .child(Self::section(
                "Strip",
                div().w(px(620.0)).h(px(110.0)).child(self.strip.clone()),
            ))
            .into_any_element()
    }

    /// Section headers in each state.
    fn section_headers_content() -> impl IntoElement {
        div()
            .w(px(760.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                Self::section_header("header-default", "Group 3", "4 frames").action(
                    Button::new("header-delete", "Delete group")
                        .variant(ButtonVariant::Ghost)
                        .size(ButtonSize::Small),
                ),
            )
            .child(Self::section_header("header-selected", "Group 3", "4 frames").checked(true))
            .child(
                Self::section_header("header-drop", "Group 4", "26 frames")
                    .drop_hint("Drop to add 3 frames"),
            )
            .child(
                Self::section_header("header-waiting", "Group 3", "4 frames")
                    .chip("Queued", Tone::Muted)
                    .note("Locked while running")
                    .locked(true),
            )
            .child(
                Self::section_header("header-running", "Group 2", "32 frames")
                    .chip("Checking frames", Tone::Accent)
                    .note("Locked while running")
                    .locked(true),
            )
            .child(
                Self::section_header("header-done", "Group 1", "24 frames")
                    .chip("Done", Tone::Success),
            )
    }

    /// The `row-queued` list row.
    fn queued_row() -> ListRow {
        ListRow::new("row-queued", "Group 2", "Queued", Tone::Muted)
            .subtitle("32 frames in")
            .dimmed(true)
            .first(true)
            .track(Self::track(
                "row-queued-track",
                "Match",
                [Pending, Pending, Pending],
            ))
            .body(Self::note("Waiting for Group 1", Tone::Muted))
    }

    /// The `row-matching` list row.
    fn matching_row() -> ListRow {
        ListRow::new("row-matching", "Group 2", "Matching", Tone::Accent)
            .subtitle("32 frames in")
            .track(Self::track(
                "row-matching-track",
                "Match",
                [Current, Pending, Pending],
            ))
            .body(Self::bar(
                "row-matching-bar",
                "Matching frames",
                "14 / 32",
                0.44,
            ))
    }

    /// The `row-checking` list row.
    fn checking_row() -> ListRow {
        ListRow::new("row-checking", "Group 2", "Checking frames", Tone::Accent)
            .subtitle("32 frames in")
            .track(Self::track(
                "row-checking-track",
                "Match",
                [Done, Current, Pending],
            ))
            .body(Self::bar(
                "row-checking-bar",
                "Checking frames",
                "14 / 31",
                0.45,
            ))
    }

    /// The `row-finishing` list row.
    fn finish_row() -> ListRow {
        ListRow::new("row-finishing", "Group 2", "Finishing", Tone::Accent)
            .subtitle("32 frames in")
            .track(Self::track(
                "row-finishing-track",
                "Match",
                [Done, Done, Current],
            ))
            .body(
                div()
                    .child(Self::bar("row-finishing-bar", "Finishing", "62%", 0.62))
                    .child(Self::note(
                        "Frame check: 1 excluded · 2 suspect",
                        Tone::Muted,
                    )),
            )
    }

    /// The `row-done` list row.
    fn done_row() -> ListRow {
        ListRow::new("row-done", "Group 2", "Done", Tone::Success)
            .subtitle("31 of 32 used")
            .track(Self::track("row-done-track", "Match", [Done, Done, Done]))
            .body(
                div()
                    .child(Self::note("out/Group 2.tif", Tone::Muted))
                    .child(
                        Disclosure::new("disclosure", "Frames left out")
                            .trailing("1 excluded · 2 suspect"),
                    ),
            )
            .action(Button::new("row-show", "Show in folder").size(ButtonSize::Small))
    }

    /// The `row-failed` list row.
    fn failed_row() -> ListRow {
        ListRow::new("row-failed", "Group 3", "Failed", Tone::Danger)
            .subtitle("4 frames in")
            .dimmed(true)
            .track(Self::track(
                "row-failed-track",
                "Match",
                [Failed, Pending, Pending],
            ))
            .body(Self::note(
                "Could not be matched: frame #04 overlaps #03 by less than 60%.",
                Tone::Danger,
            ))
    }

    /// The `row-cancelled` list row.
    fn cancelled_row() -> ListRow {
        ListRow::new("row-cancelled", "Group 2", "Cancelled", Tone::Muted)
            .subtitle("32 frames in")
            .dimmed(true)
            .track(Self::track(
                "row-cancelled-track",
                "Match",
                [Done, Pending, Pending],
            ))
            .body(Self::note("Cancelled. Nothing was written.", Tone::Muted))
    }

    /// The `row-again` list row.
    fn again_row() -> ListRow {
        ListRow::new("row-again", "Group 1", "Running again", Tone::Accent)
            .subtitle("22 of 23 used")
            .track(Self::track(
                "row-again-track",
                "Match · reused",
                [Done, Done, Current],
            ))
            .body(Self::bar(
                "row-again-bar",
                "Running again with the saved result",
                "40%",
                0.4,
            ))
    }

    /// Every state of a list row, one under the other.
    fn list_rows_content() -> impl IntoElement {
        div()
            .w(px(1000.0))
            .flex()
            .flex_col()
            .child(Self::queued_row())
            .child(Self::matching_row())
            .child(Self::checking_row())
            .child(Self::finish_row())
            .child(Self::done_row())
            .child(Self::failed_row())
            .child(Self::cancelled_row())
            .child(Self::again_row())
    }

    /// A review row of the panel `id`, used or left out.
    fn review_row(
        id: &'static str,
        name: &'static str,
        badge: &'static str,
        tone: Tone,
        on: bool,
        busy: bool,
    ) -> ReviewRow {
        ReviewRow::new(
            (id.to_string() + name).leak() as &'static str,
            "DSC04816.ARW",
            badge,
            tone,
        )
        .subtitle("#05")
        .reason("Too much movement between frames")
        .detail("shift 14.2 px · overlap 61%")
        .toggle_label(if on { "Used" } else { "Left out" }, false)
        .on(on)
        .disabled(busy)
    }

    /// A "Frames left out" panel with two review rows.
    fn review_panel(id: &'static str, expanded: bool, busy: bool) -> Disclosure {
        Disclosure::new(id, "Frames left out")
            .expanded(expanded)
            .trailing("2 excluded · 1 suspect")
            .body(
                div()
                    .child(
                        Self::review_row(id, "-a", "Excluded", Tone::Danger, false, busy)
                            .first(true),
                    )
                    .child(Self::review_row(
                        id,
                        "-b",
                        "Suspect",
                        Tone::Warning,
                        true,
                        busy,
                    )),
            )
            .footer(
                Button::new(
                    (id.to_string() + "-go").leak() as &'static str,
                    if busy { "Running again…" } else { "Apply" },
                )
                .variant(ButtonVariant::Primary)
                .size(ButtonSize::Small)
                .disabled(busy),
            )
    }

    /// The review panel closed, open and busy.
    fn reviews_content() -> impl IntoElement {
        div()
            .w(px(900.0))
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(Self::review_panel("review-closed", false, false))
            .child(Self::review_panel("review-open", true, false))
            .child(Self::review_panel("review-busy", true, true))
    }

    /// Two phase tracks.
    fn phases_content() -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(Self::track("phases-a", "Match", [Done, Current, Pending]))
            .child(Self::track("phases-b", "Match", [Failed, Pending, Pending]))
    }

    /// The review rows, disclosure, phase tracks, section headers and list rows.
    fn rows() -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(32.0))
            .child(Self::section("ReviewRow", Self::reviews_content()))
            .child(Self::section(
                "Disclosure",
                div().child(Text::caption("See the row above and the review panels.")),
            ))
            .child(Self::section("PhaseTrack", Self::phases_content()))
            .child(Self::section(
                "SectionHeader",
                Self::section_headers_content(),
            ))
            .child(Self::section("ListRow", Self::list_rows_content()))
            .into_any_element()
    }

    /// The toolbar with its breadcrumb.
    fn toolbar_content(width: Pixels) -> impl IntoElement {
        div().w(width).child(
            Toolbar::new("toolbar")
                .leading(IconButton::new(
                    "toolbar-up",
                    IconName::ArrowUp,
                    "Up one folder",
                ))
                .leading(Divider::vertical())
                .center(Breadcrumb::new(
                    "breadcrumb",
                    ["Pictures", "2026", "Spring workshop"],
                ))
                .trailing(Button::new("toolbar-open", "Open folder…"))
                .trailing(IconButton::new(
                    "toolbar-prefs",
                    IconName::Sliders,
                    "Preferences",
                )),
        )
    }

    /// The status bar.
    fn status_content(width: Pixels) -> impl IntoElement {
        div().w(width).child(
            StatusBar::new("status-bar")
                .left("42 photos")
                .left("3 selected")
                .right("Thumbnails"),
        )
    }

    /// The floating action bar.
    fn floating_content(width: Pixels) -> impl IntoElement {
        div().relative().w(width).h(px(120.0)).child(
            ActionBar::new("action-bar", "3 selected")
                .bottom(px(60.0))
                .divider()
                .action(
                    Button::new("action-new", "New group from selection")
                        .variant(ButtonVariant::Ghost)
                        .icon(IconName::Plus),
                )
                .action(
                    Button::new("action-remove", "Remove from group")
                        .variant(ButtonVariant::Ghost)
                        .icon(IconName::Minus)
                        .disabled(true),
                ),
        )
    }

    /// The activity bar, running and done.
    fn activity_content(width: Pixels) -> impl IntoElement {
        div()
            .w(width)
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                ActivityBar::new("activity-bar", "Batch")
                    .detail("Group 2 · Checking frames…")
                    .fraction(0.45)
                    .value("1 of 3 done")
                    .action(Button::new("activity-show", "Show").size(ButtonSize::Small))
                    .action(
                        Button::new("activity-cancel", "Cancel")
                            .variant(ButtonVariant::Ghost)
                            .size(ButtonSize::Small),
                    ),
            )
            .child(
                ActivityBar::new("activity-done", "Batch")
                    .detail("All groups finished")
                    .fraction(1.0)
                    .value("3 of 3 done")
                    .running(false),
            )
    }

    /// Two drag previews.
    fn drag_content() -> impl IntoElement {
        div()
            .flex()
            .gap(px(48.0))
            .p(px(20.0))
            .child(DragPreview::new(
                "drag-three",
                3,
                "Move 3 frames to Group 4",
            ))
            .child(DragPreview::new("drag-one", 1, "Move 1 frame to Group 4"))
    }

    /// The breadcrumb, toolbar, status bar, action bar, activity bar, drag preview and divider.
    fn bars(&self, width: Pixels) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap(px(32.0))
            .child(Self::section(
                "Breadcrumb",
                div().child(Text::caption("Drawn in the toolbar below.")),
            ))
            .child(Self::section("Toolbar", Self::toolbar_content(width)))
            .child(Self::section("StatusBar", Self::status_content(width)))
            .child(Self::section("ActionBar", Self::floating_content(width)))
            .child(Self::section("ActivityBar", Self::activity_content(width)))
            .child(Self::section("DragPreview", Self::drag_content()))
            .child(Self::section(
                "Divider",
                div()
                    .flex()
                    .gap(px(16.0))
                    .h(px(24.0))
                    .items_center()
                    .child(Divider::vertical())
                    .child(div().w(px(120.0)).child(Divider::horizontal())),
            ))
            .into_any_element()
    }
}
