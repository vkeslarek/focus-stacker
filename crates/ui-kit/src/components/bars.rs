//! `Breadcrumb`, `Toolbar`, `StatusBar` and `Divider`: the bars at the top
//! and bottom of a window.

use std::rc::Rc;

use gpui_kit::base::Button as BaseButton;
use gpui_kit::{
    AnyElement, App, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _,
    Styled as _, TestSupportExt as _, Window, div, px,
};

use crate::icon::{Icon, IconName};
use crate::theme::Tokens;

/// A 1 px separator.
///
/// A vertical divider is `length` high (20 px by default); a horizontal one
/// fills the width of its parent.
#[derive(IntoElement)]
pub struct Divider {
    vertical: bool,
    length: Pixels,
}

impl Divider {
    /// A vertical divider of 20 px.
    pub fn vertical() -> Self {
        Self {
            vertical: true,
            length: px(20.0),
        }
    }

    /// A horizontal divider that fills the width.
    pub fn horizontal() -> Self {
        Self {
            vertical: false,
            length: px(1.0),
        }
    }

    /// Sets the length of a vertical divider.
    pub fn length(mut self, length: Pixels) -> Self {
        self.length = length;
        self
    }
}

impl RenderOnce for Divider {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let line = Tokens::active(cx).palette.line;
        if self.vertical {
            div().flex_shrink_0().w(px(1.0)).h(self.length).bg(line)
        } else {
            div().w_full().h(px(1.0)).bg(line)
        }
    }
}

/// The callback of a bar that navigates: it receives the index of the chosen step.
type NavigateHandler = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// The path of the current location.
///
/// Props: element ID, the crumbs (the last is the current one) and a handler
/// that receives the index of a crumb the user clicks. The crumbs never
/// shrink: the row clips on its right edge instead. IDs: `(id, "crumb-i")` for
/// each crumb before the last, and `(id, "current")` for the last.
#[derive(IntoElement)]
pub struct Breadcrumb {
    id: ElementId,
    crumbs: Vec<SharedString>,
    on_navigate: Option<NavigateHandler>,
}

impl Breadcrumb {
    /// A path over `crumbs`.
    pub fn new(
        id: impl Into<ElementId>,
        crumbs: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            id: id.into(),
            crumbs: crumbs.into_iter().map(Into::into).collect(),
            on_navigate: None,
        }
    }

    /// Calls `handler` with the index of a clicked crumb.
    pub fn on_navigate(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_navigate = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Breadcrumb {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Tokens::active(cx);
        let palette = tokens.palette;
        let last = self.crumbs.len().saturating_sub(1);
        let mut row = div().flex().items_center().gap(px(2.0)).min_w_0();
        for (position, label) in self.crumbs.iter().enumerate() {
            if position == last {
                row = row.child(
                    div()
                        .id((self.id.clone(), "current"))
                        .test_support()
                        .aria_label(label.clone())
                        .flex_shrink_0()
                        .px(px(6.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(palette.text)
                        .whitespace_nowrap()
                        .child(label.clone()),
                );
                continue;
            }
            let mut crumb = BaseButton::new((self.id.clone(), format!("crumb-{i}", i = position)))
                .accessibility_label(label.clone())
                .flex_shrink_0()
                .h(px(28.0))
                .px(px(6.0))
                .rounded(tokens.radius.small)
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(palette.text_secondary)
                .whitespace_nowrap()
                .hover(|style| style.bg(palette.hover))
                .child(label.clone());
            if let Some(handler) = self.on_navigate.clone() {
                crumb = crumb.on_click(move |_, window, cx| handler(position, window, cx));
            }
            row = row.child(crumb).child(
                div().flex_shrink_0().child(
                    Icon::new(IconName::ChevronRight)
                        .size(px(14.0))
                        .color(palette.text_tertiary),
                ),
            );
        }
        div().id(self.id).overflow_hidden().min_w_0().child(row)
    }
}

/// The top application bar, 52 px high.
///
/// Props: element ID and three slots: leading and trailing keep their size,
/// the centre takes the rest and clips first when the window is narrow.
/// IDs: the bar is `id`, the slots `(id, "leading")`, `(id, "center")` and
/// `(id, "trailing")`.
#[derive(IntoElement)]
pub struct Toolbar {
    id: ElementId,
    leading: Vec<AnyElement>,
    center: Option<AnyElement>,
    trailing: Vec<AnyElement>,
}

impl Toolbar {
    /// An empty bar.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            leading: Vec::new(),
            center: None,
            trailing: Vec::new(),
        }
    }

    /// Adds an element to the leading slot.
    pub fn leading(mut self, element: impl IntoElement) -> Self {
        self.leading.push(element.into_any_element());
        self
    }

    /// Sets the centre slot.
    pub fn center(mut self, element: impl IntoElement) -> Self {
        self.center = Some(element.into_any_element());
        self
    }

    /// Adds an element to the trailing slot.
    pub fn trailing(mut self, element: impl IntoElement) -> Self {
        self.trailing.push(element.into_any_element());
        self
    }
}

impl RenderOnce for Toolbar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Tokens::active(cx).palette;
        let part = |name: &'static str| -> ElementId { (self.id.clone(), name).into() };
        let side = |name: &'static str, items: Vec<AnyElement>| {
            div()
                .id(part(name))
                .test_support()
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap(px(8.0))
                .children(items)
        };
        div()
            .id(self.id.clone())
            .test_support()
            .flex()
            .items_center()
            .gap(px(8.0))
            .flex_shrink_0()
            .w_full()
            .h(px(52.0))
            .px(px(12.0))
            .bg(palette.panel)
            .border_b_1()
            .border_color(palette.line)
            .child(side("leading", self.leading))
            .child(
                div()
                    .id(part("center"))
                    .test_support()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .children(self.center),
            )
            .child(side("trailing", self.trailing))
    }
}

/// The bottom bar, 28 px high.
///
/// Props: element ID, a left slot and a right slot. IDs: the bar is `id`,
/// the slots `(id, "left")` and `(id, "right")`.
#[derive(IntoElement)]
pub struct StatusBar {
    id: ElementId,
    left: Vec<AnyElement>,
    right: Vec<AnyElement>,
}

impl StatusBar {
    /// An empty bar.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            left: Vec::new(),
            right: Vec::new(),
        }
    }

    /// Adds an element to the left slot.
    pub fn left(mut self, element: impl IntoElement) -> Self {
        self.left.push(element.into_any_element());
        self
    }

    /// Adds an element to the right slot.
    pub fn right(mut self, element: impl IntoElement) -> Self {
        self.right.push(element.into_any_element());
        self
    }
}

impl RenderOnce for StatusBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Tokens::active(cx).palette;
        let part = |name: &'static str| -> ElementId { (self.id.clone(), name).into() };
        let side = |name: &'static str, items: Vec<AnyElement>| {
            div()
                .id(part(name))
                .test_support()
                .flex()
                .items_center()
                .gap(px(16.0))
                .children(items)
        };
        div()
            .id(self.id.clone())
            .test_support()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(16.0))
            .flex_shrink_0()
            .w_full()
            .h(px(28.0))
            .px(px(14.0))
            .bg(palette.panel)
            .border_t_1()
            .border_color(palette.line)
            .text_size(px(11.5))
            .text_color(palette.text_tertiary)
            .child(side("left", self.left))
            .child(side("right", self.right))
    }
}
