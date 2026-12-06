//! `Stepper` and `PhaseTrack`: numbered steps and the compact phase track.

use gpui_kit::base::ObservedElement;
use gpui_kit::{
    AnyElement, App, Div, ElementId, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, SharedString, Stateful, StatefulInteractiveElement as _,
    Styled as _, TestSupportExt as _, Window, div, px,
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
    pub background: Hsla,
    /// The number, check, cross or inner dot.
    pub foreground: Hsla,
    /// The ring.
    pub line: Hsla,
}

impl StepState {
    /// The colours of a stepper dot in this state.
    pub fn colors(self, palette: &Palette) -> DotColors {
        match self {
            StepState::Done => DotColors {
                background: palette.accent_fill,
                foreground: palette.on_fill,
                line: palette.accent_fill,
            },
            StepState::Current => DotColors {
                background: palette.accent_soft,
                foreground: palette.accent,
                line: palette.accent,
            },
            StepState::Upcoming => DotColors {
                background: gpui_kit::transparent_black(),
                foreground: palette.text_tertiary,
                line: palette.line,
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

impl Stepper {
    /// The line between step `index - 1` and step `index`; it is filled once `index` is reached.
    fn separator(&self, index: usize, palette: &Palette) -> Div {
        let reached = index <= self.current;
        div()
            .w(px(44.0))
            .h(px(2.0))
            .rounded(px(1.0))
            .bg(if reached {
                palette.accent_fill
            } else {
                palette.line
            })
    }

    /// The numbered circle of step `index`; a finished step shows a check instead.
    fn dot(
        &self,
        index: usize,
        state: StepState,
        colors: &DotColors,
    ) -> ObservedElement<Stateful<Div>> {
        div()
            .id((self.id.clone(), format!("dot-{index}")))
            .test_support()
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .size(px(24.0))
            .rounded(px(12.0))
            .border_1()
            .bg(colors.background)
            .border_color(colors.line)
            .text_color(colors.foreground)
            .text_size(px(12.0))
            .font_weight(FontWeight::SEMIBOLD)
            .child(match state {
                StepState::Done => Icon::new(IconName::Check)
                    .size(px(12.0))
                    .color(colors.foreground)
                    .into_any_element(),
                _ => (index + 1).to_string().into_any_element(),
            })
    }

    /// The cell of step `index`: its circle and its label.
    fn step_cell(
        &self,
        index: usize,
        label: &SharedString,
        palette: &Palette,
    ) -> ObservedElement<Stateful<Div>> {
        let state = self.state_of(index);
        let colors = state.colors(palette);
        let label_color = if index <= self.current {
            palette.text
        } else {
            palette.text_tertiary
        };
        div()
            .id((self.id.clone(), format!("step-{index}")))
            .test_support()
            .aria_label(label.clone())
            .aria_selected(state == StepState::Current)
            .aria_value(state.name())
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(self.dot(index, state, &colors))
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
            )
    }
}

impl RenderOnce for Stepper {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Tokens::active(cx).palette;
        let mut row = div().flex().items_center().gap(px(10.0));
        for (index, label) in self.steps.iter().enumerate() {
            if index > 0 {
                row = row.child(self.separator(index, &palette));
            }
            row = row.child(self.step_cell(index, label, &palette));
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
    pub fn colors(self, palette: &Palette) -> DotColors {
        match self {
            PhaseState::Pending => DotColors {
                background: gpui_kit::transparent_black(),
                foreground: palette.text_tertiary,
                line: palette.line,
            },
            PhaseState::Current => DotColors {
                background: palette.accent_soft,
                foreground: palette.accent,
                line: palette.accent,
            },
            PhaseState::Done => DotColors {
                background: palette.success_soft,
                foreground: palette.success,
                line: palette.success,
            },
            PhaseState::Failed => DotColors {
                background: palette.danger_soft,
                foreground: palette.danger,
                line: palette.danger,
            },
        }
    }

    /// The label's colour.
    pub fn label_color(self, palette: &Palette) -> Hsla {
        match self {
            PhaseState::Pending => palette.text_tertiary,
            PhaseState::Current => palette.text,
            PhaseState::Done => palette.text_secondary,
            PhaseState::Failed => palette.danger,
        }
    }
}

/// A compact horizontal track of phases: 14 px dots joined by 14 px lines.
///
/// Props: element ID and the phases, each a label and a state. Phase `i` has
/// the ID `(id, "phase-i")` and reports its label and its state name as
/// value; its dot has the ID `(id, "dot-i")`. A separator is drawn in the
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
            phases: phases
                .into_iter()
                .map(|(label, state)| (label.into(), state))
                .collect(),
        }
    }
}

impl PhaseTrack {
    /// The line before phase `index`; it is darker once the phase before it is done.
    fn separator(&self, index: usize, palette: &Palette) -> Div {
        let after_done = self.phases[index - 1].1 == PhaseState::Done;
        div().w(px(14.0)).h(px(1.5)).bg(if after_done {
            palette.text_tertiary
        } else {
            palette.line
        })
    }

    /// The small circle of phase `index` with the mark of its state inside.
    fn dot(
        &self,
        index: usize,
        state: &PhaseState,
        colors: &DotColors,
    ) -> ObservedElement<Stateful<Div>> {
        div()
            .id((self.id.clone(), format!("dot-{index}")))
            .test_support()
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .size(px(14.0))
            .rounded(px(7.0))
            .border_1()
            .bg(colors.background)
            .border_color(colors.line)
            .children(state.mark(colors))
    }

    /// The cell of phase `index`: its circle and its label.
    fn phase_cell(
        &self,
        index: usize,
        label: &SharedString,
        state: &PhaseState,
        palette: &Palette,
    ) -> ObservedElement<Stateful<Div>> {
        let colors = state.colors(palette);
        div()
            .id((self.id.clone(), format!("phase-{index}")))
            .test_support()
            .aria_label(label.clone())
            .aria_value(state.name())
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(self.dot(index, state, &colors))
            .child(
                div()
                    .text_size(px(11.5))
                    .font_weight(match state {
                        PhaseState::Current | PhaseState::Failed => FontWeight::SEMIBOLD,
                        _ => FontWeight::MEDIUM,
                    })
                    .text_color(state.label_color(palette))
                    .whitespace_nowrap()
                    .child(label.clone()),
            )
    }
}

impl PhaseState {
    /// The mark inside a phase's circle: a check, a cross, a dot, or nothing while pending.
    fn mark(&self, colors: &DotColors) -> Option<AnyElement> {
        match self {
            PhaseState::Done => Some(
                Icon::new(IconName::Check)
                    .size(px(8.0))
                    .color(colors.foreground)
                    .into_any_element(),
            ),
            PhaseState::Failed => Some(
                Icon::new(IconName::Close)
                    .size(px(8.0))
                    .color(colors.foreground)
                    .into_any_element(),
            ),
            PhaseState::Current => Some(
                div()
                    .size(px(6.0))
                    .rounded(px(3.0))
                    .bg(colors.foreground)
                    .into_any_element(),
            ),
            PhaseState::Pending => None,
        }
    }
}

impl RenderOnce for PhaseTrack {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = Tokens::active(cx).palette;
        let mut row = div().flex().items_center().gap(px(6.0));
        for (index, (label, state)) in self.phases.iter().enumerate() {
            if index > 0 {
                row = row.child(self.separator(index, &palette));
            }
            row = row.child(self.phase_cell(index, label, state, &palette));
        }
        row.id(self.id)
    }
}
