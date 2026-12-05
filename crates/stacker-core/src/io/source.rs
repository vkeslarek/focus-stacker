//! Where a frame's pixels come from, so tests can fabricate frames without
//! writing into `image_tests/`.

use crate::image::Rgb16;
use crate::io::meta::{FileKind, FrameMeta};
use crate::io::{raster, raw};
use crate::{Error, Result};
use std::path::PathBuf;

pub trait FrameSource: Send + Sync {
    fn name(&self) -> &str;
    fn meta(&self) -> Result<FrameMeta>;
    /// Decode to the working encoding. `half_size` halves both sides.
    fn decode(&self, half_size: bool) -> Result<Rgb16>;
}

/// A frame stored in a file; RAW or raster by extension.
pub struct FileSource {
    path: PathBuf,
    name: String,
}

impl FileSource {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        Self { path, name }
    }

    pub fn path(&self) -> &std::path::Path {
        &self.path
    }
}

impl FrameSource for FileSource {
    fn name(&self) -> &str {
        &self.name
    }

    fn meta(&self) -> Result<FrameMeta> {
        FrameMeta::read(&self.path)
    }

    fn decode(&self, half_size: bool) -> Result<Rgb16> {
        match FileKind::of(&self.path) {
            Some(FileKind::Raw) => raw::RawDecoder::decode(&self.path, half_size),
            Some(FileKind::Raster) => {
                let full = raster::RasterDecoder::decode(&self.path)?;
                Ok(if half_size { full.halved() } else { full })
            }
            None => Err(Error::Invalid(format!(
                "unsupported file type: {}",
                self.path.display()
            ))),
        }
    }
}

#[cfg(feature = "testkit")]
pub use testkit_sources::{MappedSource, MemorySource};

#[cfg(feature = "testkit")]
mod testkit_sources {
    use super::FrameSource;
    use crate::Result;
    use crate::image::Rgb16;
    use crate::io::meta::FrameMeta;
    use std::sync::Arc;

    /// A frame held in memory.
    pub struct MemorySource {
        pub name: String,
        pub meta: FrameMeta,
        pub image: Arc<Rgb16>,
    }

    impl FrameSource for MemorySource {
        fn name(&self) -> &str {
            &self.name
        }

        fn meta(&self) -> Result<FrameMeta> {
            Ok(self.meta.clone())
        }

        fn decode(&self, half_size: bool) -> Result<Rgb16> {
            Ok(if half_size {
                self.image.halved()
            } else {
                (*self.image).clone()
            })
        }
    }

    /// Applies `map` to the pixels of `inner` after decoding.
    pub struct MappedSource<S, F> {
        pub inner: S,
        pub map: F,
    }

    impl<S: FrameSource, F: Fn(Rgb16) -> Rgb16 + Send + Sync> FrameSource for MappedSource<S, F> {
        fn name(&self) -> &str {
            self.inner.name()
        }

        fn meta(&self) -> Result<FrameMeta> {
            self.inner.meta()
        }

        fn decode(&self, half_size: bool) -> Result<Rgb16> {
            Ok((self.map)(self.inner.decode(half_size)?))
        }
    }
}
