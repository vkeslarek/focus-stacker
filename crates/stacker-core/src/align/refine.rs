//! Sub-pixel refinement of a transform by enhanced correlation (ECC).
//!
//! OpenCV offers translation, affine and homography motion, but neither
//! scale+translation nor similarity. For those two models the affine result
//! is projected back onto the model after every round (design.md, "ECC and
//! the missing similarity mode"); the answer is always the last projection,
//! never the raw affine.

use super::model::{Model, Point, Transform};
use super::sparse::SparseRefiner;
use crate::image::Plane;
use crate::stack::settings::AlignParams;
use crate::{Error, Result};
use opencv::core::{Mat, TermCriteria, TermCriteria_COUNT, TermCriteria_EPS};
use opencv::prelude::*;
use opencv::video;

/// Below this correlation the images are taken as unrelated.
const MIN_CORRELATION: f64 = 0.3;
/// Side of the grid of points the projection onto a model is fitted over.
const GRID: usize = 5;
/// Pyramid levels whose long side is at most this keep OpenCV ECC: it is cheap there.
const SPARSE_MIN_SIDE: u32 = 1000;

pub struct Refined {
    pub transform: Transform,
    /// Enhanced correlation coefficient of the last ECC run, in -1..=1.
    pub correlation: f64,
}

/// Sub-pixel refinement of a transform by ECC, with the projection back onto the model.
pub struct EccRefiner;

impl EccRefiner {
    /// Refines `init`, a transform from `a` to `b`, against the pixels of both
    /// planes. The result is a member of `model`.
    pub fn refine(a: &Plane, b: &Plane, init: &Transform, model: Model) -> Result<Transform> {
        Self::refine_with(a, b, init, model, &AlignParams::default())
    }

    /// [`EccRefiner::refine`] with the tuning of `params`.
    pub fn refine_with(
        a: &Plane,
        b: &Plane,
        init: &Transform,
        model: Model,
        params: &AlignParams,
    ) -> Result<Transform> {
        Ok(Self::refine_with_correlation(a, b, init, model, params, 0)?.transform)
    }

    /// [`EccRefiner::refine_with`] that also reports the correlation reached. The pyramid
    /// is walked from its coarsest level down to `min_level` (0 = full resolution).
    pub fn refine_with_correlation(
        a: &Plane,
        b: &Plane,
        init: &Transform,
        model: Model,
        params: &AlignParams,
        min_level: u32,
    ) -> Result<Refined> {
        let levels = Self::pyramid_levels(a, b, params);
        let min_level = min_level.min(levels - 1);
        let mut current = Self::project(model, init, a)?;
        let mut correlation = 0.0;
        for level in (min_level..levels).rev() {
            let (refined, level_correlation) =
                Self::refine_level(a, b, &current, model, params, level)?;
            current = refined;
            correlation = level_correlation;
        }
        if correlation < MIN_CORRELATION {
            return Err(Error::Invalid(format!(
                "ECC did not converge: correlation {correlation:.3}"
            )));
        }
        Ok(Refined {
            transform: current,
            correlation,
        })
    }

    /// How many pyramid levels the planes get: halving until the coarsest side or the limit.
    fn pyramid_levels(reference: &Plane, frame: &Plane, settings: &AlignParams) -> u32 {
        let long = reference
            .width
            .max(reference.height)
            .max(frame.width.max(frame.height));
        let mut levels = 1;
        while levels < settings.max_levels && long >> levels >= settings.coarsest_side {
            levels += 1;
        }
        levels
    }

    /// One pyramid level: the planes reduced to it, ECC or the sparse refinement from the
    /// start `current`, and the result back in full-resolution coordinates with its correlation.
    fn refine_level(
        reference: &Plane,
        frame: &Plane,
        current: &Transform,
        model: Model,
        settings: &AlignParams,
        level: u32,
    ) -> Result<(Transform, f64)> {
        let factor = 1.0 / (1u32 << level) as f64;
        let iterations = if level == 0 {
            settings.full_res_iterations
        } else {
            settings.coarse_iterations
        } as i32;
        let (la, lb);
        let (pa, pb) = if level == 0 {
            (reference, frame)
        } else {
            let f = 1u32 << level;
            la = reference.resize_area((reference.width / f).max(1), (reference.height / f).max(1));
            lb = frame.resize_area((frame.width / f).max(1), (frame.height / f).max(1));
            (&la, &lb)
        };
        let start = current.scaled(factor, factor);
        let rounds = if level == 0 {
            settings.full_res_rounds
        } else {
            settings.projection_rounds
        };
        let sparse = settings
            .sparse_from_level
            .is_some_and(|from| level <= from && pa.width.max(pa.height) > SPARSE_MIN_SIDE);
        let (t, cc) = if sparse {
            // The start is a member of the model: the projection ran above and
            // `ecc_level` of the coarser level returns members only.
            SparseRefiner::refine(pa, pb, &start, model, settings, iterations as u32)?
        } else {
            Self::ecc_level(
                pa,
                pb,
                &start,
                model,
                iterations,
                rounds,
                settings.convergence_px,
            )?
        };
        Ok((t.scaled(1.0 / factor, 1.0 / factor), cc))
    }

    /// OpenCV pixel coordinates have their centres at integers.
    pub(super) fn to_opencv(t: &Transform) -> Transform {
        Transform::translation(-0.5, -0.5)
            .compose(t)
            .compose(&Transform::translation(0.5, 0.5))
    }

    /// The inverse of [`EccRefiner::to_opencv`]: OpenCV coordinates back to continuous ones.
    pub(super) fn from_opencv(t: &Transform) -> Transform {
        Transform::translation(0.5, 0.5)
            .compose(t)
            .compose(&Transform::translation(-0.5, -0.5))
    }

    /// The warp matrix OpenCV's ECC takes: the first `rows` rows of `t` in OpenCV coordinates.
    fn warp_mat(t: &Transform, rows: usize) -> Result<Mat> {
        let opencv_transform = Self::to_opencv(t);
        let data: Vec<Vec<f32>> = (0..rows)
            .map(|r| (0..3).map(|c| opencv_transform.0[r][c] as f32).collect())
            .collect();
        Ok(Mat::from_slice_2d(&data)?)
    }

    /// The transform held by the warp matrix `m` of OpenCV's ECC.
    fn warp_transform(m: &Mat) -> Result<Transform> {
        let mut t = Transform::identity();
        for r in 0..m.rows() {
            for c in 0..3 {
                t.0[r as usize][c as usize] = *m.at_2d::<f32>(r, c)? as f64;
            }
        }
        Ok(Self::from_opencv(&t))
    }

    /// Runs ECC once; returns the warp it found and its correlation.
    fn ecc_run(
        a: &Plane,
        b: &Plane,
        start: &Transform,
        motion: i32,
        iterations: i32,
    ) -> Result<(Transform, f64)> {
        let rows = if motion == video::MOTION_HOMOGRAPHY {
            3
        } else {
            2
        };
        let mut warp = Self::warp_mat(start, rows)?;
        let criteria = TermCriteria::new(TermCriteria_COUNT + TermCriteria_EPS, iterations, 1e-6)?;
        let cc = video::find_transform_ecc(
            &a.as_mat()?,
            &b.as_mat()?,
            &mut warp,
            motion,
            criteria,
            &Mat::default(),
            5,
        )
        .map_err(|e| Error::Invalid(format!("ECC did not converge: {}", e.message)))?;
        Ok((Self::warp_transform(&warp)?, cc))
    }

    /// One pyramid level of refinement.
    fn ecc_level(
        a: &Plane,
        b: &Plane,
        start: &Transform,
        model: Model,
        iterations: i32,
        rounds: u32,
        convergence_px: f64,
    ) -> Result<(Transform, f64)> {
        match model {
            Model::Translation => {
                let (t, cc) = Self::ecc_run(a, b, start, video::MOTION_TRANSLATION, iterations)?;
                Ok((Transform::translation(t.0[0][2], t.0[1][2]), cc))
            }
            Model::Perspective => Self::ecc_run(a, b, start, video::MOTION_HOMOGRAPHY, iterations),
            Model::ScaleTranslation | Model::Similarity => {
                let mut current = Self::project(model, start, a)?;
                let mut cc = 0.0;
                for _ in 0..rounds {
                    let (affine, c) =
                        Self::ecc_run(a, b, &current, video::MOTION_AFFINE, iterations)?;
                    cc = c;
                    let next = Self::project(model, &affine, a)?;
                    let moved = Self::corner_shift(&current, &next, a);
                    current = next;
                    if moved < convergence_px {
                        break;
                    }
                }
                Ok((current, cc))
            }
        }
    }

    /// The member of `model` closest to `t` over a grid of points spanning `a`.
    fn project(model: Model, t: &Transform, a: &Plane) -> Result<Transform> {
        match model {
            Model::Translation => {
                let c = t.apply(Point::new(a.width as f64 / 2.0, a.height as f64 / 2.0));
                Ok(Transform::translation(
                    c.x - a.width as f64 / 2.0,
                    c.y - a.height as f64 / 2.0,
                ))
            }
            Model::Perspective => Ok(*t),
            Model::ScaleTranslation | Model::Similarity => {
                let (w, h) = (a.width as f64, a.height as f64);
                let pairs: Vec<(Point, Point)> = (0..GRID * GRID)
                    .map(|i| {
                        let p = Point::new(
                            w * (i % GRID) as f64 / (GRID - 1) as f64,
                            h * (i / GRID) as f64 / (GRID - 1) as f64,
                        );
                        (p, t.apply(p))
                    })
                    .collect();
                model.fit(&pairs)
            }
        }
    }

    /// The largest distance between the images of the corners of `a` under `x` and `y`.
    pub(super) fn corner_shift(x: &Transform, y: &Transform, a: &Plane) -> f64 {
        let (w, h) = (a.width as f64, a.height as f64);
        [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)]
            .iter()
            .map(|&(cx, cy)| {
                let (p, q) = (x.apply(Point::new(cx, cy)), y.apply(Point::new(cx, cy)));
                (p.x - q.x).hypot(p.y - q.y)
            })
            .fold(0.0, f64::max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::align::features::FeatureDetector;
    use crate::image::Size;
    use crate::testkit::scene::Scene;
    use crate::testkit::synth::ImageMetrics;

    // Light tests (the user ordered small data that validates the algorithm,
    // not scale): 640 x 427 instead of 2000 x 1333; translations scale with it.
    const SIZE: Size = Size {
        width: 640,
        height: 427,
    };

    /// The scene the refinement tests align.
    struct RefineScenes;

    impl RefineScenes {
        /// The transform the frame is rendered under.
        fn truth() -> Transform {
            let centre = Transform::translation(320.0, 213.5);
            Transform::translation(-10.0, 6.0)
                .compose(&centre)
                .compose(&Transform::similarity(1.03, 0.7f64.to_radians(), 0.0, 0.0))
                .compose(&centre.inverse())
        }

        /// Reference sharp-ish, frame blurred more: frames of different defocus.
        fn pair(truth: &Transform) -> (Plane, Plane) {
            let scene = Scene::new(8);
            let a =
                FeatureDetector::luminance(&Scene::render(&scene, SIZE, &Transform::identity()))
                    .gaussian_blur(0.8);
            let b =
                FeatureDetector::luminance(&Scene::render(&scene, SIZE, truth)).gaussian_blur(2.2);
            (a, b)
        }
    }

    #[test]
    fn refine_improves_similarity_to_subpixel() {
        let _heavy = crate::testkit::heavy::HeavyTest::begin();
        let truth = RefineScenes::truth();
        let (a, b) = RefineScenes::pair(&truth);
        // Two pixels off in x and one in y.
        let init = Transform::translation(2.0, -1.0).compose(&truth);
        let before = ImageMetrics::corner_error(&init, &truth, SIZE);
        assert!(before > 2.0);
        let t = EccRefiner::refine(&a, &b, &init, Model::Similarity).unwrap();
        let after = ImageMetrics::corner_error(&t, &truth, SIZE);
        assert!(after <= 0.3, "corner error {after} (was {before})");
    }

    #[test]
    fn refine_keeps_result_inside_model() {
        let _heavy = crate::testkit::heavy::HeavyTest::begin();
        let truth =
            Transform::translation(4.5, -3.0).compose(&Transform::similarity(1.02, 0.0, 0.0, 0.0));
        let (a, b) = RefineScenes::pair(&truth);
        let init = Transform::translation(1.0, 1.0).compose(&truth);
        let t = EccRefiner::refine(&a, &b, &init, Model::ScaleTranslation).unwrap();
        assert_eq!(t.0[0][1], 0.0);
        assert_eq!(t.0[1][0], 0.0);
        assert_eq!(t.0[0][0], t.0[1][1]);
        assert_eq!(t.0[2], [0.0, 0.0, 1.0]);
        assert!(ImageMetrics::corner_error(&t, &truth, SIZE) <= 0.3);
        let t = EccRefiner::refine(&a, &b, &init, Model::Similarity).unwrap();
        // Similarity: the 2x2 block is scale * rotation.
        assert!((t.0[0][0] - t.0[1][1]).abs() < 1e-12);
        assert!((t.0[0][1] + t.0[1][0]).abs() < 1e-12);
        assert_eq!(t.0[2], [0.0, 0.0, 1.0]);
        let t = EccRefiner::refine(&a, &b, &init, Model::Translation).unwrap();
        assert_eq!(t.decompose().0, 1.0);
        assert_eq!(t.0[1][0], 0.0);
    }

    #[test]
    fn refine_reports_non_convergence_on_unrelated_images() {
        let _heavy = crate::testkit::heavy::HeavyTest::begin();
        let a = FeatureDetector::luminance(&Scene::render(
            &Scene::new(1),
            SIZE,
            &Transform::identity(),
        ));
        let b = FeatureDetector::luminance(&Scene::render(
            &Scene::new(2),
            SIZE,
            &Transform::identity(),
        ));
        for model in [Model::Translation, Model::Similarity, Model::Perspective] {
            let r = EccRefiner::refine(&a, &b, &Transform::identity(), model);
            assert!(r.is_err(), "{model:?} claimed to converge");
        }
    }

    #[test]
    fn align_params_change_alignment_behaviour() {
        let _heavy = crate::testkit::heavy::HeavyTest::begin();
        let truth = RefineScenes::truth();
        let (a, b) = RefineScenes::pair(&truth);
        let init = Transform::translation(2.0, -1.0).compose(&truth);
        // Full resolution only, so the iteration count is the whole search.
        let few = AlignParams {
            max_levels: 1,
            full_res_iterations: 1,
            projection_rounds: 1,
            ..AlignParams::default()
        };
        let many = AlignParams {
            max_levels: 1,
            ..AlignParams::default()
        };
        let t_few = EccRefiner::refine_with(&a, &b, &init, Model::Similarity, &few).unwrap();
        let t_many = EccRefiner::refine_with(&a, &b, &init, Model::Similarity, &many).unwrap();
        let (e_few, e_many) = (
            ImageMetrics::corner_error(&t_few, &truth, SIZE),
            ImageMetrics::corner_error(&t_many, &truth, SIZE),
        );
        assert!(
            (e_few - e_many).abs() > 0.01,
            "one iteration {e_few} px, default {e_many} px"
        );
    }
}
