//! The wizard commands of the facade (Wizard AC 3-20), each a thin wrapper
//! over `Session` and `Wizard` that refuses with an `ApiError` and changes
//! nothing when it cannot go ahead.

use super::present::wizard::WizardPresenter;
use super::*;
use crate::session::SessionError;
use crate::stack::settings::{DepthMapParameters, PyramidParameters, StackSettings};
use crate::wizard::{Step, Wizard, WizardError};

impl ApiError {
    /// The facade's error for a failed session call. A method, not a `From` impl: the worker
    /// error types stay out of the facade's public signatures (API AC 2).
    pub(super) fn from_session(error: SessionError) -> ApiError {
        match error {
            SessionError::NoGroupSelected => ApiError::NoGroupSelected,
            SessionError::WizardOpen => ApiError::WizardOpen,
            SessionError::NoWizard => ApiError::NoWizard,
            SessionError::NoDirectory => ApiError::NoFolder,
            SessionError::BatchRunning => ApiError::BatchRunning,
            SessionError::GroupNotDone(_) => {
                ApiError::Blocked("The group has not finished stacking".into())
            }
            SessionError::CannotRefuse(message) => ApiError::Blocked(message),
            SessionError::Wizard(error) => ApiError::from_wizard(error),
        }
    }

    /// The facade's error for a failed wizard call; see `from_session`.
    pub(super) fn from_wizard(error: WizardError) -> ApiError {
        match error {
            WizardError::Blocked(message) | WizardError::InvalidSettings(message) => {
                ApiError::Blocked(message)
            }
            WizardError::WrongStep(_) => ApiError::WrongStep,
        }
    }
}

/// The grid a slider snaps to: `minimum..=maximum` in multiples of `step`.
struct SnapGrid {
    /// The smallest value on the grid.
    minimum: f64,
    /// The largest value on the grid.
    maximum: f64,
    /// The distance between two neighbouring values.
    step: f64,
}

impl SnapGrid {
    /// `value` clamped to `minimum..=maximum` and rounded to a multiple of `step`.
    fn snap(&self, value: f64) -> f64 {
        let steps = ((value.clamp(self.minimum, self.maximum) - self.minimum) / self.step).round();
        (self.minimum + steps * self.step).clamp(self.minimum, self.maximum)
    }
}

impl Stacker {
    /// The open wizard, or `NoWizard`.
    fn wizard_reference(&self) -> Result<&Wizard, ApiError> {
        self.session.wizard().ok_or(ApiError::NoWizard)
    }

    /// The open wizard when it is on `step`, else `WrongStep`.
    fn wizard_on(&mut self, step: Step) -> Result<&mut Wizard, ApiError> {
        let wizard = self.session.wizard_mutable().ok_or(ApiError::NoWizard)?;
        if wizard.step() != step {
            return Err(ApiError::WrongStep);
        }
        Ok(wizard)
    }

    /// A re-fuse is the only thing running: the other groups are final.
    fn refusing_group(&self) -> Option<GroupId> {
        let batch = self.session.wizard()?.batch()?;
        batch
            .groups
            .iter()
            .find(|run| {
                self.shell.refusing.contains(&run.group)
                    && matches!(run.state, GroupRunState::Fusing)
            })
            .map(|run| run.group)
    }

    /// A group stops re-fusing once it leaves the fusing state.
    pub(super) fn forget_finished_refuses(&mut self) {
        let Some(batch) = self.session.wizard().and_then(|wizard| wizard.batch()) else {
            self.shell.refusing.clear();
            return;
        };
        self.shell.refusing.retain(|group| {
            batch
                .groups
                .iter()
                .any(|run| run.group == *group && matches!(run.state, GroupRunState::Fusing))
        });
    }

    /// Applies `edit` to the wizard's settings; only the Method step accepts it.
    fn settings_edit(
        &mut self,
        edit: impl FnOnce(&mut StackSettings),
    ) -> Result<Outcome, ApiError> {
        let wizard = self.wizard_on(Step::Method)?;
        let mut settings = *wizard.settings();
        edit(&mut settings);
        wizard.set_settings(settings);
        Ok(Outcome::Done)
    }

    /// Opens the wizard on the selected groups.
    pub(super) fn open_wizard(&mut self) -> Result<Outcome, ApiError> {
        self.session.open_wizard().map_err(ApiError::from_session)?;
        self.shell.wizard_minimized = false;
        self.shell.refusing.clear();
        self.shell.left_out_expanded.clear();
        Ok(Outcome::Done)
    }

    /// Closes the wizard; while only a re-fuse runs it hides the wizard instead.
    pub(super) fn close_wizard(&mut self) -> Result<Outcome, ApiError> {
        self.wizard_reference()?;
        // While only a re-fuse runs, closing hides the wizard and the
        // bar keeps showing it (Wizard AC 17).
        if self.refusing_group().is_some() {
            self.shell.wizard_minimized = true;
            return Ok(Outcome::Done);
        }
        self.session
            .close_wizard()
            .map_err(ApiError::from_session)?;
        self.shell.wizard_minimized = false;
        self.shell.refusing.clear();
        self.shell.left_out_expanded.clear();
        Ok(Outcome::Done)
    }

    /// Minimizes the wizard to the batch bar; only while the batch runs.
    pub(super) fn minimize_wizard(&mut self) -> Result<Outcome, ApiError> {
        let running = self
            .wizard_reference()?
            .batch()
            .is_some_and(|batch| !batch.finished());
        if !running {
            return Err(ApiError::WrongStep);
        }
        self.shell.wizard_minimized = true;
        Ok(Outcome::Done)
    }

    /// Brings a minimized wizard back.
    pub(super) fn restore_wizard(&mut self) -> Result<Outcome, ApiError> {
        self.wizard_reference()?;
        self.shell.wizard_minimized = false;
        Ok(Outcome::Done)
    }

    /// Switches one frame on or off on the Frames step.
    pub(super) fn set_frame_on(
        &mut self,
        group: GroupId,
        item: ItemId,
        on: bool,
    ) -> Result<Outcome, ApiError> {
        let wizard = self.wizard_on(Step::Frames)?;
        let frames = &wizard
            .groups()
            .iter()
            .find(|entry| entry.id == group)
            .ok_or(ApiError::UnknownGroup(group))?
            .frames;
        let frame = frames
            .iter()
            .find(|frame| frame.item == item)
            .ok_or(ApiError::UnknownItem(item))?;
        if frame.decode_error.is_some() {
            return Err(ApiError::ItemNotDecodable(item));
        }
        wizard.toggle(group, item, on);
        Ok(Outcome::Done)
    }

    /// Applies a quick action to every frame of a group on the Frames step.
    pub(super) fn set_group_frames(
        &mut self,
        group: GroupId,
        operation: FramesOperation,
    ) -> Result<Outcome, ApiError> {
        let wizard = self.wizard_on(Step::Frames)?;
        if !wizard.groups().iter().any(|entry| entry.id == group) {
            return Err(ApiError::UnknownGroup(group));
        }
        wizard.set_group_frames(group, operation);
        Ok(Outcome::Done)
    }

    /// Goes to the next wizard step.
    pub(super) fn next_step(&mut self) -> Result<Outcome, ApiError> {
        self.wizard_reference()?;
        self.session
            .wizard_mutable()
            .ok_or(ApiError::NoWizard)?
            .advance()
            .map_err(ApiError::from_wizard)?;
        Ok(Outcome::Done)
    }

    /// Goes back to the previous wizard step.
    pub(super) fn previous_step(&mut self) -> Result<Outcome, ApiError> {
        self.session
            .wizard_mutable()
            .ok_or(ApiError::NoWizard)?
            .back()
            .map_err(ApiError::from_wizard)?;
        Ok(Outcome::Done)
    }

    /// Chooses the alignment transform on the Method step.
    pub(super) fn set_transform(&mut self, choice: TransformChoice) -> Result<Outcome, ApiError> {
        self.settings_edit(|settings| settings.transform = WizardPresenter::transform_mode(choice))
    }

    /// Chooses the fusion method on the Method step.
    pub(super) fn set_fusion(&mut self, choice: FusionChoice) -> Result<Outcome, ApiError> {
        self.settings_edit(|settings| settings.method = WizardPresenter::method_choice(choice))
    }

    /// Sets one fusion parameter, clamped to its range and snapped to its step.
    pub(super) fn set_parameter(
        &mut self,
        key: ParameterKey,
        value: f64,
    ) -> Result<Outcome, ApiError> {
        if !value.is_finite() {
            return Err(ApiError::Blocked(format!(
                "{key:?} needs a number, not {value}"
            )));
        }
        self.settings_edit(|settings| match key {
            ParameterKey::SmoothingRadius => {
                let range = DepthMapParameters::RADIUS_RANGE;
                settings.depth_map.smoothing_radius = SnapGrid {
                    minimum: *range.start() as f64,
                    maximum: *range.end() as f64,
                    step: 1.0,
                }
                .snap(value) as u32;
            }
            ParameterKey::TransitionWidth => {
                let range = DepthMapParameters::TRANSITION_RANGE;
                settings.depth_map.transition_width = SnapGrid {
                    minimum: *range.start() as f64,
                    maximum: *range.end() as f64,
                    step: 0.1,
                }
                .snap(value) as f32;
            }
            ParameterKey::PyramidLevels => {
                let range = PyramidParameters::LEVELS_RANGE;
                settings.pyramid.levels = SnapGrid {
                    minimum: *range.start() as f64,
                    maximum: *range.end() as f64,
                    step: 1.0,
                }
                .snap(value) as u32;
            }
            ParameterKey::ActivityWindow => {
                settings.pyramid.activity_window = PyramidParameters::ACTIVITY_WINDOWS
                    .into_iter()
                    .min_by(|first, second| {
                        (*first as f64 - value)
                            .abs()
                            .total_cmp(&(*second as f64 - value).abs())
                    })
                    .unwrap_or_else(|| PyramidParameters::default().activity_window);
            }
        })
    }

    /// Puts the transform, the method and every parameter back to their defaults.
    pub(super) fn reset_parameters(&mut self) -> Result<Outcome, ApiError> {
        // The transform, the method and every parameter; the alignment
        // tuning is not on this screen.
        self.settings_edit(|settings| {
            *settings = StackSettings {
                align: settings.align,
                ..StackSettings::default()
            }
        })
    }

    /// Starts the batch and moves the wizard to the Processing step.
    pub(super) fn start_stacking(&mut self) -> Result<Outcome, ApiError> {
        self.wizard_on(Step::Method)?;
        self.session
            .start_processing()
            .map_err(ApiError::from_session)?;
        self.shell.wizard_minimized = false;
        self.shell.refusing.clear();
        Ok(Outcome::Done)
    }

    /// Cancels the batch that is running.
    pub(super) fn cancel_batch(&mut self) -> Result<Outcome, ApiError> {
        let running = self
            .wizard_reference()?
            .batch()
            .is_some_and(|batch| !batch.finished());
        if !running {
            return Err(ApiError::WrongStep);
        }
        self.session.cancel_batch();
        Ok(Outcome::Done)
    }

    /// Flips the "Frames left out" disclosure of a group.
    pub(super) fn toggle_left_out(&mut self, group: GroupId) -> Result<Outcome, ApiError> {
        if !self
            .wizard_reference()?
            .groups()
            .iter()
            .any(|entry| entry.id == group)
        {
            return Err(ApiError::UnknownGroup(group));
        }
        if !self.shell.left_out_expanded.remove(&group) {
            self.shell.left_out_expanded.insert(group);
        }
        Ok(Outcome::Done)
    }

    /// Puts a frame the check excluded back in (or out) for the next fuse.
    pub(super) fn set_frame_used(
        &mut self,
        group: GroupId,
        item: ItemId,
        used: bool,
    ) -> Result<Outcome, ApiError> {
        let wizard = self.wizard_reference()?;
        if !wizard.groups().iter().any(|entry| entry.id == group) {
            return Err(ApiError::UnknownGroup(group));
        }
        if !wizard
            .groups()
            .iter()
            .any(|entry| entry.frames.iter().any(|frame| frame.item == item))
        {
            return Err(ApiError::UnknownItem(item));
        }
        // Only a frame the check excluded can change (AD-010), and only
        // once its group is done.
        let wizard = self.session.wizard_mutable().ok_or(ApiError::NoWizard)?;
        if wizard.set_reinclude(group, item, used) {
            Ok(Outcome::Done)
        } else {
            Err(ApiError::Blocked(
                "Only frames left out of a finished group can be switched".into(),
            ))
        }
    }

    /// Fuses a done group again with the saved alignment.
    pub(super) fn refuse_group(&mut self, group: GroupId) -> Result<Outcome, ApiError> {
        self.remember_outputs();
        let wizard = self.wizard_reference()?;
        if !wizard.groups().iter().any(|entry| entry.id == group) {
            return Err(ApiError::UnknownGroup(group));
        }
        let changed = wizard
            .groups()
            .iter()
            .find(|entry| entry.id == group)
            .is_some_and(|entry| entry.frames.iter().any(|frame| frame.reincluded));
        if !changed {
            return Err(ApiError::NothingToRefuse(group));
        }
        self.session.refuse(group).map_err(ApiError::from_session)?;
        self.shell.refusing.insert(group);
        Ok(Outcome::Done)
    }
}
