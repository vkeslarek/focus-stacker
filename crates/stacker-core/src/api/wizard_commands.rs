//! The wizard commands of the facade (Wizard AC 3-20), each a thin wrapper
//! over `Session` and `Wizard` that refuses with an `ApiError` and changes
//! nothing when it cannot go ahead.

use super::present::wizard::WizardPresenter;
use super::*;
use crate::session::SessionError;
use crate::stack::settings::{DepthMapParams, PyramidParams, StackSettings};
use crate::wizard::{Step, Wizard, WizardError};

// Plain functions, not `From` impls: the worker error types stay out of the
// facade's public signatures (API AC 2).
fn session_error(e: SessionError) -> ApiError {
    match e {
        SessionError::NoGroupSelected => ApiError::NoGroupSelected,
        SessionError::WizardOpen => ApiError::WizardOpen,
        SessionError::NoWizard => ApiError::NoWizard,
        SessionError::NoDirectory => ApiError::NoFolder,
        SessionError::BatchRunning => ApiError::BatchRunning,
        SessionError::GroupNotDone(_) => {
            ApiError::Blocked("The group has not finished stacking".into())
        }
        SessionError::CannotRefuse(m) => ApiError::Blocked(m),
        SessionError::Wizard(e) => wizard_error(e),
    }
}

fn wizard_error(e: WizardError) -> ApiError {
    match e {
        WizardError::Blocked(m) | WizardError::InvalidSettings(m) => ApiError::Blocked(m),
        WizardError::WrongStep(_) => ApiError::WrongStep,
    }
}

/// `value` clamped to `min..=max` and rounded to a multiple of `step`.
fn snap(value: f64, min: f64, max: f64, step: f64) -> f64 {
    let steps = ((value.clamp(min, max) - min) / step).round();
    (min + steps * step).clamp(min, max)
}

impl Stacker {
    fn wizard_ref(&self) -> Result<&Wizard, ApiError> {
        self.session.wizard().ok_or(ApiError::NoWizard)
    }

    fn wizard_on(&mut self, step: Step) -> Result<&mut Wizard, ApiError> {
        let wizard = self.session.wizard_mut().ok_or(ApiError::NoWizard)?;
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
            .find(|r| {
                self.shell.refusing.contains(&r.group) && matches!(r.state, GroupRunState::Fusing)
            })
            .map(|r| r.group)
    }

    /// A group stops re-fusing once it leaves the fusing state.
    pub(super) fn forget_finished_refuses(&mut self) {
        let Some(batch) = self.session.wizard().and_then(|w| w.batch()) else {
            self.shell.refusing.clear();
            return;
        };
        self.shell.refusing.retain(|g| {
            batch
                .groups
                .iter()
                .any(|r| r.group == *g && matches!(r.state, GroupRunState::Fusing))
        });
    }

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

    pub(super) fn run_wizard(&mut self, command: Command) -> Result<Outcome, ApiError> {
        match command {
            Command::OpenWizard => {
                self.session.open_wizard().map_err(session_error)?;
                self.shell.wizard_minimized = false;
                self.shell.refusing.clear();
                self.shell.left_out_expanded.clear();
                Ok(Outcome::Done)
            }
            Command::CloseWizard => {
                self.wizard_ref()?;
                // While only a re-fuse runs, closing hides the wizard and the
                // bar keeps showing it (Wizard AC 17).
                if self.refusing_group().is_some() {
                    self.shell.wizard_minimized = true;
                    return Ok(Outcome::Done);
                }
                self.session.close_wizard().map_err(session_error)?;
                self.shell.wizard_minimized = false;
                self.shell.refusing.clear();
                self.shell.left_out_expanded.clear();
                Ok(Outcome::Done)
            }
            Command::MinimizeWizard => {
                let running = self.wizard_ref()?.batch().is_some_and(|b| !b.finished());
                if !running {
                    return Err(ApiError::WrongStep);
                }
                self.shell.wizard_minimized = true;
                Ok(Outcome::Done)
            }
            Command::RestoreWizard => {
                self.wizard_ref()?;
                self.shell.wizard_minimized = false;
                Ok(Outcome::Done)
            }
            Command::SetFrameOn { group, item, on } => {
                let wizard = self.wizard_on(Step::Frames)?;
                let frames = &wizard
                    .groups()
                    .iter()
                    .find(|g| g.id == group)
                    .ok_or(ApiError::UnknownGroup(group))?
                    .frames;
                let frame = frames
                    .iter()
                    .find(|f| f.item == item)
                    .ok_or(ApiError::UnknownItem(item))?;
                if frame.decode_error.is_some() {
                    return Err(ApiError::ItemNotDecodable(item));
                }
                wizard.toggle(group, item, on);
                Ok(Outcome::Done)
            }
            Command::SetGroupFrames { group, op } => {
                let wizard = self.wizard_on(Step::Frames)?;
                if !wizard.groups().iter().any(|g| g.id == group) {
                    return Err(ApiError::UnknownGroup(group));
                }
                wizard.set_group_frames(group, op);
                Ok(Outcome::Done)
            }
            Command::Next => {
                self.wizard_ref()?;
                self.session
                    .wizard_mut()
                    .ok_or(ApiError::NoWizard)?
                    .advance()
                    .map_err(wizard_error)?;
                Ok(Outcome::Done)
            }
            Command::Back => {
                self.session
                    .wizard_mut()
                    .ok_or(ApiError::NoWizard)?
                    .back()
                    .map_err(wizard_error)?;
                Ok(Outcome::Done)
            }
            Command::SetTransform(choice) => {
                self.settings_edit(|s| s.transform = WizardPresenter::transform_mode(choice))
            }
            Command::SetFusion(choice) => {
                self.settings_edit(|s| s.method = WizardPresenter::method_choice(choice))
            }
            Command::SetParam { key, value } if !value.is_finite() => Err(ApiError::Blocked(
                format!("{key:?} needs a number, not {value}"),
            )),
            Command::SetParam { key, value } => self.settings_edit(|s| match key {
                ParamKey::SmoothingRadius => {
                    let r = DepthMapParams::RADIUS_RANGE;
                    s.depth_map.smoothing_radius =
                        snap(value, *r.start() as f64, *r.end() as f64, 1.0) as u32;
                }
                ParamKey::TransitionWidth => {
                    let r = DepthMapParams::TRANSITION_RANGE;
                    s.depth_map.transition_width =
                        snap(value, *r.start() as f64, *r.end() as f64, 0.1) as f32;
                }
                ParamKey::PyramidLevels => {
                    let r = PyramidParams::LEVELS_RANGE;
                    s.pyramid.levels = snap(value, *r.start() as f64, *r.end() as f64, 1.0) as u32;
                }
                ParamKey::ActivityWindow => {
                    s.pyramid.activity_window = PyramidParams::ACTIVITY_WINDOWS
                        .into_iter()
                        .min_by(|a, b| {
                            (*a as f64 - value)
                                .abs()
                                .total_cmp(&(*b as f64 - value).abs())
                        })
                        .unwrap_or(3);
                }
            }),
            Command::ResetParams => {
                // The transform, the method and every parameter; the alignment
                // tuning is not on this screen.
                self.settings_edit(|s| {
                    *s = StackSettings {
                        align: s.align,
                        ..StackSettings::default()
                    }
                })
            }
            Command::StartStacking => {
                self.wizard_on(Step::Method)?;
                self.session.start_processing().map_err(session_error)?;
                self.shell.wizard_minimized = false;
                self.shell.refusing.clear();
                Ok(Outcome::Done)
            }
            Command::CancelBatch => {
                let running = self.wizard_ref()?.batch().is_some_and(|b| !b.finished());
                if !running {
                    return Err(ApiError::WrongStep);
                }
                self.session.cancel_batch();
                Ok(Outcome::Done)
            }
            Command::ToggleLeftOut(group) => {
                if !self.wizard_ref()?.groups().iter().any(|g| g.id == group) {
                    return Err(ApiError::UnknownGroup(group));
                }
                if !self.shell.left_out_expanded.remove(&group) {
                    self.shell.left_out_expanded.insert(group);
                }
                Ok(Outcome::Done)
            }
            Command::SetFrameUsed { group, item, used } => {
                let wizard = self.wizard_ref()?;
                if !wizard.groups().iter().any(|g| g.id == group) {
                    return Err(ApiError::UnknownGroup(group));
                }
                if !wizard
                    .groups()
                    .iter()
                    .any(|g| g.frames.iter().any(|f| f.item == item))
                {
                    return Err(ApiError::UnknownItem(item));
                }
                // Only a frame the check excluded can change (AD-010), and only
                // once its group is done.
                let wizard = self.session.wizard_mut().ok_or(ApiError::NoWizard)?;
                if wizard.set_reinclude(group, item, used) {
                    Ok(Outcome::Done)
                } else {
                    Err(ApiError::Blocked(
                        "Only frames left out of a finished group can be switched".into(),
                    ))
                }
            }
            Command::Refuse(group) => {
                self.remember_outputs();
                let wizard = self.wizard_ref()?;
                if !wizard.groups().iter().any(|g| g.id == group) {
                    return Err(ApiError::UnknownGroup(group));
                }
                let changed = wizard
                    .groups()
                    .iter()
                    .find(|g| g.id == group)
                    .is_some_and(|g| g.frames.iter().any(|f| f.reincluded));
                if !changed {
                    return Err(ApiError::NothingToRefuse(group));
                }
                self.session.refuse(group).map_err(session_error)?;
                self.shell.refusing.insert(group);
                Ok(Outcome::Done)
            }
            other => unreachable!("{other:?} is routed by `Stacker::run`"),
        }
    }
}
