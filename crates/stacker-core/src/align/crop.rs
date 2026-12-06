//! The region of the reference that every aligned frame covers (A9).

use super::model::{Point, Transform};
use crate::image::{Rectangle, Size};
use crate::{Error, Result};

/// The common crop of an aligned stack.
pub struct CommonCrop;

impl CommonCrop {
    /// `frames` holds each included frame's size and its transform from
    /// reference to frame coordinates. For each frame the quad it covers in
    /// reference coordinates gives `left` as the larger x of its two left
    /// corners, and likewise for the other sides; the crop is the intersection of
    /// those rectangles with the reference bounds, rounded inwards.
    pub fn of(frames: &[(Size, Transform)], reference: Size) -> Result<Rectangle> {
        let (mut left, mut top) = (0.0f64, 0.0f64);
        let (mut right, mut bottom) = (reference.width as f64, reference.height as f64);
        for (size, transform) in frames {
            let inverse = transform
                .try_inverse()
                .ok_or_else(|| Error::Invalid("singular frame transform".into()))?;
            let (width, height) = (size.width as f64, size.height as f64);
            let at = |x: f64, y: f64| inverse.apply(Point::new(x, y));
            let (top_left, top_right, bottom_right, bottom_left) = (
                at(0.0, 0.0),
                at(width, 0.0),
                at(width, height),
                at(0.0, height),
            );
            left = left.max(top_left.x).max(bottom_left.x);
            right = right.min(top_right.x).min(bottom_right.x);
            top = top.max(top_left.y).max(top_right.y);
            bottom = bottom.min(bottom_left.y).min(bottom_right.y);
        }
        // Rounding inwards, with a margin against floating-point noise on exact integers.
        let (x0, y0) = ((left - 1e-9).ceil(), (top - 1e-9).ceil());
        let (x1, y1) = ((right + 1e-9).floor(), (bottom + 1e-9).floor());
        if !(x1 > x0 && y1 > y0) {
            return Err(Error::Invalid(
                "the frames do not overlap in a common region".into(),
            ));
        }
        Ok(Rectangle {
            x: x0 as u32,
            y: y0 as u32,
            width: (x1 - x0) as u32,
            height: (y1 - y0) as u32,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::synthetic::RandomTransforms;

    /// The frame size of these tests.
    const SIZE: Size = Size {
        width: 2000,
        height: 1333,
    };

    /// The crop lies inside every warped frame.
    #[test]
    fn crop_is_inside_every_warped_frame() {
        for seed in 1..=5 {
            let mut transforms =
                RandomTransforms::similarities(8, seed, 1.0..=1.05, 1.0, 50.0, SIZE);
            transforms[0] = Transform::identity();
            let frames: Vec<(Size, Transform)> = transforms
                .iter()
                .map(|transform| (SIZE, *transform))
                .collect();
            let crop = CommonCrop::of(&frames, SIZE).unwrap();
            assert!(crop.width < SIZE.width && crop.height < SIZE.height);
            let (x0, y0) = (crop.x as f64, crop.y as f64);
            let (x1, y1) = (x0 + crop.width as f64, y0 + crop.height as f64);
            for transform in &transforms {
                for (x, y) in [(x0, y0), (x1, y0), (x1, y1), (x0, y1)] {
                    let point = transform.apply(Point::new(x, y));
                    assert!(
                        (-1e-9..=SIZE.width as f64 + 1e-9).contains(&point.x)
                            && (-1e-9..=SIZE.height as f64 + 1e-9).contains(&point.y),
                        "seed {seed}: crop corner ({x}, {y}) maps to ({}, {})",
                        point.x,
                        point.y
                    );
                }
            }
            // Not needlessly small: within a few pixels of the largest shift.
            assert!(crop.width > SIZE.width - 400 && crop.height > SIZE.height - 400);
        }
    }

    /// Identical frames crop to the full frame.
    #[test]
    fn crop_of_identical_frames_is_full_frame() {
        let frames = vec![(SIZE, Transform::identity()); 4];
        let crop = CommonCrop::of(&frames, SIZE).unwrap();
        assert_eq!(
            crop,
            Rectangle {
                x: 0,
                y: 0,
                width: SIZE.width,
                height: SIZE.height
            }
        );
    }

    /// The crop fails when the frames share no area.
    #[test]
    fn crop_fails_when_frames_do_not_overlap() {
        let frames = vec![
            (SIZE, Transform::identity()),
            (SIZE, Transform::translation(2500.0, 0.0)),
        ];
        assert!(CommonCrop::of(&frames, SIZE).is_err());
        assert!(CommonCrop::of(&[(SIZE, Transform([[0.0; 3]; 3]))], SIZE).is_err());
    }
}
