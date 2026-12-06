//! The three-step stacking wizard as a state machine (WIZ-01). It holds the
//! review state - toggles, settings, and after processing the outliers and
//! the frames the user re-includes - and never touches the library or the disk.

use crate::align::model::TransformMode;
use crate::api::view::FramesOperation;
use crate::library::{GroupId, ItemId};
use crate::outlier::MetricValue;
use crate::outlier::classify::FrameClass;
use crate::stack::batch::{BatchEvent, BatchState, GroupRunState};
use crate::stack::settings::{MethodChoice, StackSettings};

/// A step of the wizard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Choosing which frames of each group to stack.
    Frames,
    /// Choosing the transform mode, the fusion method and its parameters.
    Method,
    /// The batch runs and its results are reviewed.
    Processing,
}

impl Step {
    /// In display order.
    pub const ALL: [Step; 3] = [Step::Frames, Step::Method, Step::Processing];

    /// The name of the step as the wizard shows it.
    pub fn title(&self) -> &'static str {
        match self {
            Step::Frames => "Frames",
            Step::Method => "Method",
            Step::Processing => "Processing",
        }
    }
}

/// A group as the wizard is opened with it: members in capture order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WizardGroupInput {
    /// The library group.
    pub id: GroupId,
    /// The name of the group.
    pub name: String,
    /// The members of the group, in capture order.
    pub items: Vec<ItemId>,
}

/// One frame of a group in the wizard: whether it is included and, after processing, how it was
/// classified.
#[derive(Clone, Debug, PartialEq)]
pub struct WizardFrame {
    /// The library item of the frame.
    pub item: ItemId,
    /// `None` until processing has classified the group (and for frames that
    /// were toggled off).
    pub class: Option<FrameClass>,
    /// The metric values that decided the class.
    pub deciding: Vec<MetricValue>,
    /// The decoder's message when the frame could not be decoded.
    pub decode_error: Option<String>,
    /// Whether the frame is sent to processing.
    pub included: bool,
    /// After processing: an excluded frame the user put back for a re-fuse.
    pub reincluded: bool,
}

/// One group in the wizard with its frames.
#[derive(Clone, Debug, PartialEq)]
pub struct WizardGroup {
    /// The library group.
    pub id: GroupId,
    /// The name of the group.
    pub name: String,
    /// The frames of the group, in capture order.
    pub frames: Vec<WizardFrame>,
}

/// What a group will blend: exactly the frames toggled on, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedGroup {
    /// The library group.
    pub group: GroupId,
    /// The name of the group.
    pub name: String,
    /// The frames toggled on, in order.
    pub items: Vec<ItemId>,
}

/// Why a wizard action was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WizardError {
    /// "Next" is blocked; the message says why.
    Blocked(String),
    /// The action does not exist on this step.
    WrongStep(Step),
    /// The settings are out of range; the message says which.
    InvalidSettings(String),
}

impl std::fmt::Display for WizardError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WizardError::Blocked(message) | WizardError::InvalidSettings(message) => {
                write!(formatter, "{m}", m = message)
            }
            WizardError::WrongStep(step) => {
                write!(formatter, "not possible on the {} step", step.title())
            }
        }
    }
}

impl std::error::Error for WizardError {}

/// The stacking wizard: the step it is on, the groups with their frames, the settings and, after
/// the start, the batch state.
#[derive(Clone, Debug)]
pub struct Wizard {
    step: Step,
    groups: Vec<WizardGroup>,
    settings: StackSettings,
    batch: Option<BatchState>,
}

impl Wizard {
    /// The transform modes the Method step offers (A2).
    pub const TRANSFORM_MODES: [TransformMode; 5] = [
        TransformMode::Auto,
        TransformMode::Reposition,
        TransformMode::ScaleTranslation,
        TransformMode::Similarity,
        TransformMode::Perspective,
    ];
    /// The fusion methods the Method step offers (A3).
    pub const METHODS: [MethodChoice; 2] = [MethodChoice::DepthMap, MethodChoice::Pyramid];

    /// On the Frames step, every frame on; nothing is analysed before processing.
    pub fn open(groups: Vec<WizardGroupInput>) -> Wizard {
        let groups = groups
            .into_iter()
            .map(|group| WizardGroup {
                id: group.id,
                name: group.name,
                frames: group
                    .items
                    .into_iter()
                    .map(|item| WizardFrame {
                        item,
                        class: None,
                        deciding: Vec::new(),
                        decode_error: None,
                        included: true,
                        reincluded: false,
                    })
                    .collect(),
            })
            .collect();
        Wizard {
            step: Step::Frames,
            groups,
            settings: StackSettings::default(),
            batch: None,
        }
    }

    /// The step the wizard is on.
    pub fn step(&self) -> Step {
        self.step
    }

    /// The groups with their frames.
    pub fn groups(&self) -> &[WizardGroup] {
        &self.groups
    }

    /// Flips a frame; only on the Frames step.
    pub fn toggle(&mut self, group: GroupId, item: ItemId, on: bool) {
        if self.step != Step::Frames {
            return;
        }
        let frame = self
            .groups
            .iter_mut()
            .find(|wizard_group| wizard_group.id == group)
            .and_then(|wizard_group| {
                wizard_group
                    .frames
                    .iter_mut()
                    .find(|wizard_frame| wizard_frame.item == item)
            });
        if let Some(frame) = frame {
            frame.included = on;
        }
    }

    /// A quick action on the frames of a group: all on, all off or invert.
    /// Frames that could not be decoded stay as they are; only on the Frames
    /// step (Wizard AC 3).
    pub fn set_group_frames(&mut self, group: GroupId, operation: FramesOperation) {
        if self.step != Step::Frames {
            return;
        }
        let Some(wizard_group) = self
            .groups
            .iter_mut()
            .find(|wizard_group| wizard_group.id == group)
        else {
            return;
        };
        for frame in wizard_group
            .frames
            .iter_mut()
            .filter(|frame| frame.decode_error.is_none())
        {
            frame.included = match operation {
                FramesOperation::AllOn => true,
                FramesOperation::AllOff => false,
                FramesOperation::Invert => !frame.included,
            };
        }
    }

    /// Why "Next" is blocked on the Frames step, `None` when it is not.
    pub fn next_blocked(&self) -> Option<String> {
        if self.step != Step::Frames {
            return None;
        }
        self.groups
            .iter()
            .find(|group| group.frames.iter().filter(|frame| frame.included).count() < 2)
            .map(|group| format!("{} needs at least 2 frames", group.name))
    }

    /// Moves from the Frames step to the Method step (the step action of design.md); an
    /// error when the wizard is on another step or a group has fewer than 2 frames.
    pub fn advance(&mut self) -> Result<(), WizardError> {
        if self.step != Step::Frames {
            return Err(WizardError::WrongStep(self.step));
        }
        if let Some(message) = self.next_blocked() {
            return Err(WizardError::Blocked(message));
        }
        self.step = Step::Method;
        Ok(())
    }

    /// Toggles and settings are kept.
    pub fn back(&mut self) -> Result<(), WizardError> {
        if self.step != Step::Method {
            return Err(WizardError::WrongStep(self.step));
        }
        self.step = Step::Frames;
        Ok(())
    }

    /// The settings the batch will use.
    pub fn settings(&self) -> &StackSettings {
        &self.settings
    }

    /// Replaces the settings; they are validated when the batch starts.
    pub fn set_settings(&mut self, settings: StackSettings) {
        self.settings = settings;
    }

    /// Only on the Method step: the plan is the toggled-on frames of every
    /// group; the wizard moves to Processing with every group queued.
    pub fn start(&mut self) -> Result<Vec<PlannedGroup>, WizardError> {
        if self.step != Step::Method {
            return Err(WizardError::WrongStep(self.step));
        }
        self.settings
            .validate()
            .map_err(|error| WizardError::InvalidSettings(error.to_string()))?;
        let plan: Vec<PlannedGroup> = self
            .groups
            .iter()
            .map(|group| PlannedGroup {
                group: group.id,
                name: group.name.clone(),
                items: group
                    .frames
                    .iter()
                    .filter(|frame| frame.included)
                    .map(|frame| frame.item)
                    .collect(),
            })
            .collect();
        let ids: Vec<GroupId> = plan.iter().map(|planned| planned.group).collect();
        self.batch = Some(BatchState::new(&ids));
        self.step = Step::Processing;
        Ok(plan)
    }

    /// The batch state, once the wizard has started.
    pub fn batch(&self) -> Option<&BatchState> {
        self.batch.as_ref()
    }

    /// A `Classified` event lists the frames of the group that were sent to
    /// processing (the toggled-on ones, in order): their classes, deciding
    /// metrics and decoder messages are copied onto them.
    pub fn apply_batch(&mut self, event: BatchEvent) {
        if let BatchEvent::Classified { group, analysis } = &event
            && let Some(wizard_group) = self
                .groups
                .iter_mut()
                .find(|wizard_group| wizard_group.id == *group)
        {
            let planned = wizard_group
                .frames
                .iter_mut()
                .filter(|frame_entry| frame_entry.included);
            for (frame, verdict) in planned.zip(&analysis.frames) {
                frame.class = Some(verdict.class);
                frame.deciding = verdict.deciding.clone();
                frame.decode_error = verdict.decode_error.clone();
            }
        }
        if let Some(batch) = &mut self.batch {
            batch.apply(event);
        }
    }

    /// Whether the batch finished `group` successfully.
    fn done(&self, group: GroupId) -> bool {
        self.batch.as_ref().is_some_and(|batch| {
            batch
                .groups
                .iter()
                .any(|run| run.group == group && matches!(run.state, GroupRunState::Done { .. }))
        })
    }

    /// The frames of a done group that processing left out or flagged, in
    /// order: excluded and suspect ones with their deciding metrics. Empty
    /// while the group is not done.
    pub fn outliers(&self, group: GroupId) -> Vec<&WizardFrame> {
        if !self.done(group) {
            return Vec::new();
        }
        self.flagged_frames(group)
    }

    /// [`Wizard::outliers`] whatever the group is doing: a re-fuse shows the
    /// frames it left out while it runs.
    pub fn flagged_frames(&self, group: GroupId) -> Vec<&WizardFrame> {
        self.groups
            .iter()
            .find(|wizard_group| wizard_group.id == group)
            .map(|wizard_group| {
                wizard_group
                    .frames
                    .iter()
                    .filter(|frame| {
                        matches!(
                            frame.class,
                            Some(FrameClass::Excluded | FrameClass::Suspect)
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// How many frames a fusion of `group` blends now: the rule of
    /// [`Wizard::refuse_indices`], whatever the group is doing.
    pub fn fused_count(&self, group: GroupId) -> usize {
        self.groups
            .iter()
            .find(|wizard_group| wizard_group.id == group)
            .map_or(0, |wizard_group| {
                wizard_group
                    .frames
                    .iter()
                    .filter(|frame| frame.included)
                    .filter(|frame| {
                        frame.decode_error.is_none()
                            && (frame.class != Some(FrameClass::Excluded) || frame.reincluded)
                    })
                    .count()
            })
    }

    /// Puts an excluded frame of a done group back (or takes it out again) for
    /// the next re-fuse. Frames that could not be decoded stay out. Returns
    /// whether the frame can be re-included.
    pub fn set_reinclude(&mut self, group: GroupId, item: ItemId, on: bool) -> bool {
        if self.step != Step::Processing || !self.done(group) {
            return false;
        }
        let frame = self
            .groups
            .iter_mut()
            .find(|wizard_group| wizard_group.id == group)
            .and_then(|wizard_group| {
                wizard_group
                    .frames
                    .iter_mut()
                    .find(|wizard_frame| wizard_frame.item == item)
            });
        match frame {
            Some(wizard_frame)
                if wizard_frame.class == Some(FrameClass::Excluded)
                    && wizard_frame.decode_error.is_none() =>
            {
                wizard_frame.reincluded = on;
                true
            }
            _ => false,
        }
    }

    /// The frames a re-fuse of `group` blends, as indices into the frames that
    /// were sent to processing: everything not excluded, plus the re-included
    /// ones. `None` when the group is not done.
    pub fn refuse_indices(&self, group: GroupId) -> Option<Vec<usize>> {
        if !self.done(group) {
            return None;
        }
        let wizard_group = self
            .groups
            .iter()
            .find(|wizard_group| wizard_group.id == group)?;
        Some(
            wizard_group
                .frames
                .iter()
                .filter(|frame| frame.included)
                .enumerate()
                .filter(|(_, frame)| {
                    frame.decode_error.is_none()
                        && (frame.class != Some(FrameClass::Excluded) || frame.reincluded)
                })
                .map(|(index, _)| index)
                .collect(),
        )
    }

    /// The items of `group` that were sent to processing, in order.
    pub fn planned_items(&self, group: GroupId) -> Vec<ItemId> {
        self.groups
            .iter()
            .find(|wizard_group| wizard_group.id == group)
            .map(|wizard_group| {
                wizard_group
                    .frames
                    .iter()
                    .filter(|frame| frame.included)
                    .map(|frame| frame.item)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Before Processing, or once the batch has finished.
    pub fn can_close(&self) -> bool {
        match self.step {
            Step::Frames | Step::Method => true,
            Step::Processing => self.batch.as_ref().is_none_or(BatchState::finished),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame that could not be decoded is untouched by the quick actions.
    #[test]
    fn set_group_frames_skips_undecodable_frames() {
        let mut wizard = Wizard::open(vec![WizardGroupInput {
            id: GroupId(1),
            name: "Group 1".to_owned(),
            items: (0..3).map(ItemId).collect(),
        }]);
        wizard.groups[0].frames[1].decode_error = Some("bad header".to_owned());
        wizard.groups[0].frames[1].included = false;
        let state = |wizard: &Wizard| -> Vec<bool> {
            wizard.groups()[0]
                .frames
                .iter()
                .map(|frame| frame.included)
                .collect()
        };
        wizard.set_group_frames(GroupId(1), FramesOperation::AllOn);
        assert_eq!(state(&wizard), [true, false, true]);
        wizard.set_group_frames(GroupId(1), FramesOperation::Invert);
        assert_eq!(state(&wizard), [false, false, false]);
    }
}
