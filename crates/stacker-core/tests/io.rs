//! File I/O integration tests (real files in temp dirs).

use stacker_core::ffi::vips::{self, Arg};
use stacker_core::image::Rgb16;
use stacker_core::testkit::files;
use std::path::{Path, PathBuf};

/// A fresh directory under the target dir, removed first if present.
fn temp_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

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

/// Reopen with the named libvips loader; returns (width, height, bands, format).
fn reopen(loader: &str, path: &Path) -> (i32, i32, i32, i32) {
    let out = vips::call(loader, &[("filename", Arg::Str(path.to_str().unwrap()))]).unwrap();
    let img = out.image("out").unwrap();
    (img.width(), img.height(), img.bands(), img.format())
}

// VipsBandFormat values.
const UCHAR: i32 = 0;
const USHORT: i32 = 2;

#[test]
fn testkit_writes_tiff_png_jpeg() {
    let dir = temp_dir("t9");
    let image = ramp(13, 7);
    for (file, loader, format) in [
        ("a.tif", "tiffload", USHORT),
        ("a.png", "pngload", USHORT),
        ("a.jpg", "jpegload", UCHAR),
    ] {
        let path = dir.join(file);
        files::write_image(&path, &image).unwrap();
        assert_eq!(reopen(loader, &path), (13, 7, 3, format), "{file}");
    }
}

#[test]
fn supported_extensions_are_case_insensitive() {
    use stacker_core::io::meta::{FileKind, kind_of};
    let raw = [
        "cr2", "cr3", "nef", "arw", "raf", "orf", "rw2", "dng", "pef", "srw",
    ];
    let raster = ["jpg", "jpeg", "tif", "tiff", "png"];
    for ext in raw {
        for e in [ext.to_string(), ext.to_uppercase()] {
            assert_eq!(
                kind_of(Path::new(&format!("a.{e}"))),
                Some(FileKind::Raw),
                "{e}"
            );
        }
    }
    for ext in raster {
        for e in [ext.to_string(), ext.to_uppercase()] {
            assert_eq!(
                kind_of(Path::new(&format!("a.{e}"))),
                Some(FileKind::Raster),
                "{e}"
            );
        }
    }
    assert_eq!(kind_of(Path::new("Img.JpG")), Some(FileKind::Raster));
    assert_eq!(kind_of(Path::new("a.txt")), None);
    assert_eq!(kind_of(Path::new("a.xmp")), None);
    assert_eq!(kind_of(Path::new("noext")), None);
}

#[test]
fn raster_without_exif_uses_modification_time() {
    use stacker_core::io::meta::{FileKind, TimeSource, read_meta};
    let dir = temp_dir("t10");
    let path = dir.join("plain.png");
    files::write_image(&path, &ramp(9, 5)).unwrap();
    files::set_mtime(&path, 1_600_000_000).unwrap();
    let meta = read_meta(&path).unwrap();
    assert_eq!(meta.time_source, TimeSource::FileModified);
    assert_eq!(meta.capture_time, 1_600_000_000);
    assert_eq!(meta.kind, FileKind::Raster);
    assert_eq!((meta.width, meta.height), (9, 5));
}

fn srgb_to_linear(v: f64) -> f64 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn bt709(l: f64) -> f64 {
    if l < 0.018 {
        4.5 * l
    } else {
        1.099 * l.powf(0.45) - 0.099
    }
}

const PATCHES: [f64; 5] = [0.0, 0.2, 0.5, 0.8, 1.0];

#[test]
fn raster_is_converted_to_bt709_curve_16bit() {
    use stacker_core::io::raster::decode_raster;
    let dir = temp_dir("t11_curve");

    // 16-bit TIFF: input codes are exact, tolerance 1/65535.
    let codes16: Vec<u16> = PATCHES
        .iter()
        .map(|v| (v * 65535.0).round() as u16)
        .collect();
    let data: Vec<u16> = codes16.iter().flat_map(|&c| [c, c, c]).collect();
    let tif = dir.join("patches.tif");
    files::write_image(&tif, &Rgb16::new(5, 1, data).unwrap()).unwrap();
    let out = decode_raster(&tif).unwrap();
    assert_eq!((out.width, out.height), (5, 1));
    for (i, &c) in codes16.iter().enumerate() {
        let want = bt709(srgb_to_linear(c as f64 / 65535.0));
        for ch in 0..3 {
            let got = out.data[i * 3 + ch] as f64 / 65535.0;
            assert!(
                (got - want).abs() <= 1.0 / 65535.0,
                "tif patch {i}: {got} vs {want}"
            );
        }
    }

    // 8-bit PNG: the input is quantised to codes of 1/255.
    let codes8: Vec<u8> = PATCHES.iter().map(|v| (v * 255.0).round() as u8).collect();
    let data8: Vec<u8> = codes8.iter().flat_map(|&c| [c, c, c]).collect();
    let png = dir.join("patches.png");
    files::write_png8(&png, &data8, 5, 1, 3).unwrap();
    let out = decode_raster(&png).unwrap();
    for (i, &c) in codes8.iter().enumerate() {
        let want = bt709(srgb_to_linear(c as f64 / 255.0));
        let nominal = bt709(srgb_to_linear(PATCHES[i]));
        for ch in 0..3 {
            let got = out.data[i * 3 + ch] as f64 / 65535.0;
            assert!(
                (got - want).abs() <= 1.0 / 65535.0,
                "png patch {i}: {got} vs {want}"
            );
            assert!(
                (got - nominal).abs() <= 1.0 / 255.0,
                "png patch {i} vs nominal"
            );
        }
    }
}

#[test]
fn raster_grey_and_alpha_inputs_become_rgb() {
    use stacker_core::io::raster::decode_raster;
    let dir = temp_dir("t11_grey");
    let grey = [0u8, 51, 128, 204, 255];
    // Grey: 1 band. Grey + alpha: 2 bands. RGBA: 4 bands.
    let cases: [(&str, Vec<u8>, u32); 3] = [
        ("grey.png", grey.to_vec(), 1),
        (
            "grey_alpha.png",
            grey.iter().flat_map(|&g| [g, 128]).collect(),
            2,
        ),
        (
            "rgba.png",
            grey.iter().flat_map(|&g| [g, g, g, 77]).collect(),
            4,
        ),
    ];
    for (name, data, bands) in cases {
        let path = dir.join(name);
        files::write_png8(&path, &data, 5, 1, bands).unwrap();
        let out = decode_raster(&path).unwrap();
        assert_eq!(out.data.len(), 5 * 3, "{name}: 3 channels per pixel");
        for (i, &g) in grey.iter().enumerate() {
            let want = bt709(srgb_to_linear(g as f64 / 255.0));
            let px = &out.data[i * 3..i * 3 + 3];
            assert!(px[0] == px[1] && px[1] == px[2], "{name} px {i}: R=G=B");
            assert!(
                (px[0] as f64 / 65535.0 - want).abs() <= 1.0 / 65535.0,
                "{name} px {i}"
            );
        }
    }
}

#[test]
fn file_source_decodes_raster_by_extension() {
    use stacker_core::Error;
    use stacker_core::io::source::{FileSource, FrameSource};
    let dir = temp_dir("t12_file");
    let image = ramp(6, 4);
    for ext in ["tif", "png", "TIF"] {
        let path = dir.join(format!("f.{ext}"));
        files::write_image(&path, &image).unwrap();
        let src = FileSource::new(&path);
        assert_eq!(src.name(), format!("f.{ext}"));
        let out = src.decode(false).unwrap();
        // 16-bit lossless formats: the sRGB curve is applied to the stored
        // values, so size matches and the decode is not the identity.
        assert_eq!((out.width, out.height), (6, 4), "{ext}");
        let want = stacker_core::io::raster::decode_raster(&path).unwrap();
        assert_eq!(out, want, "{ext}");
        let half = src.decode(true).unwrap();
        assert_eq!((half.width, half.height), (3, 2), "{ext} half");
    }
    let jpg = dir.join("f.jpg");
    files::write_image(&jpg, &image).unwrap();
    assert_eq!(FileSource::new(&jpg).decode(false).unwrap().width, 6);

    let txt = dir.join("f.txt");
    std::fs::write(&txt, b"x").unwrap();
    assert!(matches!(
        FileSource::new(&txt).decode(false),
        Err(Error::Invalid(_))
    ));
}

#[test]
fn mapped_source_applies_function_after_decode() {
    use stacker_core::io::meta::{FileKind, FrameMeta, TimeSource};
    use stacker_core::io::source::{FrameSource, MappedSource, MemorySource};
    use std::sync::Arc;
    let image = ramp(4, 2);
    let meta = FrameMeta {
        kind: FileKind::Raster,
        capture_time: 5,
        time_source: TimeSource::Exif,
        camera: "c".into(),
        lens: "l".into(),
        focal_length_mm: 50.0,
        width: 4,
        height: 2,
    };
    let inner = MemorySource {
        name: "m".into(),
        meta: meta.clone(),
        image: Arc::new(image.clone()),
    };
    let mapped = MappedSource {
        inner,
        map: |mut img: Rgb16| {
            for v in img.data.iter_mut() {
                *v = v.saturating_add(1);
            }
            img
        },
    };
    let out = mapped.decode(false).unwrap();
    let want: Vec<u16> = image.data.iter().map(|v| v + 1).collect();
    assert_eq!(out.data, want);
    assert_eq!(mapped.name(), "m");
    assert_eq!(mapped.meta().unwrap(), meta);
}

#[test]
fn memory_source_returns_its_image() {
    use stacker_core::io::meta::{FileKind, FrameMeta, TimeSource};
    use stacker_core::io::source::{FrameSource, MemorySource};
    use std::sync::Arc;
    let image = ramp(5, 3);
    let src = MemorySource {
        name: "mem".into(),
        meta: FrameMeta {
            kind: FileKind::Raw,
            capture_time: 1,
            time_source: TimeSource::FileModified,
            camera: String::new(),
            lens: String::new(),
            focal_length_mm: 0.0,
            width: 5,
            height: 3,
        },
        image: Arc::new(image.clone()),
    };
    assert_eq!(src.decode(false).unwrap(), image);
    assert_eq!(src.name(), "mem");
    let half = src.decode(true).unwrap();
    assert_eq!((half.width, half.height), (2, 1));
}

#[test]
fn thumbnail_fits_max_side_for_jpeg_png_tiff() {
    use stacker_core::io::thumb::load_thumbnail;
    let dir = temp_dir("t13_fit");
    for ext in ["jpg", "png", "tif"] {
        let landscape = dir.join(format!("l.{ext}"));
        files::write_image(&landscape, &ramp(40, 20)).unwrap();
        let t = load_thumbnail(&landscape, 16).unwrap();
        assert_eq!((t.width, t.height), (16, 8), "{ext} landscape");
        assert_eq!(t.data.len(), 16 * 8 * 4);

        let portrait = dir.join(format!("p.{ext}"));
        files::write_image(&portrait, &ramp(20, 40)).unwrap();
        let t = load_thumbnail(&portrait, 16).unwrap();
        assert_eq!((t.width, t.height), (8, 16), "{ext} portrait");
        assert!(t.data.chunks(4).all(|p| p[3] == 255), "{ext} opaque");

        // An image smaller than max_px is not enlarged.
        let t = load_thumbnail(&landscape, 100).unwrap();
        assert_eq!((t.width, t.height), (40, 20), "{ext} small");
    }
}

#[test]
fn corrupt_file_yields_decoder_message() {
    use stacker_core::Error;
    use stacker_core::io::thumb::load_thumbnail;
    let dir = temp_dir("t13_corrupt");
    let jpg = dir.join("bad.jpg");
    let cr3 = dir.join("bad.cr3");
    files::corrupt_file(&jpg).unwrap();
    files::corrupt_file(&cr3).unwrap();
    match load_thumbnail(&jpg, 64) {
        Err(Error::Vips(m)) => assert!(!m.is_empty()),
        other => panic!("jpg: expected a libvips error, got ok={}", other.is_ok()),
    }
    match load_thumbnail(&cr3, 64) {
        Err(Error::Raw(m)) => assert!(!m.is_empty()),
        other => panic!("cr3: expected a LibRaw error, got ok={}", other.is_ok()),
    }
}

#[test]
fn tiffcheck_reads_tags_of_known_files() {
    use stacker_core::testkit::tiffcheck::read_tags;
    let dir = temp_dir("t15");
    let image = ramp(11, 6);
    let icc = stacker_core::io::icc::srgb_primaries_bt709_curve();

    let plain = dir.join("plain.tif");
    files::write_tiff(&plain, &image, false, None).unwrap();
    let t = read_tags(&plain).unwrap();
    assert_eq!((t.width, t.height), (11, 6));
    assert_eq!(t.bits_per_sample, vec![16, 16, 16]);
    assert_eq!(t.samples_per_pixel, 3);
    assert_eq!(t.compression, 1);
    assert_eq!(t.predictor, 1);
    assert_eq!(t.photometric, 2);
    assert_eq!(t.icc, None);

    let packed = dir.join("packed.tif");
    files::write_tiff(&packed, &image, true, Some(&icc)).unwrap();
    let t = read_tags(&packed).unwrap();
    assert_eq!((t.width, t.height), (11, 6));
    assert_eq!(t.bits_per_sample, vec![16, 16, 16]);
    assert_eq!(t.compression, 8);
    assert_eq!(t.predictor, 2);
    assert_eq!(t.icc.as_deref(), Some(&icc[..]));

    // Big-endian files are read too: build a minimal one by hand.
    let mut be = b"MM\0\x2a\0\0\0\x08".to_vec();
    be.extend_from_slice(&[0, 3]);
    for (tag, ty, val) in [(256u16, 3u16, 5u32), (257, 3, 4), (259, 3, 8)] {
        be.extend_from_slice(&tag.to_be_bytes());
        be.extend_from_slice(&ty.to_be_bytes());
        be.extend_from_slice(&1u32.to_be_bytes());
        be.extend_from_slice(&((val << 16).to_be_bytes()));
    }
    be.extend_from_slice(&[0; 4]);
    let path = dir.join("be.tif");
    std::fs::write(&path, be).unwrap();
    let t = read_tags(&path).unwrap();
    assert_eq!((t.width, t.height, t.compression), (5, 4, 8));
}

#[test]
fn tiff_is_rgb16_deflate_with_icc() {
    use stacker_core::io::icc::srgb_primaries_bt709_curve;
    use stacker_core::io::tiff::write_tiff16;
    use stacker_core::testkit::tiffcheck::read_tags;
    let dir = temp_dir("t16_tags");
    let path = dir.join("out.tif");
    write_tiff16(&path, &ramp(23, 9), &srgb_primaries_bt709_curve()).unwrap();
    let t = read_tags(&path).unwrap();
    assert_eq!(t.bits_per_sample, vec![16, 16, 16]);
    assert_eq!(t.samples_per_pixel, 3);
    assert_eq!(t.compression, 8);
    assert_eq!(t.predictor, 2);
    assert_eq!((t.width, t.height), (23, 9));
    assert_eq!(t.icc, Some(srgb_primaries_bt709_curve()));
    assert!(!dir.join("out.tif.partial").exists());
}

#[test]
fn tiff_pixels_roundtrip_exactly() {
    use stacker_core::io::icc::srgb_primaries_bt709_curve;
    use stacker_core::io::tiff::write_tiff16;
    let dir = temp_dir("t16_roundtrip");
    let path = dir.join("out.tif");
    // Values across the whole 16-bit range, including 0 and 65535.
    let data: Vec<u16> = (0..17 * 5 * 3)
        .map(|i| ((i * 977) % 65536) as u16)
        .collect();
    let image = Rgb16::new(17, 5, data).unwrap();
    write_tiff16(&path, &image, &srgb_primaries_bt709_curve()).unwrap();
    let out = vips::call(
        "tiffload",
        &[("filename", Arg::Str(path.to_str().unwrap()))],
    )
    .unwrap();
    let bytes = out.image("out").unwrap().to_bytes().unwrap();
    let back: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| u16::from_ne_bytes(*b))
        .collect();
    assert_eq!(back, image.data);
}

#[test]
fn icc_profile_maps_bt709_ramp_to_srgb() {
    use stacker_core::io::icc::srgb_primaries_bt709_curve;
    use stacker_core::io::tiff::write_tiff16;
    let dir = temp_dir("t16_icc");
    let path = dir.join("ramp.tif");
    let n = 33u32;
    let codes: Vec<f64> = (0..n).map(|i| i as f64 / (n - 1) as f64).collect();
    let data: Vec<u16> = codes
        .iter()
        .flat_map(|&v| {
            let c = (v * 65535.0).round() as u16;
            [c, c, c]
        })
        .collect();
    write_tiff16(
        &path,
        &Rgb16::new(n, 1, data).unwrap(),
        &srgb_primaries_bt709_curve(),
    )
    .unwrap();

    let img = vips::call(
        "tiffload",
        &[("filename", Arg::Str(path.to_str().unwrap()))],
    )
    .unwrap()
    .image("out")
    .unwrap();
    let out = vips::call(
        "icc_transform",
        &[
            ("in", Arg::Image(&img)),
            ("output_profile", Arg::Str("srgb")),
            ("embedded", Arg::Bool(true)),
        ],
    )
    .unwrap()
    .image("out")
    .unwrap();
    assert_eq!(out.format(), 2, "16-bit output expected");
    let bytes = out.to_bytes().unwrap();
    let px: Vec<f64> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| u16::from_ne_bytes(*b) as f64 / 65535.0)
        .collect();

    let bt709_decode = |v: f64| {
        if v < 0.081 {
            v / 4.5
        } else {
            ((v + 0.099) / 1.099).powf(1.0 / 0.45)
        }
    };
    let srgb_encode = |l: f64| {
        if l <= 0.0031308 {
            12.92 * l
        } else {
            1.055 * l.powf(1.0 / 2.4) - 0.055
        }
    };
    for (i, &v) in codes.iter().enumerate() {
        let want = srgb_encode(bt709_decode(v));
        for ch in 0..3 {
            let got = px[i * 3 + ch];
            assert!((got - want).abs() <= 2.0 / 255.0, "v={v}: {got} vs {want}");
        }
    }
}

#[test]
fn failed_write_leaves_no_file() {
    use stacker_core::Error;
    use stacker_core::io::icc::srgb_primaries_bt709_curve;
    use stacker_core::io::tiff::write_tiff16;
    let dir = temp_dir("t16_fail");
    let path = dir.join("missing_dir").join("out.tif");
    match write_tiff16(&path, &ramp(4, 4), &srgb_primaries_bt709_curve()) {
        Err(Error::Io(_) | Error::Vips(_)) => {}
        other => panic!("expected Io or Vips error, got ok={}", other.is_ok()),
    }
    assert!(!path.exists());
    assert!(!dir.join("missing_dir").join("out.tif.partial").exists());
    assert!(!dir.join("missing_dir").exists());
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
}

#[test]
fn output_path_follows_a4() {
    use stacker_core::io::output_path::output_path;
    let dir = temp_dir("t17_a4");
    let first = dir.join("sub").join("IMG_0042.CR3");
    let got = output_path(&dir, &first);
    assert_eq!(got, dir.join("stacked").join("IMG_0042_stack.tif"));
    // Neither the output directory is created nor `dir` canonicalised.
    assert!(!dir.join("stacked").exists());
    let relative = Path::new("photos/day1");
    assert_eq!(
        output_path(relative, Path::new("a.b.jpg")),
        Path::new("photos/day1/stacked/a.b_stack.tif")
    );
}

#[test]
fn existing_output_gets_numeric_suffix() {
    use stacker_core::io::output_path::output_path;
    let dir = temp_dir("t17_suffix");
    let out = dir.join("stacked");
    std::fs::create_dir_all(&out).unwrap();
    let first = dir.join("IMG_1.CR3");
    std::fs::write(out.join("IMG_1_stack.tif"), b"x").unwrap();
    assert_eq!(output_path(&dir, &first), out.join("IMG_1_stack-2.tif"));
    std::fs::write(out.join("IMG_1_stack-2.tif"), b"x").unwrap();
    assert_eq!(output_path(&dir, &first), out.join("IMG_1_stack-3.tif"));
}
