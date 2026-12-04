//! The copy of the screens: one function or constant per sentence the spec
//! names (Browser AC 1-27, Wizard AC 1-20), written exactly as the spec writes
//! it, with `…`, `’`, `·`, `×` and `–`. Presenters call these; nothing else
//! formats a sentence.

use crate::outlier::{Metric, MetricValue};
use std::path::Path;

/// "1 frame", "3 frames".
fn count(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

pub fn photos(n: usize) -> String {
    count(n, "photo", "photos")
}

pub fn frames(n: usize) -> String {
    count(n, "frame", "frames")
}

fn groups(n: usize) -> String {
    count(n, "group", "groups")
}

/// A path as the user reads it: the home directory is `~` (U14).
pub fn display_path(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|h| path.strip_prefix(h).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

// ---- Toolbar and status bar ----

pub const UP_ONE_FOLDER: &str = "Up one folder";
pub const OPEN_FOLDER: &str = "Open folder…";
pub const GROUP_AUTOMATICALLY: &str = "Group Automatically";
pub const GROUPING_BUTTON: &str = "Grouping…";
pub const FOCUS_STACKING: &str = "Focus stacking";
pub const PREFERENCES: &str = "Preferences";
pub const THUMBNAILS: &str = "Thumbnails";

/// "46%".
pub fn percent(fraction: f32) -> String {
    format!("{}%", (fraction.clamp(0.0, 1.0) * 100.0).round() as u32)
}

pub fn status_grouped(photos_n: usize, groups_n: usize, ungrouped: usize) -> String {
    format!(
        "{} · {} · {ungrouped} ungrouped",
        photos(photos_n),
        groups(groups_n)
    )
}

pub fn status_not_grouped(photos_n: usize) -> String {
    format!("{} · not grouped yet", photos(photos_n))
}

pub fn status_grouping(photos_n: usize) -> String {
    format!("{} · grouping…", photos(photos_n))
}

pub fn status_empty(folders: usize) -> String {
    format!("No images · {}", count(folders, "folder", "folders"))
}

pub fn frames_selected(k: usize) -> String {
    format!("{} selected", frames(k))
}

// ---- Folder tiles, cards and the empty state ----

/// The meta line of a folder tile (AD-017).
pub fn folder_meta(photos_n: usize) -> String {
    photos(photos_n)
}

pub fn loading_title(n: usize) -> String {
    format!("{}, nothing grouped yet", photos(n))
}

pub const LOADING_BODY: &str = "Group Automatically finds the focus brackets in this folder. You can fix any group by hand afterwards.";
pub const LOADING_PREVIEWS: &str = "Loading previews";

pub fn counter(done: usize, total: usize) -> String {
    format!("{done} / {total}")
}

pub fn grouping_title(n: usize) -> String {
    format!("Grouping {}…", photos(n))
}

pub const GROUPING_BODY: &str =
    "Comparing capture times and framing. Keep browsing while the folder is grouped.";
pub const STOP: &str = "Stop";

pub const EMPTY_TITLE: &str = "No images in this folder";
pub const EMPTY_BODY: &str = "Focus Stacker shows the RAW photos in the folder you open. Open the subfolder above, or choose another folder.";

pub fn couldnt_open(folder: &str) -> String {
    format!("Couldn't open {folder}")
}

pub fn couldnt_decode(file: &str) -> String {
    format!("Couldn't decode {file}")
}

// ---- Group sections and the selection bar ----

pub const UNGROUPED: &str = "Ungrouped";
pub const LOCKED_NOTE: &str = "Locked while stacking";
pub const DELETE_GROUP: &str = "Delete group";
pub const DELETE_GROUP_TOOLTIP: &str = "Delete group (frames go back to Ungrouped)";
pub const LOCKED_DELETE_TOOLTIP: &str = "Locked while this group is in the stacking batch";

// New groups are named by the library with this pattern.
#[allow(dead_code)]
pub fn group_name(n: u32) -> String {
    format!("Group {n}")
}

/// The accessible label of a group's checkbox.
pub fn select_group(name: &str) -> String {
    format!("Select {name}")
}

pub fn range(first: &str, last: &str) -> String {
    format!("{first} – {last}")
}

pub fn show_file(name: &str) -> String {
    format!("Show {name}")
}

pub const NEW_GROUP_FROM_SELECTION: &str = "New group from selection";
pub const REMOVE_FROM_GROUP: &str = "Remove from group";
pub const CLEAR_SELECTION: &str = "Clear selection";

// Used by the drag preview query of the facade.
#[allow(dead_code)]
pub fn drag_caption(n: usize, group: &str) -> String {
    format!("Move {} to {group}", frames(n))
}

#[allow(dead_code)]
pub fn drop_hint(n: usize, group: &str) -> String {
    format!("Drop to add {} to {group}", frames(n))
}

// ---- Dialogs and the batch bar ----

pub const REGROUP_TITLE: &str = "Regroup will replace your manual edits";
pub const REGROUP_BODY: &str = "Group Automatically rebuilds every group in this folder from scratch. The frames you moved and the group you made by hand will be lost.";
pub const KEEP_MY_GROUPS: &str = "Keep my groups";
pub const REGROUP: &str = "Regroup";

/// "A", "A and B", "A, B and C".
fn join_names(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

/// The text of the leave-during-batch question: which groups are saved and
/// which, with the phase they are in, will be cancelled (Browser AC 14).
pub fn nav_body(saved: &[String], cancelled: &[(String, String)]) -> String {
    let mut body = "Opening another folder stops the batch.".to_owned();
    match saved {
        [] => {}
        [one] => body.push_str(&format!(" {one} is already saved.")),
        many => body.push_str(&format!(" {} are already saved.", join_names(many))),
    }
    if !cancelled.is_empty() {
        let named: Vec<String> = cancelled
            .iter()
            .map(|(name, phase)| format!("{name} ({phase})"))
            .collect();
        body.push_str(&format!(" {} will be cancelled.", join_names(&named)));
    }
    body
}

pub const NAV_TITLE: &str = "Cancel the stacking batch?";
pub const KEEP_STACKING: &str = "Keep stacking";
pub const CANCEL_BATCH_AND_LEAVE: &str = "Cancel batch and leave";

pub const PREFERENCES_TITLE: &str = "Preferences";
pub const CLOSE: &str = "Close";

pub const BATCH_TITLE: &str = "Focus stacking";
pub const SHOW: &str = "Show";
pub const CANCEL: &str = "Cancel";

/// "Group 2 · Checking frames…" with the count "14 / 31" after it.
pub fn batch_detail(group: &str, phase: &str, progress: Option<(usize, usize)>) -> String {
    match progress {
        Some((d, t)) => format!("{group} · {phase}… {}", counter(d, t)),
        None => format!("{group} · {phase}…"),
    }
}

pub fn batch_done(done: usize, total: usize) -> String {
    format!("{done} of {total} done")
}

pub const CHIP_STACKED: &str = "Stacked";
pub const CHIP_ALIGNING: &str = "Aligning";
pub const CHIP_CHECKING: &str = "Checking frames";
pub const CHIP_FUSING: &str = "Fusing";
pub const CHIP_QUEUED: &str = "Queued";

// ---- Wizard shell ----

pub const WIZARD_TITLE: &str = "Focus stacking";
pub const STEP_FRAMES: &str = "Frames";
pub const STEP_METHOD: &str = "Method";
pub const STEP_PROCESSING: &str = "Processing";
pub const MINIMIZE_TO_BAR: &str = "Minimize to progress bar";

pub fn wizard_subtitle(group_count: usize, frame_count: usize) -> String {
    format!(
        "{} · {} · 16-bit TIFF",
        groups(group_count),
        frames(frame_count)
    )
}

// ---- Frames step ----

pub const FRAMES_INTRO: &str = "Frames are in focus order, near to far, and all start on. Switch off any you already know are bad; outliers are also checked automatically after alignment.";
pub const ALL_ON: &str = "All on";
pub const ALL_OFF: &str = "All off";
pub const INVERT: &str = "Invert";
pub const CANT_DECODE: &str = "Can't decode";

/// "24 frames · 22 on".
pub fn frames_on(total: usize, on: usize) -> String {
    format!("{} · {on} on", frames(total))
}

pub fn frame_index(n: usize) -> String {
    format!("#{n:02}")
}

pub fn frames_will_be_stacked(k: usize) -> String {
    format!("{} will be stacked.", frames(k))
}

pub fn needs_two_frames(group: &str) -> String {
    format!("{group} needs at least 2 frames")
}

// ---- Method step ----

pub fn method_intro(group_count: usize) -> String {
    if group_count == 1 {
        "These settings apply to the group in this batch.".to_owned()
    } else {
        format!("These settings apply to all {group_count} groups in this batch.")
    }
}

pub const RESET_TO_DEFAULTS: &str = "Reset to defaults";
pub const ALIGNMENT: &str = "Alignment";
pub const FUSION: &str = "Fusion";
pub const DEFAULT: &str = "Default";
pub const OUTPUT_NOTE: &str = "Output: one 16-bit TIFF per group, saved in the stacked folder.";
pub const NEXT: &str = "Next";
pub const BACK: &str = "Back";
pub const START_STACKING: &str = "Start stacking";
pub const LEVELS: &str = "Levels";
pub const ACTIVITY_WINDOW: &str = "Activity window";

pub const ALIGNMENT_DESCRIPTION: &str = "How frames are lined up before fusing. Refocusing makes each frame slightly larger or smaller, so some correction is almost always needed.";
pub const FUSION_DESCRIPTION: &str =
    "How the sharp parts of each frame are combined into one image.";

pub const TRANSFORM_AUTO: (&str, &str) = (
    "Auto",
    "Starts with the simplest model and steps up only when frames don’t line up.",
);
pub const TRANSFORM_REPOSITION: (&str, &str) = (
    "Reposition",
    "Shift only. For a rail or stage that moves without any focus breathing.",
);
pub const TRANSFORM_SCALE: (&str, &str) = (
    "Scale + translation",
    "Shift and zoom. Corrects focus breathing on a still subject; the usual pick for macro.",
);
pub const TRANSFORM_SIMILARITY: (&str, &str) = (
    "Similarity",
    "Adds rotation. For handheld sequences or a stage that twists slightly.",
);
pub const TRANSFORM_PERSPECTIVE: (&str, &str) = (
    "Perspective",
    "Full perspective correction for tilted setups. Slowest, and can bend the edges.",
);
pub const FUSION_DEPTH_MAP: (&str, &str) = (
    "Depth map",
    "Takes each pixel from its sharpest frame. Clean, natural colour; best for solid subjects.",
);
pub const FUSION_PYRAMID: (&str, &str) = (
    "Pyramid",
    "Blends detail from all frames at several scales. Keeps hairs and bristles, may add halos.",
);

pub const SMOOTHING_RADIUS: &str = "Smoothing radius";
pub const SMOOTHING_RADIUS_HELP: &str = "Evens out the depth map so stray pixels don’t jump between frames. Raise it if you see speckles; lower it to keep fine edges.";
pub const TRANSITION_WIDTH: &str = "Transition width";
pub const TRANSITION_WIDTH_HELP: &str = "How many neighbouring frames are blended where focus changes. Wider hides seams; narrower keeps edges crisp.";
pub const LEVELS_HELP: &str = "How many scales each frame is split into. More levels cope with large out-of-focus areas; fewer are faster.";
pub const ACTIVITY_WINDOW_HELP: &str = "The area used to judge which frame is sharpest at each point. Larger is steadier on noisy frames; smaller keeps the finest texture.";

/// "16 px".
pub fn pixels(n: u32) -> String {
    format!("{n} px")
}

/// "2.0 frames", "1.0 frame".
pub fn frames_wide(width: f32) -> String {
    let unit = if width == 1.0 { "frame" } else { "frames" };
    format!("{width:.1} {unit}")
}

/// "6 levels", "1 level".
pub fn levels(n: u32) -> String {
    if n == 1 {
        "1 level".to_owned()
    } else {
        format!("{n} levels")
    }
}

/// "3 × 3".
pub fn window_option(n: u32) -> String {
    format!("{n} × {n}")
}

// ---- Processing ----

pub fn stacking_heading(group_count: usize) -> String {
    format!("Stacking {}", groups(group_count))
}

pub const BATCH_FINISHED: &str = "Batch finished";
pub const BATCH_CANCELLED: &str = "Batch cancelled";

/// "1 of 3 done · Group 2 checking frames".
pub fn running_summary(done: usize, total: usize, group: &str, phase: &str) -> String {
    format!("{} · {group} {phase}", batch_done(done, total))
}

pub fn finished_summary(stacked: usize, failed: usize) -> String {
    format!("{stacked} stacked · {failed} failed")
}

pub fn cancelled_summary(stacked: usize, cancelled: usize) -> String {
    format!("{stacked} stacked · {cancelled} cancelled")
}

pub fn refusing_summary(stacked: usize, failed: usize, group: &str) -> String {
    format!("{stacked} stacked · {failed} failed · re-fusing {group}")
}

pub const PHASE_ALIGN: &str = "Align";
pub const PHASE_ALIGN_REUSED: &str = "Align · reused";
pub const PHASE_CHECK: &str = "Check frames";
pub const PHASE_FUSE: &str = "Fuse";

pub fn frames_in(m: usize) -> String {
    format!("{} in", frames(m))
}

pub fn fused_of(kept: usize, total: usize) -> String {
    format!("{kept} of {total} fused")
}

pub const CHIP_ALIGNING_ROW: &str = "Aligning";
pub const CHIP_DONE: &str = "Done";
pub const CHIP_FAILED: &str = "Failed";
pub const CHIP_REFUSING: &str = "Re-fusing";
pub const CHIP_CANCELLED: &str = "Cancelled";
pub const WAITING_TO_START: &str = "Waiting to start";

pub const ALIGNING_FRAMES: &str = "Aligning frames";
pub const CHECKING_FOR_OUTLIERS: &str = "Checking frames for outliers";
pub const REFUSING_DETAIL: &str = "Re-fusing with the saved alignment";
pub const CANCELLED_ROW: &str = "Cancelled. Nothing was written.";

pub fn fusing_with(method: &str) -> String {
    format!("Fusing with {method}")
}

pub const METHOD_DEPTH_MAP: &str = "the depth map";
pub const METHOD_PYRAMID: &str = "the pyramid";

pub fn excluded(n: usize) -> String {
    format!("{n} excluded")
}

pub fn suspect(n: usize) -> String {
    format!("{n} suspect")
}

pub const FRAME_CHECK_LABEL: &str = "Frame check:";

// The row shows the label and the counts as separate parts; the joined
// sentence is what the spec writes.
#[allow(dead_code)]
pub fn frame_check(excluded: usize, suspect: usize) -> String {
    format!("{FRAME_CHECK_LABEL} {}", check_summary(excluded, suspect))
}

pub fn waiting_for(previous: &str) -> String {
    format!("Waiting for {previous}")
}

pub const SHOW_IN_FOLDER: &str = "Show in folder";
pub const OPEN_OUTPUT_FOLDER: &str = "Open output folder";
pub const MINIMIZE: &str = "Minimize";
pub const LOCKED_FOOTER: &str =
    "Groups in the batch stay locked in the main window until they finish.";

pub fn refusing_footer(group: &str) -> String {
    format!("Re-fusing {group}. You can close; it keeps running in the main window.")
}

// ---- Frames left out ----

pub const FRAMES_LEFT_OUT: &str = "Frames left out";
pub const BADGE_EXCLUDED: &str = "Excluded";
pub const BADGE_SUSPECT: &str = "Suspect";
pub const SUSPECT_WARNING: &str = "Used in the fusion. Check this area in the result.";
pub const SWITCH_USED: &str = "Used";
pub const SWITCH_LEFT_OUT: &str = "Left out";
pub const REFUSE_GROUP: &str = "Re-fuse group";
pub const REFUSING_BUTTON: &str = "Re-fusing…";

/// The deciding metrics of a frame in mono: "scene match 0.41 · local motion 7.2% of area".
pub fn metrics_line(deciding: &[MetricValue]) -> String {
    let one = |m: &MetricValue| {
        let v = m.value;
        let value = match m.metric {
            Metric::Inliers => format!("{v:.0}"),
            Metric::InlierRatio
            | Metric::Zncc
            | Metric::GradientOrientation
            | Metric::PerspectiveGain => format!("{v:.2}"),
            Metric::InlierRmse | Metric::TileMedianResidual => format!("{v:.1} px"),
            Metric::InlierCoverage => format!("{v:.0} cells"),
            Metric::Scale => format!("×{v:.3}"),
            Metric::Rotation => format!("{v:.1}°"),
            Metric::Translation => format!("{:.1}% of diagonal", v * 100.0),
            Metric::TileOutlierFraction | Metric::TileCoherentCluster => {
                format!("{:.1}% of area", v * 100.0)
            }
            Metric::AlignmentFailed => return m.metric.short_label().to_owned(),
        };
        format!("{} {value}", m.metric.short_label())
    };
    deciding.iter().map(one).collect::<Vec<_>>().join(" · ")
}

#[allow(dead_code)]
pub fn check_summary(excluded: usize, suspect: usize) -> String {
    format!("{excluded} excluded · {suspect} suspect")
}

pub fn frame_number(n: usize) -> String {
    format!("Frame #{n:02}")
}

/// The note under the list; `changed` once a switch differs from its start.
pub fn refuse_note(output_file: &str, changed: bool) -> String {
    let note = format!(
        "Re-fuse reuses this group’s alignment and only redoes the fusion. It’s quick and overwrites {output_file}."
    );
    if changed {
        format!("Changes ready. {note}")
    } else {
        note
    }
}

pub fn refusing_note(output_file: &str) -> String {
    format!(
        "Re-fusing with the saved alignment. {output_file} is replaced when it finishes; the other groups are untouched."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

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
