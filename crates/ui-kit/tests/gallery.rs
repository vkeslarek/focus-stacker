//! CMP AC 2, 11 and 12, and KIT AC 1: the gallery instantiates every
//! component of the catalogue in both themes, and every interactive component
//! in it has an element ID and an accessibility label.

#[path = "../examples/gallery/catalogue.rs"]
mod catalogue;
#[path = "../examples/gallery/component_list.rs"]
mod component_list;

use gpui_kit::test::{TestQueryExt as _, TestWindowExt};
use gpui_kit::{AppContext as _, ElementId, TestAppContext, px, size};
use ui_kit::IconName;
use ui_kit::theme::{Mode, Palette, Tokens};
use ui_kit_fixtures::{ColourCode, ProbeWindow};

/// design.md "Component catalogue": every component the kit provides.
const CATALOGUE: [&str; 42] = [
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

/// The window that draws the gallery, and the ids of its sections.
struct GalleryWindow;

impl GalleryWindow {
    /// The id of the section of the component `name`.
    fn section(name: &'static str) -> ElementId {
        (ElementId::from("section"), name).into()
    }

    /// Opens a tall window with the gallery in the dark theme.
    fn open(cx: &mut TestAppContext) -> gpui_kit::AnyWindowHandle {
        cx.update(|cx| ui_kit::Theme::install(cx, Mode::Dark));
        let (window, _) = ProbeWindow::open_window(cx, size(px(1440.0), px(12000.0)), |_, cx| {
            cx.new(|cx| catalogue::Gallery::new(Mode::Dark, cx))
        });
        window
    }
}

/// The gallery lists exactly the catalogue and draws a section for every component, every icon
/// and every state of the sheet, in both themes.
#[gpui_kit::test]
fn gallery_covers_every_catalogue_component(cx: &mut TestAppContext) {
    // The gallery's own list is the catalogue, no more and no less.
    assert_eq!(component_list::COMPONENTS, CATALOGUE.as_slice());

    let window = GalleryWindow::open(cx);
    let check = |cx: &mut TestAppContext, mode: &str| {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            for name in CATALOGUE {
                let section_element = window.try_find(GalleryWindow::section(name));
                assert!(section_element.is_some(), "{mode}: no section for {name}");
                assert!(
                    section_element.unwrap().bounds().size.height > px(0.0),
                    "{mode}: {name} draws nothing"
                );
            }
            // Every icon of the set is drawn.
            for name in IconName::ALL {
                let id: ElementId = (ElementId::from("icon"), name.file_stem()).into();
                assert!(
                    window.try_find(id).is_some(),
                    "{mode}: icon {}",
                    name.file_stem()
                );
            }
            // The states of the sheet: six headers, eight rows, three review panels,
            // the tile and card states.
            for id in [
                "header-default",
                "header-selected",
                "header-drop",
                "header-waiting",
                "header-running",
                "header-done",
                "row-queued",
                "row-matching",
                "row-checking",
                "row-finishing",
                "row-done",
                "row-failed",
                "row-cancelled",
                "row-again",
                "review-closed",
                "review-open",
                "review-busy",
                "tile-loading",
                "tile-ready",
                "tile-selected",
                "tile-error",
                "tile-dragging",
                "tile-locked",
                "card-on",
                "card-off",
                "card-broken",
                "button-primary",
                "button-secondary",
                "button-ghost",
                "button-danger",
                "button-disabled",
            ] {
                assert!(window.try_find(id).is_some(), "{mode}: state {id}");
            }
        })
        .unwrap();
    };
    check(cx, "dark");
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(
            ColourCode::of(cx.global::<Tokens>().palette.background),
            ColourCode::of(Palette::dark().background)
        );
        // The header switch turns the light theme on.
        window.click("theme-switch", cx);
    })
    .unwrap();
    check(cx, "light");
    cx.update_window(window, |_, _, cx| {
        assert_eq!(
            ColourCode::of(cx.global::<Tokens>().palette.background),
            ColourCode::of(Palette::light().background)
        );
    })
    .unwrap();
}

/// CMP AC 11: every interactive element the gallery draws (any element with an interactive
/// accessibility role: buttons, checkboxes, switches, radios and segments, sliders, tabs) has an
/// element ID and a non-empty accessible name. The list is read from the rendered window, not
/// written by hand, so a component added to the gallery is checked without a test edit.
#[gpui_kit::test]
fn interactive_components_take_id_and_label(cx: &mut TestAppContext) {
    use gpui_kit::Role;
    let roles = [
        Role::Button,
        Role::CheckBox,
        Role::Switch,
        Role::RadioButton,
        Role::Slider,
        Role::Tab,
        Role::Link,
        Role::MenuItem,
    ];
    let window = GalleryWindow::open(cx);
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let mut seen = std::collections::BTreeMap::new();
        for element in window.elements() {
            let Some(role) = element.role().filter(|candidate| roles.contains(candidate)) else {
                continue;
            };
            *seen.entry(format!("{role:?}")).or_insert(0usize) += 1;
            assert!(!element.path().is_empty(), "a {role:?} has no element ID");
            let label = element.label().map(str::to_string);
            assert!(
                label.as_deref().is_some_and(|text| !text.trim().is_empty()),
                "{role:?} {:?} has no accessibility label: {label:?}",
                element.path().last()
            );
        }
        // The scan sees the kinds of control the gallery draws.
        for kind in ["Button", "CheckBox", "Switch", "RadioButton", "Slider"] {
            assert!(
                seen.contains_key(kind),
                "no {kind} found in the gallery: {seen:?}"
            );
        }
    })
    .unwrap();
}
