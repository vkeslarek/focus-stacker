//! Per-file metadata record and the supported-extension table (A11).

use crate::ffi::vips::{Arg, VipsImage, VipsOperation};
use crate::io::raw;
use crate::{Error, Result};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    Raw,
    Raster,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeSource {
    Exif,
    FileModified,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FrameMeta {
    pub kind: FileKind,
    /// Seconds since the epoch.
    pub capture_time: i64,
    pub time_source: TimeSource,
    pub camera: String,
    pub lens: String,
    pub focal_length_mm: f32,
    /// Oriented pixel size of the decoded image (camera rotation applied).
    pub width: u32,
    pub height: u32,
}

const RAW_EXTENSIONS: [&str; 10] = [
    "cr2", "cr3", "nef", "arw", "raf", "orf", "rw2", "dng", "pef", "srw",
];
const RASTER_EXTENSIONS: [&str; 5] = ["jpg", "jpeg", "tif", "tiff", "png"];

/// The kind of a supported file, by extension (any letter case).
pub fn kind_of(path: &Path) -> Option<FileKind> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    if RAW_EXTENSIONS.contains(&ext.as_str()) {
        Some(FileKind::Raw)
    } else if RASTER_EXTENSIONS.contains(&ext.as_str()) {
        Some(FileKind::Raster)
    } else {
        None
    }
}

/// Metadata of a supported file; RAW files are not unpacked.
pub fn read_meta(path: &Path) -> Result<FrameMeta> {
    match kind_of(path) {
        Some(FileKind::Raw) => raw::RawDecoder::metadata(path),
        Some(FileKind::Raster) => raster_meta(path),
        None => Err(Error::Invalid(format!(
            "unsupported file type: {}",
            path.display()
        ))),
    }
}

fn raster_meta(path: &Path) -> Result<FrameMeta> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let loader = match ext.as_str() {
        "jpg" | "jpeg" => "jpegload",
        "png" => "pngload",
        _ => "tiffload",
    };
    let file = path
        .to_str()
        .ok_or_else(|| Error::Invalid(format!("path is not UTF-8: {}", path.display())))?;
    // Header only: libvips decodes lazily, so no pixels are read here.
    let img = VipsOperation::call(loader, &[("filename", Arg::Str(file))])?.image("out")?;

    let (mut width, mut height) = (img.width() as u32, img.height() as u32);
    let orientation = img
        .field_as_string("orientation")
        .and_then(|t| t.trim().parse::<i32>().ok())
        .unwrap_or(1);
    if (5..=8).contains(&orientation) {
        std::mem::swap(&mut width, &mut height);
    }

    let (capture_time, time_source) = match exif_time(&img) {
        Some(t) => (t, TimeSource::Exif),
        None => {
            let mtime = std::fs::metadata(path)?
                .modified()?
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs() as i64);
            (mtime, TimeSource::FileModified)
        }
    };
    let make = text_field(&img, "exif-ifd0-Make");
    let model = text_field(&img, "exif-ifd0-Model");
    let camera = if model.starts_with(&make) {
        model
    } else {
        format!("{make} {model}").trim().to_owned()
    };
    Ok(FrameMeta {
        kind: FileKind::Raster,
        capture_time,
        time_source,
        camera,
        lens: text_field(&img, "exif-ifd2-LensModel"),
        focal_length_mm: rational_field(&img, "exif-ifd2-FocalLength").unwrap_or(0.0),
        width,
        height,
    })
}

/// The value of an EXIF field without libvips' parenthesised description.
fn text_field(img: &VipsImage, name: &str) -> String {
    img.field_as_string(name)
        .map(|t| t.split(" (").next().unwrap_or("").trim().to_owned())
        .unwrap_or_default()
}

/// A rational EXIF field such as `18000000/1000000`.
fn rational_field(img: &VipsImage, name: &str) -> Option<f32> {
    let text = text_field(img, name);
    match text.split_once('/') {
        Some((n, d)) => {
            let (n, d) = (n.trim().parse::<f64>().ok()?, d.trim().parse::<f64>().ok()?);
            (d != 0.0).then_some((n / d) as f32)
        }
        None => text.parse().ok(),
    }
}

/// `DateTimeOriginal` ("YYYY:MM:DD HH:MM:SS") as seconds since the epoch,
/// read as UTC because EXIF carries no zone.
fn exif_time(img: &VipsImage) -> Option<i64> {
    let text = text_field(img, "exif-ifd2-DateTimeOriginal");
    let (date, time) = text.split_once(' ')?;
    let mut d = date.split(':').map(|v| v.parse::<i64>());
    let mut t = time.split(':').map(|v| v.parse::<i64>());
    let (y, m, day) = (d.next()?.ok()?, d.next()?.ok()?, d.next()?.ok()?);
    let (h, mi, sec) = (t.next()?.ok()?, t.next()?.ok()?, t.next()?.ok()?);
    if y < 1970 || !(1..=12).contains(&m) || !(1..=31).contains(&day) {
        return None;
    }
    // Days from civil date (Howard Hinnant's algorithm).
    let (yy, mm) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = yy / 400;
    let yoe = yy - era * 400;
    let doy = (153 * mm + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + h * 3600 + mi * 60 + sec)
}
