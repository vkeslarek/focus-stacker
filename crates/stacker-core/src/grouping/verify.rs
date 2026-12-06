//! Step 4 of the cascade: SIFT similarity verification of a pair the cheap
//! descriptor could not decide.

use super::GroupingItem;
use super::rules::Thresholds;
use crate::io::thumbnail::ThumbnailLoader;
use crate::library::ItemId;
use crate::{Error, Result};
use opencv::core::{DMatch, KeyPoint, Mat, MatTraitConst, Vector, no_array};
use opencv::features2d::{BFMatcher, DescriptorMatcherTraitConst, SIFT};
use opencv::prelude::*;
use std::sync::Mutex;

/// Long side the preview is reduced to before SIFT.
const SIFT_LONG_SIDE: u32 = 1024;
/// The ratio of the best match distance to the second best that a match must stay under to count.
const RATIO_TEST: f32 = 0.75;
/// The reprojection error in pixels under which a match is an inlier of the similarity fit.
const RANSAC_PIXELS: f64 = 3.0;
/// How many frames' features the verifier keeps at once.
const CACHE: usize = 8;

/// The measurements behind a decision, kept for calibration and reporting.
#[derive(Clone, Debug, PartialEq)]
pub struct PairVerdict {
    /// Whether the pair passes every threshold.
    pub same_scene: bool,
    /// The matches that passed the ratio test.
    pub matches: usize,
    /// The matches that agree with the fitted similarity.
    pub inliers: usize,
    /// `inliers` divided by `matches`.
    pub inlier_ratio: f32,
    /// The scale of the fitted similarity.
    pub scale: f64,
    /// The rotation of the fitted similarity in degrees.
    pub rotation_degrees: f64,
    /// Shift of the image centre as a fraction of the diagonal.
    pub translation: f64,
    /// Cells of the 4 x 4 grid that hold an inlier.
    pub cells: usize,
}

impl PairVerdict {
    /// The verdict of a pair that is not the same scene, with `matches` matches and no fit.
    fn rejected(matches: usize) -> Self {
        Self {
            same_scene: false,
            matches,
            inliers: 0,
            inlier_ratio: 0.0,
            scale: 0.0,
            rotation_degrees: 0.0,
            translation: 0.0,
            cells: 0,
        }
    }
}

/// The SIFT keypoints and descriptors of one frame's preview.
struct Features {
    points: Vec<(f32, f32)>,
    /// Row-major, 128 values per keypoint.
    descriptors: Vec<f32>,
    width: f32,
    height: f32,
}

impl Features {
    /// The descriptors as a matrix with one row per keypoint.
    fn rows(&self) -> opencv::Result<opencv::boxed_ref::BoxedRef<'_, Mat>> {
        Mat::new_rows_cols_with_data(self.points.len() as i32, 128, &self.descriptors)
    }
}

/// Verifies a pair of frames with SIFT: matches, a similarity fit and the thresholds.
pub struct SiftVerifier {
    thresholds: Thresholds,
    cache: Mutex<Vec<(ItemId, std::sync::Arc<Features>)>>,
}

impl SiftVerifier {
    /// A verifier with the default thresholds.
    pub fn new() -> Self {
        Self::with_thresholds(Thresholds::default())
    }

    /// A verifier that decides with `thresholds`.
    pub fn with_thresholds(thresholds: Thresholds) -> Self {
        Self {
            thresholds,
            cache: Mutex::new(Vec::new()),
        }
    }

    /// The features of the frame, from the cache or computed from its preview.
    fn features(&self, item: &GroupingItem) -> Result<std::sync::Arc<Features>> {
        let cached = self.cache.lock().ok().and_then(|cache| {
            cache
                .iter()
                .find(|(id, _)| *id == item.id)
                .map(|(_, found)| found.clone())
        });
        if let Some(found) = cached {
            return Ok(found);
        }
        let preview = ThumbnailLoader::load(&item.path, SIFT_LONG_SIDE)?;
        let grey: Vec<u8> = preview
            .data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|pixel| {
                (0.2126 * pixel[0] as f32 + 0.7152 * pixel[1] as f32 + 0.0722 * pixel[2] as f32)
                    .round() as u8
            })
            .collect();
        let mat = Mat::new_rows_cols_with_data(preview.height as i32, preview.width as i32, &grey)?;
        let mut sift = SIFT::create_def()?;
        let mut keypoints = Vector::<KeyPoint>::new();
        let mut descriptors = Mat::default();
        sift.detect_and_compute(&mat, &no_array(), &mut keypoints, &mut descriptors, false)?;
        let features = std::sync::Arc::new(Features {
            points: keypoints
                .iter()
                .map(|keypoint| (keypoint.pt().x, keypoint.pt().y))
                .collect(),
            descriptors: descriptors.data_typed::<f32>()?.to_vec(),
            width: preview.width as f32,
            height: preview.height as f32,
        });
        if let Ok(mut cache) = self.cache.lock() {
            if cache.len() >= CACHE {
                cache.remove(0);
            }
            cache.push((item.id, features.clone()));
        }
        Ok(features)
    }
}

impl Default for SiftVerifier {
    fn default() -> Self {
        Self::new()
    }
}

impl SiftVerifier {
    /// Whether the frames `first` and `second` show one scene, with the measurements behind the
    /// verdict.
    pub fn same_scene(&self, first: &GroupingItem, second: &GroupingItem) -> Result<PairVerdict> {
        let (first_features, second_features) = (self.features(first)?, self.features(second)?);
        if first_features.points.len() < 3 || second_features.points.len() < 3 {
            return Ok(PairVerdict::rejected(0));
        }
        let good = Self::good_matches(&first_features, &second_features)?;
        if good.len() < 3 {
            return Ok(PairVerdict::rejected(good.len()));
        }
        let mut mask = Mat::default();
        let matrix = Self::fit_similarity(&first_features, &second_features, &good, &mut mask)?;
        if matrix.empty() {
            return Ok(PairVerdict::rejected(good.len()));
        }
        let at = |row: i32, column: i32| -> Result<f64> { Ok(*matrix.at_2d::<f64>(row, column)?) };
        let (matrix_00, matrix_01, matrix_02, matrix_10, matrix_12) =
            (at(0, 0)?, at(0, 1)?, at(0, 2)?, at(1, 0)?, at(1, 2)?);
        let scale = matrix_00.hypot(matrix_10);
        let rotation_degrees = matrix_10.atan2(matrix_00).to_degrees();
        let (cx, centre_y) = (
            first_features.width as f64 / 2.0,
            first_features.height as f64 / 2.0,
        );
        let moved = (
            matrix_00 * cx - matrix_01 * centre_y + matrix_02 - cx,
            matrix_10 * cx + matrix_00 * centre_y + matrix_12 - centre_y,
        );
        let diagonal = (first_features.width as f64).hypot(first_features.height as f64);
        let translation = moved.0.hypot(moved.1) / diagonal;
        let (inliers, cells) = Self::count_inliers(&first_features, &good, &mask)?;
        let inlier_ratio = inliers as f32 / good.len() as f32;
        let thresholds = &self.thresholds;
        let same_scene = inliers >= thresholds.minimum_inliers
            && inlier_ratio >= thresholds.minimum_inlier_ratio
            && (thresholds.scale_range.0..=thresholds.scale_range.1).contains(&scale)
            && rotation_degrees.abs() <= thresholds.maximum_rotation_degrees
            && translation <= thresholds.maximum_translation
            && cells >= thresholds.minimum_cells;
        Ok(PairVerdict {
            same_scene,
            matches: good.len(),
            inliers,
            inlier_ratio,
            scale,
            rotation_degrees,
            translation,
            cells,
        })
    }

    /// The nearest-neighbour matches from `first` to `second` that pass the ratio test.
    fn good_matches(first: &Features, second: &Features) -> Result<Vec<DMatch>> {
        let matcher = BFMatcher::new(opencv::core::NORM_L2, false)?;
        let mut knn = Vector::<Vector<DMatch>>::new();
        matcher.knn_train_match_def(&first.rows()?, &second.rows()?, &mut knn, 2)?;
        let mut good = Vec::new();
        for pair in knn.iter() {
            if pair.len() != 2 {
                continue;
            }
            let (best, runner_up) = (pair.get(0)?, pair.get(1)?);
            if best.distance < RATIO_TEST * runner_up.distance {
                good.push(best);
            }
        }
        Ok(good)
    }

    /// The RANSAC similarity from the keypoints of `first` to those of `second` over the matches
    /// `good`; `mask` receives one flag per match, non-zero for an inlier.
    fn fit_similarity(
        first: &Features,
        second: &Features,
        good: &[DMatch],
        mask: &mut Mat,
    ) -> Result<Mat> {
        let source: Vector<opencv::core::Point2f> = good
            .iter()
            .map(|matched| {
                let point = first.points[matched.query_idx as usize];
                opencv::core::Point2f::new(point.0, point.1)
            })
            .collect();
        let destination: Vector<opencv::core::Point2f> = good
            .iter()
            .map(|matched| {
                let point = second.points[matched.train_idx as usize];
                opencv::core::Point2f::new(point.0, point.1)
            })
            .collect();
        Ok(opencv::calib3d::estimate_affine_partial_2d(
            &source,
            &destination,
            mask,
            opencv::calib3d::RANSAC,
            RANSAC_PIXELS,
            2000,
            0.99,
            10,
        )?)
    }

    /// The number of inlier matches and the number of cells of the 4 x 4 grid that hold one.
    fn count_inliers(features: &Features, good: &[DMatch], mask: &Mat) -> Result<(usize, usize)> {
        let flags = mask.data_typed::<u8>().map_err(Error::from)?;
        let mut grid = [false; 16];
        let mut inliers = 0usize;
        for (matched, &flag) in good.iter().zip(flags) {
            if flag == 0 {
                continue;
            }
            inliers += 1;
            let point = features.points[matched.query_idx as usize];
            let column = ((point.0 / features.width * 4.0) as usize).min(3);
            let row = ((point.1 / features.height * 4.0) as usize).min(3);
            grid[row * 4 + column] = true;
        }
        let cells = grid.iter().filter(|&&occupied| occupied).count();
        Ok((inliers, cells))
    }
}
