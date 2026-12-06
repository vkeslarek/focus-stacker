//! Per-file metadata record and the supported-extension table (A11).

use crate::ffi::vips::{OperationArgument, VipsImage, VipsOperation};
use crate::io::raw;
use crate::{Error, Result};
use std::path::Path;

/// Whether a file is a camera RAW file or an ordinary raster image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    /// A camera RAW file.
    Raw,
    /// An ordinary image: JPEG, TIFF or PNG.
    Raster,
}

/// Where the capture time of a frame came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeSource {
    /// The capture time was read from the EXIF data of the file.
    Exif,
    /// The file has no EXIF capture time, so its modification time stands in.
    FileModified,
}

/// What the app knows about a frame without decoding its pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct FrameMetadata {
    /// Whether the file is RAW or raster.
    pub kind: FileKind,
    /// Seconds since the epoch.
    pub capture_time: i64,
    /// Where `capture_time` came from.
    pub time_source: TimeSource,
    /// The camera model.
    pub camera: String,
    /// The lens model.
    pub lens: String,
    /// The focal length in millimetres.
    pub focal_length_millimetres: f32,
    /// The oriented width in pixels of the decoded image (camera rotation applied).
    pub width: u32,
    /// The oriented height in pixels.
    pub height: u32,
}

/// The file extensions, in lower case, that count as camera RAW files.
const RAW_EXTENSIONS: [&str; 10] = [
    "cr2", "cr3", "nef", "arw", "raf", "orf", "rw2", "dng", "pef", "srw",
];
/// The file extensions, in lower case, that count as ordinary images.
const RASTER_EXTENSIONS: [&str; 5] = ["jpg", "jpeg", "tif", "tiff", "png"];

impl FileKind {
    /// The kind of a supported file, by extension (any letter case).
    pub fn of(path: &Path) -> Option<FileKind> {
        let extension = path.extension()?.to_str()?.to_ascii_lowercase();
        if RAW_EXTENSIONS.contains(&extension.as_str()) {
            Some(FileKind::Raw)
        } else if RASTER_EXTENSIONS.contains(&extension.as_str()) {
            Some(FileKind::Raster)
        } else {
            None
        }
    }
}

impl FrameMetadata {
    /// Metadata of a supported file; RAW files are not unpacked.
    pub fn read(path: &Path) -> Result<FrameMetadata> {
        match FileKind::of(path) {
            Some(FileKind::Raw) => raw::RawDecoder::metadata(path),
            Some(FileKind::Raster) => Self::read_raster(path),
            None => Err(Error::Invalid(format!(
                "unsupported file type: {}",
                path.display()
            ))),
        }
    }

    /// Metadata of a raster file, read from its header and EXIF fields.
    fn read_raster(path: &Path) -> Result<FrameMetadata> {
        let extension = path
            .extension()
            .and_then(|extension_text| extension_text.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let loader = match extension.as_str() {
            "jpg" | "jpeg" => "jpegload",
            "png" => "pngload",
            _ => "tiffload",
        };
        let file = path
            .to_str()
            .ok_or_else(|| Error::Invalid(format!("path is not UTF-8: {}", path.display())))?;
        // Header only: libvips decodes lazily, so no pixels are read here.
        let image = VipsOperation::call(loader, &[("filename", OperationArgument::Text(file))])?
            .image("out")?;

        let (mut width, mut height) = (image.width() as u32, image.height() as u32);
        let orientation = image
            .field_as_string("orientation")
            .and_then(|value| value.trim().parse::<i32>().ok())
            .unwrap_or(1);
        if (5..=8).contains(&orientation) {
            std::mem::swap(&mut width, &mut height);
        }

        let (capture_time, time_source) = match ExifFields(&image).capture_time() {
            Some(value) => (value, TimeSource::Exif),
            None => {
                let modified_time = std::fs::metadata(path)?
                    .modified()?
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |duration| duration.as_secs() as i64);
                (modified_time, TimeSource::FileModified)
            }
        };
        let make = ExifFields(&image).text("exif-ifd0-Make");
        let model = ExifFields(&image).text("exif-ifd0-Model");
        let camera = if model.starts_with(&make) {
            model
        } else {
            format!("{make} {model}").trim().to_owned()
        };
        Ok(FrameMetadata {
            kind: FileKind::Raster,
            capture_time,
            time_source,
            camera,
            lens: ExifFields(&image).text("exif-ifd2-LensModel"),
            focal_length_millimetres: ExifFields(&image)
                .rational("exif-ifd2-FocalLength")
                .unwrap_or(0.0),
            width,
            height,
        })
    }
}

/// The EXIF fields of an image that libvips has read.
struct ExifFields<'a>(&'a VipsImage);

impl ExifFields<'_> {
    /// The value of an EXIF field without libvips' parenthesised description.
    fn text(&self, name: &str) -> String {
        self.0
            .field_as_string(name)
            .map(|line| line.split(" (").next().unwrap_or("").trim().to_owned())
            .unwrap_or_default()
    }

    /// A rational EXIF field such as `18000000/1000000`.
    fn rational(&self, name: &str) -> Option<f32> {
        let text = self.text(name);
        match text.split_once('/') {
            Some((numerator, denominator)) => {
                let (numerator, denominator) = (
                    numerator.trim().parse::<f64>().ok()?,
                    denominator.trim().parse::<f64>().ok()?,
                );
                (denominator != 0.0).then_some((numerator / denominator) as f32)
            }
            None => text.parse().ok(),
        }
    }

    /// `DateTimeOriginal` ("YYYY:MM:DD HH:MM:SS") as seconds since the epoch,
    /// read as UTC because EXIF carries no zone.
    fn capture_time(&self) -> Option<i64> {
        let text = self.text("exif-ifd2-DateTimeOriginal");
        let (date, time) = text.split_once(' ')?;
        let mut date_parts = date.split(':').map(|part| part.parse::<i64>());
        let mut time_parts = time.split(':').map(|part| part.parse::<i64>());
        let (y, month, day) = (
            date_parts.next()?.ok()?,
            date_parts.next()?.ok()?,
            date_parts.next()?.ok()?,
        );
        let (hour, minute, second) = (
            time_parts.next()?.ok()?,
            time_parts.next()?.ok()?,
            time_parts.next()?.ok()?,
        );
        if y < 1970 || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
            return None;
        }
        // Days from civil date (Howard Hinnant's algorithm).
        let (shifted_year, shifted_month) = if month <= 2 {
            (y - 1, month + 9)
        } else {
            (y, month - 3)
        };
        let era = shifted_year / 400;
        let year_of_era = shifted_year - era * 400;
        let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
        let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
        let days = era * 146_097 + day_of_era - 719_468;
        Some(days * 86_400 + hour * 3600 + minute * 60 + second)
    }
}
