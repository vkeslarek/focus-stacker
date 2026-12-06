//! Strip scheduling and the interface between alignment and fusion.

use crate::Result;
use crate::image::{Rgb16, Size, StripF32};
use crate::jobs::{CancelToken, EventSink, Progress};

/// One strip: the rows `y0 .. y0 + rows` are produced, the rows
/// `load_y0 .. load_y0 + load_rows` (a superset, clamped to the image) are
/// what a filter needs to see to compute them exactly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StripSpan {
    /// The first row the strip produces.
    pub y0: u32,
    /// The number of rows the strip produces.
    pub rows: u32,
    /// The first row the strip needs to read.
    pub load_y0: u32,
    /// The number of rows the strip needs to read.
    pub load_rows: u32,
}

impl StripSpan {
    /// Row of the loaded strip where the core rows start.
    pub fn core_offset(&self) -> u32 {
        self.y0 - self.load_y0
    }
}

/// How an image is cut into strips.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StripPlan {
    /// The rows each strip produces.
    pub strip_rows: u32,
    /// The extra rows read above and below a strip.
    pub halo: u32,
}

impl StripPlan {
    /// `rows` is rounded up to a multiple of `align` (at least one `align`),
    /// so a pyramid of `log2(align)` levels samples the same grid in every
    /// strip as in the whole image.
    pub fn new(rows: u32, align: u32, halo: u32) -> Self {
        let align = align.max(1);
        Self {
            strip_rows: rows.max(1).div_ceil(align) * align,
            halo,
        }
    }

    /// The strips of an image `height` rows tall, top to bottom. Core rows
    /// partition the image; halos are clamped at the borders.
    pub fn strips(&self, height: u32) -> impl Iterator<Item = StripSpan> + use<> {
        let (rows, halo) = (self.strip_rows, self.halo);
        (0..height).step_by(rows as usize).map(move |y0| {
            let core = rows.min(height - y0);
            let load_y0 = y0.saturating_sub(halo);
            let load_end = (y0 + core).saturating_add(halo).min(height);
            StripSpan {
                y0,
                rows: core,
                load_y0,
                load_rows: load_end - load_y0,
            }
        })
    }
}

/// One decoded aligned frame; `strip` resamples from it.
pub trait AlignedFrame: Send + Sync {
    /// Interleaved RGB, 0..=1, rows `load_y0 .. load_y0 + load_rows` of the
    /// frame in reference coordinates.
    fn strip(&self, span: StripSpan) -> StripF32;

    /// Hint: `span` is asked for next. A frame may start computing it on a
    /// worker while the caller folds the current strip; the default does nothing.
    fn prefetch(&self, _span: StripSpan) {}

    /// The luminance of the same rows as one channel, for a pass that needs no
    /// colour. The default takes it from [`AlignedFrame::strip`].
    fn luma_strip(&self, span: StripSpan) -> StripF32 {
        crate::fusion::focus::FocusMeasure::luma_strip(&self.strip(span))
    }
}

/// The frames of a group in focus order, aligned to a common reference.
pub trait AlignedFrames: Send + Sync {
    /// The number of frames.
    fn frame_count(&self) -> usize;

    /// Whether there are no frames.
    fn is_empty(&self) -> bool {
        self.frame_count() == 0
    }

    /// Decodes frame `frame`.
    fn open(&self, frame: usize) -> Result<Box<dyn AlignedFrame>>;

    /// [`AlignedFrames::open`] for a pass that reads colour strips. Where
    /// colour is decoded on demand, only this call decodes it; the default is
    /// `open`.
    fn open_colour(&self, frame: usize) -> Result<Box<dyn AlignedFrame>> {
        self.open(frame)
    }

    /// Hint: `open_colour(k)` is coming; colour that is decoded on demand may
    /// start on a worker. The default does nothing.
    fn will_open(&self, _k: usize) {}
}

/// A way to fuse aligned frames into one image.
pub trait FusionMethod: Send + Sync {
    /// Whether the method reads colour strips of the frame cache. A method
    /// that decodes colour itself (the depth map) says no, and the cache then
    /// keeps luminance only.
    fn needs_colour_cache(&self) -> bool {
        true
    }

    /// Fuses `frames` into an image of `size`, posting progress to `sink` and stopping with
    /// `Error::Cancelled` when `cancel` is cancelled.
    fn fuse(
        &self,
        frames: &dyn AlignedFrames,
        size: Size,
        sink: &dyn EventSink<Progress>,
        cancel: &CancelToken,
    ) -> Result<Rgb16>;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The core rows of the strips cover the image exactly once.
    #[test]
    fn strips_cover_image_exactly_once() {
        for (height, rows, align) in [
            (800u32, 512u32, 64u32),
            (1, 512, 64),
            (1024, 512, 64),
            (777, 100, 8),
            (5, 1, 1),
        ] {
            let plan = StripPlan::new(rows, align, 24);
            assert_eq!(plan.strip_rows % align, 0, "multiple of the alignment");
            assert!(plan.strip_rows >= rows);
            let mut seen = vec![0u32; height as usize];
            let mut last_end = 0;
            for strip in plan.strips(height) {
                assert_eq!(strip.y0, last_end, "strips follow each other");
                assert!(strip.rows >= 1 && strip.rows <= plan.strip_rows);
                for row in strip.y0..strip.y0 + strip.rows {
                    seen[row as usize] += 1;
                }
                last_end = strip.y0 + strip.rows;
            }
            assert_eq!(last_end, height);
            assert!(seen.iter().all(|&count| count == 1), "height {height}");
        }
        assert_eq!(StripPlan::new(512, 64, 0).strips(0).count(), 0);
        // Requested rows are rounded up to the alignment.
        assert_eq!(StripPlan::new(500, 64, 0).strip_rows, 512);
        assert_eq!(StripPlan::new(1, 64, 0).strip_rows, 64);
    }

    /// The halo of the first and last strips is clamped at the image borders.
    #[test]
    fn halo_is_clamped_at_borders() {
        let plan = StripPlan::new(512, 64, 256);
        let spans: Vec<_> = plan.strips(1500).collect();
        assert_eq!(spans.len(), 3);
        // Top strip: no rows above the image.
        assert_eq!((spans[0].load_y0, spans[0].core_offset()), (0, 0));
        assert_eq!(spans[0].load_rows, 512 + 256);
        // Middle strip: full halo both sides.
        assert_eq!(spans[1].load_y0, 512 - 256);
        assert_eq!(spans[1].load_rows, 256 + 512 + 256);
        assert_eq!(spans[1].core_offset(), 256);
        // Bottom strip: loaded rows end at the last row, not beyond.
        let last = spans[2];
        assert_eq!(last.y0, 1024);
        assert_eq!(last.rows, 476);
        assert_eq!(last.load_y0 + last.load_rows, 1500);
        assert_eq!(last.load_y0, 1024 - 256);
        // A halo larger than the image is clamped on both sides.
        let tiny = StripPlan::new(512, 64, 4096).strips(100).next().unwrap();
        assert_eq!((tiny.load_y0, tiny.load_rows, tiny.rows), (0, 100, 100));
    }
}
