//! `Plane` <-> OpenCV `Mat` (`CV_32FC1`) helpers.

use crate::Result;
use crate::image::Plane;
use opencv::boxed_ref::BoxedRef;
use opencv::core::{CV_32FC1, Mat, MatTraitConstManual};

/// Version string of the OpenCV library that is loaded.
pub fn version() -> String {
    opencv::core::get_version_string().unwrap_or_else(|e| format!("unknown ({e})"))
}

/// View a plane as a `Mat` without copying; the borrow ends with the result.
pub fn plane_as_mat(p: &Plane) -> Result<BoxedRef<'_, Mat>> {
    Ok(Mat::new_rows_cols_with_data(
        p.height as i32,
        p.width as i32,
        &p.data,
    )?)
}

/// Copy a single-channel float `Mat` into a `Plane`.
pub fn mat_to_plane(m: &impl MatTraitConstManual) -> Result<Plane> {
    if m.typ() != CV_32FC1 {
        return Err(crate::Error::Invalid(format!(
            "expected CV_32FC1, got type {}",
            m.typ()
        )));
    }
    let data = m.data_typed::<f32>()?.to_vec();
    Plane::new(m.cols() as u32, m.rows() as u32, data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use opencv::core::{KeyPoint, Point, Scalar, Vector};
    use opencv::features2d::SIFT;
    use opencv::imgproc;
    use opencv::prelude::*;

    #[test]
    fn plane_roundtrips_through_mat() {
        let data: Vec<f32> = (0..12).map(|i| i as f32 * 0.25 - 1.0).collect();
        let plane = Plane::new(4, 3, data).unwrap();
        let mat = plane_as_mat(&plane).unwrap();
        assert_eq!((mat.cols(), mat.rows()), (4, 3));
        let back = mat_to_plane(&mat).unwrap();
        assert_eq!(back, plane);
    }

    #[test]
    fn opencv_sift_detects_blobs() {
        let mut img =
            Mat::new_rows_cols_with_default(256, 256, opencv::core::CV_8UC1, Scalar::all(0.0))
                .unwrap();
        for (i, (x, y, r)) in [(70, 80, 14), (170, 90, 20), (120, 180, 10), (200, 200, 16)]
            .into_iter()
            .enumerate()
        {
            let shade = 120.0 + 40.0 * i as f64;
            imgproc::circle(
                &mut img,
                Point::new(x, y),
                r,
                Scalar::all(shade),
                -1,
                imgproc::LINE_8,
                0,
            )
            .unwrap();
        }
        let mut sift = SIFT::create_def().unwrap();
        let mut keypoints = Vector::<KeyPoint>::new();
        let mut descriptors = Mat::default();
        sift.detect_and_compute(
            &img,
            &Mat::default(),
            &mut keypoints,
            &mut descriptors,
            false,
        )
        .unwrap();
        assert!(!keypoints.is_empty());
        assert_eq!(descriptors.cols(), 128);
        assert_eq!(descriptors.rows() as usize, keypoints.len());
    }
}
