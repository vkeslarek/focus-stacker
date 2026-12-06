//! The decoding tests: raster file I/O, the TIFF export, and the LibRaw and libvips bindings.

use stacker_core::ffi::vips::{OperationArgument, VipsOperation};
use stacker_core::image::Rgb16;
use stacker_core::testkit::files::TestFiles;
use stacker_core_fixtures::TemporaryFolder;
use std::path::Path;

/// Builds the images the file tests write and reads back what libvips sees in the files.
struct ImageFiles;

impl ImageFiles {
    /// The libvips band format of 8-bit samples (`VIPS_FORMAT_UCHAR`).
    const BYTE_FORMAT: i32 = 0;

    /// The libvips band format of 16-bit samples (`VIPS_FORMAT_USHORT`).
    const SHORT_FORMAT: i32 = 2;

    /// A `width` x `height` image whose three channels each change with the position, so no
    /// two pixels are alike.
    fn ramp(width: u32, height: u32) -> Rgb16 {
        let mut data = Vec::new();
        for y in 0..height {
            for x in 0..width {
                data.push((x * 4000 + 100) as u16);
                data.push((y * 5000 + 200) as u16);
                data.push(((x + y) * 2500 + 300) as u16);
            }
        }
        Rgb16::new(width, height, data).unwrap()
    }

    /// Opens `path` with the libvips loader called `loader`; returns its width, height, bands
    /// and band format.
    fn reopen(loader: &str, path: &Path) -> (i32, i32, i32, i32) {
        let out = VipsOperation::call(
            loader,
            &[("filename", OperationArgument::Text(path.to_str().unwrap()))],
        )
        .unwrap();
        let image = out.image("out").unwrap();
        (image.width(), image.height(), image.bands(), image.format())
    }
}
/// The test kit writes a TIFF, a PNG and a JPEG that libvips reopens with the same size and bands, as 16-bit samples for TIFF and PNG and 8-bit for JPEG.
#[test]
fn testkit_writes_tiff_png_jpeg() {
    let directory = TemporaryFolder::create("t9");
    let image = ImageFiles::ramp(13, 7);
    for (file, loader, format) in [
        ("a.tif", "tiffload", ImageFiles::SHORT_FORMAT),
        ("a.png", "pngload", ImageFiles::SHORT_FORMAT),
        ("a.jpg", "jpegload", ImageFiles::BYTE_FORMAT),
    ] {
        let path = directory.join(file);
        TestFiles::write_image(&path, &image).unwrap();
        assert_eq!(
            ImageFiles::reopen(loader, &path),
            (13, 7, 3, format),
            "{file}"
        );
    }
}

/// Every RAW and raster extension the application lists is recognised in lower and upper case, and other extensions and files without one are not frames.
#[test]
fn supported_extensions_are_case_insensitive() {
    use stacker_core::io::metadata::FileKind;
    let raw = [
        "cr2", "cr3", "nef", "arw", "raf", "orf", "rw2", "dng", "pef", "srw",
    ];
    let raster = ["jpg", "jpeg", "tif", "tiff", "png"];
    for extension in raw {
        for suffix in [extension.to_string(), extension.to_uppercase()] {
            assert_eq!(
                FileKind::of(Path::new(&format!("a.{suffix}"))),
                Some(FileKind::Raw),
                "{suffix}"
            );
        }
    }
    for extension in raster {
        for suffix in [extension.to_string(), extension.to_uppercase()] {
            assert_eq!(
                FileKind::of(Path::new(&format!("a.{suffix}"))),
                Some(FileKind::Raster),
                "{suffix}"
            );
        }
    }
    assert_eq!(FileKind::of(Path::new("Img.JpG")), Some(FileKind::Raster));
    assert_eq!(FileKind::of(Path::new("a.txt")), None);
    assert_eq!(FileKind::of(Path::new("a.xmp")), None);
    assert_eq!(FileKind::of(Path::new("noext")), None);
}

/// A raster file without EXIF takes its capture time from the file modification time, and reports the size and kind read from the file.
#[test]
fn raster_without_exif_uses_modification_time() {
    use stacker_core::io::metadata::{FileKind, FrameMetadata, TimeSource};
    let directory = TemporaryFolder::create("t10");
    let path = directory.join("plain.png");
    TestFiles::write_image(&path, &ImageFiles::ramp(9, 5)).unwrap();
    TestFiles::set_modified_time(&path, 1_600_000_000).unwrap();
    let metadata = FrameMetadata::read(&path).unwrap();
    assert_eq!(metadata.time_source, TimeSource::FileModified);
    assert_eq!(metadata.capture_time, 1_600_000_000);
    assert_eq!(metadata.kind, FileKind::Raster);
    assert_eq!((metadata.width, metadata.height), (9, 5));
}

/// The transfer curves the decoder is expected to apply, written out independently of it.
struct ToneCurve;

impl ToneCurve {
    /// Five sRGB grey levels from black to white that the curve tests encode.
    const PATCHES: [f64; 5] = [0.0, 0.2, 0.5, 0.8, 1.0];

    /// The linear light of an sRGB-encoded value in 0..=1.
    fn srgb_to_linear(value: f64) -> f64 {
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    }

    /// The BT.709-encoded value of linear light in 0..=1.
    fn bt709(linear: f64) -> f64 {
        if linear < 0.018 {
            4.5 * linear
        } else {
            1.099 * linear.powf(0.45) - 0.099
        }
    }
}
/// Decoding a raster file turns sRGB codes into the BT.709 curve in 16 bits: exact to one code for a 16-bit TIFF and within one 8-bit step of the nominal value for a PNG.
#[test]
fn raster_is_converted_to_bt709_curve_16bit() {
    use stacker_core::io::raster::RasterDecoder;
    let directory = TemporaryFolder::create("t11_curve");

    // 16-bit TIFF: input codes are exact, tolerance 1/65535.
    let codes16: Vec<u16> = ToneCurve::PATCHES
        .iter()
        .map(|level| (level * 65535.0).round() as u16)
        .collect();
    let data: Vec<u16> = codes16
        .iter()
        .flat_map(|&code| [code, code, code])
        .collect();
    let tiff_path = directory.join("patches.tif");
    TestFiles::write_image(&tiff_path, &Rgb16::new(5, 1, data).unwrap()).unwrap();
    let out = RasterDecoder::decode(&tiff_path).unwrap();
    assert_eq!((out.width, out.height), (5, 1));
    for (index, &code) in codes16.iter().enumerate() {
        let want = ToneCurve::bt709(ToneCurve::srgb_to_linear(code as f64 / 65535.0));
        for channel in 0..3 {
            let got = out.data[index * 3 + channel] as f64 / 65535.0;
            assert!(
                (got - want).abs() <= 1.0 / 65535.0,
                "tif patch {index}: {got} vs {want}"
            );
        }
    }

    // 8-bit PNG: the input is quantised to codes of 1/255.
    let codes8: Vec<u8> = ToneCurve::PATCHES
        .iter()
        .map(|level| (level * 255.0).round() as u8)
        .collect();
    let data8: Vec<u8> = codes8.iter().flat_map(|&code| [code, code, code]).collect();
    let png = directory.join("patches.png");
    TestFiles::write_png8(&png, &data8, 5, 1, 3).unwrap();
    let out = RasterDecoder::decode(&png).unwrap();
    for (index, &code) in codes8.iter().enumerate() {
        let want = ToneCurve::bt709(ToneCurve::srgb_to_linear(code as f64 / 255.0));
        let nominal = ToneCurve::bt709(ToneCurve::srgb_to_linear(ToneCurve::PATCHES[index]));
        for channel in 0..3 {
            let got = out.data[index * 3 + channel] as f64 / 65535.0;
            assert!(
                (got - want).abs() <= 1.0 / 65535.0,
                "png patch {index}: {got} vs {want}"
            );
            assert!(
                (got - nominal).abs() <= 1.0 / 255.0,
                "png patch {index} vs nominal"
            );
        }
    }
}

/// Grey, grey-with-alpha and RGBA PNG files all decode to three equal-or-coloured channels per pixel with the same BT.709 curve, dropping the alpha.
#[test]
fn raster_grey_and_alpha_inputs_become_rgb() {
    use stacker_core::io::raster::RasterDecoder;
    let directory = TemporaryFolder::create("t11_grey");
    let grey = [0u8, 51, 128, 204, 255];
    // Grey: 1 band. Grey + alpha: 2 bands. RGBA: 4 bands.
    let cases: [(&str, Vec<u8>, u32); 3] = [
        ("grey.png", grey.to_vec(), 1),
        (
            "grey_alpha.png",
            grey.iter()
                .flat_map(|&grey_level| [grey_level, 128])
                .collect(),
            2,
        ),
        (
            "rgba.png",
            grey.iter()
                .flat_map(|&grey_level| [grey_level, grey_level, grey_level, 77])
                .collect(),
            4,
        ),
    ];
    for (name, data, bands) in cases {
        let path = directory.join(name);
        TestFiles::write_png8(&path, &data, 5, 1, bands).unwrap();
        let out = RasterDecoder::decode(&path).unwrap();
        assert_eq!(out.data.len(), 5 * 3, "{name}: 3 channels per pixel");
        for (index, &grey_level) in grey.iter().enumerate() {
            let want = ToneCurve::bt709(ToneCurve::srgb_to_linear(grey_level as f64 / 255.0));
            let pixel = &out.data[index * 3..index * 3 + 3];
            assert!(
                pixel[0] == pixel[1] && pixel[1] == pixel[2],
                "{name} px {index}: R=G=B"
            );
            assert!(
                (pixel[0] as f64 / 65535.0 - want).abs() <= 1.0 / 65535.0,
                "{name} px {index}"
            );
        }
    }
}

/// A file source decodes TIFF and PNG (any case) and JPEG by extension, at full size or at half size, and refuses an unsupported extension with `Error::Invalid`.
#[test]
fn file_source_decodes_raster_by_extension() {
    use stacker_core::Error;
    use stacker_core::io::source::{FileSource, FrameSource};
    let directory = TemporaryFolder::create("t12_file");
    let image = ImageFiles::ramp(6, 4);
    for extension in ["tif", "png", "TIF"] {
        let path = directory.join(format!("f.{extension}"));
        TestFiles::write_image(&path, &image).unwrap();
        let source = FileSource::new(&path);
        assert_eq!(source.name(), format!("f.{extension}"));
        let out = source.decode(false).unwrap();
        // 16-bit lossless formats: the sRGB curve is applied to the stored
        // values, so size matches and the decode is not the identity.
        assert_eq!((out.width, out.height), (6, 4), "{extension}");
        let want = stacker_core::io::raster::RasterDecoder::decode(&path).unwrap();
        assert_eq!(out, want, "{extension}");
        let half = source.decode(true).unwrap();
        assert_eq!((half.width, half.height), (3, 2), "{extension} half");
    }
    let jpg = directory.join("f.jpg");
    TestFiles::write_image(&jpg, &image).unwrap();
    assert_eq!(FileSource::new(&jpg).decode(false).unwrap().width, 6);

    let text_file = directory.join("f.txt");
    std::fs::write(&text_file, b"x").unwrap();
    assert!(matches!(
        FileSource::new(&text_file).decode(false),
        Err(Error::Invalid(_))
    ));
}

/// A mapped source applies its function to the decoded image and passes the name and metadata of the inner source through.
#[test]
fn mapped_source_applies_function_after_decode() {
    use stacker_core::io::metadata::{FileKind, FrameMetadata, TimeSource};
    use stacker_core::io::source::{FrameSource, MappedSource, MemorySource};
    use std::sync::Arc;
    let image = ImageFiles::ramp(4, 2);
    let metadata = FrameMetadata {
        kind: FileKind::Raster,
        capture_time: 5,
        time_source: TimeSource::Exif,
        camera: "c".into(),
        lens: "l".into(),
        focal_length_millimetres: 50.0,
        width: 4,
        height: 2,
    };
    let inner = MemorySource {
        name: "m".into(),
        metadata: metadata.clone(),
        image: Arc::new(image.clone()),
    };
    let mapped = MappedSource {
        inner,
        map: |mut frame: Rgb16| {
            for sample in frame.data.iter_mut() {
                *sample = sample.saturating_add(1);
            }
            frame
        },
    };
    let out = mapped.decode(false).unwrap();
    let want: Vec<u16> = image.data.iter().map(|sample| sample + 1).collect();
    assert_eq!(out.data, want);
    assert_eq!(mapped.name(), "m");
    assert_eq!(mapped.metadata().unwrap(), metadata);
}

/// A memory source returns its image and name, and a half-size decode halves each side.
#[test]
fn memory_source_returns_its_image() {
    use stacker_core::io::metadata::{FileKind, FrameMetadata, TimeSource};
    use stacker_core::io::source::{FrameSource, MemorySource};
    use std::sync::Arc;
    let image = ImageFiles::ramp(5, 3);
    let source = MemorySource {
        name: "mem".into(),
        metadata: FrameMetadata {
            kind: FileKind::Raw,
            capture_time: 1,
            time_source: TimeSource::FileModified,
            camera: String::new(),
            lens: String::new(),
            focal_length_millimetres: 0.0,
            width: 5,
            height: 3,
        },
        image: Arc::new(image.clone()),
    };
    assert_eq!(source.decode(false).unwrap(), image);
    assert_eq!(source.name(), "mem");
    let half = source.decode(true).unwrap();
    assert_eq!((half.width, half.height), (2, 1));
}

/// A thumbnail of a JPEG, PNG or TIFF fits the requested longest side in both orientations, is opaque, and is never enlarged beyond the image.
#[test]
fn thumbnail_fits_maximum_side_for_jpeg_png_tiff() {
    use stacker_core::io::thumbnail::ThumbnailLoader;
    let directory = TemporaryFolder::create("t13_fit");
    for extension in ["jpg", "png", "tif"] {
        let landscape = directory.join(format!("l.{extension}"));
        TestFiles::write_image(&landscape, &ImageFiles::ramp(40, 20)).unwrap();
        let thumbnail = ThumbnailLoader::load(&landscape, 16).unwrap();
        assert_eq!(
            (thumbnail.width, thumbnail.height),
            (16, 8),
            "{extension} landscape"
        );
        assert_eq!(thumbnail.data.len(), 16 * 8 * 4);

        let portrait = directory.join(format!("p.{extension}"));
        TestFiles::write_image(&portrait, &ImageFiles::ramp(20, 40)).unwrap();
        let thumbnail = ThumbnailLoader::load(&portrait, 16).unwrap();
        assert_eq!(
            (thumbnail.width, thumbnail.height),
            (8, 16),
            "{extension} portrait"
        );
        assert!(
            thumbnail.data.chunks(4).all(|pixel| pixel[3] == 255),
            "{extension} opaque"
        );

        // An image smaller than max_px is not enlarged.
        let thumbnail = ThumbnailLoader::load(&landscape, 100).unwrap();
        assert_eq!(
            (thumbnail.width, thumbnail.height),
            (40, 20),
            "{extension} small"
        );
    }
}

/// A corrupt JPEG fails the thumbnail with the libvips message and a corrupt RAW with the LibRaw message.
#[test]
fn corrupt_file_yields_decoder_message() {
    use stacker_core::Error;
    use stacker_core::io::thumbnail::ThumbnailLoader;
    let directory = TemporaryFolder::create("t13_corrupt");
    let jpg = directory.join("bad.jpg");
    let cr3 = directory.join("bad.cr3");
    TestFiles::corrupt_file(&jpg).unwrap();
    TestFiles::corrupt_file(&cr3).unwrap();
    match ThumbnailLoader::load(&jpg, 64) {
        Err(Error::Vips(message)) => assert!(!message.is_empty()),
        other => panic!("jpg: expected a libvips error, got ok={}", other.is_ok()),
    }
    match ThumbnailLoader::load(&cr3, 64) {
        Err(Error::Raw(message)) => assert!(!message.is_empty()),
        other => panic!("cr3: expected a LibRaw error, got ok={}", other.is_ok()),
    }
}

/// The test kit's TIFF checker reads the tags of plain, compressed and ICC-tagged files written by the exporter, and of a hand-built big-endian file.
#[test]
fn tiff_check_reads_tags_of_known_files() {
    use stacker_core::testkit::tiff_check::TiffTags;
    let directory = TemporaryFolder::create("t15");
    let image = ImageFiles::ramp(11, 6);
    let icc = stacker_core::io::icc::IccProfile::srgb_primaries_bt709_curve();

    let plain = directory.join("plain.tif");
    TestFiles::write_tiff(&plain, &image, false, None).unwrap();
    let tags = TiffTags::read(&plain).unwrap();
    assert_eq!((tags.width, tags.height), (11, 6));
    assert_eq!(tags.bits_per_sample, vec![16, 16, 16]);
    assert_eq!(tags.samples_per_pixel, 3);
    assert_eq!(tags.compression, 1);
    assert_eq!(tags.predictor, 1);
    assert_eq!(tags.photometric, 2);
    assert_eq!(tags.icc, None);

    let packed = directory.join("packed.tif");
    TestFiles::write_tiff(&packed, &image, true, Some(&icc)).unwrap();
    let tags = TiffTags::read(&packed).unwrap();
    assert_eq!((tags.width, tags.height), (11, 6));
    assert_eq!(tags.bits_per_sample, vec![16, 16, 16]);
    assert_eq!(tags.compression, 8);
    assert_eq!(tags.predictor, 2);
    assert_eq!(tags.icc.as_deref(), Some(&icc[..]));

    // Big-endian files are read too: build a minimal one by hand.
    let mut be = b"MM\0\x2a\0\0\0\x08".to_vec();
    be.extend_from_slice(&[0, 3]);
    for (tag, kind, value) in [(256u16, 3u16, 5u32), (257, 3, 4), (259, 3, 8)] {
        be.extend_from_slice(&tag.to_be_bytes());
        be.extend_from_slice(&kind.to_be_bytes());
        be.extend_from_slice(&1u32.to_be_bytes());
        be.extend_from_slice(&((value << 16).to_be_bytes()));
    }
    be.extend_from_slice(&[0; 4]);
    let path = directory.join("be.tif");
    std::fs::write(&path, be).unwrap();
    let tags = TiffTags::read(&path).unwrap();
    assert_eq!((tags.width, tags.height, tags.compression), (5, 4, 8));
}

/// The exported TIFF is RGB with three 16-bit samples, deflate compression with a predictor, and the sRGB-primaries BT.709-curve ICC profile, and leaves no partial file.
#[test]
fn tiff_is_rgb16_deflate_with_icc() {
    use stacker_core::io::icc::IccProfile;
    use stacker_core::io::tiff::TiffWriter;
    use stacker_core::testkit::tiff_check::TiffTags;
    let directory = TemporaryFolder::create("t16_tags");
    let path = directory.join("out.tif");
    TiffWriter::write(
        &path,
        &ImageFiles::ramp(23, 9),
        &IccProfile::srgb_primaries_bt709_curve(),
    )
    .unwrap();
    let tags = TiffTags::read(&path).unwrap();
    assert_eq!(tags.bits_per_sample, vec![16, 16, 16]);
    assert_eq!(tags.samples_per_pixel, 3);
    assert_eq!(tags.compression, 8);
    assert_eq!(tags.predictor, 2);
    assert_eq!((tags.width, tags.height), (23, 9));
    assert_eq!(tags.icc, Some(IccProfile::srgb_primaries_bt709_curve()));
    assert!(!directory.join("out.tif.partial").exists());
}

/// Every 16-bit sample written to a TIFF is read back unchanged, from 0 to 65535.
#[test]
fn tiff_pixels_roundtrip_exactly() {
    use stacker_core::io::icc::IccProfile;
    use stacker_core::io::tiff::TiffWriter;
    let directory = TemporaryFolder::create("t16_roundtrip");
    let path = directory.join("out.tif");
    // Values across the whole 16-bit range, including 0 and 65535.
    let data: Vec<u16> = (0..17 * 5 * 3)
        .map(|index| ((index * 977) % 65536) as u16)
        .collect();
    let image = Rgb16::new(17, 5, data).unwrap();
    TiffWriter::write(&path, &image, &IccProfile::srgb_primaries_bt709_curve()).unwrap();
    let out = VipsOperation::call(
        "tiffload",
        &[("filename", OperationArgument::Text(path.to_str().unwrap()))],
    )
    .unwrap();
    let bytes = out.image("out").unwrap().to_bytes().unwrap();
    let back: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_ne_bytes(*pair))
        .collect();
    assert_eq!(back, image.data);
}

/// Converting the exported TIFF with its embedded profile gives sRGB values within two 8-bit steps of the reference BT.709 decode followed by the sRGB encode, as 16-bit output.
#[test]
fn icc_profile_maps_bt709_ramp_to_srgb() {
    use stacker_core::io::icc::IccProfile;
    use stacker_core::io::tiff::TiffWriter;
    let directory = TemporaryFolder::create("t16_icc");
    let path = directory.join("ramp.tif");
    let count = 33u32;
    let codes: Vec<f64> = (0..count)
        .map(|index| index as f64 / (count - 1) as f64)
        .collect();
    let data: Vec<u16> = codes
        .iter()
        .flat_map(|&level| {
            let code = (level * 65535.0).round() as u16;
            [code, code, code]
        })
        .collect();
    TiffWriter::write(
        &path,
        &Rgb16::new(count, 1, data).unwrap(),
        &IccProfile::srgb_primaries_bt709_curve(),
    )
    .unwrap();

    let tiff_image = VipsOperation::call(
        "tiffload",
        &[("filename", OperationArgument::Text(path.to_str().unwrap()))],
    )
    .unwrap()
    .image("out")
    .unwrap();
    let out = VipsOperation::call(
        "icc_transform",
        &[
            ("in", OperationArgument::Image(&tiff_image)),
            ("output_profile", OperationArgument::Text("srgb")),
            ("embedded", OperationArgument::Bool(true)),
        ],
    )
    .unwrap()
    .image("out")
    .unwrap();
    assert_eq!(out.format(), 2, "16-bit output expected");
    let bytes = out.to_bytes().unwrap();
    let samples: Vec<f64> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_ne_bytes(*pair) as f64 / 65535.0)
        .collect();

    let bt709_decode = |level: f64| {
        if level < 0.081 {
            level / 4.5
        } else {
            ((level + 0.099) / 1.099).powf(1.0 / 0.45)
        }
    };
    let srgb_encode = |linear: f64| {
        if linear <= 0.0031308 {
            12.92 * linear
        } else {
            1.055 * linear.powf(1.0 / 2.4) - 0.055
        }
    };
    for (index, &level) in codes.iter().enumerate() {
        let want = srgb_encode(bt709_decode(level));
        for channel in 0..3 {
            let got = samples[index * 3 + channel];
            assert!(
                (got - want).abs() <= 2.0 / 255.0,
                "v={level}: {got} vs {want}"
            );
        }
    }
}

/// A TIFF write into a missing folder fails with an I/O or libvips error and leaves no output, partial file or folder behind.
#[test]
fn failed_write_leaves_no_file() {
    use stacker_core::Error;
    use stacker_core::io::icc::IccProfile;
    use stacker_core::io::tiff::TiffWriter;
    let directory = TemporaryFolder::create("t16_fail");
    let path = directory.join("missing_dir").join("out.tif");
    match TiffWriter::write(
        &path,
        &ImageFiles::ramp(4, 4),
        &IccProfile::srgb_primaries_bt709_curve(),
    ) {
        Err(Error::Io(_) | Error::Vips(_)) => {}
        other => panic!("expected Io or Vips error, got ok={}", other.is_ok()),
    }
    assert!(!path.exists());
    assert!(
        !directory
            .join("missing_dir")
            .join("out.tif.partial")
            .exists()
    );
    assert!(!directory.join("missing_dir").exists());
    assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 0);
}

/// The output path is `<folder>/stacked/<first frame stem>_stack.tif` (rule A4), neither creating the folder nor canonicalising a relative folder.
#[test]
fn output_path_follows_a4() {
    use stacker_core::io::output_path::OutputPath;
    let directory = TemporaryFolder::create("t17_a4");
    let first = directory.join("sub").join("IMG_0042.CR3");
    let got = OutputPath::next_free(&directory, &first);
    assert_eq!(got, directory.join("stacked").join("IMG_0042_stack.tif"));
    // Neither the output directory is created nor `dir` canonicalised.
    assert!(!directory.join("stacked").exists());
    let relative = Path::new("photos/day1");
    assert_eq!(
        OutputPath::next_free(relative, Path::new("a.b.jpg")),
        Path::new("photos/day1/stacked/a.b_stack.tif")
    );
}

/// An output that already exists is never overwritten: the path gets the next numeric suffix, `-2`, `-3`, and so on.
#[test]
fn existing_output_gets_numeric_suffix() {
    use stacker_core::io::output_path::OutputPath;
    let directory = TemporaryFolder::create("t17_suffix");
    let out = directory.join("stacked");
    std::fs::create_dir_all(&out).unwrap();
    let first = directory.join("IMG_1.CR3");
    std::fs::write(out.join("IMG_1_stack.tif"), b"x").unwrap();
    assert_eq!(
        OutputPath::next_free(&directory, &first),
        out.join("IMG_1_stack-2.tif")
    );
    std::fs::write(out.join("IMG_1_stack-2.tif"), b"x").unwrap();
    assert_eq!(
        OutputPath::next_free(&directory, &first),
        out.join("IMG_1_stack-3.tif")
    );
}
