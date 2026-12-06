//! `ReviewRow` and `Disclosure`: a list row with a verdict and a toggle, and
//! the collapsible section that holds such rows.

use std::rc::Rc;

use gpui_kit::base::Button as BaseButton;
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, FontWeight, Hsla, ImageSource, InteractiveElement as _,
    IntoElement, ObjectFit, ParentElement as _, RenderOnce, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, TestSupportExt as _, Window,
    div, img, px,
};

use crate::components::{Switch, Tag, TagSize, Text, TextStyle};
use crate::icon::{Icon, IconName};
use crate::theme::{MONO_FAMILY, Palette, Tokens, Tone};

/// The colour of a review row's toggle label: the accent when the user has
/// changed the row from its starting value, the secondary text otherwise.
pub fn toggle_label_color(changed: bool, p: &Palette) -> Hsla {
    if changed { p.accent } else { p.text_secondary }
}

type ToggleHandler = Rc<dyn Fn(bool, &ClickEvent, &mut Window, &mut App)>;

/// A list row of an item with a verdict and a toggle.
///
/// Props: element ID, title (mono), subtitle, a badge (label and tone), the
/// reason, an optional warning line with an icon, a mono detail line, the
/// toggle label, `changed` (the label is drawn in the accent), the switch
/// value, `disabled` and an optional thumbnail. IDs: `(id, "title")`,
/// `(id, "subtitle")`, `(id, "badge")`, `(id, "reason")`, `(id, "warning")`,
/// `(id, "detail")`, `(id, "toggle-label")` and the switch `(id, "switch")`,
/// labelled "Use <title>".
#[derive(IntoElement)]
pub struct ReviewRow {
    id: ElementId,
    title: SharedString,
    subtitle: SharedString,
    badge: (SharedString, Tone),
    reason: SharedString,
    warning: Option<SharedString>,
    detail: SharedString,
    toggle_label: SharedString,
    changed: bool,
    on: bool,
    disabled: bool,
    thumbnail: Option<ImageSource>,
    first: bool,
    on_toggle: Option<ToggleHandler>,
}

impl ReviewRow {
    /// A row with a title and a verdict badge.
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        badge: impl Into<SharedString>,
        tone: Tone,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            subtitle: SharedString::default(),
            badge: (badge.into(), tone),
            reason: SharedString::default(),
            warning: None,
            detail: SharedString::default(),
            toggle_label: SharedString::default(),
            changed: false,
            on: false,
            disabled: false,
            thumbnail: None,
            first: false,
            on_toggle: None,
        }
    }

    /// Sets the line under the title.
    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = subtitle.into();
        self
    }

    /// Sets the reason.
    pub fn reason(mut self, reason: impl Into<SharedString>) -> Self {
        self.reason = reason.into();
        self
    }

    /// Adds a warning line under the reason.
    pub fn warning(mut self, warning: impl Into<SharedString>) -> Self {
        self.warning = Some(warning.into());
        self
    }

    /// Sets the mono detail line.
    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = detail.into();
        self
    }

    /// Sets the toggle label and whether it marks a change.
    pub fn toggle_label(mut self, label: impl Into<SharedString>, changed: bool) -> Self {
        self.toggle_label = label.into();
        self.changed = changed;
        self
    }

    /// Sets the switch.
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    /// Disables the switch.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the thumbnail.
    pub fn thumbnail(mut self, image: impl Into<ImageSource>) -> Self {
        self.thumbnail = Some(image.into());
        self
    }

    /// Draws no line above the row (the first of a list).
    pub fn first(mut self, first: bool) -> Self {
        self.first = first;
        self
    }

    /// Calls `handler` with the next value when the user flips the switch.
    pub fn on_toggle(
        mut self,
        handler: impl Fn(bool, &ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_toggle = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for ReviewRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Tokens::active(cx);
        let p = tokens.palette;
        let part = |name: &'static str| -> ElementId { (self.id.clone(), name).into() };
        let thumb = div()
            .w(px(56.0))
            .h(px(37.0))
            .flex_shrink_0()
            .rounded(tokens.radius.xs)
            .overflow_hidden()
            .bg(p.sunken)
            .children(
                self.thumbnail
                    .map(|source| img(source).size_full().object_fit(ObjectFit::Cover)),
            );
        let titles = div()
            .flex()
            .flex_col()
            .w(px(116.0))
            .flex_shrink_0()
            .gap(px(1.0))
            .child(
                div()
                    .id(part("title"))
                    .test_support()
                    .aria_label(self.title.clone())
                    .font_family(MONO_FAMILY)
                    .text_size(px(11.5))
                    .child(self.title.clone()),
            )
            .child(
                div()
                    .id(part("subtitle"))
                    .test_support()
                    .aria_label(self.subtitle.clone())
                    .text_size(px(11.0))
                    .text_color(p.text_tertiary)
                    .child(self.subtitle.clone()),
            );
        let badge = div().w(px(76.0)).flex_shrink_0().child(
            Tag::new(self.badge.0.clone())
                .tone(self.badge.1)
                .size(TagSize::Sm)
                .id(part("badge")),
        );
        let mut why = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(Text::new(TextStyle::Body, self.reason.clone()).id(part("reason")));
        if let Some(warning) = self.warning.clone() {
            why = why.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .text_size(px(11.5))
                    .text_color(p.warning)
                    .child(
                        Icon::new(IconName::AlertTriangle)
                            .size(px(12.0))
                            .color(p.warning),
                    )
                    .child(
                        div()
                            .id(part("warning"))
                            .test_support()
                            .aria_label(warning.clone())
                            .child(warning),
                    ),
            );
        }
        why = why.child(
            div()
                .id(part("detail"))
                .test_support()
                .aria_label(self.detail.clone())
                .font_family(MONO_FAMILY)
                .text_size(px(10.5))
                .text_color(p.text_tertiary)
                .child(self.detail.clone()),
        );
        let mut switch = Switch::new(part("switch"))
            .checked(self.on)
            .accessibility_label(format!("Use {}", self.title))
            .disabled(self.disabled);
        if let Some(handler) = self.on_toggle.filter(|_| !self.disabled) {
            switch =
                switch.on_change(move |next, event, window, cx| handler(next, event, window, cx));
        }
        let toggle = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .id(part("toggle-label"))
                    .test_support()
                    .aria_label(self.toggle_label.clone())
                    .text_size(px(12.0))
                    .text_color(toggle_label_color(self.changed, &p))
                    .child(self.toggle_label.clone()),
            )
            .child(switch);
        let row = div()
            .id(self.id.clone())
            .test_support()
            .flex()
            .items_center()
            .gap(px(12.0))
            .px(px(12.0))
            .py(px(9.0))
            .child(thumb)
            .child(titles)
            .child(badge)
            .child(why)
            .child(toggle);
        if self.first {
            row
        } else {
            row.border_t_1().border_color(p.line_soft)
        }
    }
}

type OpenHandler = Rc<dyn Fn(bool, &ClickEvent, &mut Window, &mut App)>;

/// A collapsible section.
///
/// Props: element ID, label, optional inline content after the label (such as
/// counts), `expanded`, the body, an optional footer and a handler that
/// receives the next value of `expanded`. The header reports its label and
/// `expanded`; the chevron turns a quarter when open. IDs: the header is
/// `id`, the panel `(id, "body")` and the footer `(id, "footer")`; a
/// collapsed section draws neither.
#[derive(IntoElement)]
pub struct Disclosure {
    id: ElementId,
    label: SharedString,
    trailing: Option<AnyElement>,
    expanded: bool,
    body: Option<AnyElement>,
    footer: Option<AnyElement>,
    on_toggle: Option<OpenHandler>,
}

impl Disclosure {
    /// A collapsed section.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            trailing: None,
            expanded: false,
            body: None,
            footer: None,
            on_toggle: None,
        }
    }

    /// Opens or closes the section.
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    /// Adds inline content after the label.
    pub fn trailing(mut self, content: impl IntoElement) -> Self {
        self.trailing = Some(content.into_any_element());
        self
    }

    /// Sets the body.
    pub fn body(mut self, body: impl IntoElement) -> Self {
        self.body = Some(body.into_any_element());
        self
    }

    /// Sets the footer slot.
    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }

    /// Calls `handler` with the next value of `expanded` on a click.
    pub fn on_toggle(
        mut self,
        handler: impl Fn(bool, &ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_toggle = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Disclosure {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Tokens::active(cx);
        let p = tokens.palette;
        let part = |name: &'static str| -> ElementId { (self.id.clone(), name).into() };
        let quarter = if self.expanded {
            std::f32::consts::FRAC_PI_2
        } else {
            0.0
        };
        let mut header = BaseButton::new(self.id.clone())
            .accessibility_label(self.label.clone())
            .aria_expanded(self.expanded)
            .h(px(24.0))
            .pl(px(4.0))
            .pr(px(8.0))
            .rounded(tokens.radius.sm)
            .gap(px(6.0))
            .text_size(px(12.0))
            .font_weight(FontWeight::MEDIUM)
            .when_expanded(self.expanded, p.hover)
            .child(
                Icon::new(IconName::ChevronRight)
                    .size(px(14.0))
                    .color(p.text_secondary)
                    .rotate(quarter),
            )
            .child(self.label.clone())
            .children(self.trailing);
        if let Some(handler) = self.on_toggle {
            let next = !self.expanded;
            header = header.on_click(move |event, window, cx| handler(next, event, window, cx));
        }
        let panel = (self.expanded && self.body.is_some()).then(|| {
            let mut panel = div()
                .id(part("body"))
                .test_support()
                .rounded(tokens.radius.lg)
                .border_1()
                .border_color(p.line_soft)
                .bg(p.raised)
                .overflow_hidden()
                .children(self.body);
            if let Some(footer) = self.footer {
                panel = panel.child(
                    div()
                        .id(part("footer"))
                        .test_support()
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .px(px(12.0))
                        .py(px(10.0))
                        .border_t_1()
                        .border_color(p.line_soft)
                        .bg(p.panel)
                        .child(footer),
                );
            }
            panel
        });
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(8.0))
            .child(header)
            .children(panel.map(|p| div().w_full().child(p)))
    }
}

/// Fills an expanded header with the hover grey.
trait WhenExpanded: Sized {
    fn when_expanded(self, expanded: bool, bg: Hsla) -> Self;
}

impl WhenExpanded for BaseButton {
    fn when_expanded(self, expanded: bool, bg: Hsla) -> Self {
        if expanded { self.bg(bg) } else { self }
    }
}
