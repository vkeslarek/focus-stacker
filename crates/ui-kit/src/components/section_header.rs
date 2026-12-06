//! `SectionHeader`: the header of a list section with its six states.

use std::rc::Rc;

use gpui_kit::base::ObservedElement;
use gpui_kit::{
    AnyElement, App, ClickEvent, Div, ElementId, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, RenderOnce, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, div, px,
};

use crate::components::{Checkbox, Tag, TagSize};
use crate::icon::{Icon, IconName};
use crate::theme::{MONO_FAMILY, Palette, Tokens, Tone};

/// How much of a header's checkbox and actions stay visible while the section
/// is locked.
pub const LOCKED_OPACITY: f32 = 0.35;

/// The surface of a header: the fill, the line and whether the line is dashed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeaderSurface {
    /// The fill.
    pub background: Hsla,
    /// The border.
    pub line: Hsla,
    /// A dashed border marks a drop target.
    pub dashed: bool,
}

impl HeaderSurface {
    /// The surface of a header in `palette`: the panel with a soft line, or the
    /// accent wash with a dashed accent line while it is a drop target.
    pub fn of(drop_target: bool, palette: &Palette) -> Self {
        if drop_target {
            Self {
                background: palette.accent_soft,
                line: palette.accent_line,
                dashed: true,
            }
        } else {
            Self {
                background: palette.panel,
                line: palette.line_soft,
                dashed: false,
            }
        }
    }
}

/// The callback of the section check box: it receives the next checked value.
type CheckHandler = Rc<dyn Fn(bool, &ClickEvent, &mut Window, &mut App)>;

/// The header of a list section.
///
/// Props: element ID, title, count text, an optional mono meta, an optional
/// status chip (label and tone), an optional locked note (a lock and a text),
/// an optional drop hint (which also turns the header into a drop target),
/// `checked`, `locked` (the checkbox and the actions are dimmed and the
/// checkbox ignores clicks), trailing actions and a handler that receives the
/// next value of the checkbox. IDs: `(id, "checkbox")` labelled
/// "Select `<title>`", `(id, "title")`, `(id, "count")`, `(id, "meta")`,
/// `(id, "chip")`, `(id, "note")`, `(id, "drop-hint")`.
#[derive(IntoElement)]
pub struct SectionHeader {
    id: ElementId,
    title: SharedString,
    count: SharedString,
    details: Option<SharedString>,
    chip: Option<(SharedString, Tone)>,
    note: Option<SharedString>,
    drop_hint: Option<SharedString>,
    checked: bool,
    locked: bool,
    actions: Vec<AnyElement>,
    on_check: Option<CheckHandler>,
}

impl SectionHeader {
    /// A header with a title and a count.
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        count: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            count: count.into(),
            details: None,
            chip: None,
            note: None,
            drop_hint: None,
            checked: false,
            locked: false,
            actions: Vec::new(),
            on_check: None,
        }
    }

    /// Adds a mono meta text after the count.
    pub fn details(mut self, details: impl Into<SharedString>) -> Self {
        self.details = Some(details.into());
        self
    }

    /// Adds a status chip.
    pub fn chip(mut self, label: impl Into<SharedString>, tone: Tone) -> Self {
        self.chip = Some((label.into(), tone));
        self
    }

    /// Adds a note with a lock icon.
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// Makes the header a drop target that shows `hint`.
    pub fn drop_hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.drop_hint = Some(hint.into());
        self
    }

    /// Sets the checkbox.
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// Locks the header.
    pub fn locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }

    /// Adds a trailing action.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }

    /// Calls `handler` with the next value when the user flips the checkbox.
    pub fn on_check(
        mut self,
        handler: impl Fn(bool, &ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_check = Some(Rc::new(handler));
        self
    }
}

impl SectionHeader {
    /// The ID of the part `name` of this header.
    fn part(&self, name: &'static str) -> ElementId {
        (self.id.clone(), name).into()
    }

    /// A one-line text cell with the ID `(id, name)`; its text is its accessibility label.
    fn text(&self, name: &'static str, value: SharedString) -> ObservedElement<Stateful<Div>> {
        div()
            .id(self.part(name))
            .test_support()
            .aria_label(value.clone())
            .whitespace_nowrap()
            .child(value)
    }

    /// The select checkbox; it reports a change to the check handler.
    fn select_checkbox(&mut self) -> Checkbox {
        let mut checkbox = Checkbox::new(self.part("checkbox"))
            .checked(self.checked)
            .accessibility_label(format!("Select {}", self.title))
            .disabled(self.locked);
        if let Some(handler) = self.on_check.take() {
            checkbox =
                checkbox.on_change(move |next, event, window, cx| handler(next, event, window, cx));
        }
        checkbox
    }

    /// Adds the meta text, the chip and the lock note, each only when it is set.
    fn with_details(
        &mut self,
        mut row: ObservedElement<Stateful<Div>>,
        palette: &Palette,
    ) -> ObservedElement<Stateful<Div>> {
        if let Some(detail_text) = self.details.take() {
            row = row.child(
                self.text("meta", detail_text)
                    .font_family(MONO_FAMILY)
                    .text_size(px(11.0))
                    .text_color(palette.text_tertiary),
            );
        }
        if let Some((label, tone)) = self.chip.take() {
            row = row.child(
                Tag::new(label)
                    .tone(tone)
                    .dot(true)
                    .size(TagSize::Medium)
                    .id(self.part("chip")),
            );
        }
        if let Some(note) = self.note.take() {
            row = row.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .text_color(palette.text_secondary)
                    .child(
                        Icon::new(IconName::Lock)
                            .size(px(14.0))
                            .color(palette.text_secondary),
                    )
                    .child(self.text("note", note).text_size(px(12.0))),
            );
        }
        row
    }
}

impl RenderOnce for SectionHeader {
    fn render(mut self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Tokens::active(cx);
        let palette = tokens.palette;
        let surface = HeaderSurface::of(self.drop_hint.is_some(), &palette);
        let checkbox = self.select_checkbox();
        let mut row = div()
            .id(self.id.clone())
            .test_support()
            .flex()
            .items_center()
            .gap(px(12.0))
            .min_h(px(44.0))
            .px(px(10.0))
            .rounded(tokens.radius.large)
            .border_1()
            .border_color(surface.line)
            .bg(surface.background)
            .child(checkbox)
            .child(
                self.text("title", self.title.clone())
                    .text_size(px(14.0))
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(
                self.text("count", self.count.clone())
                    .text_size(px(12.0))
                    .text_color(palette.text_secondary),
            );
        row = self.with_details(row, &palette);
        row = row.child(div().flex_1());
        if surface.dashed {
            row = row.border_dashed();
        }
        if let Some(hint) = self.drop_hint.take() {
            row = row.child(
                self.text("drop-hint", hint)
                    .text_size(px(12.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(palette.accent),
            );
        }
        let actions = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .children(self.actions);
        row.child(if self.locked {
            actions.opacity(LOCKED_OPACITY)
        } else {
            actions
        })
    }
}
