//! CMP AC 2: `RadioCardGroup` and `ChoiceCardGroup` are exclusive choices with
//! descriptions and a "Default" word; the chosen card reports `checked`, a
//! click on another card emits its value and a click on the chosen one nothing.

use std::cell::RefCell;
use std::rc::Rc;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, ElementId, IntoElement, ParentElement as _, Styled as _, TestAppContext, px,
    size,
};
use ui_kit::theme::Mode;
use ui_kit::{ChoiceCardGroup, ChoiceOption, RadioCardGroup};
use ui_kit_fixtures::ProbeWindow;

fn card(group: &'static str, value: &'static str) -> ElementId {
    (ElementId::from(group), value).into()
}

fn part(group: &'static str, value: &'static str, name: &'static str) -> ElementId {
    (card(group, value), name).into()
}

fn alignment() -> Vec<ChoiceOption> {
    vec![
        ChoiceOption::new("auto", "Automatic", "Pick the model that fits.")
            .default_label("Default"),
        ChoiceOption::new("scale", "Scale and shift", "Corrects zoom between frames."),
        ChoiceOption::new("none", "None", "Frames are already aligned."),
    ]
}

fn fusion() -> Vec<ChoiceOption> {
    vec![
        ChoiceOption::new("depth", "Depth map", "Smooth and fast.").default_label("Default"),
        ChoiceOption::new("pyramid", "Pyramid", "Keeps fine detail."),
    ]
}

#[gpui_kit::test]
fn radio_and_choice_card_selection(cx: &mut TestAppContext) {
    cx.update(|cx| ui_kit::init(cx, Mode::Dark));
    let emitted: Rc<RefCell<Vec<String>>> = Rc::default();
    let log = emitted.clone();
    let (window, _) = ProbeWindow::open_probe(cx, size(px(640.0), px(400.0)), move |_, _| {
        let (a, b) = (log.clone(), log.clone());
        gpui_kit::div()
            .w(px(600.0))
            .child(
                RadioCardGroup::new("align")
                    .options(alignment())
                    .selected("auto")
                    .on_change(move |v, _, _| a.borrow_mut().push(format!("align:{v}"))),
            )
            .child(
                ChoiceCardGroup::new("fuse")
                    .options(fusion())
                    .columns(2)
                    .selected("pyramid")
                    .on_change(move |v, _, _| b.borrow_mut().push(format!("fuse:{v}"))),
            )
            .into_any_element()
    });
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        for (value, label, on) in [
            ("auto", "Automatic", true),
            ("scale", "Scale and shift", false),
            ("none", "None", false),
        ] {
            let row = window.find(card("align", value));
            assert_eq!(row.checked(), Some(on), "align {value}");
            assert_eq!(row.label(), Some(label));
        }
        for (value, on) in [("depth", false), ("pyramid", true)] {
            assert_eq!(
                window.find(card("fuse", value)).checked(),
                Some(on),
                "fuse {value}"
            );
        }
        // Descriptions are drawn; only the default option carries "Default".
        assert_eq!(
            window.find(part("align", "scale", "description")).label(),
            Some("Corrects zoom between frames.")
        );
        assert_eq!(
            window.find(part("align", "auto", "default")).label(),
            Some("Default")
        );
        assert!(window.try_find(part("align", "scale", "default")).is_none());
        assert_eq!(
            window.find(part("fuse", "depth", "default")).label(),
            Some("Default")
        );
        // Rows stack vertically; cards sit side by side in equal columns.
        let (first, second) = (
            window.find(card("align", "auto")),
            window.find(card("align", "scale")),
        );
        assert!(second.bounds().origin.y > first.bounds().origin.y);
        let (left, right) = (
            window.find(card("fuse", "depth")),
            window.find(card("fuse", "pyramid")),
        );
        assert_eq!(left.bounds().origin.y, right.bounds().origin.y);
        assert!(right.bounds().origin.x > left.bounds().origin.x);
        assert_eq!(left.bounds().size.width, right.bounds().size.width);

        window.click(card("align", "auto"), cx); // chosen: nothing
        window.click(card("align", "none"), cx);
        window.click(card("fuse", "pyramid"), cx); // chosen: nothing
        window.click(card("fuse", "depth"), cx);
    })
    .unwrap();
    assert_eq!(
        *emitted.borrow(),
        vec!["align:none".to_string(), "fuse:depth".to_string()]
    );
}
