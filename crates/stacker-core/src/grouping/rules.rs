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
    pub time_gap_floor_s: i64,
    /// A gap above this multiple of the group's median gap cuts.
    pub time_gap_factor: i64,
    /// Descriptor ZNCC at or above this is the same group without SIFT.
    pub zncc_same: f32,
    /// Descriptor ZNCC at or below this is a different group without SIFT.
    pub zncc_different: f32,
    /// SIFT verification: minimum inliers.
    pub min_inliers: usize,
    /// SIFT verification: minimum inliers / matches.
    pub min_inlier_ratio: f32,
    /// SIFT verification: accepted scale range.
    pub scale_range: (f64, f64),
    /// SIFT verification: largest rotation in degrees.
    pub max_rotation_deg: f64,
    /// SIFT verification: largest shift of the image centre, as a fraction of the diagonal.
    pub max_translation: f64,
    /// SIFT verification: cells of a 4 x 4 grid that must hold an inlier.
    pub min_cells: usize,
    /// How many of the last frames of the group (i-1, i-2, i-3) a frame is compared with before it is cut.
    pub look_back: usize,
}

impl Default for Thresholds {
    fn default() -> Self {
        Self {
            focal_tolerance: 0.01,
            time_gap_floor_s: 20,
            time_gap_factor: 6,
            zncc_same: 0.92,
            zncc_different: 0.55,
            min_inliers: 12,
            min_inlier_ratio: 0.25,
            scale_range: (0.90, 1.11),
            max_rotation_deg: 3.0,
            max_translation: 0.10,
            min_cells: 3,
            look_back: 3,
        }
    }
}

/// Why two adjacent frames cannot share a group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CutReason {
    Camera,
    Lens,
    FocalLength,
    Dimensions,
    TimeGap,
}

impl Thresholds {
    /// Step 1: a different camera, lens, focal length (beyond `focal_tolerance`) or pixel
    /// size between two adjacent frames.
    pub fn hard_cut(&self, a: &FrameMetadata, b: &FrameMetadata) -> Option<CutReason> {
        let tolerance = self.focal_tolerance;
        if a.camera != b.camera {
            Some(CutReason::Camera)
        } else if a.lens != b.lens {
            Some(CutReason::Lens)
        } else if (a.focal_length_millimetres - b.focal_length_millimetres).abs()
            > tolerance * a.focal_length_millimetres.max(b.focal_length_millimetres)
        {
            Some(CutReason::FocalLength)
        } else if (a.width, a.height) != (b.width, b.height) {
            Some(CutReason::Dimensions)
        } else {
            None
        }
    }

    /// Step 2: `gap_s` seconds since the previous frame cuts when it exceeds
    /// `max(floor, factor x median of group_gaps_s)`, the gaps inside the current group.
    pub fn time_gap_cut(&self, gap_s: i64, group_gaps_s: &[i64]) -> Option<CutReason> {
        let median = if group_gaps_s.is_empty() {
            0
        } else {
            let mut sorted = group_gaps_s.to_vec();
            sorted.sort_unstable();
            sorted[sorted.len() / 2]
        };
        let limit = self.time_gap_floor_s.max(self.time_gap_factor * median);
        (gap_s > limit).then_some(CutReason::TimeGap)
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

    #[test]
    fn hard_cut_on_camera_lens_focal_and_dimensions() {
        let a = SampleFrame::metadata();
        assert_eq!(Thresholds::default().hard_cut(&a, &a.clone()), None);

        let mut b = SampleFrame::metadata();
        b.camera = "Canon EOS R6".into();
        assert_eq!(
            Thresholds::default().hard_cut(&a, &b),
            Some(CutReason::Camera)
        );

        let mut b = SampleFrame::metadata();
        b.lens = "RF24-70mm".into();
        assert_eq!(
            Thresholds::default().hard_cut(&a, &b),
            Some(CutReason::Lens)
        );

        let mut b = SampleFrame::metadata();
        b.focal_length_millimetres = 101.5;
        assert_eq!(
            Thresholds::default().hard_cut(&a, &b),
            Some(CutReason::FocalLength)
        );

        let mut b = SampleFrame::metadata();
        b.width = 4020;
        b.height = 6024;
        assert_eq!(
            Thresholds::default().hard_cut(&a, &b),
            Some(CutReason::Dimensions)
        );
        let mut b = SampleFrame::metadata();
        b.height = 4000;
        assert_eq!(
            Thresholds::default().hard_cut(&a, &b),
            Some(CutReason::Dimensions)
        );

        // The focal tolerance is 1%: 0.9% is the same lens setting, 1.5% is not.
        let mut b = SampleFrame::metadata();
        b.focal_length_millimetres = 100.9;
        assert_eq!(Thresholds::default().hard_cut(&a, &b), None);
        b.focal_length_millimetres = 99.1;
        assert_eq!(Thresholds::default().hard_cut(&a, &b), None);
        b.focal_length_millimetres = 98.5;
        assert_eq!(
            Thresholds::default().hard_cut(&a, &b),
            Some(CutReason::FocalLength)
        );
    }

    #[test]
    fn time_gap_cut_uses_floor_and_relative_term() {
        let t = Thresholds::default();
        // No history or fast history: the 20 s floor decides.
        assert_eq!(t.time_gap_cut(20, &[]), None);
        assert_eq!(t.time_gap_cut(21, &[]), Some(CutReason::TimeGap));
        assert_eq!(t.time_gap_cut(21, &[1, 1, 2, 1]), Some(CutReason::TimeGap));
        assert_eq!(t.time_gap_cut(10, &[1, 1, 1]), None);
        // A slow rig (median 10 s) allows up to 6 x 10 = 60 s.
        let slow = [10, 9, 11, 10, 10];
        assert_eq!(t.time_gap_cut(60, &slow), None);
        assert_eq!(t.time_gap_cut(61, &slow), Some(CutReason::TimeGap));
        // The median, not the mean, is used: one long gap in the group does not raise the limit.
        assert_eq!(
            t.time_gap_cut(30, &[1, 1, 1, 1, 500]),
            Some(CutReason::TimeGap)
        );
    }
}
