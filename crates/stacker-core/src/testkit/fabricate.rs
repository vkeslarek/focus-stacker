//! Fabricated outliers (A18): frames edited at run time, never written into
//! `image_tests/`.

use crate::image::Rgb16;

/// A copy of `img` in which a centred rectangle of at least `area_fraction`
/// of the image area, with the aspect ratio of the image, shows the content of
/// the block `(dx, dy)` away: for every pixel `p` of the rectangle,
/// `out[p] = img[p - (dx, dy)]`. Pixels outside the rectangle are unchanged.
/// The rectangle is moved if needed so that it and its source both lie inside
/// the image. Panics when that is impossible.
pub fn displace_region(img: &Rgb16, area_fraction: f32, dx: i32, dy: i32) -> Rgb16 {
    let (w, h) = (img.width as i64, img.height as i64);
    let side = (area_fraction.clamp(0.0, 1.0) as f64).sqrt();
    let (rw, rh) = (
        ((w as f64 * side).ceil() as i64).clamp(1, w),
        ((h as f64 * side).ceil() as i64).clamp(1, h),
    );
    let (dx, dy) = (dx as i64, dy as i64);
    // The rectangle at x0 and its source at x0 - dx must both fit.
    let place = |centred: i64, len: i64, total: i64, d: i64| {
        let lo = d.max(0);
        let hi = (total - len).min(total - len + d);
        assert!(
            lo <= hi,
            "a {len} px block cannot move {d} px inside {total} px"
        );
        centred.clamp(lo, hi)
    };
    let x0 = place((w - rw) / 2, rw, w, dx);
    let y0 = place((h - rh) / 2, rh, h, dy);
    let mut out = img.clone();
    for y in y0..y0 + rh {
        for x in x0..x0 + rw {
            let dst = ((y * w + x) * 3) as usize;
            let src = (((y - dy) * w + (x - dx)) * 3) as usize;
            out.data[dst..dst + 3].copy_from_slice(&img.data[src..src + 3]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::align::model::Transform;
    use crate::image::Size;
    use crate::testkit::scene::{Scene, render};

    #[test]
    fn displace_region_moves_at_least_requested_area() {
        let size = Size {
            width: 400,
            height: 300,
        };
        let img = render(&Scene::new(3), size, &Transform::identity());
        let original = img.clone();
        for (dx, dy) in [(40, 0), (0, -40), (-40, 40)] {
            let out = displace_region(&img, 0.10, dx, dy);
            assert_eq!(img, original, "the input must not be modified");
            assert_eq!(out.size(), size);
            let (w, h) = (400usize, 300usize);
            let differs = |x: usize, y: usize| {
                let at = (y * w + x) * 3;
                out.data[at..at + 3] != img.data[at..at + 3]
            };
            let (mut count, mut bbox) = (0usize, (w, h, 0usize, 0usize));
            for y in 0..h {
                for x in 0..w {
                    if differs(x, y) {
                        count += 1;
                        bbox = (bbox.0.min(x), bbox.1.min(y), bbox.2.max(x), bbox.3.max(y));
                    }
                }
            }
            assert!(
                count * 10 >= w * h,
                "({dx}, {dy}): only {count} pixels differ"
            );
            // Inside the changed block every pixel equals the source block (dx, dy) away.
            for y in bbox.1..=bbox.3 {
                for x in bbox.0..=bbox.2 {
                    let at = (y * w + x) * 3;
                    let src =
                        ((y as i64 - dy as i64) as usize * w + (x as i64 - dx as i64) as usize) * 3;
                    assert_eq!(out.data[at..at + 3], img.data[src..src + 3], "({x}, {y})");
                }
            }
        }
    }
}
