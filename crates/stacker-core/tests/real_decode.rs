#![cfg(feature = "real-data")]
//! Tests on the user's real CR3 files (AD-005). They fail, never skip, when
//! the files are missing.

use std::path::PathBuf;

/// `FOCUS_STACKER_IMAGE_TESTS`, else `<workspace>/image_tests`.
fn image_tests_dir() -> PathBuf {
    let dir = std::env::var_os("FOCUS_STACKER_IMAGE_TESTS")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../image_tests"));
    assert!(
        dir.is_dir(),
        "real-data tests need the CR3 files: {} is missing; set FOCUS_STACKER_IMAGE_TESTS or put the files in <workspace>/image_tests",
        dir.display()
    );
    dir
}

fn first_cr3() -> PathBuf {
    let path = image_tests_dir().join("IMG_9712.CR3");
    assert!(path.is_file(), "missing real-data file {}", path.display());
    path
}

#[test]
fn real_cr3_decodes_to_16bit_rgb() {
    use stacker_core::io::raw::{decode_raw, raw_meta};
    let path = first_cr3();
    let meta = raw_meta(&path).expect("raw_meta");
    let full = decode_raw(&path, false).expect("full decode");
    eprintln!(
        "IMG_9712.CR3 decoded size: {} x {}",
        full.width, full.height
    );

    // 3 channels of u16, dimensions as announced by the metadata.
    assert_eq!(
        full.data.len(),
        full.width as usize * full.height as usize * 3
    );
    assert_eq!((full.width, full.height), (meta.width, meta.height));

    // 16-bit data, not 8-bit scaled up: many distinct code values.
    let mut seen = vec![false; 65536];
    for &v in &full.data {
        seen[v as usize] = true;
    }
    let distinct = seen.iter().filter(|&&s| s).count();
    assert!(distinct > 256, "only {distinct} distinct values");

    let half = decode_raw(&path, true).expect("half decode");
    assert!(
        (half.width as i64 - (full.width / 2) as i64).abs() <= 1,
        "half width {} vs full {}",
        half.width,
        full.width
    );
    assert!(
        (half.height as i64 - (full.height / 2) as i64).abs() <= 1,
        "half height {} vs full {}",
        half.height,
        full.height
    );
}

#[test]
fn raw_decode_applies_ad001_parameters() {
    let p = stacker_core::io::raw::applied_params(&first_cr3()).expect("applied_params");
    assert_eq!(p.output_bps, 16);
    assert_eq!(p.no_auto_bright, 1);
    assert_eq!(p.use_camera_wb, 1);
    assert_eq!(p.gamm, [0.45, 4.5]);
    assert_eq!(p.output_color, 1);
}

#[test]
fn real_cr3_meta_has_camera_lens_and_capture_time() {
    use stacker_core::io::meta::{FileKind, TimeSource, read_meta};
    let path = first_cr3();
    let meta = read_meta(&path).expect("read_meta");
    eprintln!("{meta:?}");
    assert_eq!(meta.kind, FileKind::Raw);
    assert!(!meta.camera.is_empty(), "camera is empty");
    assert!(!meta.lens.is_empty(), "lens is empty");
    assert_eq!(meta.time_source, TimeSource::Exif);
    assert!(meta.capture_time > 0);
    assert!(meta.width > 0 && meta.height > 0);
}

#[test]
fn real_cr3_embedded_thumbnail_loads() {
    let thumb = stacker_core::io::thumb::load_thumbnail(&first_cr3(), 256).expect("thumbnail");
    assert_eq!(thumb.width.max(thumb.height), 256);
    assert!(thumb.width > 0 && thumb.height > 0);
    assert_eq!(
        thumb.data.len(),
        thumb.width as usize * thumb.height as usize * 4
    );
    let first = &thumb.data[..3];
    assert!(
        thumb.data.chunks(4).any(|p| &p[..3] != first),
        "thumbnail is a flat colour"
    );
}
