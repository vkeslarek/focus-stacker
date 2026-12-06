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

    /// Every line below is the spec's text, character for character.
    #[test]
    fn api_text_lines_match_spec() {
        // Browser AC 3, 4, 6
        assert_eq!(loading_title(93), "93 photos, nothing grouped yet");
        assert_eq!(
            LOADING_BODY,
            "Group Automatically finds the focus brackets in this folder. You can fix any group by hand afterwards."
        );
        assert_eq!(LOADING_PREVIEWS, "Loading previews");
        assert_eq!(counter(21, 93), "21 / 93");
        assert_eq!(GROUPING_BUTTON, "Grouping…");
        assert_eq!(percent(0.46), "46%");
        assert_eq!(grouping_title(93), "Grouping 93 photos…");
        assert_eq!(
            GROUPING_BODY,
            "Comparing capture times and framing. Keep browsing while the folder is grouped."
        );
        assert_eq!(STOP, "Stop");
        assert_eq!(EMPTY_TITLE, "No images in this folder");
        assert_eq!(
            EMPTY_BODY,
            "Focus Stacker shows the RAW photos in the folder you open. Open the subfolder above, or choose another folder."
        );
        assert_eq!(OPEN_FOLDER, "Open folder…");
        assert_eq!(GROUP_AUTOMATICALLY, "Group Automatically");
        assert_eq!(FOCUS_STACKING, "Focus stacking");
        // Browser AC 2, 25
        assert_eq!(
            couldnt_decode("IMG_9769.CR3"),
            "Couldn't decode IMG_9769.CR3"
        );
        assert_eq!(couldnt_open("Trip"), "Couldn't open Trip");
        // Browser AC 7
        assert_eq!(drag_caption(3, "Group 2"), "Move 3 frames to Group 2");
        assert_eq!(drop_hint(3, "Group 2"), "Drop to add 3 frames to Group 2");
        assert_eq!(drag_caption(1, "Group 2"), "Move 1 frame to Group 2");
        // Browser AC 9, 14, 17
        assert_eq!(REGROUP_TITLE, "Regroup will replace your manual edits");
        assert_eq!(
            REGROUP_BODY,
            "Group Automatically rebuilds every group in this folder from scratch. The frames you moved and the group you made by hand will be lost."
        );
        assert_eq!((KEEP_MY_GROUPS, REGROUP), ("Keep my groups", "Regroup"));
        assert_eq!(NAV_TITLE, "Cancel the stacking batch?");
        assert_eq!(
            (KEEP_STACKING, CANCEL_BATCH_AND_LEAVE),
            ("Keep stacking", "Cancel batch and leave")
        );
        assert_eq!((PREFERENCES_TITLE, CLOSE), ("Preferences", "Close"));
        // Browser AC 11, 12, 18
        assert_eq!(BATCH_TITLE, "Focus stacking");
        assert_eq!(
            batch_detail("Group 2", CHIP_CHECKING, Some((14, 31))),
            "Group 2 · Checking frames… 14 / 31"
        );
        assert_eq!(
            batch_detail("Group 2", CHIP_ALIGNING, None),
            "Group 2 · Aligning…"
        );
        assert_eq!(batch_done(1, 3), "1 of 3 done");
        assert_eq!((SHOW, CANCEL), ("Show", "Cancel"));
        assert_eq!(
            [
                CHIP_STACKED,
                CHIP_ALIGNING,
                CHIP_CHECKING,
                CHIP_FUSING,
                CHIP_QUEUED
            ],
            ["Stacked", "Aligning", "Checking frames", "Fusing", "Queued"]
        );
        assert_eq!(LOCKED_NOTE, "Locked while stacking");
        assert_eq!(
            LOCKED_DELETE_TOOLTIP,
            "Locked while this group is in the stacking batch"
        );
        assert_eq!(show_file("IMG_9712_stack.tif"), "Show IMG_9712_stack.tif");
        // Browser AC 19
        assert_eq!(
            status_grouped(93, 3, 12),
            "93 photos · 3 groups · 12 ungrouped"
        );
        assert_eq!(status_grouped(1, 1, 0), "1 photo · 1 group · 0 ungrouped");
        assert_eq!(status_not_grouped(93), "93 photos · not grouped yet");
        assert_eq!(status_grouping(93), "93 photos · grouping…");
        assert_eq!(status_empty(2), "No images · 2 folders");
        assert_eq!(status_empty(1), "No images · 1 folder");
        assert_eq!(frames_selected(4), "4 frames selected");
        assert_eq!(frames_selected(1), "1 frame selected");
        assert_eq!(THUMBNAILS, "Thumbnails");
        // Browser AC 21, 23, folder tile (AD-017)
        assert_eq!(NEW_GROUP_FROM_SELECTION, "New group from selection");
        assert_eq!(REMOVE_FROM_GROUP, "Remove from group");
        assert_eq!(CLEAR_SELECTION, "Clear selection");
        assert_eq!(group_name(2), "Group 2");
        assert_eq!(frames(24), "24 frames");
        assert_eq!(
            range("IMG_0001.CR3", "IMG_0024.CR3"),
            "IMG_0001.CR3 – IMG_0024.CR3"
        );
        assert_eq!(DELETE_GROUP, "Delete group");
        assert_eq!(
            DELETE_GROUP_TOOLTIP,
            "Delete group (frames go back to Ungrouped)"
        );
        assert_eq!(UNGROUPED, "Ungrouped");
        assert_eq!(folder_meta(3), "3 photos");
        assert_eq!(UP_ONE_FOLDER, "Up one folder");
        assert_eq!(PREFERENCES, "Preferences");
        // U14
        let home = Path::new("/home/ana");
        assert_eq!(
            display_path(Path::new("/home/ana/Pictures/Trip"), Some(home)),
            "~/Pictures/Trip"
        );
        assert_eq!(display_path(home, Some(home)), "~");
        assert_eq!(
            display_path(Path::new("/mnt/disk"), Some(home)),
            "/mnt/disk"
        );

        // Wizard AC 1
        assert_eq!(WIZARD_TITLE, "Focus stacking");
        assert_eq!(wizard_subtitle(3, 60), "3 groups · 60 frames · 16-bit TIFF");
        assert_eq!(
            [STEP_FRAMES, STEP_METHOD, STEP_PROCESSING],
            ["Frames", "Method", "Processing"]
        );
        // Wizard AC 2-6
        assert_eq!(
            FRAMES_INTRO,
            "Frames are in focus order, near to far, and all start on. Switch off any you already know are bad; outliers are also checked automatically after alignment."
        );
        assert_eq!(frames_on(24, 22), "24 frames · 22 on");
        assert_eq!([ALL_ON, ALL_OFF, INVERT], ["All on", "All off", "Invert"]);
        assert_eq!(frame_index(7), "#07");
        assert_eq!(frame_index(18), "#18");
        assert_eq!(CANT_DECODE, "Can't decode");
        assert_eq!(frames_will_be_stacked(60), "60 frames will be stacked.");
        assert_eq!(
            needs_two_frames("Group 2"),
            "Group 2 needs at least 2 frames"
        );
        // Wizard AC 7-9
        assert_eq!(
            method_intro(3),
            "These settings apply to all 3 groups in this batch."
        );
        assert_eq!(RESET_TO_DEFAULTS, "Reset to defaults");
        assert_eq!(
            (ALIGNMENT, FUSION, DEFAULT),
            ("Alignment", "Fusion", "Default")
        );
        assert_eq!(
            OUTPUT_NOTE,
            "Output: one 16-bit TIFF per group, saved in the stacked folder."
        );
        assert_eq!((BACK, START_STACKING), ("Back", "Start stacking"));
        assert_eq!((LEVELS, ACTIVITY_WINDOW), ("Levels", "Activity window"));
        assert_eq!(
            [window_option(3), window_option(5), window_option(7)],
            ["3 × 3", "5 × 5", "7 × 7"]
        );
        // Wizard AC 11-13
        assert_eq!(stacking_heading(3), "Stacking 3 groups");
        assert_eq!(
            running_summary(1, 3, "Group 2", "checking frames"),
            "1 of 3 done · Group 2 checking frames"
        );
        assert_eq!(
            [PHASE_ALIGN, PHASE_CHECK, PHASE_FUSE],
            ["Align", "Check frames", "Fuse"]
        );
        assert_eq!(frames_in(31), "31 frames in");
        assert_eq!(
            LOCKED_FOOTER,
            "Groups in the batch stay locked in the main window until they finish."
        );
        assert_eq!(
            (MINIMIZE, MINIMIZE_TO_BAR),
            ("Minimize", "Minimize to progress bar")
        );
        assert_eq!(ALIGNING_FRAMES, "Aligning frames");
        assert_eq!(CHECKING_FOR_OUTLIERS, "Checking frames for outliers");
        assert_eq!(fusing_with(METHOD_DEPTH_MAP), "Fusing with the depth map");
        assert_eq!(fusing_with(METHOD_PYRAMID), "Fusing with the pyramid");
        assert_eq!(frame_check(2, 1), "Frame check: 2 excluded · 1 suspect");
        assert_eq!(waiting_for("Group 1"), "Waiting for Group 1");
        // Wizard AC 14, 15
        assert_eq!(BATCH_CANCELLED, "Batch cancelled");
        assert_eq!(cancelled_summary(1, 2), "1 stacked · 2 cancelled");
        assert_eq!(CANCELLED_ROW, "Cancelled. Nothing was written.");
        assert_eq!(BATCH_FINISHED, "Batch finished");
        assert_eq!(finished_summary(2, 1), "2 stacked · 1 failed");
        assert_eq!(fused_of(21, 23), "21 of 23 fused");
        assert_eq!([CHIP_DONE, CHIP_FAILED], ["Done", "Failed"]);
        assert_eq!(
            (SHOW_IN_FOLDER, OPEN_OUTPUT_FOLDER),
            ("Show in folder", "Open output folder")
        );
        // Wizard AC 16, 17
        assert_eq!(FRAMES_LEFT_OUT, "Frames left out");
        assert_eq!(check_summary(2, 1), "2 excluded · 1 suspect");
        assert_eq!(frame_number(18), "Frame #18");
        assert_eq!(frame_number(5), "Frame #05");
        assert_eq!([BADGE_EXCLUDED, BADGE_SUSPECT], ["Excluded", "Suspect"]);
        assert_eq!(
            SUSPECT_WARNING,
            "Used in the fusion. Check this area in the result."
        );
        assert_eq!([SWITCH_USED, SWITCH_LEFT_OUT], ["Used", "Left out"]);
        assert_eq!(
            refuse_note("IMG_9712_stack.tif", false),
            "Re-fuse reuses this group’s alignment and only redoes the fusion. It’s quick and overwrites IMG_9712_stack.tif."
        );
        assert_eq!(
            refuse_note("IMG_9712_stack.tif", true),
            "Changes ready. Re-fuse reuses this group’s alignment and only redoes the fusion. It’s quick and overwrites IMG_9712_stack.tif."
        );
        assert_eq!(REFUSE_GROUP, "Re-fuse group");
        assert_eq!(
            refusing_summary(2, 1, "Group 1"),
            "2 stacked · 1 failed · re-fusing Group 1"
        );
        assert_eq!(CHIP_REFUSING, "Re-fusing");
        assert_eq!(PHASE_ALIGN_REUSED, "Align · reused");
        assert_eq!(REFUSING_DETAIL, "Re-fusing with the saved alignment");
        assert_eq!(
            refusing_note("IMG_9712_stack.tif"),
            "Re-fusing with the saved alignment. IMG_9712_stack.tif is replaced when it finishes; the other groups are untouched."
        );
        assert_eq!(REFUSING_BUTTON, "Re-fusing…");
        assert_eq!(
            refusing_footer("Group 1"),
            "Re-fusing Group 1. You can close; it keeps running in the main window."
        );
    }
}
