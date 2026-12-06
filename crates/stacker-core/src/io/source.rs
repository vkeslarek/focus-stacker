//! Where a frame's pixels come from, so tests can fabricate frames without
//! writing into `image_tests/`.

use crate::image::Rgb16;
use crate::io::metadata::{FileKind, FrameMetadata};
use crate::io::{raster, raw};
use crate::{Error, Result};
use std::path::PathBuf;

/// Where a frame comes from: it names the frame, reads its metadata and decodes its pixels.
pub trait FrameSource: Send + Sync {
    /// The name the frame is shown by.
    fn name(&self) -> &str;
    /// The metadata of the frame, read without decoding its pixels.
    fn metadata(&self) -> Result<FrameMetadata>;
    /// Decode to the working encoding. `half_size` halves both sides.
    fn decode(&self, half_size: bool) -> Result<Rgb16>;
}

/// A frame stored in a file; RAW or raster by extension.
pub struct FileSource {
    path: PathBuf,
    name: String,
}

impl FileSource {
    /// A source for the file at `path`; its name is the file name.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let name = path
            .file_name()
            .map(|file_name| file_name.to_string_lossy().into_owned())
            .unwrap_or_default();
        Self { path, name }
    }

    /// The path of the file.
    pub fn path(&self) -> &std::path::Path {
        &self.path
    }
}

impl FrameSource for FileSource {
    fn name(&self) -> &str {
        &self.name
    }

    fn metadata(&self) -> Result<FrameMetadata> {
        FrameMetadata::read(&self.path)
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
    use crate::io::metadata::FrameMetadata;
    use std::sync::Arc;

    /// A frame held in memory.
    pub struct MemorySource {
        /// The name of the frame.
        pub name: String,
        /// The metadata `metadata` returns.
        pub metadata: FrameMetadata,
        /// The decoded pixels.
        pub image: Arc<Rgb16>,
    }

    impl FrameSource for MemorySource {
        /// The name of the frame.
        fn name(&self) -> &str {
            &self.name
        }

        /// The metadata `metadata` returns.
        fn metadata(&self) -> Result<FrameMetadata> {
            Ok(self.metadata.clone())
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
        /// The source whose frames are mapped.
        pub inner: S,
        /// The function applied to each decoded frame.
        pub map: F,
    }

    impl<S: FrameSource, F: Fn(Rgb16) -> Rgb16 + Send + Sync> FrameSource for MappedSource<S, F> {
        fn name(&self) -> &str {
            self.inner.name()
        }

        fn metadata(&self) -> Result<FrameMetadata> {
            self.inner.metadata()
        }

        fn decode(&self, half_size: bool) -> Result<Rgb16> {
            Ok((self.map)(self.inner.decode(half_size)?))
        }
    }
}
