//! Metadata rules of the grouping cascade (steps 1 and 2) and the table of
//! thresholds the whole cascade reads. The values are starting values from
//! the research; the real-data calibration adjusts them here and nowhere else.

use crate::io::metadata::FrameMetadata;

/// Every threshold of the grouping cascade.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thresholds {
    /// Focal lengths differing by more than this fraction cut the group.
    pub focal_tolerance: f32,
    /// A time gap below this many seconds never cuts.
    pub time_gap_floor_seconds: i64,
    /// A gap above this multiple of the group's median gap cuts.
    pub time_gap_factor: i64,
    /// Descriptor ZNCC at or above this is the same group without SIFT.
    pub zncc_same: f32,
    /// Descriptor ZNCC at or below this is a different group without SIFT.
    pub zncc_different: f32,
    /// SIFT verification: minimum inliers.
    pub minimum_inliers: usize,
    /// SIFT verification: minimum inliers / matches.
    pub minimum_inlier_ratio: f32,
    /// SIFT verification: accepted scale range.
    pub scale_range: (f64, f64),
    /// SIFT verification: largest rotation in degrees.
    pub maximum_rotation_degrees: f64,
    /// SIFT verification: largest shift of the image centre, as a fraction of the diagonal.
    pub maximum_translation: f64,
    /// SIFT verification: cells of a 4 x 4 grid that must hold an inlier.
    pub minimum_cells: usize,
    /// How many of the last frames of the group (i-1, i-2, i-3) a frame is compared with before it
    /// is cut.
    pub look_back: usize,
}

impl Default for Thresholds {
    fn default() -> Self {
        Self {
            focal_tolerance: 0.01,
            time_gap_floor_seconds: 20,
            time_gap_factor: 6,
            zncc_same: 0.92,
            zncc_different: 0.55,
            minimum_inliers: 12,
            minimum_inlier_ratio: 0.25,
            scale_range: (0.90, 1.11),
            maximum_rotation_degrees: 3.0,
            maximum_translation: 0.10,
            minimum_cells: 3,
            look_back: 3,
        }
    }
}

/// Why two adjacent frames cannot share a group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CutReason {
    /// The two frames come from different cameras.
    Camera,
    /// The two frames used different lenses.
    Lens,
    /// The focal lengths differ by more than the tolerance.
    FocalLength,
    /// The two frames differ in pixel size.
    Dimensions,
    /// The time between the two captures is too long.
    TimeGap,
}

impl Thresholds {
    /// Step 1: a different camera, lens, focal length (beyond `focal_tolerance`) or pixel
    /// size between two adjacent frames.
    pub fn hard_cut(&self, first: &FrameMetadata, second: &FrameMetadata) -> Option<CutReason> {
        let tolerance = self.focal_tolerance;
        if first.camera != second.camera {
            Some(CutReason::Camera)
        } else if first.lens != second.lens {
            Some(CutReason::Lens)
        } else if (first.focal_length_millimetres - second.focal_length_millimetres).abs()
            > tolerance
                * first
                    .focal_length_millimetres
                    .max(second.focal_length_millimetres)
        {
            Some(CutReason::FocalLength)
        } else if (first.width, first.height) != (second.width, second.height) {
            Some(CutReason::Dimensions)
        } else {
            None
        }
    }

    /// Step 2: `gap_seconds` seconds since the previous frame cuts when it exceeds
    /// `max(floor, factor x median of group_gaps_s)`, the gaps inside the current group.
    pub fn time_gap_cut(&self, gap_seconds: i64, group_gap_seconds: &[i64]) -> Option<CutReason> {
        let median = if group_gap_seconds.is_empty() {
            0
        } else {
            let mut sorted = group_gap_seconds.to_vec();
            sorted.sort_unstable();
            sorted[sorted.len() / 2]
        };
        let limit = self
            .time_gap_floor_seconds
            .max(self.time_gap_factor * median);
        (gap_seconds > limit).then_some(CutReason::TimeGap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::metadata::{FileKind, TimeSource};

    /// The frame metadata the rule tests start from.
    struct SampleFrame;

    impl SampleFrame {
        /// A Canon EOS R5 frame of 6024 x 4020 pixels at 100 mm.
        fn metadata() -> FrameMetadata {
            FrameMetadata {
                kind: FileKind::Raw,
                capture_time: 0,
                time_source: TimeSource::Exif,
                camera: "Canon EOS R5".into(),
                lens: "RF100mm F2.8 L MACRO IS USM".into(),
                focal_length_millimetres: 100.0,
                width: 6024,
                height: 4020,
            }
        }
    }

    /// A change of camera, lens, focal length or dimensions cuts, and identical metadata does not.
    #[test]
    fn hard_cut_on_camera_lens_focal_and_dimensions() {
        let first = SampleFrame::metadata();
        assert_eq!(Thresholds::default().hard_cut(&first, &first.clone()), None);

        let mut second = SampleFrame::metadata();
        second.camera = "Canon EOS R6".into();
        assert_eq!(
            Thresholds::default().hard_cut(&first, &second),
            Some(CutReason::Camera)
        );

        let mut second = SampleFrame::metadata();
        second.lens = "RF24-70mm".into();
        assert_eq!(
            Thresholds::default().hard_cut(&first, &second),
            Some(CutReason::Lens)
        );

        let mut second = SampleFrame::metadata();
        second.focal_length_millimetres = 101.5;
        assert_eq!(
            Thresholds::default().hard_cut(&first, &second),
            Some(CutReason::FocalLength)
        );

        let mut second = SampleFrame::metadata();
        second.width = 4020;
        second.height = 6024;
        assert_eq!(
            Thresholds::default().hard_cut(&first, &second),
            Some(CutReason::Dimensions)
        );
        let mut second = SampleFrame::metadata();
        second.height = 4000;
        assert_eq!(
            Thresholds::default().hard_cut(&first, &second),
            Some(CutReason::Dimensions)
        );

        // The focal tolerance is 1%: 0.9% is the same lens setting, 1.5% is not.
        let mut second = SampleFrame::metadata();
        second.focal_length_millimetres = 100.9;
        assert_eq!(Thresholds::default().hard_cut(&first, &second), None);
        second.focal_length_millimetres = 99.1;
        assert_eq!(Thresholds::default().hard_cut(&first, &second), None);
        second.focal_length_millimetres = 98.5;
        assert_eq!(
            Thresholds::default().hard_cut(&first, &second),
            Some(CutReason::FocalLength)
        );
    }

    /// A time gap cuts above the 20 second floor and above the term relative to the recent gaps.
    #[test]
    fn time_gap_cut_uses_floor_and_relative_term() {
        let thresholds = Thresholds::default();
        // No history or fast history: the 20 s floor decides.
        assert_eq!(thresholds.time_gap_cut(20, &[]), None);
        assert_eq!(thresholds.time_gap_cut(21, &[]), Some(CutReason::TimeGap));
        assert_eq!(
            thresholds.time_gap_cut(21, &[1, 1, 2, 1]),
            Some(CutReason::TimeGap)
        );
        assert_eq!(thresholds.time_gap_cut(10, &[1, 1, 1]), None);
        // A slow rig (median 10 s) allows up to 6 x 10 = 60 s.
        let slow = [10, 9, 11, 10, 10];
        assert_eq!(thresholds.time_gap_cut(60, &slow), None);
        assert_eq!(thresholds.time_gap_cut(61, &slow), Some(CutReason::TimeGap));
        // The median, not the mean, is used: one long gap in the group does not raise the limit.
        assert_eq!(
            thresholds.time_gap_cut(30, &[1, 1, 1, 1, 500]),
            Some(CutReason::TimeGap)
        );
    }
}
