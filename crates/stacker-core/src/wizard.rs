//! The three-step stacking wizard as a state machine (WIZ-01). It holds the
//! review state - analysis results, toggles, settings - and never touches
//! the library or the disk.

use crate::align::model::TransformMode;
use crate::library::{GroupId, ItemId};
use crate::outlier::classify::FrameClass;
use crate::outlier::{AnalysisEvent, GroupAnalysis, MetricValue};
use crate::stack::batch::{BatchEvent, BatchState};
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
pub enum AnalysisState {
    Pending,
    /// 0.0 to 1.0.
    Running(f32),
    Done,
    Failed(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct WizardFrame {
    pub item: ItemId,
    /// `None` until the group's analysis is done.
    pub class: Option<FrameClass>,
    /// The metric values that decided the class.
    pub deciding: Vec<MetricValue>,
    /// The decoder's message when the frame could not be decoded.
    pub decode_error: Option<String>,
    /// Whether the frame goes into the blend.
    pub included: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WizardGroup {
    pub id: GroupId,
    pub name: String,
    pub analysis: AnalysisState,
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

    /// On the Frames step, every analysis pending, every frame on.
    pub fn open(groups: Vec<WizardGroupInput>) -> Wizard {
        let groups = groups
            .into_iter()
            .map(|g| WizardGroup {
                id: g.id,
                name: g.name,
                analysis: AnalysisState::Pending,
                frames: g
                    .items
                    .into_iter()
                    .map(|item| WizardFrame {
                        item,
                        class: None,
                        deciding: Vec::new(),
                        decode_error: None,
                        included: true,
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

    // SPEC_DEVIATION: apply_analysis takes the group id, which design.md leaves out.
    // Reason: `AnalysisEvent` does not say which group it belongs to, and the
    // wizard analyses several groups.
    /// Progress updates the group's bar; `Done` lists its frames with their
    /// classes and presets the toggles: on for included and suspect frames,
    /// off for excluded ones (A7).
    pub fn apply_analysis(&mut self, group: GroupId, e: AnalysisEvent) {
        let Some(g) = self.groups.iter_mut().find(|g| g.id == group) else {
            return;
        };
        match e {
            AnalysisEvent::Progress(p) => {
                if !matches!(g.analysis, AnalysisState::Done | AnalysisState::Failed(_)) {
                    g.analysis = AnalysisState::Running(p.fraction());
                }
            }
            AnalysisEvent::Done(GroupAnalysis { frames, .. }) => {
                for (frame, a) in g.frames.iter_mut().zip(frames) {
                    frame.class = Some(a.class);
                    frame.deciding = a.deciding;
                    frame.decode_error = a.decode_error;
                    frame.included = a.class != FrameClass::Excluded;
                }
                g.analysis = AnalysisState::Done;
            }
        }
    }

    /// The analysis of `group` stopped with an error.
    pub fn fail_analysis(&mut self, group: GroupId, message: String) {
        if let Some(g) = self.groups.iter_mut().find(|g| g.id == group) {
            g.analysis = AnalysisState::Failed(message);
        }
    }

    /// Flips a frame; only on the Frames step, after the group's analysis.
    pub fn toggle(&mut self, group: GroupId, item: ItemId, on: bool) {
        if self.step != Step::Frames {
            return;
        }
        let frame = self
            .groups
            .iter_mut()
            .find(|g| g.id == group && g.analysis == AnalysisState::Done)
            .and_then(|g| g.frames.iter_mut().find(|f| f.item == item));
        if let Some(frame) = frame {
            frame.included = on;
        }
    }

    /// Why "Next" is blocked on the Frames step, `None` when it is not.
    pub fn next_blocked(&self) -> Option<String> {
        if self.step != Step::Frames {
            return None;
        }
        for g in &self.groups {
            match &g.analysis {
                AnalysisState::Pending | AnalysisState::Running(_) => {
                    return Some("Frames are still being analysed".to_owned());
                }
                AnalysisState::Failed(m) => {
                    return Some(format!("Analysis of {} failed: {m}", g.name));
                }
                AnalysisState::Done => {}
            }
        }
        self.groups
            .iter()
            .find(|g| g.frames.iter().filter(|f| f.included).count() < 2)
            .map(|g| format!("Group {} needs at least 2 frames", g.name))
    }

    #[allow(clippy::should_implement_trait)] // the step action of design.md, not an iterator
    pub fn next(&mut self) -> Result<(), WizardError> {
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

    pub fn apply_batch(&mut self, e: BatchEvent) {
        if let Some(b) = &mut self.batch {
            b.apply(e);
        }
    }

    /// Before Processing, or once the batch has finished.
    pub fn can_close(&self) -> bool {
        match self.step {
            Step::Frames | Step::Method => true,
            Step::Processing => self.batch.as_ref().is_none_or(BatchState::finished),
        }
    }
}
