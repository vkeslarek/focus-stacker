//! Half-resolution accumulators of pass A: for every block the frame where
//! the focus measure peaks, its neighbours' values and the winner's luma.

use crate::image::StripF32;
use rayon::prelude::*;

/// The per-block winner of the focus measure over the frames, and what the
/// depth estimate needs around it.
#[derive(Clone, Debug, PartialEq)]
pub struct DepthAccumulator {
    /// Blocks per row.
    pub width: u32,
    /// Block rows.
    pub height: u32,
    /// How many frames the accumulator expects.
    pub frames: usize,
    /// Highest focus measure seen at each block.
    pub best: Vec<f32>,
    /// Frame that produced it (the earliest on ties).
    pub index: Vec<u32>,
    /// Measure of the frame before the winner (0 for the first frame).
    pub left: Vec<f32>,
    /// Measure of the frame after the winner (0 for the last frame).
    pub right: Vec<f32>,
    /// Sum of the measure over all frames.
    pub sum: Vec<f32>,
    /// Luma of the winning frame.
    pub guide: Vec<f32>,
    /// The previous frame's measure; frames must arrive in order.
    previous: Vec<f32>,
}

impl DepthAccumulator {
    /// Size of the half-resolution plane of a `width` x `height` image.
    pub fn half_size(width: u32, height: u32) -> (u32, u32) {
        (width.div_ceil(2), height.div_ceil(2))
    }

    /// Mean of each 2 x 2 block of rows `core_offset .. core_offset + rows` of a
    /// one-channel strip; `core_offset` and the strip's `y0 + core_offset` are
    /// even so blocks align with the whole image. An odd trailing row or column
    /// averages the pixels it has.
    pub fn halve_rows(strip: &StripF32, core_offset: u32, rows: u32) -> Vec<f32> {
        assert_eq!(strip.channels, 1);
        assert_eq!(
            (strip.y0 + core_offset) % 2,
            0,
            "blocks must align with the image"
        );
        let (width, half_width) = (strip.width as usize, strip.width.div_ceil(2) as usize);
        let rows = rows as usize;
        let mut out = vec![0.0f32; half_width * rows.div_ceil(2)];
        if half_width == 0 {
            return out;
        }
        // Block rows are independent and each sum keeps its serial order, so the
        // result does not depend on the number of threads.
        out.par_chunks_mut(half_width)
            .enumerate()
            .for_each(|(block_row, destination)| {
                let by = 2 * block_row;
                let row_starts: Vec<usize> = (by..(by + 2).min(rows))
                    .map(|y| (core_offset as usize + y) * width)
                    .collect();
                for (block_x, output_value) in destination.iter_mut().enumerate() {
                    let columns = 2 * block_x..(2 * block_x + 2).min(width);
                    let count = (row_starts.len() * columns.len()) as f32;
                    let sum: f32 = row_starts
                        .iter()
                        .map(|&row_start| {
                            columns
                                .clone()
                                .map(|x| strip.data[row_start + x])
                                .sum::<f32>()
                        })
                        .sum();
                    *output_value = sum / count;
                }
            });
        out
    }

    /// An empty accumulator of `width` by `height` blocks for `frames` frames.
    pub fn new(width: u32, height: u32, frames: usize) -> Self {
        let pixel_count = width as usize * height as usize;
        Self {
            width,
            height,
            frames,
            best: vec![f32::NEG_INFINITY; pixel_count],
            index: vec![0; pixel_count],
            left: vec![0.0; pixel_count],
            right: vec![0.0; pixel_count],
            sum: vec![0.0; pixel_count],
            guide: vec![0.0; pixel_count],
            previous: vec![0.0; pixel_count],
        }
    }

    /// Folds frame `frame`'s values for the block rows `row0 .. row0 + rows`
    /// into the accumulators. `measure` and `guide` hold `width * rows`
    /// values. A frame's rows may arrive in any order and in any chunking, but
    /// frame `k - 1` must have been folded for these rows before frame `k`.
    pub fn update(&mut self, frame: usize, row0: u32, rows: u32, measure: &[f32], guide: &[f32]) {
        let width = self.width as usize;
        let count = width * rows as usize;
        assert_eq!((measure.len(), guide.len()), (count, count));
        assert!(frame < self.frames && (row0 + rows) <= self.height);
        let base = row0 as usize * width;
        let span = base..base + count;
        // Every block is independent of the others, so rows fold in parallel
        // with the same result as one thread.
        self.best[span.clone()]
            .par_chunks_mut(width)
            .zip(self.index[span.clone()].par_chunks_mut(width))
            .zip(self.left[span.clone()].par_chunks_mut(width))
            .zip(self.right[span.clone()].par_chunks_mut(width))
            .zip(self.sum[span.clone()].par_chunks_mut(width))
            .zip(self.guide[span.clone()].par_chunks_mut(width))
            .zip(self.previous[span].par_chunks_mut(width))
            .enumerate()
            .for_each(
                |(row, ((((((best, index), left), right), sum), guide_slot), previous))| {
                    for x in 0..best.len() {
                        let value = measure[row * width + x];
                        if value > best[x] {
                            best[x] = value;
                            index[x] = frame as u32;
                            left[x] = if frame == 0 { 0.0 } else { previous[x] };
                            right[x] = 0.0;
                            guide_slot[x] = guide[row * width + x];
                        } else if frame > 0 && index[x] as usize == frame - 1 {
                            right[x] = value;
                        }
                        sum[x] += value;
                        previous[x] = value;
                    }
                },
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Halving a strip averages 2 x 2 blocks and handles an odd last column and row.
    #[test]
    fn halve_rows_averages_blocks_and_handles_odd_edges() {
        // 3 x 3 strip starting at row 4: blocks are 2 x 2 with a 1-wide column and 1-high row.
        let strip = StripF32::new(4, 3, 3, 1, (0..9).map(|value| value as f32).collect()).unwrap();
        let halved = DepthAccumulator::halve_rows(&strip, 0, 3);
        assert_eq!(
            halved,
            vec![
                (0.0 + 1.0 + 3.0 + 4.0) / 4.0,
                (2.0 + 5.0) / 2.0,
                (6.0 + 7.0) / 2.0,
                8.0
            ]
        );
        // Only the requested core rows are used.
        assert_eq!(DepthAccumulator::halve_rows(&strip, 2, 1), vec![6.5, 8.0]);
    }

    /// The accumulator keeps the index of the sharpest frame per block, with the measures of its
    /// two neighbours; a tie goes to the earliest frame.
    #[test]
    fn accumulator_tracks_argmax_and_neighbours() {
        // Four frames over three blocks (width 3, height 1).
        let values = [
            [1.0, 4.0, 1.0],
            [3.0, 1.0, 9.0],
            [5.0, 1.0, 2.0],
            [2.0, 1.0, 9.0],
        ];
        let mut accumulator = DepthAccumulator::new(3, 1, 4);
        for (frame, measure) in values.iter().enumerate() {
            let guide = [frame as f32 * 10.0; 3];
            accumulator.update(frame, 0, 1, measure, &guide);
        }
        // Block 0 peaks at frame 2 with neighbours 3 and 2.
        assert_eq!(
            (
                accumulator.index[0],
                accumulator.best[0],
                accumulator.left[0],
                accumulator.right[0]
            ),
            (2, 5.0, 3.0, 2.0)
        );
        assert_eq!(accumulator.sum[0], 11.0);
        assert_eq!(accumulator.guide[0], 20.0);
        // Block 1 peaks at the first frame: no left neighbour.
        assert_eq!(
            (
                accumulator.index[1],
                accumulator.best[1],
                accumulator.left[1],
                accumulator.right[1]
            ),
            (0, 4.0, 0.0, 1.0)
        );
        assert_eq!(accumulator.guide[1], 0.0);
        // Block 2 ties between frames 1 and 3: the earliest wins.
        assert_eq!(
            (
                accumulator.index[2],
                accumulator.best[2],
                accumulator.left[2],
                accumulator.right[2]
            ),
            (1, 9.0, 1.0, 2.0)
        );
        assert_eq!(accumulator.guide[2], 10.0);
        // A peak at the last frame has no right neighbour.
        let mut last = DepthAccumulator::new(1, 1, 3);
        for (frame, measure) in [1.0f32, 2.0, 7.0].iter().enumerate() {
            last.update(frame, 0, 1, &[*measure], &[0.5]);
        }
        assert_eq!((last.index[0], last.left[0], last.right[0]), (2, 2.0, 0.0));
    }

    /// The accumulator gives the same result whatever strip size feeds it.
    #[test]
    fn accumulator_result_is_independent_of_strip_size() {
        let (width, height, frames) = (7u32, 13u32, 5usize);
        let value = |frame: usize, pixel: usize| {
            ((pixel * 31 + frame * 17 + pixel * frame) % 23) as f32 * 0.5
        };
        let run = |chunk: u32| {
            let mut accumulator = DepthAccumulator::new(width, height, frames);
            for frame in 0..frames {
                for row0 in (0..height).step_by(chunk as usize) {
                    let rows = chunk.min(height - row0);
                    let range = (row0 * width) as usize..((row0 + rows) * width) as usize;
                    let measure: Vec<f32> =
                        range.clone().map(|pixel| value(frame, pixel)).collect();
                    let guide: Vec<f32> = range
                        .map(|pixel| value(frame, pixel) * 0.1 + pixel as f32)
                        .collect();
                    accumulator.update(frame, row0, rows, &measure, &guide);
                }
            }
            accumulator
        };
        let whole = run(height);
        assert!(
            whole.index.iter().any(|&pixel| pixel > 0),
            "the test data must exercise several winners"
        );
        for chunk in [1u32, 2, 4, 5] {
            assert_eq!(run(chunk), whole, "chunk {chunk}");
        }
    }

    /// The one-thread reference of `halve_rows`.
    struct SerialReference;

    impl SerialReference {
        /// The block means of `strip`, computed on one thread.
        fn halve_rows(strip: &StripF32, core_offset: u32, rows: u32) -> Vec<f32> {
            let (width, half_width) = (strip.width as usize, strip.width.div_ceil(2) as usize);
            let mut out = Vec::new();
            for by in (0..rows as usize).step_by(2) {
                let row_starts: Vec<usize> = (by..(by + 2).min(rows as usize))
                    .map(|y| (core_offset as usize + y) * width)
                    .collect();
                for block_x in 0..half_width {
                    let columns = 2 * block_x..(2 * block_x + 2).min(width);
                    let count = (row_starts.len() * columns.len()) as f32;
                    let sum: f32 = row_starts
                        .iter()
                        .map(|&row_start| {
                            columns
                                .clone()
                                .map(|x| strip.data[row_start + x])
                                .sum::<f32>()
                        })
                        .sum();
                    out.push(sum / count);
                }
            }
            out
        }
    }

    /// The parallel focus measure equals the serial one.
    #[test]
    fn parallel_focus_measure_matches_serial() {
        // Odd sizes, several frames, a thread pool wider than one.
        let (width, height, frames) = (101u32, 67u32, 6usize);
        let value = |frame: usize, pixel: usize| {
            ((pixel * 2_654_435_761usize + frame * 40_503) % 997) as f32 * 0.01
        };
        let strip = |frame: usize| {
            let data = (0..(width * height) as usize)
                .map(|pixel| value(frame, pixel))
                .collect();
            StripF32::new(0, height, width, 1, data).unwrap()
        };
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(4)
            .build()
            .unwrap();
        let mut serial = DepthAccumulator::new(width.div_ceil(2), height.div_ceil(2), frames);
        let mut parallel = serial.clone();
        for frame in 0..frames {
            let strip_frame = strip(frame);
            let want = SerialReference::halve_rows(&strip_frame, 0, height);
            let got = pool.install(|| DepthAccumulator::halve_rows(&strip_frame, 0, height));
            assert_eq!(got, want, "halve_rows, frame {k}", k = frame);
            let guide: Vec<f32> = want
                .iter()
                .map(|scaled| scaled * 0.5 + frame as f32)
                .collect();
            // The serial accumulator folds one row at a time on one thread.
            let half_width = serial.width as usize;
            for (row, (measure, guide_value)) in want
                .chunks(half_width)
                .zip(guide.chunks(half_width))
                .enumerate()
            {
                serial.update(frame, row as u32, 1, measure, guide_value);
            }
            pool.install(|| parallel.update(frame, 0, height.div_ceil(2), &got, &guide));
        }
        assert!(parallel.index.iter().any(|&pixel| pixel > 0));
        assert_eq!(parallel, serial);
    }
}
