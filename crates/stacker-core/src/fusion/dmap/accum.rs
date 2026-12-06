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
    prev: Vec<f32>,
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
    pub fn halve_rows(s: &StripF32, core_offset: u32, rows: u32) -> Vec<f32> {
        assert_eq!(s.channels, 1);
        assert_eq!(
            (s.y0 + core_offset) % 2,
            0,
            "blocks must align with the image"
        );
        let (w, hw) = (s.width as usize, s.width.div_ceil(2) as usize);
        let rows = rows as usize;
        let mut out = vec![0.0f32; hw * rows.div_ceil(2)];
        if hw == 0 {
            return out;
        }
        // Block rows are independent and each sum keeps its serial order, so the
        // result does not depend on the number of threads.
        out.par_chunks_mut(hw).enumerate().for_each(|(i, dst)| {
            let by = 2 * i;
            let ys: Vec<usize> = (by..(by + 2).min(rows))
                .map(|y| (core_offset as usize + y) * w)
                .collect();
            for (bx, o) in dst.iter_mut().enumerate() {
                let xs = 2 * bx..(2 * bx + 2).min(w);
                let n = (ys.len() * xs.len()) as f32;
                let sum: f32 = ys
                    .iter()
                    .map(|&r| xs.clone().map(|x| s.data[r + x]).sum::<f32>())
                    .sum();
                *o = sum / n;
            }
        });
        out
    }

    /// An empty accumulator of `width` by `height` blocks for `frames` frames.
    pub fn new(width: u32, height: u32, frames: usize) -> Self {
        let n = width as usize * height as usize;
        Self {
            width,
            height,
            frames,
            best: vec![f32::NEG_INFINITY; n],
            index: vec![0; n],
            left: vec![0.0; n],
            right: vec![0.0; n],
            sum: vec![0.0; n],
            guide: vec![0.0; n],
            prev: vec![0.0; n],
        }
    }

    /// Folds frame `frame`'s values for the block rows `row0 .. row0 + rows`
    /// into the accumulators. `measure` and `guide` hold `width * rows`
    /// values. A frame's rows may arrive in any order and in any chunking, but
    /// frame `k - 1` must have been folded for these rows before frame `k`.
    pub fn update(&mut self, frame: usize, row0: u32, rows: u32, measure: &[f32], guide: &[f32]) {
        let w = self.width as usize;
        let n = w * rows as usize;
        assert_eq!((measure.len(), guide.len()), (n, n));
        assert!(frame < self.frames && (row0 + rows) <= self.height);
        let base = row0 as usize * w;
        let span = base..base + n;
        // Every block is independent of the others, so rows fold in parallel
        // with the same result as one thread.
        self.best[span.clone()]
            .par_chunks_mut(w)
            .zip(self.index[span.clone()].par_chunks_mut(w))
            .zip(self.left[span.clone()].par_chunks_mut(w))
            .zip(self.right[span.clone()].par_chunks_mut(w))
            .zip(self.sum[span.clone()].par_chunks_mut(w))
            .zip(self.guide[span.clone()].par_chunks_mut(w))
            .zip(self.prev[span].par_chunks_mut(w))
            .enumerate()
            .for_each(|(r, ((((((best, index), left), right), sum), gd), prev))| {
                for x in 0..best.len() {
                    let v = measure[r * w + x];
                    if v > best[x] {
                        best[x] = v;
                        index[x] = frame as u32;
                        left[x] = if frame == 0 { 0.0 } else { prev[x] };
                        right[x] = 0.0;
                        gd[x] = guide[r * w + x];
                    } else if frame > 0 && index[x] as usize == frame - 1 {
                        right[x] = v;
                    }
                    sum[x] += v;
                    prev[x] = v;
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halve_rows_averages_blocks_and_handles_odd_edges() {
        // 3 x 3 strip starting at row 4: blocks are 2 x 2 with a 1-wide column and 1-high row.
        let s = StripF32::new(4, 3, 3, 1, (0..9).map(|v| v as f32).collect()).unwrap();
        let h = DepthAccumulator::halve_rows(&s, 0, 3);
        assert_eq!(
            h,
            vec![
                (0.0 + 1.0 + 3.0 + 4.0) / 4.0,
                (2.0 + 5.0) / 2.0,
                (6.0 + 7.0) / 2.0,
                8.0
            ]
        );
        // Only the requested core rows are used.
        assert_eq!(DepthAccumulator::halve_rows(&s, 2, 1), vec![6.5, 8.0]);
    }

    #[test]
    fn accumulator_tracks_argmax_and_neighbours() {
        // Four frames over three blocks (width 3, height 1).
        let values = [
            [1.0, 4.0, 1.0],
            [3.0, 1.0, 9.0],
            [5.0, 1.0, 2.0],
            [2.0, 1.0, 9.0],
        ];
        let mut acc = DepthAccumulator::new(3, 1, 4);
        for (k, v) in values.iter().enumerate() {
            let guide = [k as f32 * 10.0; 3];
            acc.update(k, 0, 1, v, &guide);
        }
        // Block 0 peaks at frame 2 with neighbours 3 and 2.
        assert_eq!(
            (acc.index[0], acc.best[0], acc.left[0], acc.right[0]),
            (2, 5.0, 3.0, 2.0)
        );
        assert_eq!(acc.sum[0], 11.0);
        assert_eq!(acc.guide[0], 20.0);
        // Block 1 peaks at the first frame: no left neighbour.
        assert_eq!(
            (acc.index[1], acc.best[1], acc.left[1], acc.right[1]),
            (0, 4.0, 0.0, 1.0)
        );
        assert_eq!(acc.guide[1], 0.0);
        // Block 2 ties between frames 1 and 3: the earliest wins.
        assert_eq!(
            (acc.index[2], acc.best[2], acc.left[2], acc.right[2]),
            (1, 9.0, 1.0, 2.0)
        );
        assert_eq!(acc.guide[2], 10.0);
        // A peak at the last frame has no right neighbour.
        let mut last = DepthAccumulator::new(1, 1, 3);
        for (k, v) in [1.0f32, 2.0, 7.0].iter().enumerate() {
            last.update(k, 0, 1, &[*v], &[0.5]);
        }
        assert_eq!((last.index[0], last.left[0], last.right[0]), (2, 2.0, 0.0));
    }

    #[test]
    fn accumulator_result_is_independent_of_strip_size() {
        let (w, h, frames) = (7u32, 13u32, 5usize);
        let value = |k: usize, i: usize| ((i * 31 + k * 17 + i * k) % 23) as f32 * 0.5;
        let run = |chunk: u32| {
            let mut acc = DepthAccumulator::new(w, h, frames);
            for k in 0..frames {
                for row0 in (0..h).step_by(chunk as usize) {
                    let rows = chunk.min(h - row0);
                    let idx = (row0 * w) as usize..((row0 + rows) * w) as usize;
                    let m: Vec<f32> = idx.clone().map(|i| value(k, i)).collect();
                    let g: Vec<f32> = idx.map(|i| value(k, i) * 0.1 + i as f32).collect();
                    acc.update(k, row0, rows, &m, &g);
                }
            }
            acc
        };
        let whole = run(h);
        assert!(
            whole.index.iter().any(|&i| i > 0),
            "the test data must exercise several winners"
        );
        for chunk in [1u32, 2, 4, 5] {
            assert_eq!(run(chunk), whole, "chunk {chunk}");
        }
    }

    /// The one-thread reference of `halve_rows`.
    struct SerialReference;

    impl SerialReference {
        /// The block means of `s`, computed on one thread.
        fn halve_rows(s: &StripF32, core_offset: u32, rows: u32) -> Vec<f32> {
            let (w, hw) = (s.width as usize, s.width.div_ceil(2) as usize);
            let mut out = Vec::new();
            for by in (0..rows as usize).step_by(2) {
                let ys: Vec<usize> = (by..(by + 2).min(rows as usize))
                    .map(|y| (core_offset as usize + y) * w)
                    .collect();
                for bx in 0..hw {
                    let xs = 2 * bx..(2 * bx + 2).min(w);
                    let n = (ys.len() * xs.len()) as f32;
                    let sum: f32 = ys
                        .iter()
                        .map(|&r| xs.clone().map(|x| s.data[r + x]).sum::<f32>())
                        .sum();
                    out.push(sum / n);
                }
            }
            out
        }
    }

    #[test]
    fn parallel_focus_measure_matches_serial() {
        // Odd sizes, several frames, a thread pool wider than one.
        let (w, h, frames) = (101u32, 67u32, 6usize);
        let value =
            |k: usize, i: usize| ((i * 2_654_435_761usize + k * 40_503) % 997) as f32 * 0.01;
        let strip = |k: usize| {
            let data = (0..(w * h) as usize).map(|i| value(k, i)).collect();
            StripF32::new(0, h, w, 1, data).unwrap()
        };
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(4)
            .build()
            .unwrap();
        let mut serial = DepthAccumulator::new(w.div_ceil(2), h.div_ceil(2), frames);
        let mut par = serial.clone();
        for k in 0..frames {
            let s = strip(k);
            let want = SerialReference::halve_rows(&s, 0, h);
            let got = pool.install(|| DepthAccumulator::halve_rows(&s, 0, h));
            assert_eq!(got, want, "halve_rows, frame {k}");
            let guide: Vec<f32> = want.iter().map(|v| v * 0.5 + k as f32).collect();
            // The serial accumulator folds one row at a time on one thread.
            let hw = serial.width as usize;
            for (r, (m, g)) in want.chunks(hw).zip(guide.chunks(hw)).enumerate() {
                serial.update(k, r as u32, 1, m, g);
            }
            pool.install(|| par.update(k, 0, h.div_ceil(2), &got, &guide));
        }
        assert!(par.index.iter().any(|&i| i > 0));
        assert_eq!(par, serial);
    }
}
