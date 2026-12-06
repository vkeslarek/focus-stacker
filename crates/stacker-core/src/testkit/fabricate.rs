//! Fabricated outliers (A18): frames edited at run time, never written into
//! `image_tests/`.

use crate::image::Rgb16;

/// The fabricated edits of a frame; every function is an associated function.
pub struct Displacement;

impl Displacement {
    /// A copy of `image` in which a centred rectangle of at least `area_fraction`
    /// of the image area, with the aspect ratio of the image, shows the content of
    /// the block `(shift_x, shift_y)` away: for every pixel `p` of the rectangle,
    /// `out[p] = image[p - (shift_x, shift_y)]`. Pixels outside the rectangle are
    /// unchanged. The rectangle is moved if needed so that it and its source both
    /// lie inside the image. Panics when that is impossible.
    pub fn region(image: &Rgb16, area_fraction: f32, shift_x: i32, shift_y: i32) -> Rgb16 {
        let (width, height) = (image.width as i64, image.height as i64);
        let side = (area_fraction.clamp(0.0, 1.0) as f64).sqrt();
        let (rectangle_width, rectangle_height) = (
            ((width as f64 * side).ceil() as i64).clamp(1, width),
            ((height as f64 * side).ceil() as i64).clamp(1, height),
        );
        let (shift_x, shift_y) = (shift_x as i64, shift_y as i64);
        // The rectangle at its start and its source at start - shift must both fit.
        let place = |centred: i64, length: i64, total: i64, shift: i64| {
            let minimum = shift.max(0);
            let maximum = (total - length).min(total - length + shift);
            assert!(
                minimum <= maximum,
                "a {len} px block cannot move {d} px inside {total} px",
                len = length,
                d = shift
            );
            centred.clamp(minimum, maximum)
        };
        let start_x = place(
            (width - rectangle_width) / 2,
            rectangle_width,
            width,
            shift_x,
        );
        let start_y = place(
            (height - rectangle_height) / 2,
            rectangle_height,
            height,
            shift_y,
        );
        let mut out = image.clone();
        for y in start_y..start_y + rectangle_height {
            for x in start_x..start_x + rectangle_width {
                let destination = ((y * width + x) * 3) as usize;
                let source = (((y - shift_y) * width + (x - shift_x)) * 3) as usize;
                out.data[destination..destination + 3]
                    .copy_from_slice(&image.data[source..source + 3]);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::align::model::Transform;
    use crate::image::Size;
    use crate::testkit::scene::Scene;

    /// A displaced region covers at least the requested area and copies the block that
    /// lies the shift away, and the input stays unchanged.
    #[test]
    fn displace_region_moves_at_least_requested_area() {
        let size = Size {
            width: 400,
            height: 300,
        };
        let image = Scene::new(3).render(size, &Transform::identity());
        let original = image.clone();
        for (shift_x, shift_y) in [(40, 0), (0, -40), (-40, 40)] {
            let out = Displacement::region(&image, 0.10, shift_x, shift_y);
            assert_eq!(image, original, "the input must not be modified");
            assert_eq!(out.size(), size);
            let (width, height) = (400usize, 300usize);
            let differs = |x: usize, y: usize| {
                let at = (y * width + x) * 3;
                out.data[at..at + 3] != image.data[at..at + 3]
            };
            let (mut count, mut bounds) = (0usize, (width, height, 0usize, 0usize));
            for y in 0..height {
                for x in 0..width {
                    if differs(x, y) {
                        count += 1;
                        bounds = (
                            bounds.0.min(x),
                            bounds.1.min(y),
                            bounds.2.max(x),
                            bounds.3.max(y),
                        );
                    }
                }
            }
            assert!(
                count * 10 >= width * height,
                "({dx}, {dy}): only {count} pixels differ",
                dx = shift_x,
                dy = shift_y
            );
            // Inside the changed block every pixel equals the source block (shift_x, shift_y) away.
            for y in bounds.1..=bounds.3 {
                for x in bounds.0..=bounds.2 {
                    let at = (y * width + x) * 3;
                    let source = ((y as i64 - shift_y as i64) as usize * width
                        + (x as i64 - shift_x as i64) as usize)
                        * 3;
                    assert_eq!(
                        out.data[at..at + 3],
                        image.data[source..source + 3],
                        "({x}, {y})"
                    );
                }
            }
        }
    }
}
