//! The two questions of the browser and the Preferences modal (Browser AC 9,
//! 14, 17). The safe answer is the cancel button: Escape and "Dismiss" pick it,
//! and the confirm button is the destructive one.

use super::text::DialogText;
use crate::api::view::*;
use crate::session::Session;
use crate::stack::batch::GroupRunState;

/// Builds the regroup and leave-during-batch confirmations and the Preferences modal.
pub struct DialogPresenter;

impl DialogPresenter {
    /// The question asked before Group Automatically replaces the manual edits.
    pub(in crate::api) fn regroup() -> Confirmation {
        Confirmation {
            kind: ConfirmKind::Regroup,
            title: DialogText::REGROUP_TITLE.into(),
            body: DialogText::REGROUP_BODY.into(),
            cancel_label: DialogText::KEEP_GROUPS.into(),
            confirm_label: DialogText::REGROUP.into(),
            destructive: true,
        }
    }

    /// The groups already stacked are saved; the others are cancelled.
    pub(in crate::api) fn leave_during_batch(session: &Session) -> Confirmation {
        let (mut saved, mut cancelled) = (Vec::new(), Vec::new());
        if let Some(wizard) = session.wizard()
            && let Some(batch) = wizard.batch()
        {
            for run in &batch.groups {
                let name = wizard
                    .groups()
                    .iter()
                    .find(|group| group.id == run.group)
                    .map_or_else(String::new, |group| group.name.clone());
                let phase = match &run.state {
                    GroupRunState::Done { .. } => {
                        saved.push(name);
                        continue;
                    }
                    GroupRunState::Failed { .. } | GroupRunState::Cancelled => continue,
                    GroupRunState::Queued => "queued",
                    GroupRunState::Aligning => "aligning",
                    GroupRunState::Checking => "checking frames",
                    GroupRunState::Fusing => "fusing",
                };
                cancelled.push((name, phase.to_owned()));
            }
        }
        Confirmation {
            kind: ConfirmKind::LeaveDuringBatch,
            title: DialogText::NAVIGATION_TITLE.into(),
            body: DialogText::navigation_body(&saved, &cancelled),
            cancel_label: DialogText::KEEP_STACKING.into(),
            confirm_label: DialogText::CANCEL_BATCH_AND_LEAVE.into(),
            destructive: true,
        }
    }

    /// Empty for now (AD-016): a title and Close; settings are added as fields.
    pub(in crate::api) fn preferences() -> PreferencesView {
        PreferencesView {
            title: DialogText::PREFERENCES_TITLE.into(),
            close: ActionView {
                label: DialogText::CLOSE.into(),
                enabled: true,
                tooltip: None,
            },
        }
    }
}
