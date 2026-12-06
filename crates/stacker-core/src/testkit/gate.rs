//! A gate that holds frame decoding until a test opens it, so a batch stays running.

use crate::Result;
use crate::image::Rgb16;
use crate::io::metadata::FrameMetadata;
use crate::io::source::{FileSource, FrameSource};
use crate::testkit::FrameSourceFactory;
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, PoisonError};

/// Whether the gate is open, with the signal that wakes the decoders waiting on it.
#[derive(Default)]
struct GateState {
    /// True once the gate is open; it never closes again.
    open: Mutex<bool>,
    /// Signalled when the gate opens.
    opened: Condvar,
}

/// Holds every frame decode made through its sources until `open` is called (or the gate is
/// dropped), so a test can keep a batch in a known running state.
pub struct FrameGate {
    /// Shared with every source the gate made.
    state: Arc<GateState>,
}

impl FrameGate {
    /// A closed gate.
    pub fn closed() -> Self {
        Self {
            state: Arc::new(GateState::default()),
        }
    }

    /// The factory of file sources that wait for this gate before they decode.
    pub fn factory(&self) -> FrameSourceFactory {
        let state = self.state.clone();
        Arc::new(move |path: &Path| {
            Arc::new(GatedSource {
                inner: FileSource::new(path),
                state: state.clone(),
            }) as Arc<dyn FrameSource>
        })
    }

    /// Lets every waiting and later decode through.
    pub fn open(&self) {
        *self
            .state
            .open
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = true;
        self.state.opened.notify_all();
    }
}

impl Drop for FrameGate {
    /// Opens the gate so no worker thread stays blocked after the test.
    fn drop(&mut self) {
        self.open();
    }
}

/// A file source whose decode waits for the gate.
struct GatedSource {
    /// The file the frame is read from.
    inner: FileSource,
    /// The gate the decode waits for.
    state: Arc<GateState>,
}

impl FrameSource for GatedSource {
    /// The name of the file.
    fn name(&self) -> &str {
        self.inner.name()
    }

    /// The metadata of the file, which does not wait for the gate.
    fn metadata(&self) -> Result<FrameMetadata> {
        self.inner.metadata()
    }

    /// Waits until the gate is open, then decodes the file.
    fn decode(&self, half_size: bool) -> Result<Rgb16> {
        let mut open = self
            .state
            .open
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        while !*open {
            open = self
                .state
                .opened
                .wait(open)
                .unwrap_or_else(PoisonError::into_inner);
        }
        drop(open);
        self.inner.decode(half_size)
    }
}
