//! The three-step stacking wizard as a state machine (WIZ-01). It holds the
//! review state - toggles, settings, and after processing the outliers and
//! the frames the user re-includes - and never touches the library or the disk.

use crate::align::model::TransformMode;
use crate::api::view::FramesOp;
use crate::library::{GroupId, ItemId};
use crate::outlier::MetricValue;
use crate::outlier::classify::FrameClass;
use crate::stack::batch::{BatchEvent, BatchState, GroupRunState};
use crate::stack::settings::{MethodChoice, StackSettings};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Frames,
    Method,
    Processing,
}

impl Step {
    /// In display order.
    pub const ALL: [Step; 3] = [Step::Frames, Step::Method, Step::Processing];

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
    pub id: GroupId,
    pub name: String,
    pub items: Vec<ItemId>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WizardFrame {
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

#[derive(Clone, Debug, PartialEq)]
pub struct WizardGroup {
    pub id: GroupId,
    pub name: String,
    pub frames: Vec<WizardFrame>,
}

/// What a group will blend: exactly the frames toggled on, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedGroup {
    pub group: GroupId,
    pub name: String,
    pub items: Vec<ItemId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WizardError {
    /// "Next" is blocked; the message says why.
    Blocked(String),
    /// The action does not exist on this step.
    WrongStep(Step),
    InvalidSettings(String),
}

impl std::fmt::Display for WizardError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WizardError::Blocked(m) | WizardError::InvalidSettings(m) => write!(f, "{m}"),
            WizardError::WrongStep(s) => write!(f, "not possible on the {} step", s.title()),
        }
    }
}

impl std::error::Error for WizardError {}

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
            .map(|g| WizardGroup {
                id: g.id,
                name: g.name,
                frames: g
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

    pub fn step(&self) -> Step {
        self.step
    }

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
            .find(|g| g.id == group)
            .and_then(|g| g.frames.iter_mut().find(|f| f.item == item));
        if let Some(frame) = frame {
            frame.included = on;
        }
    }

    /// A quick action on the frames of a group: all on, all off or invert.
    /// Frames that could not be decoded stay as they are; only on the Frames
    /// step (Wizard AC 3).
    pub fn set_group_frames(&mut self, group: GroupId, op: FramesOp) {
        if self.step != Step::Frames {
            return;
        }
        let Some(g) = self.groups.iter_mut().find(|g| g.id == group) else {
            return;
        };
        for f in g.frames.iter_mut().filter(|f| f.decode_error.is_none()) {
            f.included = match op {
                FramesOp::AllOn => true,
                FramesOp::AllOff => false,
                FramesOp::Invert => !f.included,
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
            .find(|g| g.frames.iter().filter(|f| f.included).count() < 2)
            .map(|g| format!("{} needs at least 2 frames", g.name))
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

    pub fn settings(&self) -> &StackSettings {
        &self.settings
    }

    pub fn set_settings(&mut self, s: StackSettings) {
        self.settings = s;
    }

    /// Only on the Method step: the plan is the toggled-on frames of every
    /// group; the wizard moves to Processing with every group queued.
    pub fn start(&mut self) -> Result<Vec<PlannedGroup>, WizardError> {
        if self.step != Step::Method {
            return Err(WizardError::WrongStep(self.step));
        }
        self.settings
            .validate()
            .map_err(|e| WizardError::InvalidSettings(e.to_string()))?;
        let plan: Vec<PlannedGroup> = self
            .groups
            .iter()
            .map(|g| PlannedGroup {
                group: g.id,
                name: g.name.clone(),
                items: g
                    .frames
                    .iter()
                    .filter(|f| f.included)
                    .map(|f| f.item)
                    .collect(),
            })
            .collect();
        let ids: Vec<GroupId> = plan.iter().map(|p| p.group).collect();
        self.batch = Some(BatchState::new(&ids));
        self.step = Step::Processing;
        Ok(plan)
    }

    pub fn batch(&self) -> Option<&BatchState> {
        self.batch.as_ref()
    }

    /// A `Classified` event lists the frames of the group that were sent to
    /// processing (the toggled-on ones, in order): their classes, deciding
    /// metrics and decoder messages are copied onto them.
    pub fn apply_batch(&mut self, e: BatchEvent) {
        if let BatchEvent::Classified { group, analysis } = &e
            && let Some(g) = self.groups.iter_mut().find(|g| g.id == *group)
        {
            let planned = g.frames.iter_mut().filter(|f| f.included);
            for (frame, a) in planned.zip(&analysis.frames) {
                frame.class = Some(a.class);
                frame.deciding = a.deciding.clone();
                frame.decode_error = a.decode_error.clone();
            }
        }
        if let Some(b) = &mut self.batch {
            b.apply(e);
        }
    }

    fn done(&self, group: GroupId) -> bool {
        self.batch.as_ref().is_some_and(|b| {
            b.groups
                .iter()
                .any(|r| r.group == group && matches!(r.state, GroupRunState::Done { .. }))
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
            .find(|g| g.id == group)
            .map(|g| {
                g.frames
                    .iter()
                    .filter(|f| matches!(f.class, Some(FrameClass::Excluded | FrameClass::Suspect)))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// How many frames a fusion of `group` blends now: the rule of
    /// [`Wizard::refuse_indices`], whatever the group is doing.
    pub fn fused_count(&self, group: GroupId) -> usize {
        self.groups.iter().find(|g| g.id == group).map_or(0, |g| {
            g.frames
                .iter()
                .filter(|f| f.included)
                .filter(|f| {
                    f.decode_error.is_none()
                        && (f.class != Some(FrameClass::Excluded) || f.reincluded)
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
            .find(|g| g.id == group)
            .and_then(|g| g.frames.iter_mut().find(|f| f.item == item));
        match frame {
            Some(f) if f.class == Some(FrameClass::Excluded) && f.decode_error.is_none() => {
                f.reincluded = on;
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
        let g = self.groups.iter().find(|g| g.id == group)?;
        Some(
            g.frames
                .iter()
                .filter(|f| f.included)
                .enumerate()
                .filter(|(_, f)| {
                    f.decode_error.is_none()
                        && (f.class != Some(FrameClass::Excluded) || f.reincluded)
                })
                .map(|(i, _)| i)
                .collect(),
        )
    }

    /// The items of `group` that were sent to processing, in order.
    pub fn planned_items(&self, group: GroupId) -> Vec<ItemId> {
        self.groups
            .iter()
            .find(|g| g.id == group)
            .map(|g| {
                g.frames
                    .iter()
                    .filter(|f| f.included)
                    .map(|f| f.item)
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
        let mut w = Wizard::open(vec![WizardGroupInput {
            id: GroupId(1),
            name: "Group 1".to_owned(),
            items: (0..3).map(ItemId).collect(),
        }]);
        w.groups[0].frames[1].decode_error = Some("bad header".to_owned());
        w.groups[0].frames[1].included = false;
        let state =
            |w: &Wizard| -> Vec<bool> { w.groups()[0].frames.iter().map(|f| f.included).collect() };
        w.set_group_frames(GroupId(1), FramesOp::AllOn);
        assert_eq!(state(&w), [true, false, true]);
        w.set_group_frames(GroupId(1), FramesOp::Invert);
        assert_eq!(state(&w), [false, false, false]);
    }
}
