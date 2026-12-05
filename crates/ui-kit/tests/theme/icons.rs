//! CMP AC 2: the kit carries every stroke icon the canvas draws.

use gpui_kit::test::{TestSupportExt, TestWindowExt};
use gpui_kit::{
    AppContext, Context, InteractiveElement, IntoElement, ParentElement, Render, Styled,
    TestAppContext, Window, div, px, size,
};
use ui_kit::{Icon, IconName};
use ui_kit_fixtures::ProbeWindow;

/// The icon names of design.md "Component catalogue", in the file stem form.
const CANVAS_ICONS: [&str; 22] = [
    "layers",
    "arrow-up",
    "chevron-right",
    "folder",
    "grid-auto",
    "list-queue",
    "sliders",
    "lock",
    "trash",
    "arrow-down",
    "plus",
    "minus",
    "close",
    "check",
    "alert-circle",
    "alert-triangle",
    "image-off",
    "image-frame",
    "reset",
    "minimize-down",
    "split-arrows",
    "arc",
];

/// A window content that draws every icon of the set in a 24 px cell.
struct Sheet;

impl Render for Sheet {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .children(IconName::ALL.iter().map(|name| {
                div()
                    .id(format!("icon-{}", name.file_stem()))
                    .test_support()
                    .size(px(24.0))
                    .child(Icon::new(*name).size(px(24.0)))
            }))
    }
}

/// The set holds exactly the canvas icons; each is a stroked SVG on the 24 grid, and each is drawn
/// at 24 px.
#[gpui_kit::test]
fn icons_load_every_name(cx: &mut TestAppContext) {
    let stems: Vec<_> = IconName::ALL.iter().map(|name| name.file_stem()).collect();
    assert_eq!(
        stems, CANVAS_ICONS,
        "the set holds exactly the canvas icons"
    );
    for name in IconName::ALL {
        let svg = std::str::from_utf8(name.svg()).expect("SVG is text");
        assert!(svg.trim_start().starts_with("<svg"), "{name:?} is an SVG");
        assert!(
            svg.contains("viewBox=\"0 0 24 24\""),
            "{name:?} is on the 24 grid"
        );
        assert!(
            svg.contains("stroke=\"currentColor\""),
            "{name:?} takes the text colour"
        );
        assert!(svg.trim_end().ends_with("</svg>"), "{name:?} is closed");
    }

    cx.update(gpui_kit::init);
    let (window, _) =
        ProbeWindow::open_window(cx, size(px(400.0), px(200.0)), |_, cx| cx.new(|_| Sheet));
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        for name in IconName::ALL {
            let cell = window.find(format!("icon-{}", name.file_stem()));
            assert!(cell.visible(), "{name:?} is drawn");
            assert_eq!(
                cell.bounds().size,
                size(px(24.0), px(24.0)),
                "{name:?} size"
            );
        }
    })
    .unwrap();
}
