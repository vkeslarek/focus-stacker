//! Synthetic focus stacks with a known ground truth and known geometry.

use super::files::TestFiles;
use super::scene::{RandomStream, Scene};
use crate::Result;
use crate::align::model::{Point, Transform};
use crate::image::{Plane, Rgb16, Size};
use crate::io::metadata::{FileKind, FrameMetadata, TimeSource};
use crate::io::source::MemorySource;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// How the depth bands cut the reference image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandLayout {
    /// Bands are columns, left to right.
    Vertical,
    /// Bands are rows, top to bottom.
    Horizontal,
    /// Bands are diagonal stripes, top-left to bottom-right.
    Diagonal,
}

impl BandLayout {
    /// The band of the reference point `(x, y)` among `count` bands.
    pub fn band_of(&self, x: f64, y: f64, size: Size, count: usize) -> usize {
        let (width, height) = (size.width as f64, size.height as f64);
        let position = match self {
            BandLayout::Vertical => x / width,
            BandLayout::Horizontal => y / height,
            BandLayout::Diagonal => (x + y) / (width + height),
        };
        ((position * count as f64).floor().max(0.0) as usize).min(count.saturating_sub(1))
    }
}

/// What a synthetic stack is made of.
#[derive(Clone, Debug)]
pub struct StackDescription {
    /// The size of every frame.
    pub size: Size,
    /// How many frames the stack has.
    pub frames: usize,
    /// How the depth bands cut the reference image.
    pub bands: BandLayout,
    /// Frame k is blurred by `blur_sigma_per_step * |band - k|` in band `band`.
    pub blur_sigma_per_step: f32,
    /// Reference to frame transform per frame; empty means identity for all.
    pub transforms: Vec<Transform>,
    /// The seed of the scene.
    pub seed: u64,
}

/// A synthetic stack with its ground truth.
pub struct SyntheticStack {
    /// The frames, in focus order.
    pub frames: Vec<MemorySource>,
    /// The scene rendered sharp in reference geometry.
    pub ground_truth: Rgb16,
    /// The reference to frame transform of every frame.
    pub true_transforms: Vec<Transform>,
}

/// Measures of how far an image or a transform is from the truth.
pub struct ImageMetrics;

impl ImageMetrics {
    /// Peak signal-to-noise ratio in dB over all 16-bit samples; infinite for
    /// identical images.
    pub fn peak_signal_to_noise(first: &Rgb16, second: &Rgb16) -> f64 {
        assert_eq!(
            first.size(),
            second.size(),
            "psnr needs images of equal size"
        );
        let sum: f64 = first
            .data
            .iter()
            .zip(&second.data)
            .map(|(&x, &y)| (x as f64 - y as f64).powi(2))
            .sum();
        if sum == 0.0 {
            return f64::INFINITY;
        }
        let mean_square = sum / first.data.len() as f64;
        10.0 * (65535.0f64 * 65535.0 / mean_square).log10()
    }

    /// The largest gap, over the four corners of a `size` image, between
    /// where `estimate` and where `truth` send the corner.
    pub fn corner_error(estimate: &Transform, truth: &Transform, size: Size) -> f64 {
        let (width, height) = (size.width as f64, size.height as f64);
        [(0.0, 0.0), (width, 0.0), (width, height), (0.0, height)]
            .iter()
            .map(|&(x, y)| {
                let (from_estimate, from_truth) = (
                    estimate.apply(Point::new(x, y)),
                    truth.apply(Point::new(x, y)),
                );
                (from_estimate.x - from_truth.x).hypot(from_estimate.y - from_truth.y)
            })
            .fold(0.0, f64::max)
    }
}

/// Random transforms for alignment tests.
pub struct RandomTransforms;

impl RandomTransforms {
    /// `count` similarities about the centre of `size`: scale in `scale`, rotation up
    /// to `largest_rotation_degrees` either way and a shift up to `largest_shift` pixels along
    /// each axis.
    pub fn similarities(
        count: usize,
        seed: u64,
        scale: RangeInclusive<f64>,
        largest_rotation_degrees: f64,
        largest_shift: f64,
        size: Size,
    ) -> Vec<Transform> {
        let mut stream = RandomStream::new(seed);
        let centre = Transform::translation(size.width as f64 / 2.0, size.height as f64 / 2.0);
        let uncentre = centre.inverse();
        (0..count)
            .map(|_| {
                let factor = stream.range(*scale.start(), *scale.end());
                let rotation = stream
                    .range(-largest_rotation_degrees, largest_rotation_degrees)
                    .to_radians();
                let (shift_x, shift_y) = (
                    stream.range(-largest_shift, largest_shift),
                    stream.range(-largest_shift, largest_shift),
                );
                Transform::translation(shift_x, shift_y)
                    .compose(&centre)
                    .compose(&Transform::similarity(factor, rotation, 0.0, 0.0))
                    .compose(&uncentre)
            })
            .collect()
    }
}

/// How the frames of a drifting stack move from the first to the last, and the stack they make.
/// Shifts are fractions of the frame size, so the geometry means the same at every size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drift {
    /// The size of every frame.
    pub size: Size,
    /// How many frames drift.
    pub frames: usize,
    /// The seed of the scene and of the blur bands.
    pub seed: u64,
    /// The shift along x of a frame that has drifted the full way, as a fraction of the width.
    pub shift_x: f64,
    /// The shift along y of a frame that has drifted the full way, as a fraction of the height.
    pub shift_y: f64,
    /// The zoom added to a frame that has drifted the full way (0.03 is 3%).
    pub zoom: f64,
    /// The rotation about the centre of a frame that has drifted the full way, in degrees.
    pub rotation_degrees: f64,
    /// How many frame-to-frame steps the full drift takes, so that frame `k` has drifted
    /// `k / full_steps` of it. `None` spreads the full drift over all frames: the last frame
    /// has drifted the whole way.
    pub full_steps: Option<usize>,
}

impl Drift {
    /// A drift within the ranges of STK-02 AC 7 that spreads over all `frames`: a shift of 1.5%
    /// of the width and 1.8% of the height, 3% of zoom and 0.6 degrees of rotation.
    pub fn standard(size: Size, frames: usize, seed: u64) -> Self {
        Self {
            size,
            frames,
            seed,
            shift_x: 0.015,
            shift_y: -0.018,
            zoom: 0.03,
            rotation_degrees: 0.6,
            full_steps: None,
        }
    }

    /// The widest drift of STK-02 AC 7 (scale 1.00-1.05, rotation up to 1 degree, shift up to
    /// 2.5% of the width and 3% of the height) after five steps, so fewer frames drift less in
    /// total: each frame moves a fixed step from the one before it.
    pub fn widest(size: Size, frames: usize) -> Self {
        Self {
            size,
            frames,
            seed: 5,
            shift_x: 0.025,
            shift_y: -0.03,
            zoom: 0.05,
            rotation_degrees: 1.0,
            full_steps: Some(5),
        }
    }
}

impl SyntheticStack {
    /// `image` blurred with a Gaussian of `sigma` pixels, channel by channel.
    fn blurred(image: &Rgb16, sigma: f32) -> Rgb16 {
        let count = image.width as usize * image.height as usize;
        let mut out = vec![0u16; count * 3];
        for channel in 0..3 {
            let plane = Plane {
                width: image.width,
                height: image.height,
                data: (0..count)
                    .map(|index| image.data[index * 3 + channel] as f32)
                    .collect(),
            };
            let blurred = plane.gaussian_blur(sigma);
            for (index, value) in blurred.data.iter().enumerate() {
                out[index * 3 + channel] = value.round().clamp(0.0, 65535.0) as u16;
            }
        }
        Rgb16 {
            width: image.width,
            height: image.height,
            data: out,
        }
    }

    /// Frame `frame` of the stack: the scene through `transform`, sharp in the band of the
    /// frame and blurred by the gap from that band elsewhere.
    fn frame_image(
        description: &StackDescription,
        scene: &Scene,
        frame: usize,
        transform: &Transform,
    ) -> Rgb16 {
        let (size, count) = (description.size, description.frames);
        let width = size.width as usize;
        let sharp = scene.render(size, transform);
        let inverse = transform.inverse();
        // The band gap of each frame pixel from the band of this frame.
        let gaps: Vec<u8> = (0..width * size.height as usize)
            .map(|index| {
                let point = inverse.apply(Point::new(
                    (index % width) as f64 + 0.5,
                    (index / width) as f64 + 0.5,
                ));
                description
                    .bands
                    .band_of(point.x, point.y, size, count)
                    .abs_diff(frame) as u8
            })
            .collect();
        let mut levels: Vec<Option<Rgb16>> = vec![None; count];
        let mut data = sharp.data.clone();
        for (index, &gap) in gaps.iter().enumerate() {
            if gap == 0 {
                continue;
            }
            let level = levels[gap as usize].get_or_insert_with(|| {
                Self::blurred(&sharp, description.blur_sigma_per_step * gap as f32)
            });
            data[index * 3..index * 3 + 3].copy_from_slice(&level.data[index * 3..index * 3 + 3]);
        }
        Rgb16 {
            width: size.width,
            height: size.height,
            data,
        }
    }

    /// Frame k shows the scene through `transforms[k]`; it is bit-identical to the
    /// sharp rendering where the reference point lies in band k and blurred by
    /// `blur_sigma_per_step * |band - k|` elsewhere.
    pub fn build(description: &StackDescription) -> SyntheticStack {
        let scene = Scene::new(description.seed);
        let count = description.frames;
        let transforms = if description.transforms.is_empty() {
            vec![Transform::identity(); count]
        } else {
            assert_eq!(
                description.transforms.len(),
                count,
                "one transform per frame"
            );
            description.transforms.clone()
        };
        let size = description.size;
        let ground_truth = scene.render(size, &Transform::identity());
        let frames = transforms
            .iter()
            .enumerate()
            .map(|(frame, transform)| MemorySource {
                name: format!("synth_{frame:02}.tif"),
                metadata: FrameMetadata {
                    kind: FileKind::Raster,
                    capture_time: 1_000_000 + frame as i64,
                    time_source: TimeSource::Exif,
                    camera: "Synthetic camera".into(),
                    lens: "Synthetic lens".into(),
                    focal_length_millimetres: 50.0,
                    width: size.width,
                    height: size.height,
                },
                image: Arc::new(Self::frame_image(description, &scene, frame, transform)),
            })
            .collect();
        SyntheticStack {
            frames,
            ground_truth,
            true_transforms: transforms,
        }
    }

    /// Writes each frame as a 16-bit TIFF `synth_NN.tif` whose modification time
    /// is the frame's capture time. Returns the paths in frame order.
    pub fn write_as_tiffs(&self, directory: &Path) -> Result<Vec<PathBuf>> {
        self.frames
            .iter()
            .map(|frame| {
                let path = directory.join(&frame.name);
                TestFiles::write_tiff(&path, &frame.image, true, None)?;
                TestFiles::set_modified_time(&path, frame.metadata.capture_time)?;
                Ok(path)
            })
            .collect()
    }

    /// The size of the small stacks that the always-run tests share. The user
    /// ordered light tests that validate the algorithm only, not scale or
    /// memory (those live in the `real_*` targets): at this size SIFT still
    /// finds many matches and a frame is 0.9 MB.
    pub const SMALL_SIZE: Size = Size {
        width: 480,
        height: 320,
    };

    /// The frames of `drift`: each one has moved a step further from the first, about the
    /// centre of the frame.
    pub fn drifting(drift: &Drift) -> Self {
        let (width, height) = (drift.size.width as f64, drift.size.height as f64);
        let centre = Transform::translation(width / 2.0, height / 2.0);
        let full_steps = drift.full_steps.unwrap_or((drift.frames - 1).max(1)) as f64;
        let transforms = (0..drift.frames)
            .map(|frame| {
                let fraction = frame as f64 / full_steps;
                Transform::translation(
                    drift.shift_x * width * fraction,
                    drift.shift_y * height * fraction,
                )
                .compose(&centre)
                .compose(&Transform::similarity(
                    1.0 + drift.zoom * fraction,
                    (drift.rotation_degrees * fraction).to_radians(),
                    0.0,
                    0.0,
                ))
                .compose(&centre.inverse())
            })
            .collect();
        Self::build(&StackDescription {
            size: drift.size,
            frames: drift.frames,
            bands: BandLayout::Diagonal,
            blur_sigma_per_step: 0.8,
            transforms,
            seed: drift.seed,
        })
    }

    /// The stack of the processing proofs: six drifting frames of
    /// [`Self::SMALL_SIZE`] in which frame 3 shows another scene on its right
    /// 45%. It still aligns, on the left part, but its photometric metrics
    /// fail, so processing leaves it out (OUT-01). A displaced region would be
    /// the more literal outlier, but the tile metric only sees one on frames
    /// of about 1000 px, which is not light; `tests/stacking/outlier.rs` proves that
    /// rule on its own, at the size it needs. A whole other scene would not
    /// align at all and would fail the group.
    pub fn drifting_with_foreign_frame() -> Self {
        let mut stack = Self::drifting(&Drift::standard(Self::SMALL_SIZE, 6, 5));
        let foreign = Scene::new(404).render(Self::SMALL_SIZE, &Transform::identity());
        let mut image = (*stack.frames[3].image).clone();
        let width = image.width as usize;
        let first = width * 55 / 100;
        for y in 0..image.height as usize {
            let row = (y * width + first) * 3..(y + 1) * width * 3;
            image.data[row.clone()].copy_from_slice(&foreign.data[row]);
        }
        stack.frames[3].image = Arc::new(image);
        stack
    }

    /// Writes the stack as `a_00.tif`.. into `directory`, one second apart. Lets a
    /// UI test, which may name only `stacker_core::testkit`, build the stack.
    pub fn write_as_numbered_tiffs(&self, directory: &Path) -> Result<()> {
        for (index, frame) in self.frames.iter().enumerate() {
            let path = directory.join(format!("a_{index:02}.tif"));
            TestFiles::write_tiff(&path, &frame.image, true, None)?;
            TestFiles::set_modified_time(&path, 1_000 + index as i64)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::source::FrameSource;

    /// The checks that the synthetic stack tests share.
    struct StackChecks;

    impl StackChecks {
        /// The size of the frames of these tests.
        const SIZE: Size = Size {
            width: 192,
            height: 128,
        };

        /// The mean absolute error against the truth, the mean horizontal gradient and the
        /// pixel count inside one band of `count` bands.
        fn band_statistics(
            image: &Rgb16,
            truth: &Rgb16,
            band: usize,
            count: usize,
        ) -> (f64, f64, usize) {
            let width = image.width as usize;
            let (mut error, mut gradient, mut pixel_count, mut gradient_count) =
                (0.0, 0.0, 0usize, 0usize);
            for y in 0..image.height as usize {
                for x in 0..width {
                    let band_at = |x: usize| {
                        BandLayout::Diagonal.band_of(
                            x as f64 + 0.5,
                            y as f64 + 0.5,
                            Self::SIZE,
                            count,
                        )
                    };
                    if band_at(x) != band {
                        continue;
                    }
                    let at = (y * width + x) * 3;
                    error += (0..3)
                        .map(|channel| {
                            (image.data[at + channel] as f64 - truth.data[at + channel] as f64)
                                .abs()
                        })
                        .sum::<f64>();
                    pixel_count += 1;
                    if x + 1 < width && band_at(x + 1) == band {
                        gradient += (image.data[at + 3] as f64 - image.data[at] as f64).abs();
                        gradient_count += 1;
                    }
                }
            }
            (
                error / (3 * pixel_count) as f64,
                gradient / gradient_count as f64,
                pixel_count,
            )
        }
    }

    /// A frame is sharp only inside its own band, and the error grows with the gap from it.
    #[test]
    fn stack_frame_is_sharp_only_in_its_band() {
        let count = 4;
        let stack = SyntheticStack::build(&StackDescription {
            size: StackChecks::SIZE,
            frames: count,
            bands: BandLayout::Diagonal,
            blur_sigma_per_step: 1.5,
            transforms: vec![],
            seed: 9,
        });
        assert_eq!(stack.frames.len(), count);
        for (frame_index, frame) in stack.frames.iter().enumerate() {
            let image = frame.decode(false).unwrap();
            assert_eq!(image.size(), StackChecks::SIZE);
            let mut previous_error = 0.0;
            for band in 0..count {
                let (error, gradient, pixel_count) =
                    StackChecks::band_statistics(&image, &stack.ground_truth, band, count);
                let (_, truth_gradient, _) = StackChecks::band_statistics(
                    &stack.ground_truth,
                    &stack.ground_truth,
                    band,
                    count,
                );
                assert!(pixel_count > 0);
                if band == frame_index {
                    // Bit-identical to the ground truth inside its own band.
                    assert_eq!(error, 0.0, "frame {k} band {band}", k = frame_index);
                    assert_eq!(gradient, truth_gradient);
                } else {
                    assert!(
                        error > 20.0,
                        "frame {k} band {band}: error {err}",
                        k = frame_index,
                        err = error
                    );
                    assert!(
                        gradient < 0.9 * truth_gradient,
                        "frame {k} band {band}: gradient {grad} vs {truth_grad}",
                        k = frame_index,
                        grad = gradient,
                        truth_grad = truth_gradient
                    );
                }
                // The error grows with the gap from the band of this frame.
                if band > frame_index {
                    assert!(
                        error > previous_error,
                        "frame {k}: band {band} error {err} <= {previous_err}",
                        k = frame_index,
                        err = error,
                        previous_err = previous_error
                    );
                }
                previous_error = error;
            }
        }
        // Frames carry an increasing capture time and identity transforms.
        let times: Vec<i64> = stack
            .frames
            .iter()
            .map(|frame| frame.metadata().unwrap().capture_time)
            .collect();
        assert!(times.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(
            stack
                .true_transforms
                .iter()
                .all(|transform| *transform == Transform::identity())
        );
        // The same stack can be written as TIFFs for end-to-end tests.
        let directory = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/tmp/synth_tiffs");
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        let paths = stack.write_as_tiffs(&directory).unwrap();
        assert_eq!(paths.len(), count);
        let metadata = crate::io::metadata::FrameMetadata::read(&paths[2]).unwrap();
        assert_eq!((metadata.width, metadata.height), (192, 128));
    }

    /// The random similarities stay inside the requested ranges and use them.
    #[test]
    fn random_similarities_respect_requested_ranges() {
        let size = Size {
            width: 2000,
            height: 1333,
        };
        let transforms = RandomTransforms::similarities(200, 42, 1.0..=1.05, 1.0, 50.0, size);
        assert_eq!(transforms.len(), 200);
        assert_eq!(
            transforms,
            RandomTransforms::similarities(200, 42, 1.0..=1.05, 1.0, 50.0, size)
        );
        assert_ne!(
            transforms,
            RandomTransforms::similarities(200, 43, 1.0..=1.05, 1.0, 50.0, size)
        );
        let centre = Point::new(1000.0, 666.5);
        let (mut largest_scale, mut least_scale, mut largest_rotation, mut largest_shift) =
            (0.0f64, 9.0f64, 0.0f64, 0.0f64);
        for transform in &transforms {
            let (scale, rotation, _, _) = transform.decompose();
            assert!(
                (1.0..=1.05 + 1e-12).contains(&scale),
                "scale {s}",
                s = scale
            );
            assert!(
                rotation.to_degrees().abs() <= 1.0 + 1e-9,
                "rotation {}",
                rotation.to_degrees()
            );
            // Rotation and scale are about the centre, so the centre only shifts.
            let moved = transform.apply(centre);
            let (shift_x, shift_y) = (moved.x - centre.x, moved.y - centre.y);
            assert!(
                shift_x.abs() <= 50.0 + 1e-9 && shift_y.abs() <= 50.0 + 1e-9,
                "shift {dx} {dy}",
                dx = shift_x,
                dy = shift_y
            );
            largest_scale = largest_scale.max(scale);
            least_scale = least_scale.min(scale);
            largest_rotation = largest_rotation.max(rotation.to_degrees().abs());
            largest_shift = largest_shift.max(shift_x.abs()).max(shift_y.abs());
        }
        // The ranges are actually used, not just respected.
        assert!(least_scale < 1.01 && largest_scale > 1.04);
        assert!(largest_rotation > 0.8 && largest_shift > 40.0);
    }

    /// Identical images have an infinite ratio, and known noise gives the known ratio.
    #[test]
    fn peak_signal_to_noise_of_identical_images_is_infinite_and_known_noise_matches() {
        let first = Rgb16::new(8, 8, vec![30_000; 192]).unwrap();
        assert_eq!(
            ImageMetrics::peak_signal_to_noise(&first, &first.clone()),
            f64::INFINITY
        );
        // Alternating +-655 on every sample: MSE = 655^2, PSNR = 20 log10(65535 / 655).
        let noisy: Vec<u16> = (0..192)
            .map(|index| if index % 2 == 0 { 30_655 } else { 29_345 })
            .collect();
        let second = Rgb16::new(8, 8, noisy).unwrap();
        let want = 20.0 * (65535.0f64 / 655.0).log10();
        assert!((ImageMetrics::peak_signal_to_noise(&first, &second) - want).abs() < 1e-9);
        assert!((want - 40.0).abs() < 0.01);
    }

    /// The corner error is zero for equal transforms and matches known offsets.
    #[test]
    fn corner_error_of_known_offset() {
        let size = Size {
            width: 1000,
            height: 500,
        };
        let truth = Transform::similarity(1.02, 0.01, 10.0, 20.0);
        assert_eq!(ImageMetrics::corner_error(&truth, &truth, size), 0.0);
        let shifted = Transform::translation(0.3, 0.4).compose(&truth);
        assert!((ImageMetrics::corner_error(&shifted, &truth, size) - 0.5).abs() < 1e-9);
        // A 0.1% scale error moves the far corner by (1.0, 0.5).
        let scaled = Transform::similarity(1.001, 0.0, 0.0, 0.0);
        let error = ImageMetrics::corner_error(&scaled, &Transform::identity(), size);
        assert!((error - 1.0f64.hypot(0.5)).abs() < 1e-9);
    }
}
