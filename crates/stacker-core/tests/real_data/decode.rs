//! Tests on the user's real CR3 files (AD-005). They fail, never skip, when
//! the files are missing.

use stacker_core_fixtures::RealImageSet;

/// A real CR3 decodes to 16-bit RGB at the announced size, with many distinct values, and half size is half.
#[test]
fn real_cr3_decodes_to_16bit_rgb() {
    use stacker_core::io::raw::RawDecoder;
    let path = RealImageSet::first_cr3();
    let metadata = RawDecoder::metadata(&path).expect("raw_meta");
    let full = RawDecoder::decode(&path, false).expect("full decode");
    eprintln!(
        "IMG_9712.CR3 decoded size: {} x {}",
        full.width, full.height
    );

    // 3 channels of u16, dimensions as announced by the metadata.
    assert_eq!(
        full.data.len(),
        full.width as usize * full.height as usize * 3
    );
    assert_eq!((full.width, full.height), (metadata.width, metadata.height));

    // 16-bit data, not 8-bit scaled up: many distinct code values.
    let mut seen = vec![false; 65536];
    for &value in &full.data {
        seen[value as usize] = true;
    }
    let distinct = seen.iter().filter(|&&present| present).count();
    assert!(distinct > 256, "only {distinct} distinct values");

    let half = RawDecoder::decode(&path, true).expect("half decode");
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

/// The decoder runs with 16-bit output, no auto brightness, the camera white balance, the BT.709 curve and sRGB primaries.
#[test]
fn raw_decode_applies_the_camera_parameters() {
    let parameters =
        stacker_core::io::raw::RawDecoder::applied_parameters(&RealImageSet::first_cr3())
            .expect("applied_params");
    assert_eq!(parameters.output_bits_per_sample, 16);
    assert_eq!(parameters.no_auto_bright, 1);
    assert_eq!(parameters.use_camera_white_balance, 1);
    assert_eq!(parameters.gamma, [0.45, 4.5]);
    assert_eq!(parameters.output_color, 1);
}

/// The metadata of a real CR3 names the camera and the lens and has an EXIF capture time.
#[test]
fn real_cr3_metadata_has_camera_lens_and_capture_time() {
    use stacker_core::io::metadata::{FileKind, FrameMetadata, TimeSource};
    let path = RealImageSet::first_cr3();
    let metadata = FrameMetadata::read(&path).expect("read_meta");
    eprintln!("{metadata:?}");
    assert_eq!(metadata.kind, FileKind::Raw);
    assert!(!metadata.camera.is_empty(), "camera is empty");
    assert!(!metadata.lens.is_empty(), "lens is empty");
    assert_eq!(metadata.time_source, TimeSource::Exif);
    assert!(metadata.capture_time > 0);
    assert!(metadata.width > 0 && metadata.height > 0);
}

/// The embedded thumbnail of a real CR3 loads at 256 pixels and is not a flat colour.
#[test]
fn real_cr3_embedded_thumbnail_loads() {
    let thumbnail =
        stacker_core::io::thumbnail::ThumbnailLoader::load(&RealImageSet::first_cr3(), 256)
            .expect("thumbnail");
    assert_eq!(thumbnail.width.max(thumbnail.height), 256);
    assert!(thumbnail.width > 0 && thumbnail.height > 0);
    assert_eq!(
        thumbnail.data.len(),
        thumbnail.width as usize * thumbnail.height as usize * 4
    );
    let first = &thumbnail.data[..3];
    assert!(
        thumbnail.data.chunks(4).any(|pixel| &pixel[..3] != first),
        "thumbnail is a flat colour"
    );
}
