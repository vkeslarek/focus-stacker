//! Shared fixtures of the fusion tests: the depth-band stack of design.md and
//! its aligned-frame adapter.

#![allow(dead_code)]

use stacker_core::Result;
use stacker_core::align::model::Transform;
use stacker_core::align::resample::resample_strip;
use stacker_core::fusion::{AlignedFrame, AlignedFrames, StripSpan};
use stacker_core::image::{Rect, Rgb16, Size, StripF32};
use stacker_core::testkit::synth::{BandLayout, StackSpec, SynthStack, build_stack};
use std::sync::{Arc, OnceLock};

// Light tests (the user ordered small data that validates the algorithm, not
// scale or memory): 640 x 427 instead of 1200 x 800.
pub const SIZE: Size = Size {
    width: 640,
    height: 427,
};
pub const BANDS: usize = 6;

pub fn spec(size: Size, frames: usize) -> StackSpec {
    StackSpec {
        size,
        frames,
        bands: BandLayout::Diagonal,
        blur_sigma_per_step: 2.0,
        transforms: vec![],
        seed: 31,
    }
}

/// The 640 x 427 stack with 6 diagonal depth bands (identity geometry).
pub fn stack() -> &'static SynthStack {
    static STACK: OnceLock<SynthStack> = OnceLock::new();
    STACK.get_or_init(|| build_stack(&spec(SIZE, BANDS)))
}

struct Frame(Arc<Rgb16>);

impl AlignedFrame for Frame {
    fn strip(&self, span: StripSpan) -> StripF32 {
        let crop = Rect {
            x: 0,
            y: 0,
            width: self.0.width,
            height: self.0.height,
        };
        resample_strip(
            &self.0,
            &Transform::identity(),
            crop,
            span.load_y0,
            span.load_rows,
        )
    }
}

/// The frames of a stack, which already share the reference geometry.
pub struct StackFrames(pub Vec<Arc<Rgb16>>);

impl StackFrames {
    pub fn of(stack: &SynthStack) -> Self {
        Self(stack.frames.iter().map(|f| f.image.clone()).collect())
    }
}

impl AlignedFrames for StackFrames {
    fn len(&self) -> usize {
        self.0.len()
    }

    fn open(&self, k: usize) -> Result<Box<dyn AlignedFrame>> {
        Ok(Box::new(Frame(self.0[k].clone())))
    }
}

/// Mean absolute error against `truth` over the samples within 16 px of a band
/// boundary and over all other samples: `(near, far)`.
pub fn seam_errors(out: &Rgb16, truth: &Rgb16, bands: usize) -> (f64, f64) {
    let (w, h) = (out.width as usize, out.height as usize);
    let step = (w + h) as f64 / bands as f64;
    let (mut near, mut far) = ((0.0f64, 0usize), (0.0f64, 0usize));
    for y in 0..h {
        for x in 0..w {
            // Diagonal bands: the boundary j is the line x + y = j * step.
            let s = x as f64 + y as f64 + 1.0;
            let dist = (1..bands)
                .map(|j| (s - j as f64 * step).abs() / std::f64::consts::SQRT_2)
                .fold(f64::INFINITY, f64::min);
            let e: f64 = (0..3)
                .map(|c| {
                    (out.data[(y * w + x) * 3 + c] as f64 - truth.data[(y * w + x) * 3 + c] as f64)
                        .abs()
                })
                .sum();
            let slot = if dist <= 16.0 { &mut near } else { &mut far };
            slot.0 += e;
            slot.1 += 3;
        }
    }
    (near.0 / near.1 as f64, far.0 / far.1 as f64)
}

// ---- Shared by the pipeline, batch and session tests ----

use stacker_core::io::source::{FileSource, FrameSource};
use stacker_core::testkit::files;
use std::path::{Path, PathBuf};

/// An empty directory under the target temp dir.
pub fn temp_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Writes the frames of `stack` as `<prefix>NN.tif` into `dir`, one second
/// apart from `base_time` on; returns the paths in frame order.
pub fn write_group_files(
    stack: &SynthStack,
    dir: &Path,
    prefix: &str,
    base_time: i64,
) -> Vec<PathBuf> {
    stack
        .frames
        .iter()
        .enumerate()
        .map(|(k, f)| {
            let path = dir.join(format!("{prefix}{k:02}.tif"));
            files::write_tiff(&path, &f.image, true, None).unwrap();
            files::set_mtime(&path, base_time + k as i64).unwrap();
            path
        })
        .collect()
}

pub fn file_sources(paths: &[PathBuf]) -> Vec<Arc<dyn FrameSource>> {
    paths
        .iter()
        .map(|p| Arc::new(FileSource::new(p)) as Arc<dyn FrameSource>)
        .collect()
}

/// Every file name under `dir/stacked` ending in `.tif` or `.partial`.
pub fn stacked_outputs(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir.join("stacked")) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".tif") || n.ends_with(".partial"))
        .collect();
    names.sort();
    names
}

/// The ground truth as the pipeline sees a frame file: written as a TIFF and
/// decoded to the working encoding (A5), which is what the output is in.
pub fn truth_as_decoded(truth: &Rgb16, dir: &Path) -> Rgb16 {
    // A fresh name per call: libvips caches loads by file name.
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let path = dir.join(format!("truth_probe_{n}.tif"));
    files::write_tiff(&path, truth, true, None).unwrap();
    let decoded = stacker_core::io::raster::decode_raster(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    decoded
}

/// The best PSNR of `out` against any placement inside `truth`, since the
/// crop's offset is the alignment's business.
pub fn best_psnr_in(truth: &Rgb16, out: &Rgb16) -> f64 {
    let (tw, th) = (truth.width as usize, truth.height as usize);
    let (ow, oh) = (out.width as usize, out.height as usize);
    assert!(ow <= tw && oh <= th && tw - ow <= 8 && th - oh <= 8);
    let mut best = 0.0f64;
    for oy in 0..=th - oh {
        for ox in 0..=tw - ow {
            let mut data = Vec::with_capacity(ow * oh * 3);
            for y in 0..oh {
                let from = ((oy + y) * tw + ox) * 3;
                data.extend_from_slice(&truth.data[from..from + ow * 3]);
            }
            let cut = Rgb16::new(ow as u32, oh as u32, data).unwrap();
            best = best.max(stacker_core::testkit::synth::psnr(out, &cut));
        }
    }
    best
}
