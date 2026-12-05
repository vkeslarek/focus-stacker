//! Writers for test input files, through libvips.

use crate::ffi::vips::{Arg, VipsImage, VipsOperation};
use crate::image::Rgb16;
use crate::{Error, Result};
use std::path::Path;

fn to_vips(image: &Rgb16) -> Result<VipsImage> {
    VipsImage::from_u16(&image.data, image.width as i32, image.height as i32, 3)
}

fn path_str(path: &Path) -> Result<&str> {
    path.to_str()
        .ok_or_else(|| Error::Invalid(format!("path is not UTF-8: {}", path.display())))
}

/// Write the synthetic scene of `seed`, `width` x `height`, to `path` (the
/// format follows the extension, as `write_image`). Lets a test that may name
/// only `stacker_core::testkit` make frames of a size the outlier metrics need.
pub fn write_scene(path: &Path, seed: u64, width: u32, height: u32) -> Result<()> {
    use crate::align::model::Transform;
    use crate::image::Size;
    use crate::testkit::scene::{Scene, render};
    let frame = render(
        &Scene::new(seed),
        Size { width, height },
        &Transform::identity(),
    );
    write_image(path, &frame)
}

/// Write `image` as 16-bit TIFF, 16-bit PNG or 8-bit JPEG, chosen by the
/// extension of `path`.
pub fn write_image(path: &Path, image: &Rgb16) -> Result<()> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let img = to_vips(image)?;
    let file = path_str(path)?;
    match ext.as_str() {
        "tif" | "tiff" => VipsOperation::call(
            "tiffsave",
            &[("in", Arg::Image(&img)), ("filename", Arg::Str(file))],
        ),
        "png" => VipsOperation::call(
            "pngsave",
            &[
                ("in", Arg::Image(&img)),
                ("filename", Arg::Str(file)),
                ("bitdepth", Arg::Int(16)),
            ],
        ),
        "jpg" | "jpeg" => VipsOperation::call(
            "jpegsave",
            &[("in", Arg::Image(&img)), ("filename", Arg::Str(file))],
        ),
        other => {
            return Err(Error::Invalid(format!(
                "unsupported test image extension `{other}`"
            )));
        }
    }?;
    Ok(())
}

/// Write a 16-bit TIFF, optionally deflate-compressed (horizontal predictor)
/// and optionally with an embedded ICC profile.
pub fn write_tiff(path: &Path, image: &Rgb16, deflate: bool, icc: Option<&[u8]>) -> Result<()> {
    let img = to_vips(image)?;
    if let Some(icc) = icc {
        img.set_blob("icc-profile-data", icc)?;
    }
    let file = path_str(path)?;
    let mut args = vec![("in", Arg::Image(&img)), ("filename", Arg::Str(file))];
    if deflate {
        args.push(("compression", Arg::Enum("deflate")));
        args.push(("predictor", Arg::Enum("horizontal")));
    }
    VipsOperation::call("tiffsave", &args)?;
    Ok(())
}

/// Set the modification time of `path` to `secs` seconds since the epoch.
pub fn set_mtime(path: &Path, secs: i64) -> Result<()> {
    let time = if secs >= 0 {
        std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs as u64)
    } else {
        std::time::UNIX_EPOCH - std::time::Duration::from_secs(secs.unsigned_abs())
    };
    std::fs::File::options()
        .write(true)
        .open(path)?
        .set_modified(time)?;
    Ok(())
}

/// Overwrite `path` with bytes that no image decoder accepts.
pub fn corrupt_file(path: &Path) -> Result<()> {
    let junk: Vec<u8> = (0..4096u32)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8)
        .collect();
    std::fs::write(path, junk)?;
    Ok(())
}

/// Write 8-bit interleaved samples (`bands` of 1 to 4) as an 8-bit PNG, for
/// grey and alpha inputs.
pub fn write_png8(path: &Path, data: &[u8], width: u32, height: u32, bands: u32) -> Result<()> {
    let img = VipsImage::from_u8(data, width as i32, height as i32, bands as i32)?;
    VipsOperation::call(
        "pngsave",
        &[
            ("in", Arg::Image(&img)),
            ("filename", Arg::Str(path_str(path)?)),
        ],
    )?;
    Ok(())
}
