//! The regroup, leave-during-batch and preferences dialog sentences.

/// The sentences of the regroup, leave-during-batch and preferences dialogs.
pub struct DialogText;

impl DialogText {
    /// The heading of the regroup question.
    pub const REGROUP_TITLE: &str = "Regroup will replace your manual edits";
    /// The text of the regroup question.
    pub const REGROUP_BODY: &str = "Group Automatically rebuilds every group in this folder from scratch. The frames you moved and the group you made by hand will be lost.";
    /// The label of the regroup button that keeps the groups.
    pub const KEEP_GROUPS: &str = "Keep my groups";
    /// The label of the regroup button that goes ahead.
    pub const REGROUP: &str = "Regroup";

    /// "A", "A and B", "A, B and C".
    fn join_names(names: &[String]) -> String {
        match names {
            [] => String::new(),
            [one] => one.clone(),
            [leading @ .., last] => format!("{} and {last}", leading.join(", ")),
        }
    }

    /// The text of the leave-during-batch question: which groups are saved and
    /// which, with the phase they are in, will be cancelled (Browser AC 14).
    pub fn navigation_body(saved: &[String], cancelled: &[(String, String)]) -> String {
        let mut body = "Opening another folder stops the batch.".to_owned();
        match saved {
            [] => {}
            [one] => body.push_str(&format!(" {one} is already saved.")),
            many => body.push_str(&format!(" {} are already saved.", Self::join_names(many))),
        }
        if !cancelled.is_empty() {
            let named: Vec<String> = cancelled
                .iter()
                .map(|(name, phase)| format!("{name} ({phase})"))
                .collect();
            body.push_str(&format!(" {} will be cancelled.", Self::join_names(&named)));
        }
        body
    }

    /// The heading of the question asked when leaving the folder during a batch.
    pub const NAVIGATION_TITLE: &str = "Cancel the stacking batch?";
    /// The label of the button that stays in the folder.
    pub const KEEP_STACKING: &str = "Keep stacking";
    /// The label of the button that cancels the batch and leaves.
    pub const CANCEL_BATCH_AND_LEAVE: &str = "Cancel batch and leave";

    /// The heading of the Preferences modal.
    pub const PREFERENCES_TITLE: &str = "Preferences";
    /// The label of a Close button.
    pub const CLOSE: &str = "Close";
}
