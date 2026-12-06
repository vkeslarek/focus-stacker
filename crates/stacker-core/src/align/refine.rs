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
use crate::stack::settings::AlignParameters;
use crate::{Error, Result};
use opencv::core::{Mat, TermCriteria, TermCriteria_COUNT, TermCriteria_EPS};
use opencv::prelude::*;
use opencv::video;

/// Below this correlation the images are taken as unrelated.
const MINIMUM_CORRELATION: f64 = 0.3;
/// Side of the grid of points the projection onto a model is fitted over.
const GRID: usize = 5;
/// Pyramid levels whose long side is at most this keep OpenCV ECC: it is cheap there.
const SPARSE_MINIMUM_SIDE: u32 = 1000;

/// A refined transform with the correlation it reached.
pub struct Refined {
    /// The refined transform.
    pub transform: Transform,
    /// Enhanced correlation coefficient of the last ECC run, in -1..=1.
    pub correlation: f64,
}

/// Sub-pixel refinement of a transform by ECC, with the projection back onto the model.
pub struct EccRefiner;

impl EccRefiner {
    /// Refines `initial`, a transform from `reference` to `frame_plane`, against the pixels of both
    /// planes. The result is a member of `model`.
    pub fn refine(
        reference: &Plane,
        frame_plane: &Plane,
        initial: &Transform,
        model: Model,
    ) -> Result<Transform> {
        Self::refine_with(
            reference,
            frame_plane,
            initial,
            model,
            &AlignParameters::default(),
        )
    }

    /// [`EccRefiner::refine`] with the tuning of `parameters`.
    pub fn refine_with(
        reference: &Plane,
        frame_plane: &Plane,
        initial: &Transform,
        model: Model,
        parameters: &AlignParameters,
    ) -> Result<Transform> {
        Ok(
            Self::refine_with_correlation(reference, frame_plane, initial, model, parameters, 0)?
                .transform,
        )
    }

    /// [`EccRefiner::refine_with`] that also reports the correlation reached. The pyramid
    /// is walked from its coarsest level down to `minimum_level` (0 = full resolution).
    pub fn refine_with_correlation(
        reference: &Plane,
        frame_plane: &Plane,
        initial: &Transform,
        model: Model,
        parameters: &AlignParameters,
        minimum_level: u32,
    ) -> Result<Refined> {
        let levels = Self::pyramid_levels(reference, frame_plane, parameters);
        let minimum_level = minimum_level.min(levels - 1);
        let mut current = Self::project(model, initial, reference)?;
        let mut correlation = 0.0;
        for level in (minimum_level..levels).rev() {
            let (refined, level_correlation) =
                Self::refine_level(reference, frame_plane, &current, model, parameters, level)?;
            current = refined;
            correlation = level_correlation;
        }
        if correlation < MINIMUM_CORRELATION {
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
    fn pyramid_levels(reference: &Plane, frame: &Plane, settings: &AlignParameters) -> u32 {
        let long = reference
            .width
            .max(reference.height)
            .max(frame.width.max(frame.height));
        let mut levels = 1;
        while levels < settings.maximum_levels && long >> levels >= settings.coarsest_side {
            levels += 1;
        }
        levels
    }

    /// `plane` shrunk by the integer `factor`, at least one pixel on each side.
    fn reduced(plane: &Plane, factor: u32) -> Plane {
        plane.resize_area(
            (plane.width / factor).max(1),
            (plane.height / factor).max(1),
        )
    }

    /// One pyramid level: the planes reduced to it, ECC or the sparse refinement from the
    /// start `current`, and the result back in full-resolution coordinates with its correlation.
    fn refine_level(
        reference: &Plane,
        frame: &Plane,
        current: &Transform,
        model: Model,
        settings: &AlignParameters,
        level: u32,
    ) -> Result<(Transform, f64)> {
        let factor = 1.0 / (1u32 << level) as f64;
        let iterations = if level == 0 {
            settings.full_resolution_iterations
        } else {
            settings.coarse_iterations
        } as i32;
        let (reference_level, frame_level);
        let (reference_plane, frame_plane) = if level == 0 {
            (reference, frame)
        } else {
            let level_factor = 1u32 << level;
            reference_level = Self::reduced(reference, level_factor);
            frame_level = Self::reduced(frame, level_factor);
            (&reference_level, &frame_level)
        };
        let start = current.scaled(factor, factor);
        let rounds = if level == 0 {
            settings.full_resolution_rounds
        } else {
            settings.projection_rounds
        };
        let sparse = settings.sparse_from_level.is_some_and(|from| {
            level <= from && reference_plane.width.max(reference_plane.height) > SPARSE_MINIMUM_SIDE
        });
        let (found, correlation_value) = if sparse {
            // The start is a member of the model: the projection ran above and
            // `ecc_level` of the coarser level returns members only.
            SparseRefiner::refine(
                reference_plane,
                frame_plane,
                &start,
                model,
                settings,
                iterations as u32,
            )?
        } else {
            Self::ecc_level(
                reference_plane,
                frame_plane,
                &start,
                model,
                iterations,
                rounds,
                settings.convergence_pixels,
            )?
        };
        Ok((found.scaled(1.0 / factor, 1.0 / factor), correlation_value))
    }

    /// OpenCV pixel coordinates have their centres at integers.
    pub(super) fn to_opencv(transform: &Transform) -> Transform {
        Transform::translation(-0.5, -0.5)
            .compose(transform)
            .compose(&Transform::translation(0.5, 0.5))
    }

    /// The inverse of [`EccRefiner::to_opencv`]: OpenCV coordinates back to continuous ones.
    pub(super) fn from_opencv(transform: &Transform) -> Transform {
        Transform::translation(0.5, 0.5)
            .compose(transform)
            .compose(&Transform::translation(-0.5, -0.5))
    }

    /// The warp matrix OpenCV's ECC takes: the first `rows` rows of `transform` in OpenCV
    /// coordinates.
    fn warp_mat(transform: &Transform, rows: usize) -> Result<Mat> {
        let opencv_transform = Self::to_opencv(transform);
        let data: Vec<Vec<f32>> = (0..rows)
            .map(|row| {
                (0..3)
                    .map(|column| opencv_transform.0[row][column] as f32)
                    .collect()
            })
            .collect();
        Ok(Mat::from_slice_2d(&data)?)
    }

    /// The transform held by the warp matrix `matrix` of OpenCV's ECC.
    fn warp_transform(matrix: &Mat) -> Result<Transform> {
        let mut transform = Transform::identity();
        for row in 0..matrix.rows() {
            for column in 0..3 {
                transform.0[row as usize][column as usize] =
                    *matrix.at_2d::<f32>(row, column)? as f64;
            }
        }
        Ok(Self::from_opencv(&transform))
    }

    /// Runs ECC once; returns the warp it found and its correlation.
    fn ecc_run(
        reference: &Plane,
        frame_plane: &Plane,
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
        let correlation_value = video::find_transform_ecc(
            &reference.as_mat()?,
            &frame_plane.as_mat()?,
            &mut warp,
            motion,
            criteria,
            &Mat::default(),
            5,
        )
        .map_err(|error| Error::Invalid(format!("ECC did not converge: {}", error.message)))?;
        Ok((Self::warp_transform(&warp)?, correlation_value))
    }

    /// One pyramid level of refinement.
    fn ecc_level(
        reference: &Plane,
        frame_plane: &Plane,
        start: &Transform,
        model: Model,
        iterations: i32,
        rounds: u32,
        convergence_pixels: f64,
    ) -> Result<(Transform, f64)> {
        match model {
            Model::Translation => {
                let (found, correlation_value) = Self::ecc_run(
                    reference,
                    frame_plane,
                    start,
                    video::MOTION_TRANSLATION,
                    iterations,
                )?;
                Ok((
                    Transform::translation(found.0[0][2], found.0[1][2]),
                    correlation_value,
                ))
            }
            Model::Perspective => Self::ecc_run(
                reference,
                frame_plane,
                start,
                video::MOTION_HOMOGRAPHY,
                iterations,
            ),
            Model::ScaleTranslation | Model::Similarity => {
                let mut current = Self::project(model, start, reference)?;
                let mut correlation_value = 0.0;
                for _ in 0..rounds {
                    let (affine, correlation) = Self::ecc_run(
                        reference,
                        frame_plane,
                        &current,
                        video::MOTION_AFFINE,
                        iterations,
                    )?;
                    correlation_value = correlation;
                    let next = Self::project(model, &affine, reference)?;
                    let moved = Self::corner_shift(&current, &next, reference);
                    current = next;
                    if moved < convergence_pixels {
                        break;
                    }
                }
                Ok((current, correlation_value))
            }
        }
    }

    /// The member of `model` closest to `transform` over a grid of points spanning `plane`.
    fn project(model: Model, transform: &Transform, plane: &Plane) -> Result<Transform> {
        match model {
            Model::Translation => {
                let centre = transform.apply(Point::new(
                    plane.width as f64 / 2.0,
                    plane.height as f64 / 2.0,
                ));
                Ok(Transform::translation(
                    centre.x - plane.width as f64 / 2.0,
                    centre.y - plane.height as f64 / 2.0,
                ))
            }
            Model::Perspective => Ok(*transform),
            Model::ScaleTranslation | Model::Similarity => {
                let (width, height) = (plane.width as f64, plane.height as f64);
                let pairs: Vec<(Point, Point)> = (0..GRID * GRID)
                    .map(|index| {
                        let point = Point::new(
                            width * (index % GRID) as f64 / (GRID - 1) as f64,
                            height * (index / GRID) as f64 / (GRID - 1) as f64,
                        );
                        (point, transform.apply(point))
                    })
                    .collect();
                model.fit(&pairs)
            }
        }
    }

    /// The largest distance between the images of the corners of `plane` under `x` and `y`.
    pub(super) fn corner_shift(x: &Transform, y: &Transform, plane: &Plane) -> f64 {
        let (width, height) = (plane.width as f64, plane.height as f64);
        [(0.0, 0.0), (width, 0.0), (width, height), (0.0, height)]
            .iter()
            .map(|&(cx, corner_y)| {
                let (first_point, second_point) = (
                    x.apply(Point::new(cx, corner_y)),
                    y.apply(Point::new(cx, corner_y)),
                );
                (first_point.x - second_point.x).hypot(first_point.y - second_point.y)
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
    use crate::testkit::synthetic::ImageMetrics;

    // Light tests (the user ordered small data that validates the algorithm,
    // not scale): 640 x 427 instead of 2000 x 1333; translations scale with it.
    /// The frame size of the synthetic scenes of these tests.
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
            let reference =
                FeatureDetector::luminance(&Scene::render(&scene, SIZE, &Transform::identity()))
                    .gaussian_blur(0.8);
            let frame_plane =
                FeatureDetector::luminance(&Scene::render(&scene, SIZE, truth)).gaussian_blur(2.2);
            (reference, frame_plane)
        }
    }

    /// Refinement improves a similarity to sub-pixel accuracy.
    #[test]
    fn refine_improves_similarity_to_subpixel() {
        let _heavy = crate::testkit::heavy::HeavyTest::begin();
        let truth = RefineScenes::truth();
        let (reference, frame_plane) = RefineScenes::pair(&truth);
        // Two pixels off in x and one in y.
        let initial = Transform::translation(2.0, -1.0).compose(&truth);
        let before = ImageMetrics::corner_error(&initial, &truth, SIZE);
        assert!(before > 2.0);
        let transform =
            EccRefiner::refine(&reference, &frame_plane, &initial, Model::Similarity).unwrap();
        let after = ImageMetrics::corner_error(&transform, &truth, SIZE);
        assert!(after <= 0.3, "corner error {after} (was {before})");
    }

    /// The refined result is still a member of the model.
    #[test]
    fn refine_keeps_result_inside_model() {
        let _heavy = crate::testkit::heavy::HeavyTest::begin();
        let truth =
            Transform::translation(4.5, -3.0).compose(&Transform::similarity(1.02, 0.0, 0.0, 0.0));
        let (reference, frame_plane) = RefineScenes::pair(&truth);
        let initial = Transform::translation(1.0, 1.0).compose(&truth);
        let transform =
            EccRefiner::refine(&reference, &frame_plane, &initial, Model::ScaleTranslation)
                .unwrap();
        assert_eq!(transform.0[0][1], 0.0);
        assert_eq!(transform.0[1][0], 0.0);
        assert_eq!(transform.0[0][0], transform.0[1][1]);
        assert_eq!(transform.0[2], [0.0, 0.0, 1.0]);
        assert!(ImageMetrics::corner_error(&transform, &truth, SIZE) <= 0.3);
        let transform =
            EccRefiner::refine(&reference, &frame_plane, &initial, Model::Similarity).unwrap();
        // Similarity: the 2x2 block is scale * rotation.
        assert!((transform.0[0][0] - transform.0[1][1]).abs() < 1e-12);
        assert!((transform.0[0][1] + transform.0[1][0]).abs() < 1e-12);
        assert_eq!(transform.0[2], [0.0, 0.0, 1.0]);
        let transform =
            EccRefiner::refine(&reference, &frame_plane, &initial, Model::Translation).unwrap();
        assert_eq!(transform.decompose().0, 1.0);
        assert_eq!(transform.0[1][0], 0.0);
    }

    /// Refine reports failure to converge on unrelated images.
    #[test]
    fn refine_reports_failure_to_converge_on_unrelated_images() {
        let _heavy = crate::testkit::heavy::HeavyTest::begin();
        let reference = FeatureDetector::luminance(&Scene::render(
            &Scene::new(1),
            SIZE,
            &Transform::identity(),
        ));
        let frame_plane = FeatureDetector::luminance(&Scene::render(
            &Scene::new(2),
            SIZE,
            &Transform::identity(),
        ));
        for model in [Model::Translation, Model::Similarity, Model::Perspective] {
            let result =
                EccRefiner::refine(&reference, &frame_plane, &Transform::identity(), model);
            assert!(result.is_err(), "{model:?} claimed to converge");
        }
    }

    /// Align parameters change alignment behaviour.
    #[test]
    fn align_parameters_change_alignment_behaviour() {
        let _heavy = crate::testkit::heavy::HeavyTest::begin();
        let truth = RefineScenes::truth();
        let (reference, frame_plane) = RefineScenes::pair(&truth);
        let initial = Transform::translation(2.0, -1.0).compose(&truth);
        // Full resolution only, so the iteration count is the whole search.
        let few = AlignParameters {
            maximum_levels: 1,
            full_resolution_iterations: 1,
            projection_rounds: 1,
            ..AlignParameters::default()
        };
        let many = AlignParameters {
            maximum_levels: 1,
            ..AlignParameters::default()
        };
        let transform_few =
            EccRefiner::refine_with(&reference, &frame_plane, &initial, Model::Similarity, &few)
                .unwrap();
        let transform_many =
            EccRefiner::refine_with(&reference, &frame_plane, &initial, Model::Similarity, &many)
                .unwrap();
        let (error_few, error_many) = (
            ImageMetrics::corner_error(&transform_few, &truth, SIZE),
            ImageMetrics::corner_error(&transform_many, &truth, SIZE),
        );
        assert!(
            (error_few - error_many).abs() > 0.01,
            "one iteration {e_few} px, default {e_many} px",
            e_few = error_few,
            e_many = error_many
        );
    }
}
