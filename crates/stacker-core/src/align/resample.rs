//! Single-pass bicubic resampling of a frame into reference coordinates.

use super::model::{Point, Transform};
use crate::image::{Rectangle, Rgb16, StripF32};
use rayon::prelude::*;

/// Resamples frames into reference coordinates, one strip of rows at a time.
pub struct Resampler;

impl Resampler {
    /// Catmull-Rom weights for the taps at offsets -1, 0, 1, 2 around the sample.
    fn weights(fraction: f64) -> [f32; 4] {
        let (fraction_squared, fraction_cubed) =
            (fraction * fraction, fraction * fraction * fraction);
        [
            (-0.5 * fraction_cubed + fraction_squared - 0.5 * fraction) as f32,
            (1.5 * fraction_cubed - 2.5 * fraction_squared + 1.0) as f32,
            (-1.5 * fraction_cubed + 2.0 * fraction_squared + 0.5 * fraction) as f32,
            (0.5 * fraction_cubed - 0.5 * fraction_squared) as f32,
        ]
    }

    /// Rows `y0 .. y0 + rows` of the crop `crop` (reference pixel coordinates) of
    /// the frame `source` seen through `transform`, which maps reference to frame
    /// coordinates. Each output pixel is one Catmull-Rom interpolation of the
    /// decoded `u16` samples, scaled to 0..=1; taps outside the frame repeat the
    /// edge pixel.
    pub fn strip(
        source: &Rgb16,
        transform: &Transform,
        crop: Rectangle,
        y0: u32,
        rows: u32,
    ) -> StripF32 {
        Self::strip_view(
            source.width,
            source.height,
            &source.data,
            transform,
            crop,
            y0,
            rows,
        )
    }

    /// [`Resampler::strip`] on interleaved samples that are not owned, such as a
    /// memory-mapped frame of the cache.
    pub fn strip_view(
        source_width: u32,
        source_height: u32,
        source: &[u16],
        transform: &Transform,
        crop: Rectangle,
        y0: u32,
        rows: u32,
    ) -> StripF32 {
        let width = crop.width as usize;
        let mut data = vec![0.0f32; width * rows as usize * 3];
        let (signed_width, signed_height) = (source_width as isize, source_height as isize);
        let tap = |pixel_x: isize, pixel_y: isize, channel: usize| -> f32 {
            let (pixel_x, pixel_y) = (
                pixel_x.clamp(0, signed_width - 1) as usize,
                pixel_y.clamp(0, signed_height - 1) as usize,
            );
            Rgb16::unit_from_code(source[(pixel_y * signed_width as usize + pixel_x) * 3 + channel])
        };
        if width > 0 {
            data.par_chunks_mut(width * 3)
                .enumerate()
                .for_each(|(output_row, out)| {
                    let source_y = (crop.y + y0) as f64 + output_row as f64 + 0.5;
                    for (x, pixel) in out.as_chunks_mut::<3>().0.iter_mut().enumerate() {
                        let source_x = (crop.x as usize + x) as f64 + 0.5;
                        let mapped = transform.apply(Point::new(source_x, source_y));
                        // Pixel centres sit at half-integer coordinates.
                        let (sample_x, sample_y) = (mapped.x - 0.5, mapped.y - 0.5);
                        let (floor_x, floor_y) = (sample_x.floor(), sample_y.floor());
                        let weights_x = Self::weights(sample_x - floor_x);
                        let weights_y = Self::weights(sample_y - floor_y);
                        let (pixel_x, pixel_y) = (floor_x as isize, floor_y as isize);
                        for (channel, output_value) in pixel.iter_mut().enumerate() {
                            let mut accumulator = 0.0f32;
                            for (row_tap, weight_y) in weights_y.iter().enumerate() {
                                let mut row = 0.0f32;
                                for (column_tap, weight_x) in weights_x.iter().enumerate() {
                                    row += weight_x
                                        * tap(
                                            pixel_x + column_tap as isize - 1,
                                            pixel_y + row_tap as isize - 1,
                                            channel,
                                        );
                                }
                                accumulator += weight_y * row;
                            }
                            *output_value = accumulator;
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
        source_width: u32,
        source_height: u32,
        source: &[u16],
        transform: &Transform,
        crop: Rectangle,
        y0: u32,
        rows: u32,
    ) -> StripF32 {
        let width = crop.width as usize;
        let mut data = vec![0.0f32; width * rows as usize];
        let (signed_width, signed_height) = (source_width as isize, source_height as isize);
        let tap = |pixel_x: isize, pixel_y: isize| -> f32 {
            let (pixel_x, pixel_y) = (
                pixel_x.clamp(0, signed_width - 1) as usize,
                pixel_y.clamp(0, signed_height - 1) as usize,
            );
            Rgb16::unit_from_code(source[pixel_y * signed_width as usize + pixel_x])
        };
        if width > 0 {
            data.par_chunks_mut(width)
                .enumerate()
                .for_each(|(output_row, out)| {
                    let source_y = (crop.y + y0) as f64 + output_row as f64 + 0.5;
                    for (x, output_value) in out.iter_mut().enumerate() {
                        let source_x = (crop.x as usize + x) as f64 + 0.5;
                        let mapped = transform.apply(Point::new(source_x, source_y));
                        let (sample_x, sample_y) = (mapped.x - 0.5, mapped.y - 0.5);
                        let (floor_x, floor_y) = (sample_x.floor(), sample_y.floor());
                        let (weights_x, weights_y) = (
                            Self::weights(sample_x - floor_x),
                            Self::weights(sample_y - floor_y),
                        );
                        let (pixel_x, pixel_y) = (floor_x as isize, floor_y as isize);
                        let mut accumulator = 0.0f32;
                        for (row_tap, weight_y) in weights_y.iter().enumerate() {
                            let mut row = 0.0f32;
                            for (column_tap, weight_x) in weights_x.iter().enumerate() {
                                row += weight_x
                                    * tap(
                                        pixel_x + column_tap as isize - 1,
                                        pixel_y + row_tap as isize - 1,
                                    );
                            }
                            accumulator += weight_y * row;
                        }
                        *output_value = accumulator;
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
        /// A deterministic pseudo-random image of `width` x `height` pixels.
        fn textured(width: u32, height: u32) -> Rgb16 {
            let data = (0..width * height * 3)
                .map(|index| (index.wrapping_mul(2_654_435_761) >> 16) as u16)
                .collect();
            Rgb16::new(width, height, data).unwrap()
        }

        /// The rectangle covering a whole `width` x `height` image.
        fn whole(width: u32, height: u32) -> Rectangle {
            Rectangle {
                x: 0,
                y: 0,
                width,
                height,
            }
        }
    }

    /// Resampling through the identity returns the samples unchanged.
    #[test]
    fn identity_resample_is_exact() {
        let image = ResampleImages::textured(37, 29);
        let strip = Resampler::strip(
            &image,
            &Transform::identity(),
            ResampleImages::whole(37, 29),
            0,
            29,
        );
        let want: Vec<f32> = image
            .data
            .iter()
            .map(|&code| Rgb16::unit_from_code(code))
            .collect();
        assert_eq!(strip.data, want);
        // A crop in the interior reads the matching pixels.
        let crop = Rectangle {
            x: 5,
            y: 4,
            width: 10,
            height: 8,
        };
        let part = Resampler::strip(&image, &Transform::identity(), crop, 2, 3);
        for row in 0..3usize {
            for x in 0..10usize {
                for channel in 0..3usize {
                    let source_index = ((4 + 2 + row) * 37 + 5 + x) * 3 + channel;
                    assert_eq!(
                        part.data[(row * 10 + x) * 3 + channel],
                        Rgb16::unit_from_code(image.data[source_index])
                    );
                }
            }
        }
    }

    /// Resampling through a whole-pixel shift is exact.
    #[test]
    fn integer_shift_resample_is_exact() {
        let image = ResampleImages::textured(40, 30);
        let crop = Rectangle {
            x: 6,
            y: 6,
            width: 20,
            height: 15,
        };
        let transform = Transform::translation(3.0, -2.0);
        let strip = Resampler::strip(&image, &transform, crop, 0, 15);
        for y in 0..15usize {
            for x in 0..20usize {
                for channel in 0..3usize {
                    let source_index = ((6 + y - 2) * 40 + 6 + x + 3) * 3 + channel;
                    assert_eq!(
                        strip.data[(y * 20 + x) * 3 + channel],
                        Rgb16::unit_from_code(image.data[source_index])
                    );
                }
            }
        }
    }

    /// A sub-pixel shift of a smooth signal is resampled accurately.
    #[test]
    fn subpixel_shift_of_smooth_signal_is_accurate() {
        // Band-limited signal, periods 48 and 40 px; pixel (i, j) holds the
        // signal at its centre (i + 0.5, j + 0.5).
        let signal = |x: f64, y: f64| {
            0.5 + 0.25 * (std::f64::consts::TAU * x / 48.0).sin()
                + 0.15 * (std::f64::consts::TAU * y / 40.0).cos()
        };
        let (width, height) = (96u32, 80u32);
        let mut data = Vec::new();
        for row in 0..height {
            for column in 0..width {
                let code = (signal(column as f64 + 0.5, row as f64 + 0.5) * 65535.0).round() as u16;
                data.extend([code, code, code]);
            }
        }
        let image = Rgb16::new(width, height, data).unwrap();
        let (shift_x, shift_y) = (0.37, -0.61);
        let crop = Rectangle {
            x: 8,
            y: 8,
            width: 80,
            height: 64,
        };
        let strip = Resampler::strip(
            &image,
            &Transform::translation(shift_x, shift_y),
            crop,
            0,
            64,
        );
        let mut worst = 0.0f64;
        for y in 0..64usize {
            for x in 0..80usize {
                let want = signal(8.5 + x as f64 + shift_x, 8.5 + y as f64 + shift_y);
                for channel in 0..3 {
                    let got = strip.data[(y * 80 + x) * 3 + channel] as f64;
                    worst = worst.max((got - want).abs());
                }
            }
        }
        assert!(worst < 1e-3, "worst error {worst}");
    }

    /// Strips resampled one after the other make the whole image.
    #[test]
    fn strips_concatenate_to_whole_image() {
        let image = ResampleImages::textured(64, 48);
        let transform = Transform::similarity(1.03, 0.7f64.to_radians(), -4.5, 3.25);
        let crop = Rectangle {
            x: 10,
            y: 6,
            width: 40,
            height: 31,
        };
        let whole_strip = Resampler::strip(&image, &transform, crop, 0, 31);
        let mut joined = Vec::new();
        let mut y0 = 0;
        while y0 < 31 {
            let rows = 7.min(31 - y0);
            let part = Resampler::strip(&image, &transform, crop, y0, rows);
            assert_eq!(
                (part.y0, part.rows, part.width, part.channels),
                (y0, rows, 40, 3)
            );
            joined.extend(part.data);
            y0 += rows;
        }
        assert_eq!(joined, whole_strip.data);
        assert_eq!(whole_strip.data.len(), 40 * 31 * 3);
    }
}
