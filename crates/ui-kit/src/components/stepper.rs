//! `Stepper` and `PhaseTrack`: numbered steps and the compact phase track.

use gpui_kit::{
    App, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _,
    Window, div, px,
};

use crate::icon::{Icon, IconName};
use crate::theme::{Palette, Tokens};

/// The three states of a [`Stepper`] step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepState {
    /// Finished: a check on an accent fill.
    Done,
    /// The step in progress: accent wash and ring, bold label.
    Current,
    /// Not reached yet: its number on a grey ring.
    Upcoming,
}

impl StepState {
    /// The name the step reports as its accessibility value.
    pub fn name(self) -> &'static str {
        match self {
            StepState::Done => "done",
            StepState::Current => "current",
            StepState::Upcoming => "upcoming",
        }
    }
}

/// The fill, ink and ring of a step or phase dot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DotColors {
    /// The dot's fill.
    pub bg: Hsla,
    /// The number, check, cross or inner dot.
    pub fg: Hsla,
    /// The ring.
    pub line: Hsla,
}

impl StepState {
    /// The colours of a stepper dot in this state.
    pub fn colors(self, p: &Palette) -> DotColors {
        match self {
            StepState::Done => DotColors {
                bg: p.accent_fill,
                fg: p.on_fill,
                line: p.accent_fill,
            },
            StepState::Current => DotColors {
                bg: p.accent_soft,
                fg: p.accent,
                line: p.accent,
            },
            StepState::Upcoming => DotColors {
                bg: gpui_kit::transparent_black(),
                fg: p.text_tertiary,
                line: p.line,
            },
        }
    }
}

/// A numbered stepper.
///
/// Props: element ID, the step labels, the current step and the set of done
/// steps (a step is done when it is in the set, current when it is the current
/// one and not done, upcoming otherwise). Step `i` has the ID `(id, "step-i")`
/// and reports its label, `selected` when current and its state name as value;
/// its dot has the ID `(id, "dot-i")`.
#[derive(IntoElement)]
pub struct Stepper {
    id: ElementId,
    steps: Vec<SharedString>,
    current: usize,
    done: Vec<usize>,
}

impl Stepper {
    /// A stepper over `steps`, at the first step with none done.
    pub fn new(
        id: impl Into<ElementId>,
        steps: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            id: id.into(),
            steps: steps.into_iter().map(Into::into).collect(),
            current: 0,
            done: Vec::new(),
        }
    }

    /// Sets the current step.
    pub fn current(mut self, current: usize) -> Self {
        self.current = current;
        self
    }

    /// Sets the done steps.
    pub fn done(mut self, done: impl IntoIterator<Item = usize>) -> Self {
        self.done = done.into_iter().collect();
        self
    }

    /// The state of step `index`.
    pub fn state_of(&self, index: usize) -> StepState {
        if self.done.contains(&index) {
            StepState::Done
        } else if index == self.current {
            StepState::Current
        } else {
            StepState::Upcoming
        }
    }
}

impl RenderOnce for Stepper {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = Tokens::active(cx).palette;
        let mut row = div().flex().items_center().gap(px(10.0));
        for (i, label) in self.steps.iter().enumerate() {
            let state = self.state_of(i);
            let colors = state.colors(&p);
            if i > 0 {
                let reached = i <= self.current;
                row = row.child(
                    div()
                        .w(px(44.0))
                        .h(px(2.0))
                        .rounded(px(1.0))
                        .bg(if reached { p.accent_fill } else { p.line }),
                );
            }
            let dot = div()
                .id((self.id.clone(), format!("dot-{i}")))
                .test_support()
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .size(px(24.0))
                .rounded(px(12.0))
                .border_1()
                .bg(colors.bg)
                .border_color(colors.line)
                .text_color(colors.fg)
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD)
                .child(match state {
                    StepState::Done => Icon::new(IconName::Check)
                        .size(px(12.0))
                        .color(colors.fg)
                        .into_any_element(),
                    _ => (i + 1).to_string().into_any_element(),
                });
            let label_color = if i <= self.current {
                p.text
            } else {
                p.text_tertiary
            };
            row = row.child(
                div()
                    .id((self.id.clone(), format!("step-{i}")))
                    .test_support()
                    .aria_label(label.clone())
                    .aria_selected(state == StepState::Current)
                    .aria_value(state.name())
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(dot)
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(if state == StepState::Current {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .text_color(label_color)
                            .whitespace_nowrap()
                            .child(label.clone()),
                    ),
            );
        }
        row.id(self.id)
    }
}

/// The four states of a [`PhaseTrack`] phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhaseState {
    /// Not started: an empty grey ring.
    Pending,
    /// Running: accent ring with a dot.
    Current,
    /// Finished: success ring with a check.
    Done,
    /// Failed: danger ring with a cross.
    Failed,
}

impl PhaseState {
    /// The name the phase reports as its accessibility value.
    pub fn name(self) -> &'static str {
        match self {
            PhaseState::Pending => "pending",
            PhaseState::Current => "current",
            PhaseState::Done => "done",
            PhaseState::Failed => "failed",
        }
    }

    /// The colours of a track dot in this state.
    pub fn colors(self, p: &Palette) -> DotColors {
        match self {
            PhaseState::Pending => DotColors {
                bg: gpui_kit::transparent_black(),
                fg: p.text_tertiary,
                line: p.line,
            },
            PhaseState::Current => DotColors {
                bg: p.accent_soft,
                fg: p.accent,
                line: p.accent,
            },
            PhaseState::Done => DotColors {
                bg: p.success_soft,
                fg: p.success,
                line: p.success,
            },
            PhaseState::Failed => DotColors {
                bg: p.danger_soft,
                fg: p.danger,
                line: p.danger,
            },
        }
    }

    /// The label's colour.
    pub fn label_color(self, p: &Palette) -> Hsla {
        match self {
            PhaseState::Pending => p.text_tertiary,
            PhaseState::Current => p.text,
            PhaseState::Done => p.text_secondary,
            PhaseState::Failed => p.danger,
        }
    }
}

/// A compact horizontal track of phases: 14 px dots joined by 14 px lines.
///
/// Props: element ID and the phases, each a label and a state. Phase `i` has
/// the ID `(id, "phase-i")` and reports its label and its state name as
/// value; its dot has the ID `(id, "dot-i")`. A connector is drawn in the
/// strong grey when the phase before it is done.
#[derive(IntoElement)]
pub struct PhaseTrack {
    id: ElementId,
    phases: Vec<(SharedString, PhaseState)>,
}

impl PhaseTrack {
    /// A track over `phases`.
    pub fn new(
        id: impl Into<ElementId>,
        phases: impl IntoIterator<Item = (impl Into<SharedString>, PhaseState)>,
    ) -> Self {
        Self {
            id: id.into(),
            phases: phases.into_iter().map(|(l, s)| (l.into(), s)).collect(),
        }
    }
}

impl RenderOnce for PhaseTrack {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = Tokens::active(cx).palette;
        let mut row = div().flex().items_center().gap(px(6.0));
        for (i, (label, state)) in self.phases.iter().enumerate() {
            if i > 0 {
                let after_done = self.phases[i - 1].1 == PhaseState::Done;
                row = row.child(div().w(px(14.0)).h(px(1.5)).bg(if after_done {
                    p.text_tertiary
                } else {
                    p.line
                }));
            }
            let colors = state.colors(&p);
            let mark = match state {
                PhaseState::Done => Some(
                    Icon::new(IconName::Check)
                        .size(px(8.0))
                        .color(colors.fg)
                        .into_any_element(),
                ),
                PhaseState::Failed => Some(
                    Icon::new(IconName::Close)
                        .size(px(8.0))
                        .color(colors.fg)
                        .into_any_element(),
                ),
                PhaseState::Current => Some(
                    div()
                        .size(px(6.0))
                        .rounded(px(3.0))
                        .bg(colors.fg)
                        .into_any_element(),
                ),
                PhaseState::Pending => None,
            };
            let dot = div()
                .id((self.id.clone(), format!("dot-{i}")))
                .test_support()
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .size(px(14.0))
                .rounded(px(7.0))
                .border_1()
                .bg(colors.bg)
                .border_color(colors.line)
                .children(mark);
            row = row.child(
                div()
                    .id((self.id.clone(), format!("phase-{i}")))
                    .test_support()
                    .aria_label(label.clone())
                    .aria_value(state.name())
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(dot)
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(match state {
                                PhaseState::Current | PhaseState::Failed => FontWeight::SEMIBOLD,
                                _ => FontWeight::MEDIUM,
                            })
                            .text_color(state.label_color(&p))
                            .whitespace_nowrap()
                            .child(label.clone()),
                    ),
            );
        }
        row.id(self.id)
    }
}
