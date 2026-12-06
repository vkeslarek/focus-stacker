//! `RadioCardGroup` and `ChoiceCardGroup`: option cards with descriptions.

use std::rc::Rc;

use gpui_kit::base::{Radio, RadioGroup};
use gpui_kit::{
    App, Axis, ElementId, FontWeight, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window, div, hsla, px,
};

use crate::components::{Text, TextStyle};
use crate::theme::{Tokens, Tone};

/// The callback of a choice of cards: it receives the value of the chosen card.
type ChangeHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// One option of a card group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChoiceOption {
    /// The value the group reports when this option is chosen.
    pub value: SharedString,
    /// The option's name; also its accessibility label.
    pub label: SharedString,
    /// A sentence under the name.
    pub description: SharedString,
    /// A small word after the name, such as "Default".
    pub default_label: Option<SharedString>,
}

impl ChoiceOption {
    /// The ID of the part `name` of this option in the group `id`.
    fn part(&self, id: &ElementId, name: &'static str) -> ElementId {
        (ElementId::from((id.clone(), self.value.clone())), name).into()
    }

    /// The name line and the description of a card.
    fn card_text(&self, id: &ElementId, weight: FontWeight, cx: &App) -> impl IntoElement {
        let default = self.default_label.clone().map(|text| {
            Text::new(TextStyle::Caption, text)
                .tone(Tone::Muted)
                .id(self.part(id, "default"))
        });
        div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .min_w_0()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(Tokens::active(cx).text.body.size)
                            .font_weight(weight)
                            .text_color(Tokens::active(cx).palette.text)
                            .child(self.label.clone()),
                    )
                    .children(default),
            )
            .child(
                Text::new(TextStyle::Label, self.description.clone())
                    .tone(Tone::Muted)
                    .id(self.part(id, "description")),
            )
    }

    /// An option with a value, a name and a description.
    pub fn new(
        value: impl Into<SharedString>,
        label: impl Into<SharedString>,
        description: impl Into<SharedString>,
    ) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            description: description.into(),
            default_label: None,
        }
    }

    /// Marks the option with a small word after its name.
    pub fn default_label(mut self, text: impl Into<SharedString>) -> Self {
        self.default_label = Some(text.into());
        self
    }
}

/// Shared props of both groups.
struct Cards {
    id: ElementId,
    options: Vec<ChoiceOption>,
    selected: Option<SharedString>,
    disabled: bool,
    on_change: Option<ChangeHandler>,
}

impl Cards {
    /// The props of a group with this element ID and nothing else yet.
    fn new(id: ElementId) -> Self {
        Self {
            id,
            options: Vec::new(),
            selected: None,
            disabled: false,
            on_change: None,
        }
    }

    /// Adds an option.
    fn option(mut self, option: ChoiceOption) -> Self {
        self.options.push(option);
        self
    }

    /// Adds options.
    fn options(mut self, options: impl IntoIterator<Item = ChoiceOption>) -> Self {
        self.options.extend(options);
        self
    }

    /// Marks the option with this value as selected.
    fn selected(mut self, value: impl Into<SharedString>) -> Self {
        self.selected = Some(value.into());
        self
    }

    /// Disables the group.
    fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Calls `handler` with the value of a newly chosen option.
    fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// One radio per option; `style` shapes the card.
    fn radios(
        &self,
        style: impl Fn(Radio, bool) -> Radio,
        body: impl Fn(&ChoiceOption, bool) -> gpui_kit::AnyElement,
    ) -> Vec<Radio> {
        let size = self.options.len();
        self.options
            .iter()
            .enumerate()
            .map(|(index, option)| {
                let on = self.selected.as_ref() == Some(&option.value);
                let mut radio = Radio::new((self.id.clone(), option.value.clone()))
                    .checked(on)
                    .disabled(self.disabled)
                    .accessibility_label(option.label.clone())
                    .set_position(index + 1, size);
                radio = style(radio, on).child(body(option, on));
                if let Some(handler) = self.on_change.clone() {
                    let value = option.value.clone();
                    radio = radio.on_change(move |_, _, window, cx| handler(&value, window, cx));
                }
                radio
            })
            .collect()
    }
}

/// Vertical option rows with a radio mark, a description and an optional
/// "Default" word.
///
/// Props: element ID, options, selected value, disabled and a change
/// handler. A selected row has an accent soft fill, an accent line and a
/// filled dot. Each row has the ID `(id, value)`, reports `checked` and its
/// label; its description and default word have IDs `((id, value),
/// "description")` and `((id, value), "default")`.
#[derive(IntoElement)]
pub struct RadioCardGroup {
    cards: Cards,
}

impl RadioCardGroup {
    /// A group with no options yet.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            cards: Cards::new(id.into()),
        }
    }

    /// Adds an option.
    pub fn option(self, option: ChoiceOption) -> Self {
        Self {
            cards: self.cards.option(option),
        }
    }

    /// Adds options.
    pub fn options(self, options: impl IntoIterator<Item = ChoiceOption>) -> Self {
        Self {
            cards: self.cards.options(options),
        }
    }

    /// Marks the option with this value as selected.
    pub fn selected(self, value: impl Into<SharedString>) -> Self {
        Self {
            cards: self.cards.selected(value),
        }
    }

    /// Disables the group.
    pub fn disabled(self, disabled: bool) -> Self {
        Self {
            cards: self.cards.disabled(disabled),
        }
    }

    /// Calls `handler` with the value of a newly chosen option; choosing the selected option
    /// emits nothing.
    pub fn on_change(
        self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            cards: self.cards.on_change(handler),
        }
    }
}

impl RenderOnce for RadioCardGroup {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Tokens::active(cx);
        let (palette, radius) = (tokens.palette, tokens.radius.large);
        let clear = hsla(0.0, 0.0, 0.0, 0.0);
        let id = self.cards.id.clone();
        let rows = self.cards.radios(
            |radio, on| {
                radio
                    .w_full()
                    .flex()
                    .items_start()
                    .gap(px(12.0))
                    .px(px(12.0))
                    .py(px(10.0))
                    .rounded(radius)
                    .border_1()
                    .border_color(if on {
                        palette.accent_line
                    } else {
                        palette.line_soft
                    })
                    .bg(if on { palette.accent_soft } else { clear })
            },
            |option, on| {
                let ring = [palette.text_tertiary, palette.accent][usize::from(on)];
                div()
                    .flex()
                    .items_start()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex_shrink_0()
                            .mt(px(1.0))
                            .size(px(16.0))
                            .rounded(px(8.0))
                            .border_2()
                            .border_color(ring)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(div().size(px(8.0)).rounded(px(4.0)).bg(if on {
                                palette.accent
                            } else {
                                clear
                            })),
                    )
                    .child(option.card_text(&id, FontWeight::MEDIUM, cx))
                    .into_any_element()
            },
        );
        RadioGroup::new(self.cards.id)
            .axis(Axis::Vertical)
            .flex()
            .flex_col()
            .gap(px(6.0))
            .children(rows)
    }
}

/// A grid of option cards with a name, a description and an optional "Default"
/// word.
///
/// Props: element ID, options, columns (2 by default), selected value,
/// disabled and a change handler. A selected card has a 1.5 px accent border
/// and an accent soft fill. IDs and reported state are those of
/// [`RadioCardGroup`].
#[derive(IntoElement)]
pub struct ChoiceCardGroup {
    cards: Cards,
    columns: u16,
}

impl ChoiceCardGroup {
    /// A two-column group with no options yet.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            cards: Cards::new(id.into()),
            columns: 2,
        }
    }

    /// Sets the number of columns.
    pub fn columns(mut self, columns: u16) -> Self {
        self.columns = columns.max(1);
        self
    }

    /// Adds an option.
    pub fn option(self, option: ChoiceOption) -> Self {
        Self {
            cards: self.cards.option(option),
            ..self
        }
    }

    /// Adds options.
    pub fn options(self, options: impl IntoIterator<Item = ChoiceOption>) -> Self {
        Self {
            cards: self.cards.options(options),
            ..self
        }
    }

    /// Marks the option with this value as selected.
    pub fn selected(self, value: impl Into<SharedString>) -> Self {
        Self {
            cards: self.cards.selected(value),
            ..self
        }
    }

    /// Disables the group.
    pub fn disabled(self, disabled: bool) -> Self {
        Self {
            cards: self.cards.disabled(disabled),
            ..self
        }
    }

    /// Calls `handler` with the value of a newly chosen option; choosing the selected option
    /// emits nothing.
    pub fn on_change(
        self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            cards: self.cards.on_change(handler),
            ..self
        }
    }
}

impl RenderOnce for ChoiceCardGroup {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = Tokens::active(cx);
        let (palette, radius) = (tokens.palette, tokens.radius.large);
        let id = self.cards.id.clone();
        let cards = self.cards.radios(
            |radio, on| {
                radio
                    .min_w_0()
                    .p(px(12.0))
                    .rounded(radius)
                    .border(px(1.5))
                    .border_color(if on {
                        palette.accent
                    } else {
                        palette.line_soft
                    })
                    .bg(if on {
                        palette.accent_soft
                    } else {
                        palette.raised
                    })
            },
            |option, _| {
                // The name of a card is semibold, unlike a row's.
                option
                    .card_text(&id, FontWeight::SEMIBOLD, cx)
                    .into_any_element()
            },
        );
        RadioGroup::new(self.cards.id)
            .axis(Axis::Horizontal)
            .grid()
            .grid_cols(self.columns)
            .gap(px(8.0))
            .children(cards)
    }
}
