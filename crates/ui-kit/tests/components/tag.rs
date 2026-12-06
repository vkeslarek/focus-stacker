//! CMP AC 2: `Tag`, `Badge` and `Indicator` draw the chips of
//! `Components.dc.html` (state chips, class badges, count pills) in their
//! tones, sizes and dots.

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, IntoElement, ParentElement as _, Styled as _, TestAppContext, px, size,
};
use ui_kit::theme::{Mode, Palette, Tone};
use ui_kit::{Badge, BadgeSize, BadgeTone, Indicator, Tag, TagColors, TagSize};
use ui_kit_fixtures::{ColourCode, ProbeWindow};

/// Each tone is the pill of the sheet: the chip wash and text colours, and the six tones differ.
#[test]
fn tag_tone_colours_match_the_chips() {
    let palette = Palette::dark();
    let rgba = |colour: gpui_kit::Hsla| (ColourCode::of(colour), (colour.a * 100.0).round() as u32);
    // "Queued": #23262B wash, #A7ADB6 text.
    let queued = TagColors::of(Tone::Muted, &palette);
    assert_eq!(
        (
            ColourCode::of(queued.background),
            ColourCode::of(queued.foreground)
        ),
        ("#23262B".into(), "#A7ADB6".into())
    );
    // "Checking frames" / "Aligning": 13% #86A4FF wash, #86A4FF text.
    let blue = TagColors::of(Tone::Accent, &palette);
    assert_eq!(rgba(blue.background), ("#86A4FF".to_string(), 13));
    assert_eq!(ColourCode::of(blue.foreground), "#86A4FF");
    // "Stacked": 13% #52C98F wash, #52C98F text.
    let green = TagColors::of(Tone::Success, &palette);
    assert_eq!(rgba(green.background), ("#52C98F".to_string(), 13));
    assert_eq!(ColourCode::of(green.foreground), "#52C98F");
    // "Suspect": 13% #F1B34D; "Excluded": 13% #F47A73.
    let amber = TagColors::of(Tone::Warning, &palette);
    assert_eq!(
        (rgba(amber.background), ColourCode::of(amber.foreground)),
        (("#F1B34D".to_string(), 13), "#F1B34D".to_string())
    );
    let red = TagColors::of(Tone::Danger, &palette);
    assert_eq!(
        (rgba(red.background), ColourCode::of(red.foreground)),
        (("#F47A73".to_string(), 13), "#F47A73".to_string())
    );
    // The six tones are six different pills.
    let tones = [
        Tone::Neutral,
        Tone::Muted,
        Tone::Accent,
        Tone::Success,
        Tone::Warning,
        Tone::Danger,
    ];
    for (index, first_tone) in tones.iter().enumerate() {
        for second_tone in &tones[index + 1..] {
            assert_ne!(
                TagColors::of(*first_tone, &palette),
                TagColors::of(*second_tone, &palette),
                "{first_tone:?} vs {second_tone:?}"
            );
        }
    }
}

/// Tags, badges and indicators draw their label, height and width by size and tone.
#[gpui_kit::test]
fn tag_badge_indicator_tones(cx: &mut TestAppContext) {
    cx.update(|cx| ui_kit::Theme::install(cx, Mode::Dark));
    let (window, _) = ProbeWindow::open_probe(cx, size(px(700.0), px(120.0)), |_, _| {
        gpui_kit::div()
            .flex()
            .items_start()
            .gap_2()
            .child(Tag::new("Excluded").tone(Tone::Danger).id("excluded"))
            .child(
                Tag::new("Checking frames")
                    .tone(Tone::Accent)
                    .size(TagSize::Medium)
                    .dot(true)
                    .id("checking"),
            )
            .child(Tag::new("DSC04815.ARW").mono(true).id("mono"))
            .child(Badge::new(3).id("count"))
            .child(
                Badge::new(12)
                    .size(BadgeSize::Medium)
                    .tone(BadgeTone::Neutral)
                    .id("big"),
            )
            .child(Indicator::new("2 excluded").tone(Tone::Danger).id("legend"))
            .into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let tag = window.find("excluded");
        assert_eq!(tag.label(), Some("Excluded"));
        assert_eq!(tag.bounds().size.height, px(20.0), "Sm tag");
        let with_dot = window.find("checking");
        assert_eq!(with_dot.label(), Some("Checking frames"));
        assert_eq!(with_dot.bounds().size.height, px(22.0), "Md tag");
        // The dot widens the pill: 6 px dot + 6 px gap more than the bare label would be.
        assert!(with_dot.bounds().size.width > px(60.0));
        assert_eq!(window.find("mono").label(), Some("DSC04815.ARW"));

        let count = window.find("count");
        assert_eq!(count.label(), Some("3"));
        assert_eq!(count.bounds().size.height, px(18.0));
        assert!(count.bounds().size.width >= px(18.0), "min width 18");
        let big = window.find("big");
        assert_eq!(big.label(), Some("12"));
        assert_eq!(big.bounds().size.height, px(24.0));

        assert_eq!(window.find("legend").label(), Some("2 excluded"));
    })
    .unwrap();
}
