//! Pumping a session or the facade until a condition holds.

use stacker_core::api::Stacker;
use stacker_core::session::Session;
use std::time::{Duration, Instant};

/// Drives the events of a `Session` or a `Stacker` from the test thread. The four methods differ
/// in what they pump and in how long they wait (a batch takes longer than thumbnails).
pub struct SessionDriver;

impl SessionDriver {
    /// Pumps `session` until `done` holds; fails after 60 s.
    pub fn pump_session_until(
        session: &mut Session,
        what: &str,
        mut done: impl FnMut(&Session) -> bool,
    ) {
        let start = Instant::now();
        while !done(session) {
            assert!(start.elapsed() < Duration::from_secs(60), "timeout: {what}");
            session.pump();
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Pumps `stacker` until `done` holds; fails after 60 s.
    pub fn pump_stacker_until(
        stacker: &mut Stacker,
        what: &str,
        mut done: impl FnMut(&Stacker) -> bool,
    ) {
        let start = Instant::now();
        while !done(stacker) {
            assert!(start.elapsed() < Duration::from_secs(60), "timeout: {what}");
            stacker.pump();
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Pumps `stacker` through a batch until `done` holds; fails after 180 s.
    pub fn pump_stacker_through_batch(
        stacker: &mut Stacker,
        what: &str,
        mut done: impl FnMut(&Stacker) -> bool,
    ) {
        let start = Instant::now();
        while !done(stacker) {
            assert!(
                start.elapsed() < Duration::from_secs(180),
                "timeout: {what}"
            );
            stacker.pump();
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Pumps `session` through a batch until `done` holds; fails after 120 s.
    pub fn pump_session_through_batch(
        session: &mut Session,
        what: &str,
        mut done: impl FnMut(&Session) -> bool,
    ) {
        let start = Instant::now();
        while !done(session) {
            assert!(
                start.elapsed() < Duration::from_secs(120),
                "timeout: {what}"
            );
            session.pump();
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}
