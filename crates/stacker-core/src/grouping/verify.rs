//! Step 4 of the cascade: SIFT similarity verification of a pair the cheap
//! descriptor could not decide.

use super::GroupingItem;
use super::rules::Thresholds;
use crate::io::thumb::ThumbnailLoader;
use crate::library::ItemId;
use crate::{Error, Result};
use opencv::core::{DMatch, KeyPoint, Mat, MatTraitConst, Vector, no_array};
use opencv::features2d::{BFMatcher, DescriptorMatcherTraitConst, SIFT};
use opencv::prelude::*;
use std::sync::Mutex;

/// Long side the preview is reduced to before SIFT.
const SIFT_LONG_SIDE: u32 = 1024;
const RATIO_TEST: f32 = 0.75;
const RANSAC_PX: f64 = 3.0;
const CACHE: usize = 8;

/// The measurements behind a decision, kept for calibration and reporting.
#[derive(Clone, Debug, PartialEq)]
pub struct PairVerdict {
    pub same_scene: bool,
    pub matches: usize,
    pub inliers: usize,
    pub inlier_ratio: f32,
    pub scale: f64,
    pub rotation_deg: f64,
    /// Shift of the image centre as a fraction of the diagonal.
    pub translation: f64,
    /// Cells of the 4 x 4 grid that hold an inlier.
    pub cells: usize,
}

impl PairVerdict {
    fn rejected(matches: usize) -> Self {
        Self {
            same_scene: false,
            matches,
            inliers: 0,
            inlier_ratio: 0.0,
            scale: 0.0,
            rotation_deg: 0.0,
            translation: 0.0,
            cells: 0,
        }
    }
}

pub trait PairVerifier: Send + Sync {
    fn same_scene(&self, a: &GroupingItem, b: &GroupingItem) -> Result<PairVerdict>;
}

struct Features {
    points: Vec<(f32, f32)>,
    /// Row-major, 128 values per keypoint.
    descriptors: Vec<f32>,
    width: f32,
    height: f32,
}

pub struct SiftVerifier {
    thresholds: Thresholds,
    cache: Mutex<Vec<(ItemId, std::sync::Arc<Features>)>>,
}

impl SiftVerifier {
    pub fn new() -> Self {
        Self::with_thresholds(Thresholds::default())
    }

    pub fn with_thresholds(thresholds: Thresholds) -> Self {
        Self {
            thresholds,
            cache: Mutex::new(Vec::new()),
        }
    }

    fn features(&self, item: &GroupingItem) -> Result<std::sync::Arc<Features>> {
        let cached = self.cache.lock().ok().and_then(|c| {
            c.iter()
                .find(|(id, _)| *id == item.id)
                .map(|(_, f)| f.clone())
        });
        if let Some(f) = cached {
            return Ok(f);
        }
        let preview = ThumbnailLoader::load(&item.path, SIFT_LONG_SIDE)?;
        let grey: Vec<u8> = preview
            .data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| {
                (0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32).round() as u8
            })
            .collect();
        let mat = Mat::new_rows_cols_with_data(preview.height as i32, preview.width as i32, &grey)?;
        let mut sift = SIFT::create_def()?;
        let mut keypoints = Vector::<KeyPoint>::new();
        let mut descriptors = Mat::default();
        sift.detect_and_compute(&mat, &no_array(), &mut keypoints, &mut descriptors, false)?;
        let features = std::sync::Arc::new(Features {
            points: keypoints.iter().map(|k| (k.pt().x, k.pt().y)).collect(),
            descriptors: descriptors.data_typed::<f32>()?.to_vec(),
            width: preview.width as f32,
            height: preview.height as f32,
        });
        if let Ok(mut c) = self.cache.lock() {
            if c.len() >= CACHE {
                c.remove(0);
            }
            c.push((item.id, features.clone()));
        }
        Ok(features)
    }
}

impl Default for SiftVerifier {
    fn default() -> Self {
        Self::new()
    }
}

impl PairVerifier for SiftVerifier {
    fn same_scene(&self, a: &GroupingItem, b: &GroupingItem) -> Result<PairVerdict> {
        let (fa, fb) = (self.features(a)?, self.features(b)?);
        if fa.points.len() < 3 || fb.points.len() < 3 {
            return Ok(PairVerdict::rejected(0));
        }
        let matcher = BFMatcher::new(opencv::core::NORM_L2, false)?;
        let mut knn = Vector::<Vector<DMatch>>::new();
        fn rows(f: &Features) -> opencv::Result<opencv::boxed_ref::BoxedRef<'_, Mat>> {
            Mat::new_rows_cols_with_data(f.points.len() as i32, 128, &f.descriptors)
        }
        matcher.knn_train_match_def(&rows(&fa)?, &rows(&fb)?, &mut knn, 2)?;
        let good: Vec<DMatch> = knn
            .iter()
            .filter(|m| {
                m.len() == 2 && m.get(0).unwrap().distance < RATIO_TEST * m.get(1).unwrap().distance
            })
            .map(|m| m.get(0).unwrap())
            .collect();
        if good.len() < 3 {
            return Ok(PairVerdict::rejected(good.len()));
        }
        let src: Vector<opencv::core::Point2f> = good
            .iter()
            .map(|m| {
                let p = fa.points[m.query_idx as usize];
                opencv::core::Point2f::new(p.0, p.1)
            })
            .collect();
        let dst: Vector<opencv::core::Point2f> = good
            .iter()
            .map(|m| {
                let p = fb.points[m.train_idx as usize];
                opencv::core::Point2f::new(p.0, p.1)
            })
            .collect();
        let mut mask = Mat::default();
        let m = opencv::calib3d::estimate_affine_partial_2d(
            &src,
            &dst,
            &mut mask,
            opencv::calib3d::RANSAC,
            RANSAC_PX,
            2000,
            0.99,
            10,
        )?;
        if m.empty() {
            return Ok(PairVerdict::rejected(good.len()));
        }
        let at = |r: i32, c: i32| -> Result<f64> { Ok(*m.at_2d::<f64>(r, c)?) };
        let (m00, m01, m02, m10, m12) = (at(0, 0)?, at(0, 1)?, at(0, 2)?, at(1, 0)?, at(1, 2)?);
        let scale = m00.hypot(m10);
        let rotation_deg = m10.atan2(m00).to_degrees();
        let (cx, cy) = (fa.width as f64 / 2.0, fa.height as f64 / 2.0);
        let moved = (
            m00 * cx - m01 * cy + m02 - cx,
            m10 * cx + m00 * cy + m12 - cy,
        );
        let diagonal = (fa.width as f64).hypot(fa.height as f64);
        let translation = moved.0.hypot(moved.1) / diagonal;

        let flags = mask.data_typed::<u8>().map_err(Error::from)?;
        let mut grid = [false; 16];
        let mut inliers = 0usize;
        for (m, &f) in good.iter().zip(flags) {
            if f == 0 {
                continue;
            }
            inliers += 1;
            let p = fa.points[m.query_idx as usize];
            let col = ((p.0 / fa.width * 4.0) as usize).min(3);
            let row = ((p.1 / fa.height * 4.0) as usize).min(3);
            grid[row * 4 + col] = true;
        }
        let cells = grid.iter().filter(|&&g| g).count();
        let inlier_ratio = inliers as f32 / good.len() as f32;
        let t = &self.thresholds;
        let same_scene = inliers >= t.min_inliers
            && inlier_ratio >= t.min_inlier_ratio
            && (t.scale_range.0..=t.scale_range.1).contains(&scale)
            && rotation_deg.abs() <= t.max_rotation_deg
            && translation <= t.max_translation
            && cells >= t.min_cells;
        Ok(PairVerdict {
            same_scene,
            matches: good.len(),
            inliers,
            inlier_ratio,
            scale,
            rotation_deg,
            translation,
            cells,
        })
    }
}
