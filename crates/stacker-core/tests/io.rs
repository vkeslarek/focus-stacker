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
