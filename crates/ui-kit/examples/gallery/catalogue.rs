//! The gallery's content: every component of the kit in every state of the
//! design's component sheet. The example window and the gallery test both
//! draw it.
#![allow(dead_code)]

use gpui_kit::component::slider::SliderState;
use gpui_kit::{
    AnyElement, AppContext as _, Context, ElementId, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, div, px,
};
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

/// Every component of the catalogue, in the order of its section.
pub const COMPONENTS: &[&str] = &[
    "Icon",
    "Text",
    "Button",
    "IconButton",
    "Checkbox",
    "Switch",
    "Slider",
    "SliderField",
    "SegmentedControl",
    "RadioCardGroup",
    "ChoiceCardGroup",
    "Badge",
    "Tag",
    "Indicator",
    "Tooltip",
    "ProgressBar",
    "Spinner",
    "Skeleton",
    "Stepper",
    "Modal",
    "Dialog",
    "Card",
    "Callout",
    "Alert",
    "EmptyState",
    "ActionTile",
    "ImageTile",
    "MediaCard",
    "ReviewRow",
    "Disclosure",
    "PhaseTrack",
    "SectionHeader",
    "ListRow",
    "Breadcrumb",
    "Toolbar",
    "StatusBar",
    "ActionBar",
    "ActivityBar",
    "DragPreview",
    "Divider",
    "TileGrid",
    "Strip",
];

/// The IDs of the gallery's interactive components; each must report a label.
pub const INTERACTIVE: &[&str] = &[
    "button-primary",
    "button-secondary",
    "button-ghost",
    "button-danger",
    "button-disabled",
    "icon-button",
    "checkbox-on",
    "checkbox-off",
    "switch-on",
    "switch-off",
    "action-tile",
    "tile-ready",
    "tile-selected",
    "disclosure",
    "header-delete",
    "theme-switch",
];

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

fn cell(width: f32, child: impl IntoElement) -> AnyElement {
    div().w(px(width)).child(child).into_any_element()
}

fn track(id: &'static str, first: &'static str, s: [PhaseState; 3]) -> PhaseTrack {
    PhaseTrack::new(
        id,
        [(first, s[0]), ("Check frames", s[1]), ("Finish", s[2])],
    )
}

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
            Strip::new("strip", 40, px(124.0), px(110.0), |i, _, _| {
                MediaCard::new(("strip-card", i), format!("IMG{i:04}"), i + 1).into_any_element()
            })
        });
        Self {
            mode,
            value,
            grid: TileGridState::new(),
            strip,
        }
    }

    /// The mode the gallery shows.
    pub fn mode(&self) -> Mode {
        self.mode
    }
}

impl Render for Gallery {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = cx.global::<ui_kit::theme::Tokens>().palette;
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
                        ui_kit::set_mode(cx, mode);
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
            .bg(p.bg)
            .text_color(p.text)
            .p(px(32.0))
            .flex()
            .flex_col()
            .gap(px(32.0))
            .child(header)
            .child(self.foundations())
            .child(self.controls())
            .child(self.indicators())
            .child(self.surfaces())
            .child(self.tiles_and_cards())
            .child(self.rows(width))
            .child(self.bars(width))
    }
}

impl Gallery {
    fn foundations(&self) -> AnyElement {
        let icons =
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
                }));
        let text = div()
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
            .child(Text::mono("Mono 11 DSC04815.ARW"));
        div()
            .flex()
            .flex_col()
            .gap(px(32.0))
            .child(section("Icon", icons))
            .child(section("Text", text))
            .into_any_element()
    }

    fn controls(&self) -> AnyElement {
        let buttons = div()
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
                    .size(ButtonSize::Sm),
            )
            .child(Button::new("button-danger", "Regroup").variant(ButtonVariant::Danger))
            .child(Button::new("button-disabled", "Next").disabled(true))
            .child(
                Button::new("button-progress", "Group Automatically")
                    .icon(IconName::GridAuto)
                    .progress(0.46),
            )
            .child(Button::new("button-loading", "Working").loading(true));
        let checks = div()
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
            );
        let slider = div()
            .w(px(360.0))
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(Slider::new(&self.value, "Radius"))
            .child(Slider::new(&self.value, "Radius, disabled").disabled(true));
        let field = div().w(px(360.0)).child(
            SliderField::new("slider-field", &self.value, "Smoothing radius", "16 px")
                .modified(true)
                .range("2 px", "64 px")
                .help("Evens out the depth map."),
        );
        let windows = SegmentedControl::new("segmented")
            .options([
                Segment::new("3", "3 × 3"),
                Segment::new("5", "5 × 5"),
                Segment::new("7", "7 × 7"),
            ])
            .selected("5")
            .mono(true);
        let radios = div().w(px(420.0)).child(
            RadioCardGroup::new("radio-cards")
                .options([
                    ChoiceOption::new("auto", "Automatic", "Picks what suits the photos.")
                        .default_label("Default"),
                    ChoiceOption::new("fixed", "Fixed", "Uses the same setting everywhere."),
                ])
                .selected("auto"),
        );
        let choices = div().w(px(560.0)).child(
            ChoiceCardGroup::new("choice-cards")
                .columns(2)
                .options([
                    ChoiceOption::new("a", "Depth map", "Smooth and fast."),
                    ChoiceOption::new("b", "Pyramid", "Keeps fine detail."),
                ])
                .selected("a"),
        );
        div()
            .flex()
            .flex_col()
            .gap(px(32.0))
            .child(section("Button", buttons))
            .child(section(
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
            .child(section("Checkbox", checks))
            .child(section(
                "Switch",
                div().child(Text::caption("See the row above.")),
            ))
            .child(section("Slider", slider))
            .child(section("SliderField", field))
            .child(section("SegmentedControl", windows))
            .child(section("RadioCardGroup", radios))
            .child(section("ChoiceCardGroup", choices))
            .into_any_element()
    }

    fn indicators(&self) -> AnyElement {
        let tags = div().flex().flex_col().gap(px(8.0)).child(
            div().flex().gap(px(8.0)).children(
                [
                    ("Neutral", Tone::Neutral),
                    ("Muted", Tone::Muted),
                    ("Accent", Tone::Accent),
                    ("Success", Tone::Success),
                    ("Warning", Tone::Warning),
                    ("Danger", Tone::Danger),
                ]
                .map(|(label, tone)| Tag::new(label).tone(tone).dot(true).size(TagSize::Md)),
            ),
        );
        let badges = div()
            .flex()
            .gap(px(8.0))
            .child(Badge::new(3))
            .child(Badge::new(12).tone(BadgeTone::Neutral))
            .child(Badge::new(7).size(BadgeSize::Md));
        let bars = div()
            .w(px(420.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(ProgressBar::new("progress-62", 0.62).label_row("Progress", "62%"))
            .child(ProgressBar::new("progress-thin", 0.3).size(ProgressSize::Sm))
            .child(
                ProgressBar::new("progress-thick", 0.8)
                    .size(ProgressSize::Lg)
                    .tone(Tone::Success),
            );
        let tooltips = div()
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
            .child(Text::caption("Shown on hover or from the keyboard."));
        let steps = div()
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
            );
        div()
            .flex()
            .flex_col()
            .gap(px(32.0))
            .child(section("Badge", badges))
            .child(section("Tag", tags))
            .child(section(
                "Indicator",
                div()
                    .flex()
                    .gap(px(12.0))
                    .child(Indicator::new("2 excluded").tone(Tone::Danger))
                    .child(Indicator::new("1 suspect").tone(Tone::Warning)),
            ))
            .child(section("Tooltip", tooltips))
            .child(section("ProgressBar", bars))
            .child(section(
                "Spinner",
                div()
                    .flex()
                    .gap(px(12.0))
                    .child(Spinner::new())
                    .child(Spinner::new().size(px(24.0)).tone(Tone::Success)),
            ))
            .child(section(
                "Skeleton",
                div()
                    .w(px(220.0))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(Skeleton::block("skeleton-block", px(60.0)))
                    .child(Skeleton::line("skeleton-line").width(px(120.0))),
            ))
            .child(section("Stepper", steps))
            .into_any_element()
    }

    fn surfaces(&self) -> AnyElement {
        let frame = |w: f32, h: f32, child: AnyElement| {
            div()
                .relative()
                .w(px(w))
                .h(px(h))
                .overflow_hidden()
                .child(child)
                .into_any_element()
        };
        let modal = frame(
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
        );
        let dialog = frame(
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
        );
        let cards = div()
            .flex()
            .gap(px(16.0))
            .child(cell(240.0, Card::new("card").child(Text::body("A card"))))
            .child(cell(
                240.0,
                Card::new("card-error")
                    .outline(Tone::Danger)
                    .child(Text::body("A failed card")),
            ));
        let callouts = div()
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
            );
        div()
            .flex()
            .flex_col()
            .gap(px(32.0))
            .child(section("Modal", modal))
            .child(section("Dialog", dialog))
            .child(section("Card", cards))
            .child(section("Callout", callouts))
            .child(section(
                "Alert",
                div().w(px(520.0)).child(Alert::new(
                    "alert",
                    "Couldn't open the folder",
                    "Permission denied.",
                )),
            ))
            .child(section(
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

    fn tiles_and_cards(&self) -> AnyElement {
        let t = |id: &'static str| ImageTile::new(id, "DSC04815.ARW");
        let tiles = div()
            .flex()
            .gap(px(12.0))
            .child(cell(140.0, t("tile-loading").state(TileState::Loading)))
            .child(cell(140.0, t("tile-ready")))
            .child(cell(140.0, t("tile-selected").selected(true)))
            .child(cell(
                140.0,
                t("tile-error").state(TileState::Error {
                    badge: "Can't decode".into(),
                    title: "Couldn't decode DSC04819.ARW".into(),
                    message: "Unexpected end of data. The file may be truncated.".into(),
                }),
            ))
            .child(cell(140.0, t("tile-dragging").dragging(true)))
            .child(cell(140.0, t("tile-locked").disabled(true)));
        let cards = div()
            .flex()
            .gap(px(14.0))
            .child(cell(124.0, MediaCard::new("card-on", "DSC04817", 6)))
            .child(cell(
                124.0,
                MediaCard::new("card-off", "DSC04818", 7).on(false),
            ))
            .child(cell(
                124.0,
                MediaCard::new("card-broken", "DSC04819", 8).broken(true),
            ));
        let grid = self.grid.clone();
        let tile_grid = div().w(px(620.0)).h(px(300.0)).child(TileGrid::new(
            "tile-grid",
            &grid,
            24,
            px(620.0),
            px(140.0),
            px(120.0),
            |i, _, _| ImageTile::new(("grid-tile", i), format!("IMG{i:04}")).into_any_element(),
        ));
        div()
            .flex()
            .flex_col()
            .gap(px(32.0))
            .child(section(
                "ActionTile",
                div().w(px(260.0)).child(ActionTile::new(
                    "action-tile",
                    IconName::Folder,
                    "Spring workshop",
                    "42 photos",
                )),
            ))
            .child(section("ImageTile", tiles))
            .child(section("MediaCard", cards))
            .child(section("TileGrid", tile_grid))
            .child(section(
                "Strip",
                div().w(px(620.0)).h(px(110.0)).child(self.strip.clone()),
            ))
            .into_any_element()
    }

    fn rows(&self, _width: gpui_kit::Pixels) -> AnyElement {
        use PhaseState::{Current, Done, Failed, Pending};
        let bar = |id: &'static str, label: &'static str, value: &'static str, f: f32| {
            ProgressBar::new(id, f).label_row(label, value)
        };
        let note = |text: &'static str, tone: Tone| Text::new(TextStyle::Caption, text).tone(tone);
        let header = |id: &'static str, title: &'static str, count: &'static str| {
            SectionHeader::new(id, title, count)
        };
        let headers = div()
            .w(px(760.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                header("header-default", "Group 3", "4 frames").action(
                    Button::new("header-delete", "Delete group")
                        .variant(ButtonVariant::Ghost)
                        .size(ButtonSize::Sm),
                ),
            )
            .child(header("header-selected", "Group 3", "4 frames").checked(true))
            .child(header("header-drop", "Group 4", "26 frames").drop_hint("Drop to add 3 frames"))
            .child(
                header("header-waiting", "Group 3", "4 frames")
                    .chip("Queued", Tone::Muted)
                    .note("Locked while running")
                    .locked(true),
            )
            .child(
                header("header-running", "Group 2", "32 frames")
                    .chip("Checking frames", Tone::Accent)
                    .note("Locked while running")
                    .locked(true),
            )
            .child(header("header-done", "Group 1", "24 frames").chip("Done", Tone::Success));
        let rows = div()
            .w(px(1000.0))
            .flex()
            .flex_col()
            .child(
                ListRow::new("row-queued", "Group 2", "Queued", Tone::Muted)
                    .subtitle("32 frames in")
                    .dimmed(true)
                    .first(true)
                    .track(track(
                        "row-queued-track",
                        "Match",
                        [Pending, Pending, Pending],
                    ))
                    .body(note("Waiting for Group 1", Tone::Muted)),
            )
            .child(
                ListRow::new("row-matching", "Group 2", "Matching", Tone::Accent)
                    .subtitle("32 frames in")
                    .track(track(
                        "row-matching-track",
                        "Match",
                        [Current, Pending, Pending],
                    ))
                    .body(bar("row-matching-bar", "Matching frames", "14 / 32", 0.44)),
            )
            .child(
                ListRow::new("row-checking", "Group 2", "Checking frames", Tone::Accent)
                    .subtitle("32 frames in")
                    .track(track(
                        "row-checking-track",
                        "Match",
                        [Done, Current, Pending],
                    ))
                    .body(bar("row-checking-bar", "Checking frames", "14 / 31", 0.45)),
            )
            .child(
                ListRow::new("row-finishing", "Group 2", "Finishing", Tone::Accent)
                    .subtitle("32 frames in")
                    .track(track("row-finishing-track", "Match", [Done, Done, Current]))
                    .body(
                        div()
                            .child(bar("row-finishing-bar", "Finishing", "62%", 0.62))
                            .child(note("Frame check: 1 excluded · 2 suspect", Tone::Muted)),
                    ),
            )
            .child(
                ListRow::new("row-done", "Group 2", "Done", Tone::Success)
                    .subtitle("31 of 32 used")
                    .track(track("row-done-track", "Match", [Done, Done, Done]))
                    .body(
                        div().child(note("out/Group 2.tif", Tone::Muted)).child(
                            Disclosure::new("disclosure", "Frames left out")
                                .trailing("1 excluded · 2 suspect"),
                        ),
                    )
                    .action(Button::new("row-show", "Show in folder").size(ButtonSize::Sm)),
            )
            .child(
                ListRow::new("row-failed", "Group 3", "Failed", Tone::Danger)
                    .subtitle("4 frames in")
                    .dimmed(true)
                    .track(track(
                        "row-failed-track",
                        "Match",
                        [Failed, Pending, Pending],
                    ))
                    .body(note(
                        "Could not be matched: frame #04 overlaps #03 by less than 60%.",
                        Tone::Danger,
                    )),
            )
            .child(
                ListRow::new("row-cancelled", "Group 2", "Cancelled", Tone::Muted)
                    .subtitle("32 frames in")
                    .dimmed(true)
                    .track(track(
                        "row-cancelled-track",
                        "Match",
                        [Done, Pending, Pending],
                    ))
                    .body(note("Cancelled. Nothing was written.", Tone::Muted)),
            )
            .child(
                ListRow::new("row-again", "Group 1", "Running again", Tone::Accent)
                    .subtitle("22 of 23 used")
                    .track(track(
                        "row-again-track",
                        "Match · reused",
                        [Done, Done, Current],
                    ))
                    .body(bar(
                        "row-again-bar",
                        "Running again with the saved result",
                        "40%",
                        0.4,
                    )),
            );
        let panel = |id: &'static str, expanded: bool, busy: bool| {
            let row = |name: &'static str, badge: &'static str, tone: Tone, on: bool| {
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
            };
            Disclosure::new(id, "Frames left out")
                .expanded(expanded)
                .trailing("2 excluded · 1 suspect")
                .body(
                    div()
                        .child(row("-a", "Excluded", Tone::Danger, false).first(true))
                        .child(row("-b", "Suspect", Tone::Warning, true)),
                )
                .footer(
                    Button::new(
                        (id.to_string() + "-go").leak() as &'static str,
                        if busy { "Running again…" } else { "Apply" },
                    )
                    .variant(ButtonVariant::Primary)
                    .size(ButtonSize::Sm)
                    .disabled(busy),
                )
        };
        let reviews = div()
            .w(px(900.0))
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(panel("review-closed", false, false))
            .child(panel("review-open", true, false))
            .child(panel("review-busy", true, true));
        let phases = div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(track("phases-a", "Match", [Done, Current, Pending]))
            .child(track("phases-b", "Match", [Failed, Pending, Pending]));
        div()
            .flex()
            .flex_col()
            .gap(px(32.0))
            .child(section("ReviewRow", reviews))
            .child(section(
                "Disclosure",
                div().child(Text::caption("See the row above and the review panels.")),
            ))
            .child(section("PhaseTrack", phases))
            .child(section("SectionHeader", headers))
            .child(section("ListRow", rows))
            .into_any_element()
    }

    fn bars(&self, width: gpui_kit::Pixels) -> AnyElement {
        let toolbar = div().w(width).child(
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
        );
        let status = div().w(width).child(
            StatusBar::new("status-bar")
                .left("42 photos")
                .left("3 selected")
                .right("Thumbnails"),
        );
        let floating = div().relative().w(width).h(px(120.0)).child(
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
        );
        let activity = div()
            .w(width)
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                ActivityBar::new("activity-bar", "Batch")
                    .detail("Group 2 · Checking frames…")
                    .fraction(0.45)
                    .value("1 of 3 done")
                    .action(Button::new("activity-show", "Show").size(ButtonSize::Sm))
                    .action(
                        Button::new("activity-cancel", "Cancel")
                            .variant(ButtonVariant::Ghost)
                            .size(ButtonSize::Sm),
                    ),
            )
            .child(
                ActivityBar::new("activity-done", "Batch")
                    .detail("All groups finished")
                    .fraction(1.0)
                    .value("3 of 3 done")
                    .running(false),
            );
        let drag = div()
            .flex()
            .gap(px(48.0))
            .p(px(20.0))
            .child(DragPreview::new(
                "drag-three",
                3,
                "Move 3 frames to Group 4",
            ))
            .child(DragPreview::new("drag-one", 1, "Move 1 frame to Group 4"));
        div()
            .flex()
            .flex_col()
            .gap(px(32.0))
            .child(section(
                "Breadcrumb",
                div().child(Text::caption("Drawn in the toolbar below.")),
            ))
            .child(section("Toolbar", toolbar))
            .child(section("StatusBar", status))
            .child(section("ActionBar", floating))
            .child(section("ActivityBar", activity))
            .child(section("DragPreview", drag))
            .child(section(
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

/// A caption used by the example window's title.
pub fn title() -> SharedString {
    "ui-kit gallery".into()
}
