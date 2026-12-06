//! The 16-bit output TIFF.

use crate::ffi::vips::{OperationArgument, VipsImage, VipsOperation};
use crate::image::Rgb16;
use crate::{Error, Result};
use std::ffi::OsString;
use std::path::Path;

/// Writes the 16-bit output TIFF.
pub struct TiffWriter;

impl TiffWriter {
    /// Write `image` as 16-bit RGB TIFF, deflate with horizontal predictor, with
    /// `icc` embedded. The data goes to `<path>.partial` first and is renamed on
    /// success, so a failed write leaves neither the file nor the partial.
    pub fn write(path: &Path, image: &Rgb16, icc: &[u8]) -> Result<()> {
        let vips_image =
            VipsImage::from_u16(&image.data, image.width as i32, image.height as i32, 3)?;
        vips_image.set_blob("icc-profile-data", icc)?;

        let mut partial = OsString::from(path.as_os_str());
        partial.push(".partial");
        let partial = std::path::PathBuf::from(partial);
        let file = partial
            .to_str()
            .ok_or_else(|| Error::Invalid(format!("path is not UTF-8: {}", partial.display())))?;

        let saved = VipsOperation::call(
            "tiffsave",
            &[
                ("in", OperationArgument::Image(&vips_image)),
                ("filename", OperationArgument::Text(file)),
                ("compression", OperationArgument::Enum("deflate")),
                ("predictor", OperationArgument::Enum("horizontal")),
            ],
        );
        let result = saved
            .map(|_| ())
            .and_then(|()| std::fs::rename(&partial, path).map_err(Error::from));
        if result.is_err() {
            let _ = std::fs::remove_file(&partial);
        }
        result
    }
}
