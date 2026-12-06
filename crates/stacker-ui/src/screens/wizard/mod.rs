//! `StackingWizard`: the modal over the core's `WizardView`: header with the
//! title, subtitle, stepper and Close or Minimize; the step in the body; the
//! footer with its message and buttons (SCRW-01..03, Wizard AC 1, 13, 19, 20).

pub mod frames;
pub mod method;
pub mod processing;

pub use frames::FramesStep;
pub use method::MethodStep;
pub use processing::ProcessingStep;

use crate::dispatch::{Dispatch, Images, ToneMap};
use gpui_kit::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, div, px,
};
use stacker_core::api::{
    Command, Emphasis, FooterAction, FooterButton, HeaderAction, MessageKind, MessageView,
    StepState, WizardBody, WizardView,
};
use ui_kit::theme::{Tokens, Tone};
use ui_kit::{
    Button, ButtonVariant, Icon, IconButton, IconName, Modal, Spinner, Stepper, Text, TextStyle,
};

/// The wizard modal. A view the shell holds and feeds with `set_view`, because
/// the Frames and Method steps keep entities. IDs: the modal is
/// `wizard-dialog` (parts per `Modal`), `wizard-title`, `wizard-subtitle`, the
/// stepper `wizard-stepper`, the header button `wizard-header-close` or
/// `wizard-header-minimize`, the message `wizard-message` (`wizard-blocked`
/// when it is an error), and the footer buttons `wizard-back`, `wizard-next`,
/// `wizard-start`, `wizard-minimize`, `wizard-cancel`, `wizard-open-output`
/// and `wizard-close`.
pub struct StackingWizard {
    view: Option<WizardView>,
    frames: Entity<FramesStep>,
    method: Entity<MethodStep>,
    images: Images,
    dispatch: Dispatch,
}

impl StackingWizard {
    /// An empty wizard; `set_view` fills it.
    pub fn new(images: Images, dispatch: Dispatch, cx: &mut Context<Self>) -> Self {
        let (frames_images, frames_dispatch) = (images.clone(), dispatch.clone());
        let method_dispatch = dispatch.clone();
        Self {
            view: None,
            frames: cx.new(|_| FramesStep::new(frames_images, frames_dispatch)),
            method: cx.new(|_| MethodStep::new(method_dispatch)),
            images,
            dispatch,
        }
    }

    /// Shows `view`.
    pub fn set_view(&mut self, view: &WizardView, window: &mut Window, cx: &mut Context<Self>) {
        match &view.body {
            WizardBody::Frames(frames) => {
                self.frames.update(cx, |step, cx| step.set_view(frames, cx))
            }
            WizardBody::Method(method) => self
                .method
                .update(cx, |step, cx| step.set_view(method, window, cx)),
            WizardBody::Processing(_) => {}
        }
        if self.view.as_ref() != Some(view) {
            self.view = Some(view.clone());
            cx.notify();
        }
    }

    /// The command a footer button sends.
    fn command_of(action: FooterAction) -> Command {
        match action {
            FooterAction::Back => Command::Back,
            FooterAction::Next => Command::Next,
            FooterAction::Start => Command::StartStacking,
            FooterAction::Minimize => Command::MinimizeWizard,
            FooterAction::Cancel => Command::CancelBatch,
            FooterAction::OpenOutputFolder => Command::OpenOutputFolder,
            FooterAction::Close => Command::CloseWizard,
        }
    }

    /// The element ID of a footer button.
    fn button_id(action: FooterAction) -> &'static str {
        match action {
            FooterAction::Back => "wizard-back",
            FooterAction::Next => "wizard-next",
            FooterAction::Start => "wizard-start",
            FooterAction::Minimize => "wizard-minimize",
            FooterAction::Cancel => "wizard-cancel",
            FooterAction::OpenOutputFolder => "wizard-open-output",
            FooterAction::Close => "wizard-close",
        }
    }

    /// A footer button that sends its action's command.
    fn footer_button(button: &FooterButton, dispatch: &Dispatch) -> Button {
        let (command, dispatch) = (Self::command_of(button.action), dispatch.clone());
        Button::new(Self::button_id(button.action), button.label.clone())
            .variant(match button.emphasis {
                Emphasis::Primary => ButtonVariant::Primary,
                Emphasis::Normal => ButtonVariant::Secondary,
                Emphasis::Destructive => ButtonVariant::DangerText,
            })
            .disabled(!button.enabled)
            .on_click(move |_, window, cx| dispatch(command.clone(), window, cx))
    }

    /// The footer message: a spinner or an icon, then the text.
    fn message(message: &MessageView, cx: &gpui_kit::App) -> impl IntoElement {
        let palette = Tokens::active(cx).palette;
        let icon = match message.kind {
            MessageKind::Busy => Spinner::new().into_any_element(),
            MessageKind::Information => Icon::new(IconName::AlertCircle)
                .size(px(16.0))
                .color(palette.text_tertiary)
                .into_any_element(),
            MessageKind::Warning | MessageKind::Error => Icon::new(IconName::AlertTriangle)
                .size(px(16.0))
                .color(palette.tone(ToneMap::of(message.tone)))
                .into_any_element(),
        };
        let id = if message.kind == MessageKind::Error {
            "wizard-blocked"
        } else {
            "wizard-message"
        };
        div().flex().items_center().gap(px(8.0)).child(icon).child(
            Text::new(TextStyle::Body, message.text.clone())
                .tone(ToneMap::of(message.tone))
                .id(id),
        )
    }

    /// The stepper over the steps of `view`.
    fn stepper(view: &WizardView) -> Stepper {
        let current = view
            .steps
            .iter()
            .position(|step| step.state == StepState::Current)
            .unwrap_or(0);
        let done: Vec<usize> = view
            .steps
            .iter()
            .enumerate()
            .filter(|(_, step)| step.state == StepState::Done)
            .map(|(position, _)| position)
            .collect();
        Stepper::new(
            "wizard-stepper",
            view.steps.iter().map(|step| step.label.clone()),
        )
        .current(current)
        .done(done)
    }

    /// The header button: Close or Minimize.
    fn header_action(&self, view: &WizardView) -> IconButton {
        let dispatch = self.dispatch.clone();
        match &view.header_action {
            HeaderAction::Close(action) => {
                IconButton::new("wizard-header-close", IconName::Close, action.label.clone())
                    .disabled(!action.enabled)
                    .on_click(move |_, window, cx| dispatch(Command::CloseWizard, window, cx))
            }
            HeaderAction::Minimize(action) => IconButton::new(
                "wizard-header-minimize",
                IconName::MinimizeDown,
                action.label.clone(),
            )
            .disabled(!action.enabled)
            .on_click(move |_, window, cx| dispatch(Command::MinimizeWizard, window, cx)),
        }
    }

    /// The header: title and subtitle, the stepper and the header button.
    fn header(&self, view: &WizardView) -> gpui_kit::Div {
        div()
            .flex()
            .items_center()
            .gap(px(24.0))
            .w_full()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .child(Text::new(TextStyle::ModalTitle, view.title.clone()).id("wizard-title"))
                    .child(
                        Text::new(TextStyle::Caption, view.subtitle.clone())
                            .tone(Tone::Muted)
                            .id("wizard-subtitle"),
                    ),
            )
            .child(Self::stepper(view))
            .child(self.header_action(view))
    }

    /// The body of the current step.
    fn body(&self, view: &WizardView) -> gpui_kit::AnyElement {
        match &view.body {
            WizardBody::Frames(_) => self.frames.clone().into_any_element(),
            WizardBody::Method(_) => self.method.clone().into_any_element(),
            WizardBody::Processing(processing) => {
                ProcessingStep::new(processing, self.images.clone(), self.dispatch.clone())
                    .into_any_element()
            }
        }
    }

    /// The footer: the message on the left, the buttons on the right.
    fn footer(&self, view: &WizardView, cx: &mut Context<Self>) -> gpui_kit::Div {
        let mut buttons = div().flex().items_center().gap(px(8.0));
        for button in &view.footer.buttons {
            buttons = buttons.child(Self::footer_button(button, &self.dispatch));
        }
        div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .child(match &view.footer.message {
                Some(message) => Self::message(message, cx).into_any_element(),
                None => div().into_any_element(),
            })
            .child(buttons)
    }
}

impl Render for StackingWizard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(view) = self.view.clone() else {
            return div().into_any_element();
        };
        let header = self.header(&view);
        let body = self.body(&view);
        let footer = self.footer(&view, cx);
        Modal::new("wizard-dialog")
            .label(view.title.clone())
            .header(header)
            .body(
                div()
                    .id("wizard-body")
                    .test_support()
                    .size_full()
                    .overflow_y_scroll()
                    .child(body),
            )
            .footer(footer)
            .into_any_element()
    }
}
