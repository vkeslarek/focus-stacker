//! RAW decoding with the AD-001 parameters: `output_bps = 16`,
//! `no_auto_bright = 1`, `use_camera_wb = 1`; everything else stays at the
//! LibRaw defaults (BT.709 gamma 0.45/4.5, sRGB primaries).

use crate::ffi::libraw::{LibRaw, sys};
use crate::io::meta::{FileKind, FrameMeta, TimeSource};
use crate::{Error, Result};
#[cfg(unix)]
use std::ffi::CString;
use std::ffi::c_char;
use std::path::Path;

/// Owns a `libraw_data_t` and closes it on drop. On Windows it also owns the
/// file mapping the handle reads from; `libraw_open_file` takes an ANSI path
/// there, so the file is opened from a buffer instead.
struct Handle {
    ptr: *mut sys::libraw_data_t,
    #[cfg(windows)]
    _map: memmap2::Mmap,
}

impl Handle {
    #[cfg(unix)]
    fn open(path: &Path) -> Result<Self> {
        let c_path = path_to_cstring(path)?;
        let handle = Handle { ptr: init()? };
        // SAFETY: the handle and the path string are valid.
        let rc = unsafe { sys::libraw_open_file(handle.ptr, c_path.as_ptr()) };
        check(rc, path)?;
        Ok(handle)
    }

    #[cfg(windows)]
    fn open(path: &Path) -> Result<Self> {
        let file = std::fs::File::open(path)
            .map_err(|e| Error::Raw(format!("{}: {e}", path.display())))?;
        // SAFETY: the file is a camera original that is never modified while
        // it is decoded.
        let map = unsafe { memmap2::Mmap::map(&file) }
            .map_err(|e| Error::Raw(format!("{}: {e}", path.display())))?;
        // The mapping is a field of the handle, so it outlives LibRaw's use
        // of the buffer; `Drop` closes LibRaw before the field is dropped.
        let handle = Handle {
            ptr: init()?,
            _map: map,
        };
        // SAFETY: the handle is valid and the buffer holds `len` bytes.
        let rc = unsafe {
            sys::libraw_open_buffer(handle.ptr, handle._map.as_ptr().cast(), handle._map.len())
        };
        check(rc, path)?;
        Ok(handle)
    }

    /// Apply the AD-001 parameters (and `half_size`).
    fn configure(&self, half_size: bool) {
        // SAFETY: the handle is valid; `params` is plain data.
        unsafe {
            sys::libraw_set_output_bps(self.ptr, 16);
            sys::libraw_set_no_auto_bright(self.ptr, 1);
            (*self.ptr).params.use_camera_wb = 1;
            (*self.ptr).params.half_size = half_size as i32;
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: closes the handle created in `open`.
        unsafe { sys::libraw_close(self.ptr) };
    }
}

fn init() -> Result<*mut sys::libraw_data_t> {
    // SAFETY: libraw_init returns a fresh handle or null.
    let ptr = unsafe { sys::libraw_init(0) };
    if ptr.is_null() {
        Err(Error::Raw("libraw_init failed".into()))
    } else {
        Ok(ptr)
    }
}

#[cfg(unix)]
fn path_to_cstring(path: &Path) -> Result<CString> {
    use std::os::unix::ffi::OsStrExt;
    CString::new(path.as_os_str().as_bytes())
        .map_err(|_| Error::Invalid(format!("path contains a NUL byte: {}", path.display())))
}

fn check(rc: i32, path: &Path) -> Result<()> {
    if rc == 0 {
        Ok(())
    } else {
        Err(Error::Raw(format!(
            "{}: {}",
            path.display(),
            LibRaw::strerror(rc)
        )))
    }
}

fn c_chars(s: &[c_char]) -> String {
    let bytes: Vec<u8> = s
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as u8)
        .collect();
    String::from_utf8_lossy(&bytes).trim().to_owned()
}

/// Decode to 16-bit RGB in the working encoding. `half_size` skips the
/// interpolation and halves both sides.
pub fn decode_raw(path: &Path, half_size: bool) -> Result<crate::image::Rgb16> {
    let handle = Handle::open(path)?;
    // SAFETY: every call below receives the valid handle; the processed image
    // pointer is checked for null and freed with libraw_dcraw_clear_mem.
    unsafe {
        check(sys::libraw_unpack(handle.ptr), path)?;
        handle.configure(half_size);
        check(sys::libraw_dcraw_process(handle.ptr), path)?;
        let mut err = 0;
        let img = sys::libraw_dcraw_make_mem_image(handle.ptr, &mut err);
        if img.is_null() {
            return Err(Error::Raw(format!(
                "{}: {}",
                path.display(),
                LibRaw::strerror(err)
            )));
        }
        let result = copy_rgb16(&*img, path);
        sys::libraw_dcraw_clear_mem(img);
        result
    }
}

/// Copy a processed 16-bit, 3-colour image out of LibRaw's buffer.
unsafe fn copy_rgb16(
    img: &sys::libraw_processed_image_t,
    path: &Path,
) -> Result<crate::image::Rgb16> {
    if img.bits != 16 || img.colors != 3 {
        return Err(Error::Raw(format!(
            "{}: expected 16-bit RGB, got {} bit x {} colours",
            path.display(),
            img.bits,
            img.colors
        )));
    }
    let samples = img.width as usize * img.height as usize * 3;
    // SAFETY: LibRaw allocated data_size bytes after the header; the length
    // check ties the slice to what was allocated.
    let bytes = unsafe { std::slice::from_raw_parts(img.data.as_ptr(), img.data_size as usize) };
    if bytes.len() < samples * 2 {
        return Err(Error::Raw(format!(
            "{}: short pixel buffer",
            path.display()
        )));
    }
    let data = bytes[..samples * 2]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| u16::from_ne_bytes(*b))
        .collect();
    crate::image::Rgb16::new(img.width as u32, img.height as u32, data)
}

/// The parameters LibRaw holds after our configuration, read back from its
/// own `params` struct.
#[derive(Clone, Debug, PartialEq)]
pub struct AppliedParams {
    pub output_bps: i32,
    pub no_auto_bright: i32,
    pub use_camera_wb: i32,
    pub gamm: [f64; 2],
    pub output_color: i32,
    pub user_qual: i32,
    pub half_size: i32,
}

pub fn applied_params(path: &Path) -> Result<AppliedParams> {
    let handle = Handle::open(path)?;
    handle.configure(false);
    // SAFETY: the handle is valid; `params` is plain data.
    let p = unsafe { &(*handle.ptr).params };
    Ok(AppliedParams {
        output_bps: p.output_bps,
        no_auto_bright: p.no_auto_bright,
        use_camera_wb: p.use_camera_wb,
        gamm: [p.gamm[0], p.gamm[1]],
        output_color: p.output_color,
        user_qual: p.user_qual,
        half_size: p.half_size,
    })
}

/// Metadata from `open_file` only; no unpack.
pub fn raw_meta(path: &Path) -> Result<FrameMeta> {
    let handle = Handle::open(path)?;
    // SAFETY: the handle is valid after open_file.
    let (idata, sizes, other, lens) = unsafe {
        let d = &*handle.ptr;
        (&d.idata, &d.sizes, &d.other, &d.lens)
    };
    let camera = format!("{} {}", c_chars(&idata.make), c_chars(&idata.model))
        .trim()
        .to_owned();
    let (mut width, mut height) = (sizes.iwidth as u32, sizes.iheight as u32);
    // flip 5..=8 rotate by 90 degrees; dcraw_process applies it to the output.
    if sizes.flip & 4 != 0 {
        std::mem::swap(&mut width, &mut height);
    }
    let (capture_time, time_source) = if other.timestamp > 0 {
        (other.timestamp, TimeSource::Exif)
    } else {
        let mtime = std::fs::metadata(path)?
            .modified()?
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        (mtime, TimeSource::FileModified)
    };
    Ok(FrameMeta {
        kind: FileKind::Raw,
        capture_time,
        time_source,
        camera,
        lens: c_chars(&lens.Lens),
        focal_length_mm: other.focal_len,
        width,
        height,
    })
}

/// The embedded JPEG preview, as JPEG bytes.
pub fn embedded_preview(path: &Path) -> Result<Vec<u8>> {
    let handle = Handle::open(path)?;
    // SAFETY: the handle is valid; the thumbnail image is checked for null and
    // freed with libraw_dcraw_clear_mem.
    unsafe {
        check(sys::libraw_unpack_thumb(handle.ptr), path)?;
        let mut err = 0;
        let img = sys::libraw_dcraw_make_mem_thumb(handle.ptr, &mut err);
        if img.is_null() {
            return Err(Error::Raw(format!(
                "{}: {}",
                path.display(),
                LibRaw::strerror(err)
            )));
        }
        let image = &*img;
        let result = if image.type_ == sys::LibRaw_image_formats_LIBRAW_IMAGE_JPEG {
            Ok(std::slice::from_raw_parts(image.data.as_ptr(), image.data_size as usize).to_vec())
        } else {
            Err(Error::Raw(format!(
                "{}: embedded preview is not a JPEG",
                path.display()
            )))
        };
        sys::libraw_dcraw_clear_mem(img);
        result
    }
}
