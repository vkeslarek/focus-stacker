//! CMP AC 2 (text helpers) and edge case 2: the helpers use the type scale and
//! a truncated text keeps its full text in the accessibility label.

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext, Context, IntoElement, ParentElement, Render, Styled, TestAppContext, Window, div,
    px, size,
};
use ui_kit::theme::{Mode, Palette, Tone, TypeScale};
use ui_kit::{Text, TextStyle};
use ui_kit_fixtures::ProbeWindow;

/// A file name too long for the 120 px slot.
const LONG: &str = "DSC04819_a_very_long_group_name_that_does_not_fit_in_its_slot.ARW";

/// Every text constructor uses its type scale step, with the design's size, weight and mono flag,
/// and the palette maps tones to text colours.
#[test]
fn text_helpers_use_type_scale() {
    let scale = TypeScale::standard();
    let cases = [
        (Text::title("t"), TextStyle::Title, scale.title),
        (
            Text::modal_title("t"),
            TextStyle::ModalTitle,
            scale.modal_title,
        ),
        (
            Text::dialog_title("t"),
            TextStyle::DialogTitle,
            scale.dialog_title,
        ),
        (Text::section("t"), TextStyle::Section, scale.section),
        (Text::body("t"), TextStyle::Body, scale.body),
        (Text::label("t"), TextStyle::Label, scale.label),
        (Text::caption("t"), TextStyle::Caption, scale.caption),
        (Text::mono("t"), TextStyle::Mono, scale.mono),
    ];
    for (text, style, token) in cases {
        assert_eq!(text.style(), style, "{style:?} constructor");
        assert_eq!(style.token(&scale), token, "{style:?}");
    }
    // The design's steps: 17/600, 14/600, 13/400, 12/500, 11.5/400, 11/400 mono.
    let size_weight_and_face = |style: TextStyle| {
        let token = style.token(&scale);
        (f32::from(token.size), token.weight.0, token.mono)
    };
    assert_eq!(size_weight_and_face(TextStyle::Title), (17.0, 600.0, false));
    assert_eq!(
        size_weight_and_face(TextStyle::Section),
        (14.0, 600.0, false)
    );
    assert_eq!(size_weight_and_face(TextStyle::Body), (13.0, 400.0, false));
    assert_eq!(size_weight_and_face(TextStyle::Label), (12.0, 500.0, false));
    assert_eq!(
        size_weight_and_face(TextStyle::Caption),
        (11.5, 400.0, false)
    );
    assert_eq!(size_weight_and_face(TextStyle::Mono), (11.0, 400.0, true));

    let palette = Palette::of(Mode::Dark);
    assert_eq!(palette.tone(Tone::Neutral), palette.text);
    assert_eq!(palette.tone(Tone::Muted), palette.text_secondary);
    assert_eq!(palette.tone(Tone::Danger), palette.danger);
}

/// A 120 px slot holding a truncated mono text and a short body text.
struct Slot;

impl Render for Slot {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(120.0))
            .child(Text::mono(LONG).truncate())
            .child(Text::body("Short").id("short"))
    }
}

/// Truncated text is cut to its slot but keeps its full label readable.
#[gpui_kit::test]
fn truncated_text_keeps_full_label(cx: &mut TestAppContext) {
    cx.update(|cx| ui_kit::Theme::install(cx, Mode::Dark));
    let (window, _) =
        ProbeWindow::open_window(cx, size(px(400.0), px(200.0)), |_, cx| cx.new(|_| Slot));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let cut = window.find(LONG);
        assert_eq!(cut.label(), Some(LONG), "the full text stays readable");
        assert!(cut.visible());
        assert!(
            cut.bounds().size.width <= px(120.0),
            "the text is cut to its slot, not grown: {:?}",
            cut.bounds().size
        );
        assert_eq!(window.find("short").label(), Some("Short"));
    })
    .unwrap();
}
