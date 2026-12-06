//! The copy of the screens: one function or constant per sentence the spec
//! names (Browser AC 1-27, Wizard AC 1-20), written exactly as the spec writes
//! it, with `…`, `’`, `·`, `×` and `–`. Presenters call these; nothing else
//! formats a sentence.

mod batch;
mod browser;
mod dialogs;
mod plural;
mod processing;
mod status;
mod wizard;

pub use batch::*;
pub use browser::*;
pub use dialogs::*;
pub use plural::*;
pub use processing::*;
pub use status::*;
pub use wizard::*;

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// The browser lines of the specification from the loading state to the dialogs, character for
    /// character.
    #[test]
    fn api_text_lines_match_the_specification_browser_part_one() {
        // Browser AC 3, 4, 6
        assert_eq!(
            BrowserText::loading_title(93),
            "93 photos, nothing grouped yet"
        );
        assert_eq!(
            BrowserText::LOADING_BODY,
            "Group Automatically finds the focus brackets in this folder. You can fix any group by hand afterwards."
        );
        assert_eq!(BrowserText::LOADING_PREVIEWS, "Loading previews");
        assert_eq!(BrowserText::counter(21, 93), "21 / 93");
        assert_eq!(StatusText::GROUPING_BUTTON, "Grouping…");
        assert_eq!(StatusText::percent(0.46), "46%");
        assert_eq!(BrowserText::grouping_title(93), "Grouping 93 photos…");
        assert_eq!(
            BrowserText::GROUPING_BODY,
            "Comparing capture times and framing. Keep browsing while the folder is grouped."
        );
        assert_eq!(BrowserText::STOP, "Stop");
        assert_eq!(BrowserText::EMPTY_TITLE, "No images in this folder");
        assert_eq!(
            BrowserText::EMPTY_BODY,
            "Focus Stacker shows the RAW photos in the folder you open. Open the subfolder above, or choose another folder."
        );
        assert_eq!(StatusText::OPEN_FOLDER, "Open folder…");
        assert_eq!(StatusText::GROUP_AUTOMATICALLY, "Group Automatically");
        assert_eq!(StatusText::FOCUS_STACKING, "Focus stacking");
        // Browser AC 2, 25
        assert_eq!(
            BrowserText::could_not_decode("IMG_9769.CR3"),
            "Couldn't decode IMG_9769.CR3"
        );
        assert_eq!(BrowserText::could_not_open("Trip"), "Couldn't open Trip");
        // Browser AC 7
        assert_eq!(
            BrowserText::drag_caption(3, "Group 2"),
            "Move 3 frames to Group 2"
        );
        assert_eq!(
            BrowserText::drop_hint(3, "Group 2"),
            "Drop to add 3 frames to Group 2"
        );
        assert_eq!(
            BrowserText::drag_caption(1, "Group 2"),
            "Move 1 frame to Group 2"
        );
        // Browser AC 9, 14, 17
        assert_eq!(
            DialogText::REGROUP_TITLE,
            "Regroup will replace your manual edits"
        );
        assert_eq!(
            DialogText::REGROUP_BODY,
            "Group Automatically rebuilds every group in this folder from scratch. The frames you moved and the group you made by hand will be lost."
        );
        assert_eq!(
            (DialogText::KEEP_GROUPS, DialogText::REGROUP),
            ("Keep my groups", "Regroup")
        );
        assert_eq!(DialogText::NAVIGATION_TITLE, "Cancel the stacking batch?");
        assert_eq!(
            (
                DialogText::KEEP_STACKING,
                DialogText::CANCEL_BATCH_AND_LEAVE
            ),
            ("Keep stacking", "Cancel batch and leave")
        );
        assert_eq!(
            (DialogText::PREFERENCES_TITLE, DialogText::CLOSE),
            ("Preferences", "Close")
        );
    }

    /// The rest of the browser lines of the specification, character for character.
    #[test]
    fn api_text_lines_match_the_specification_browser_part_two() {
        // Browser AC 11, 12, 18
        assert_eq!(BatchText::BATCH_TITLE, "Focus stacking");
        assert_eq!(
            BatchText::batch_detail("Group 2", BatchText::CHIP_CHECKING, Some((14, 31))),
            "Group 2 · Checking frames… 14 / 31"
        );
        assert_eq!(
            BatchText::batch_detail("Group 2", BatchText::CHIP_ALIGNING, None),
            "Group 2 · Aligning…"
        );
        assert_eq!(BatchText::batch_done(1, 3), "1 of 3 done");
        assert_eq!((BatchText::SHOW, BatchText::CANCEL), ("Show", "Cancel"));
        assert_eq!(
            [
                BatchText::CHIP_STACKED,
                BatchText::CHIP_ALIGNING,
                BatchText::CHIP_CHECKING,
                BatchText::CHIP_FUSING,
                BatchText::CHIP_QUEUED
            ],
            ["Stacked", "Aligning", "Checking frames", "Fusing", "Queued"]
        );
        assert_eq!(BrowserText::LOCKED_NOTE, "Locked while stacking");
        assert_eq!(
            BrowserText::LOCKED_DELETE_TOOLTIP,
            "Locked while this group is in the stacking batch"
        );
        assert_eq!(
            BrowserText::show_file("IMG_9712_stack.tif"),
            "Show IMG_9712_stack.tif"
        );
        // Browser AC 19
        assert_eq!(
            StatusText::status_grouped(93, 3, 12),
            "93 photos · 3 groups · 12 ungrouped"
        );
        assert_eq!(
            StatusText::status_grouped(1, 1, 0),
            "1 photo · 1 group · 0 ungrouped"
        );
        assert_eq!(
            StatusText::status_not_grouped(93),
            "93 photos · not grouped yet"
        );
        assert_eq!(StatusText::status_grouping(93), "93 photos · grouping…");
        assert_eq!(StatusText::status_empty(2), "No images · 2 folders");
        assert_eq!(StatusText::status_empty(1), "No images · 1 folder");
        assert_eq!(StatusText::frames_selected(4), "4 frames selected");
        assert_eq!(StatusText::frames_selected(1), "1 frame selected");
        assert_eq!(StatusText::THUMBNAILS, "Thumbnails");
        // Browser AC 21, 23, folder tile (AD-017)
        assert_eq!(
            BrowserText::NEW_GROUP_FROM_SELECTION,
            "New group from selection"
        );
        assert_eq!(BrowserText::REMOVE_FROM_GROUP, "Remove from group");
        assert_eq!(BrowserText::CLEAR_SELECTION, "Clear selection");
        assert_eq!(BrowserText::group_name(2), "Group 2");
        assert_eq!(Plural::frames(24), "24 frames");
        assert_eq!(
            BrowserText::range("IMG_0001.CR3", "IMG_0024.CR3"),
            "IMG_0001.CR3 – IMG_0024.CR3"
        );
        assert_eq!(BrowserText::DELETE_GROUP, "Delete group");
        assert_eq!(
            BrowserText::DELETE_GROUP_TOOLTIP,
            "Delete group (frames go back to Ungrouped)"
        );
        assert_eq!(BrowserText::UNGROUPED, "Ungrouped");
        assert_eq!(BrowserText::folder_details(Some(3)), "3 photos");
        assert_eq!(StatusText::UP_ONE_FOLDER, "Up one folder");
        assert_eq!(StatusText::PREFERENCES, "Preferences");
        // U14
        let home = Path::new("/home/ana");
        assert_eq!(
            BrowserText::display_path(Path::new("/home/ana/Pictures/Trip"), Some(home)),
            "~/Pictures/Trip"
        );
        assert_eq!(BrowserText::display_path(home, Some(home)), "~");
        assert_eq!(
            BrowserText::display_path(Path::new("/mnt/disk"), Some(home)),
            "/mnt/disk"
        );
    }

    /// The wizard title and step names and the Frames and Method lines of the specification
    /// (Wizard AC 1-9), character for character.
    #[test]
    fn api_text_lines_match_the_specification_wizard_part_one() {
        // Wizard AC 1
        assert_eq!(WizardText::WIZARD_TITLE, "Focus stacking");
        assert_eq!(
            WizardText::wizard_subtitle(3, 60),
            "3 groups · 60 frames · 16-bit TIFF"
        );
        assert_eq!(
            [
                WizardText::STEP_FRAMES,
                WizardText::STEP_METHOD,
                WizardText::STEP_PROCESSING
            ],
            ["Frames", "Method", "Processing"]
        );
        // Wizard AC 2-6
        assert_eq!(
            WizardText::FRAMES_INTRODUCTION,
            "Frames are in focus order, near to far, and all start on. Switch off any you already know are bad; outliers are also checked automatically after alignment."
        );
        assert_eq!(WizardText::frames_on(24, 22), "24 frames · 22 on");
        assert_eq!(
            [WizardText::ALL_ON, WizardText::ALL_OFF, WizardText::INVERT],
            ["All on", "All off", "Invert"]
        );
        assert_eq!(WizardText::frame_index(7), "#07");
        assert_eq!(WizardText::frame_index(18), "#18");
        assert_eq!(WizardText::CANNOT_DECODE, "Can't decode");
        assert_eq!(
            WizardText::frames_will_be_stacked(60),
            "60 frames will be stacked."
        );
        assert_eq!(
            WizardText::needs_two_frames("Group 2"),
            "Group 2 needs at least 2 frames"
        );
        // Wizard AC 7-9
        assert_eq!(
            WizardText::method_introduction(3),
            "These settings apply to all 3 groups in this batch."
        );
        assert_eq!(WizardText::RESET_TO_DEFAULTS, "Reset to defaults");
        assert_eq!(
            (
                WizardText::ALIGNMENT,
                WizardText::FUSION,
                WizardText::DEFAULT
            ),
            ("Alignment", "Fusion", "Default")
        );
        assert_eq!(
            WizardText::OUTPUT_NOTE,
            "Output: one 16-bit TIFF per group, saved in the stacked folder."
        );
        assert_eq!(
            (WizardText::BACK, WizardText::START_STACKING),
            ("Back", "Start stacking")
        );
        assert_eq!(
            (WizardText::LEVELS, WizardText::ACTIVITY_WINDOW),
            ("Levels", "Activity window")
        );
        assert_eq!(
            [
                WizardText::window_option(3),
                WizardText::window_option(5),
                WizardText::window_option(7)
            ],
            ["3 × 3", "5 × 5", "7 × 7"]
        );
    }

    /// The Processing lines of the specification for a running batch (Wizard AC 11-15), character
    /// for character.
    #[test]
    fn api_text_lines_match_the_specification_wizard_part_two() {
        // Wizard AC 11-13
        assert_eq!(ProcessingText::stacking_heading(3), "Stacking 3 groups");
        assert_eq!(
            ProcessingText::running_summary(1, 3, "Group 2", "checking frames"),
            "1 of 3 done · Group 2 checking frames"
        );
        assert_eq!(
            [
                ProcessingText::PHASE_ALIGN,
                ProcessingText::PHASE_CHECK,
                ProcessingText::PHASE_FUSE
            ],
            ["Align", "Check frames", "Fuse"]
        );
        assert_eq!(ProcessingText::frames_in(31), "31 frames in");
        assert_eq!(
            ProcessingText::LOCKED_FOOTER,
            "Groups in the batch stay locked in the main window until they finish."
        );
        assert_eq!(
            (ProcessingText::MINIMIZE, WizardText::MINIMIZE_TO_BAR),
            ("Minimize", "Minimize to progress bar")
        );
        assert_eq!(ProcessingText::ALIGNING_FRAMES, "Aligning frames");
        assert_eq!(
            ProcessingText::CHECKING_FOR_OUTLIERS,
            "Checking frames for outliers"
        );
        assert_eq!(
            ProcessingText::fusing_with(ProcessingText::METHOD_DEPTH_MAP),
            "Fusing with the depth map"
        );
        assert_eq!(
            ProcessingText::fusing_with(ProcessingText::METHOD_PYRAMID),
            "Fusing with the pyramid"
        );
        assert_eq!(
            ProcessingText::frame_check(2, 1),
            "Frame check: 2 excluded · 1 suspect"
        );
        assert_eq!(
            ProcessingText::waiting_for("Group 1"),
            "Waiting for Group 1"
        );
        // Wizard AC 14, 15
        assert_eq!(ProcessingText::BATCH_CANCELLED, "Batch cancelled");
        assert_eq!(
            ProcessingText::cancelled_summary(1, 2),
            "1 stacked · 2 cancelled"
        );
        assert_eq!(
            ProcessingText::CANCELLED_ROW,
            "Cancelled. Nothing was written."
        );
        assert_eq!(ProcessingText::BATCH_FINISHED, "Batch finished");
        assert_eq!(
            ProcessingText::finished_summary(2, 1),
            "2 stacked · 1 failed"
        );
        assert_eq!(ProcessingText::fused_of(21, 23), "21 of 23 fused");
        assert_eq!(
            [ProcessingText::CHIP_DONE, ProcessingText::CHIP_FAILED],
            ["Done", "Failed"]
        );
        assert_eq!(
            (
                ProcessingText::SHOW_IN_FOLDER,
                ProcessingText::OPEN_OUTPUT_FOLDER
            ),
            ("Show in folder", "Open output folder")
        );
    }

    /// The Processing lines for frames left out and fusing a group again (Wizard AC 16, 17),
    /// character for character.
    #[test]
    fn api_text_lines_match_the_specification_wizard_part_three() {
        // Wizard AC 16, 17
        assert_eq!(ProcessingText::FRAMES_LEFT_OUT, "Frames left out");
        assert_eq!(
            ProcessingText::check_summary(2, 1),
            "2 excluded · 1 suspect"
        );
        assert_eq!(ProcessingText::frame_number(18), "Frame #18");
        assert_eq!(ProcessingText::frame_number(5), "Frame #05");
        assert_eq!(
            [
                ProcessingText::BADGE_EXCLUDED,
                ProcessingText::BADGE_SUSPECT
            ],
            ["Excluded", "Suspect"]
        );
        assert_eq!(
            ProcessingText::SUSPECT_WARNING,
            "Used in the fusion. Check this area in the result."
        );
        assert_eq!(
            [ProcessingText::SWITCH_USED, ProcessingText::SWITCH_LEFT_OUT],
            ["Used", "Left out"]
        );
        assert_eq!(
            ProcessingText::refuse_note("IMG_9712_stack.tif", false),
            "Re-fuse reuses this group’s alignment and only redoes the fusion. It’s quick and overwrites IMG_9712_stack.tif."
        );
        assert_eq!(
            ProcessingText::refuse_note("IMG_9712_stack.tif", true),
            "Changes ready. Re-fuse reuses this group’s alignment and only redoes the fusion. It’s quick and overwrites IMG_9712_stack.tif."
        );
        assert_eq!(ProcessingText::REFUSE_GROUP, "Re-fuse group");
        assert_eq!(
            ProcessingText::refusing_summary(2, 1, "Group 1"),
            "2 stacked · 1 failed · re-fusing Group 1"
        );
        assert_eq!(ProcessingText::CHIP_REFUSING, "Re-fusing");
        assert_eq!(ProcessingText::PHASE_ALIGN_REUSED, "Align · reused");
        assert_eq!(
            ProcessingText::REFUSING_DETAIL,
            "Re-fusing with the saved alignment"
        );
        assert_eq!(
            ProcessingText::refusing_note("IMG_9712_stack.tif"),
            "Re-fusing with the saved alignment. IMG_9712_stack.tif is replaced when it finishes; the other groups are untouched."
        );
        assert_eq!(ProcessingText::REFUSING_BUTTON, "Re-fusing…");
        assert_eq!(
            ProcessingText::refusing_footer("Group 1"),
            "Re-fusing Group 1. You can close; it keeps running in the main window."
        );
    }
}
