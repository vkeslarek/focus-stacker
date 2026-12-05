//! A lock that lets one memory-heavy test run at a time.

use std::sync::{Mutex, MutexGuard, PoisonError};

/// The one lock of the process: tests run on parallel threads, and each test
/// that aligns or fuses a synthetic stack holds 100 to 300 MB while it runs.
static HEAVY: Mutex<()> = Mutex::new(());

/// Proof that the calling test is the only heavy test running in this
/// process; dropping it lets the next one start.
#[must_use = "the lock is held only while this value lives"]
pub struct HeavyTest {
    /// The held lock; released when the test ends.
    _lock: MutexGuard<'static, ()>,
}

impl HeavyTest {
    /// Waits for the other heavy tests of this process and returns the guard.
    /// The user ordered light tests: a target peaks at one test's memory, not
    /// at the sum of the tests that its threads would run together. A test
    /// that panicked while holding the lock does not block the others.
    pub fn begin() -> Self {
        Self {
            _lock: HEAVY.lock().unwrap_or_else(PoisonError::into_inner),
        }
    }
}
