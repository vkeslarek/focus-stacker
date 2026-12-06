//! The regroup, leave-during-batch and preferences dialog sentences.

/// The sentences of the regroup, leave-during-batch and preferences dialogs.
pub struct DialogText;

impl DialogText {
    pub const REGROUP_TITLE: &str = "Regroup will replace your manual edits";
    pub const REGROUP_BODY: &str = "Group Automatically rebuilds every group in this folder from scratch. The frames you moved and the group you made by hand will be lost.";
    pub const KEEP_GROUPS: &str = "Keep my groups";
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

    pub const NAVIGATION_TITLE: &str = "Cancel the stacking batch?";
    pub const KEEP_STACKING: &str = "Keep stacking";
    pub const CANCEL_BATCH_AND_LEAVE: &str = "Cancel batch and leave";

    pub const PREFERENCES_TITLE: &str = "Preferences";
    pub const CLOSE: &str = "Close";
}
