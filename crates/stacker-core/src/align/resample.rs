//! Single-pass bicubic resampling of a frame into reference coordinates.

use super::model::{Point, Transform};
use crate::image::{Rectangle, Rgb16, StripF32};
use rayon::prelude::*;

/// Resamples frames into reference coordinates, one strip of rows at a time.
pub struct Resampler;

impl Resampler {
    /// Catmull-Rom weights for the taps at offsets -1, 0, 1, 2 around the sample.
    fn weights(t: f64) -> [f32; 4] {
        let (t2, t3) = (t * t, t * t * t);
        [
            (-0.5 * t3 + t2 - 0.5 * t) as f32,
            (1.5 * t3 - 2.5 * t2 + 1.0) as f32,
            (-1.5 * t3 + 2.0 * t2 + 0.5 * t) as f32,
            (0.5 * t3 - 0.5 * t2) as f32,
        ]
    }

    /// Rows `y0 .. y0 + rows` of the crop `crop` (reference pixel coordinates) of
    /// the frame `src` seen through `t`, which maps reference to frame
    /// coordinates. Each output pixel is one Catmull-Rom interpolation of the
    /// decoded `u16` samples, scaled to 0..=1; taps outside the frame repeat the
    /// edge pixel.
    pub fn strip(src: &Rgb16, t: &Transform, crop: Rectangle, y0: u32, rows: u32) -> StripF32 {
        Self::strip_view(src.width, src.height, &src.data, t, crop, y0, rows)
    }

    /// [`Resampler::strip`] on interleaved samples that are not owned, such as a
    /// memory-mapped frame of the cache.
    pub fn strip_view(
        src_width: u32,
        src_height: u32,
        src: &[u16],
        t: &Transform,
        crop: Rectangle,
        y0: u32,
        rows: u32,
    ) -> StripF32 {
        let width = crop.width as usize;
        let mut data = vec![0.0f32; width * rows as usize * 3];
        let (sw, sh) = (src_width as isize, src_height as isize);
        let tap = |ix: isize, iy: isize, c: usize| -> f32 {
            let (ix, iy) = (ix.clamp(0, sw - 1) as usize, iy.clamp(0, sh - 1) as usize);
            Rgb16::unit_from_code(src[(iy * sw as usize + ix) * 3 + c])
        };
        if width > 0 {
            data.par_chunks_mut(width * 3)
                .enumerate()
                .for_each(|(r, out)| {
                    let ry = (crop.y + y0) as f64 + r as f64 + 0.5;
                    for (x, px) in out.as_chunks_mut::<3>().0.iter_mut().enumerate() {
                        let rx = (crop.x as usize + x) as f64 + 0.5;
                        let s = t.apply(Point::new(rx, ry));
                        // Pixel centres sit at half-integer coordinates.
                        let (u, v) = (s.x - 0.5, s.y - 0.5);
                        let (fu, fv) = (u.floor(), v.floor());
                        let (wx, wy) = (Self::weights(u - fu), Self::weights(v - fv));
                        let (ix, iy) = (fu as isize, fv as isize);
                        for (c, o) in px.iter_mut().enumerate() {
                            let mut acc = 0.0f32;
                            for (j, wyj) in wy.iter().enumerate() {
                                let mut row = 0.0f32;
                                for (i, wxi) in wx.iter().enumerate() {
                                    row += wxi * tap(ix + i as isize - 1, iy + j as isize - 1, c);
                                }
                                acc += wyj * row;
                            }
                            *o = acc;
                        }
                    }
                });
        }
        StripF32 {
            y0,
            rows,
            width: crop.width,
            channels: 3,
            data,
        }
    }

    /// [`Resampler::strip_view`] for a one-channel plane of `u16` luminance: the
    /// strip has one channel.
    pub fn luma_view(
        src_width: u32,
        src_height: u32,
        src: &[u16],
        t: &Transform,
        crop: Rectangle,
        y0: u32,
        rows: u32,
    ) -> StripF32 {
        let width = crop.width as usize;
        let mut data = vec![0.0f32; width * rows as usize];
        let (sw, sh) = (src_width as isize, src_height as isize);
        let tap = |ix: isize, iy: isize| -> f32 {
            let (ix, iy) = (ix.clamp(0, sw - 1) as usize, iy.clamp(0, sh - 1) as usize);
            Rgb16::unit_from_code(src[iy * sw as usize + ix])
        };
        if width > 0 {
            data.par_chunks_mut(width).enumerate().for_each(|(r, out)| {
                let ry = (crop.y + y0) as f64 + r as f64 + 0.5;
                for (x, o) in out.iter_mut().enumerate() {
                    let rx = (crop.x as usize + x) as f64 + 0.5;
                    let s = t.apply(Point::new(rx, ry));
                    let (u, v) = (s.x - 0.5, s.y - 0.5);
                    let (fu, fv) = (u.floor(), v.floor());
                    let (wx, wy) = (Self::weights(u - fu), Self::weights(v - fv));
                    let (ix, iy) = (fu as isize, fv as isize);
                    let mut acc = 0.0f32;
                    for (j, wyj) in wy.iter().enumerate() {
                        let mut row = 0.0f32;
                        for (i, wxi) in wx.iter().enumerate() {
                            row += wxi * tap(ix + i as isize - 1, iy + j as isize - 1);
                        }
                        acc += wyj * row;
                    }
                    *o = acc;
                }
            });
        }
        StripF32 {
            y0,
            rows,
            width: crop.width,
            channels: 1,
            data,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Images the resampling tests read.
    struct ResampleImages;

    impl ResampleImages {
        /// A deterministic pseudo-random image of `w` x `h` pixels.
        fn textured(w: u32, h: u32) -> Rgb16 {
            let data = (0..w * h * 3)
                .map(|i| (i.wrapping_mul(2_654_435_761) >> 16) as u16)
                .collect();
            Rgb16::new(w, h, data).unwrap()
        }

        /// The rectangle covering a whole `w` x `h` image.
        fn whole(w: u32, h: u32) -> Rectangle {
            Rectangle {
                x: 0,
                y: 0,
                width: w,
                height: h,
            }
        }
    }

    #[test]
    fn identity_resample_is_exact() {
        let img = ResampleImages::textured(37, 29);
        let strip = Resampler::strip(
            &img,
            &Transform::identity(),
            ResampleImages::whole(37, 29),
            0,
            29,
        );
        let want: Vec<f32> = img.data.iter().map(|&v| Rgb16::unit_from_code(v)).collect();
        assert_eq!(strip.data, want);
        // A crop in the interior reads the matching pixels.
        let crop = Rectangle {
            x: 5,
            y: 4,
            width: 10,
            height: 8,
        };
        let part = Resampler::strip(&img, &Transform::identity(), crop, 2, 3);
        for r in 0..3usize {
            for x in 0..10usize {
                for c in 0..3usize {
                    let s = ((4 + 2 + r) * 37 + 5 + x) * 3 + c;
                    assert_eq!(
                        part.data[(r * 10 + x) * 3 + c],
                        Rgb16::unit_from_code(img.data[s])
                    );
                }
            }
        }
    }

    #[test]
    fn integer_shift_resample_is_exact() {
        let img = ResampleImages::textured(40, 30);
        let crop = Rectangle {
            x: 6,
            y: 6,
            width: 20,
            height: 15,
        };
        let t = Transform::translation(3.0, -2.0);
        let strip = Resampler::strip(&img, &t, crop, 0, 15);
        for y in 0..15usize {
            for x in 0..20usize {
                for c in 0..3usize {
                    let s = ((6 + y - 2) * 40 + 6 + x + 3) * 3 + c;
                    assert_eq!(
                        strip.data[(y * 20 + x) * 3 + c],
                        Rgb16::unit_from_code(img.data[s])
                    );
                }
            }
        }
    }

    #[test]
    fn subpixel_shift_of_smooth_signal_is_accurate() {
        // Band-limited signal, periods 48 and 40 px; pixel (i, j) holds the
        // signal at its centre (i + 0.5, j + 0.5).
        let f = |x: f64, y: f64| {
            0.5 + 0.25 * (std::f64::consts::TAU * x / 48.0).sin()
                + 0.15 * (std::f64::consts::TAU * y / 40.0).cos()
        };
        let (w, h) = (96u32, 80u32);
        let mut data = Vec::new();
        for j in 0..h {
            for i in 0..w {
                let v = (f(i as f64 + 0.5, j as f64 + 0.5) * 65535.0).round() as u16;
                data.extend([v, v, v]);
            }
        }
        let img = Rgb16::new(w, h, data).unwrap();
        let (dx, dy) = (0.37, -0.61);
        let crop = Rectangle {
            x: 8,
            y: 8,
            width: 80,
            height: 64,
        };
        let strip = Resampler::strip(&img, &Transform::translation(dx, dy), crop, 0, 64);
        let mut worst = 0.0f64;
        for y in 0..64usize {
            for x in 0..80usize {
                let want = f(8.5 + x as f64 + dx, 8.5 + y as f64 + dy);
                for c in 0..3 {
                    let got = strip.data[(y * 80 + x) * 3 + c] as f64;
                    worst = worst.max((got - want).abs());
                }
            }
        }
        assert!(worst < 1e-3, "worst error {worst}");
    }

    #[test]
    fn strips_concatenate_to_whole_image() {
        let img = ResampleImages::textured(64, 48);
        let t = Transform::similarity(1.03, 0.7f64.to_radians(), -4.5, 3.25);
        let crop = Rectangle {
            x: 10,
            y: 6,
            width: 40,
            height: 31,
        };
        let whole_strip = Resampler::strip(&img, &t, crop, 0, 31);
        let mut joined = Vec::new();
        let mut y0 = 0;
        while y0 < 31 {
            let rows = 7.min(31 - y0);
            let s = Resampler::strip(&img, &t, crop, y0, rows);
            assert_eq!((s.y0, s.rows, s.width, s.channels), (y0, rows, 40, 3));
            joined.extend(s.data);
            y0 += rows;
        }
        assert_eq!(joined, whole_strip.data);
        assert_eq!(whole_strip.data.len(), 40 * 31 * 3);
    }
}
