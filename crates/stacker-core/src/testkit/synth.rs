//! Synthetic focus stacks with a known ground truth and known geometry.

use super::files;
use super::scene::{Rng, Scene, render};
use crate::Result;
use crate::align::model::{Point, Transform};
use crate::filter::gaussian_blur;
use crate::image::{Plane, Rgb16, Size};
use crate::io::meta::{FileKind, FrameMeta, TimeSource};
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
    /// The band of the reference point `(x, y)` among `n` bands.
    pub fn band_of(&self, x: f64, y: f64, size: Size, n: usize) -> usize {
        let (w, h) = (size.width as f64, size.height as f64);
        let u = match self {
            BandLayout::Vertical => x / w,
            BandLayout::Horizontal => y / h,
            BandLayout::Diagonal => (x + y) / (w + h),
        };
        ((u * n as f64).floor().max(0.0) as usize).min(n.saturating_sub(1))
    }
}

#[derive(Clone, Debug)]
pub struct StackSpec {
    pub size: Size,
    pub frames: usize,
    pub bands: BandLayout,
    /// Frame k is blurred by `blur_sigma_per_step * |band - k|` in band `band`.
    pub blur_sigma_per_step: f32,
    /// Reference to frame transform per frame; empty means identity for all.
    pub transforms: Vec<Transform>,
    pub seed: u64,
}

pub struct SynthStack {
    pub frames: Vec<MemorySource>,
    /// The scene rendered sharp in reference geometry.
    pub ground_truth: Rgb16,
    pub true_transforms: Vec<Transform>,
}

fn blur_rgb(img: &Rgb16, sigma: f32) -> Rgb16 {
    let n = img.width as usize * img.height as usize;
    let mut out = vec![0u16; n * 3];
    for c in 0..3 {
        let plane = Plane {
            width: img.width,
            height: img.height,
            data: (0..n).map(|i| img.data[i * 3 + c] as f32).collect(),
        };
        let blurred = gaussian_blur(&plane, sigma);
        for (i, v) in blurred.data.iter().enumerate() {
            out[i * 3 + c] = v.round().clamp(0.0, 65535.0) as u16;
        }
    }
    Rgb16 {
        width: img.width,
        height: img.height,
        data: out,
    }
}

/// Frame k shows the scene through `transforms[k]`; it is bit-identical to the
/// sharp rendering where the reference point lies in band k and blurred by
/// `blur_sigma_per_step * |band - k|` elsewhere.
pub fn build_stack(spec: &StackSpec) -> SynthStack {
    let scene = Scene::new(spec.seed);
    let n = spec.frames;
    let transforms = if spec.transforms.is_empty() {
        vec![Transform::identity(); n]
    } else {
        assert_eq!(spec.transforms.len(), n, "one transform per frame");
        spec.transforms.clone()
    };
    let size = spec.size;
    let w = size.width as usize;
    let ground_truth = render(&scene, size, &Transform::identity());
    let mut frames = Vec::with_capacity(n);
    for (k, t) in transforms.iter().enumerate() {
        let sharp = render(&scene, size, t);
        let inv = t.inverse();
        // Distance of each frame pixel's band from band k.
        let dist: Vec<u8> = (0..w * size.height as usize)
            .map(|i| {
                let p = inv.apply(Point::new((i % w) as f64 + 0.5, (i / w) as f64 + 0.5));
                spec.bands.band_of(p.x, p.y, size, n).abs_diff(k) as u8
            })
            .collect();
        let mut levels: Vec<Option<Rgb16>> = vec![None; n];
        let mut data = sharp.data.clone();
        for (i, &d) in dist.iter().enumerate() {
            if d == 0 {
                continue;
            }
            let level = levels[d as usize]
                .get_or_insert_with(|| blur_rgb(&sharp, spec.blur_sigma_per_step * d as f32));
            data[i * 3..i * 3 + 3].copy_from_slice(&level.data[i * 3..i * 3 + 3]);
        }
        let image = Rgb16 {
            width: size.width,
            height: size.height,
            data,
        };
        frames.push(MemorySource {
            name: format!("synth_{k:02}.tif"),
            meta: FrameMeta {
                kind: FileKind::Raster,
                capture_time: 1_000_000 + k as i64,
                time_source: TimeSource::Exif,
                camera: "Synthetic camera".into(),
                lens: "Synthetic lens".into(),
                focal_length_mm: 50.0,
                width: size.width,
                height: size.height,
            },
            image: Arc::new(image),
        });
    }
    SynthStack {
        frames,
        ground_truth,
        true_transforms: transforms,
    }
}

/// `n` similarities about the centre of `size`: scale in `scale`, rotation up
/// to `max_rot_deg` either way and a shift up to `max_shift_px` along each axis.
pub fn random_similarities(
    n: usize,
    seed: u64,
    scale: RangeInclusive<f64>,
    max_rot_deg: f64,
    max_shift_px: f64,
    size: Size,
) -> Vec<Transform> {
    let mut rng = Rng::new(seed);
    let centre = Transform::translation(size.width as f64 / 2.0, size.height as f64 / 2.0);
    let uncentre = centre.inverse();
    (0..n)
        .map(|_| {
            let s = rng.range(*scale.start(), *scale.end());
            let r = rng.range(-max_rot_deg, max_rot_deg).to_radians();
            let (dx, dy) = (
                rng.range(-max_shift_px, max_shift_px),
                rng.range(-max_shift_px, max_shift_px),
            );
            Transform::translation(dx, dy)
                .compose(&centre)
                .compose(&Transform::similarity(s, r, 0.0, 0.0))
                .compose(&uncentre)
        })
        .collect()
}

/// Peak signal-to-noise ratio in dB over all 16-bit samples; infinite for
/// identical images.
pub fn psnr(a: &Rgb16, b: &Rgb16) -> f64 {
    assert_eq!(a.size(), b.size(), "psnr needs images of equal size");
    let sum: f64 = a
        .data
        .iter()
        .zip(&b.data)
        .map(|(&x, &y)| (x as f64 - y as f64).powi(2))
        .sum();
    if sum == 0.0 {
        return f64::INFINITY;
    }
    let mse = sum / a.data.len() as f64;
    10.0 * (65535.0f64 * 65535.0 / mse).log10()
}

/// The largest distance, over the four corners of a `size` image, between
/// where `est` and where `truth` send the corner.
pub fn corner_error(est: &Transform, truth: &Transform, size: Size) -> f64 {
    let (w, h) = (size.width as f64, size.height as f64);
    [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)]
        .iter()
        .map(|&(x, y)| {
            let (a, b) = (est.apply(Point::new(x, y)), truth.apply(Point::new(x, y)));
            (a.x - b.x).hypot(a.y - b.y)
        })
        .fold(0.0, f64::max)
}

/// Writes each frame as a 16-bit TIFF `synth_NN.tif` whose modification time
/// is the frame's capture time. Returns the paths in frame order.
pub fn write_stack_as_tiffs(stack: &SynthStack, dir: &Path) -> Result<Vec<PathBuf>> {
    stack
        .frames
        .iter()
        .map(|f| {
            let path = dir.join(&f.name);
            files::write_tiff(&path, &f.image, true, None)?;
            files::set_mtime(&path, f.meta.capture_time)?;
            Ok(path)
        })
        .collect()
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

impl SynthStack {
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
        let (w, h) = (drift.size.width as f64, drift.size.height as f64);
        let centre = Transform::translation(w / 2.0, h / 2.0);
        let full_steps = drift.full_steps.unwrap_or((drift.frames - 1).max(1)) as f64;
        let transforms = (0..drift.frames)
            .map(|k| {
                let f = k as f64 / full_steps;
                Transform::translation(drift.shift_x * w * f, drift.shift_y * h * f)
                    .compose(&centre)
                    .compose(&Transform::similarity(
                        1.0 + drift.zoom * f,
                        (drift.rotation_degrees * f).to_radians(),
                        0.0,
                        0.0,
                    ))
                    .compose(&centre.inverse())
            })
            .collect();
        build_stack(&StackSpec {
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
        let foreign = render(&Scene::new(404), Self::SMALL_SIZE, &Transform::identity());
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

    /// Writes the stack as `a_00.tif`.. into `dir`, one second apart. Lets a
    /// UI test, which may name only `stacker_core::testkit`, build the stack.
    pub fn write_as_numbered_tiffs(&self, dir: &Path) -> Result<()> {
        for (k, f) in self.frames.iter().enumerate() {
            let path = dir.join(format!("a_{k:02}.tif"));
            files::write_tiff(&path, &f.image, true, None)?;
            files::set_mtime(&path, 1_000 + k as i64)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::source::FrameSource;

    const SIZE: Size = Size {
        width: 192,
        height: 128,
    };

    fn band_stats(img: &Rgb16, truth: &Rgb16, band: usize, n: usize) -> (f64, f64, usize) {
        // (mean abs error vs truth, mean horizontal gradient, pixel count) in one band.
        let w = img.width as usize;
        let (mut err, mut grad, mut count, mut gcount) = (0.0, 0.0, 0usize, 0usize);
        for y in 0..img.height as usize {
            for x in 0..w {
                let b = |x: usize| {
                    BandLayout::Diagonal.band_of(x as f64 + 0.5, y as f64 + 0.5, SIZE, n)
                };
                if b(x) != band {
                    continue;
                }
                let at = (y * w + x) * 3;
                err += (0..3)
                    .map(|c| (img.data[at + c] as f64 - truth.data[at + c] as f64).abs())
                    .sum::<f64>();
                count += 1;
                if x + 1 < w && b(x + 1) == band {
                    grad += (img.data[at + 3] as f64 - img.data[at] as f64).abs();
                    gcount += 1;
                }
            }
        }
        (err / (3 * count) as f64, grad / gcount as f64, count)
    }

    #[test]
    fn stack_frame_is_sharp_only_in_its_band() {
        let n = 4;
        let stack = build_stack(&StackSpec {
            size: SIZE,
            frames: n,
            bands: BandLayout::Diagonal,
            blur_sigma_per_step: 1.5,
            transforms: vec![],
            seed: 9,
        });
        assert_eq!(stack.frames.len(), n);
        for (k, frame) in stack.frames.iter().enumerate() {
            let img = frame.decode(false).unwrap();
            assert_eq!(img.size(), SIZE);
            let mut previous_err = 0.0;
            for band in 0..n {
                let (err, grad, count) = band_stats(&img, &stack.ground_truth, band, n);
                let (_, truth_grad, _) =
                    band_stats(&stack.ground_truth, &stack.ground_truth, band, n);
                assert!(count > 0);
                if band == k {
                    // Bit-identical to the ground truth inside its own band.
                    assert_eq!(err, 0.0, "frame {k} band {band}");
                    assert_eq!(grad, truth_grad);
                } else {
                    assert!(err > 20.0, "frame {k} band {band}: error {err}");
                    assert!(
                        grad < 0.9 * truth_grad,
                        "frame {k} band {band}: gradient {grad} vs {truth_grad}"
                    );
                }
                // The error grows with the distance from band k.
                if band > k {
                    assert!(
                        err > previous_err,
                        "frame {k}: band {band} error {err} <= {previous_err}"
                    );
                }
                previous_err = err;
            }
        }
        // Frames carry an increasing capture time and identity transforms.
        let times: Vec<i64> = stack
            .frames
            .iter()
            .map(|f| f.meta().unwrap().capture_time)
            .collect();
        assert!(times.windows(2).all(|p| p[0] < p[1]));
        assert!(
            stack
                .true_transforms
                .iter()
                .all(|t| *t == Transform::identity())
        );
        // The same stack can be written as TIFFs for end-to-end tests.
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/tmp/synth_tiffs");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let paths = write_stack_as_tiffs(&stack, &dir).unwrap();
        assert_eq!(paths.len(), n);
        let meta = crate::io::meta::read_meta(&paths[2]).unwrap();
        assert_eq!((meta.width, meta.height), (192, 128));
    }

    #[test]
    fn random_similarities_respect_requested_ranges() {
        let size = Size {
            width: 2000,
            height: 1333,
        };
        let ts = random_similarities(200, 42, 1.0..=1.05, 1.0, 50.0, size);
        assert_eq!(ts.len(), 200);
        assert_eq!(
            ts,
            random_similarities(200, 42, 1.0..=1.05, 1.0, 50.0, size)
        );
        assert_ne!(
            ts,
            random_similarities(200, 43, 1.0..=1.05, 1.0, 50.0, size)
        );
        let centre = Point::new(1000.0, 666.5);
        let (mut max_scale, mut min_scale, mut max_rot, mut max_shift) =
            (0.0f64, 9.0f64, 0.0f64, 0.0f64);
        for t in &ts {
            let (s, r, _, _) = t.decompose();
            assert!((1.0..=1.05 + 1e-12).contains(&s), "scale {s}");
            assert!(
                r.to_degrees().abs() <= 1.0 + 1e-9,
                "rotation {}",
                r.to_degrees()
            );
            // Rotation and scale are about the centre, so the centre only shifts.
            let c = t.apply(centre);
            let (dx, dy) = (c.x - centre.x, c.y - centre.y);
            assert!(
                dx.abs() <= 50.0 + 1e-9 && dy.abs() <= 50.0 + 1e-9,
                "shift {dx} {dy}"
            );
            max_scale = max_scale.max(s);
            min_scale = min_scale.min(s);
            max_rot = max_rot.max(r.to_degrees().abs());
            max_shift = max_shift.max(dx.abs()).max(dy.abs());
        }
        // The ranges are actually used, not just respected.
        assert!(min_scale < 1.01 && max_scale > 1.04);
        assert!(max_rot > 0.8 && max_shift > 40.0);
    }

    #[test]
    fn psnr_of_identical_images_is_infinite_and_known_noise_matches() {
        let a = Rgb16::new(8, 8, vec![30_000; 192]).unwrap();
        assert_eq!(psnr(&a, &a.clone()), f64::INFINITY);
        // Alternating +-655 on every sample: MSE = 655^2, PSNR = 20 log10(65535 / 655).
        let noisy: Vec<u16> = (0..192)
            .map(|i| if i % 2 == 0 { 30_655 } else { 29_345 })
            .collect();
        let b = Rgb16::new(8, 8, noisy).unwrap();
        let want = 20.0 * (65535.0f64 / 655.0).log10();
        assert!((psnr(&a, &b) - want).abs() < 1e-9);
        assert!((want - 40.0).abs() < 0.01);
    }

    #[test]
    fn corner_error_of_known_offset() {
        let size = Size {
            width: 1000,
            height: 500,
        };
        let truth = Transform::similarity(1.02, 0.01, 10.0, 20.0);
        assert_eq!(corner_error(&truth, &truth, size), 0.0);
        let shifted = Transform::translation(0.3, 0.4).compose(&truth);
        assert!((corner_error(&shifted, &truth, size) - 0.5).abs() < 1e-9);
        // A 0.1% scale error moves the far corner by (1.0, 0.5).
        let scaled = Transform::similarity(1.001, 0.0, 0.0, 0.0);
        let err = corner_error(&scaled, &Transform::identity(), size);
        assert!((err - 1.0f64.hypot(0.5)).abs() < 1e-9);
    }
}
