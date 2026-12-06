//! Cancellation, event delivery and progress shared by every worker.

use crate::{Error, Result};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

/// A shared cancel flag; clones observe the same state.
#[derive(Clone, Debug, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }

    /// `Err(Error::Cancelled)` once cancelled; the cancel point of a worker.
    pub fn check(&self) -> Result<()> {
        if self.is_cancelled() {
            Err(Error::Cancelled)
        } else {
            Ok(())
        }
    }
}

/// Where a worker posts its events.
pub trait EventSink<E>: Send + Sync {
    fn send(&self, event: E);
}

impl<E, F: Fn(E) + Send + Sync> EventSink<E> for F {
    fn send(&self, event: E) {
        self(event)
    }
}

/// Sending half of an event queue; calls the waker after every send so the
/// consumer (the UI thread) knows to pump.
pub struct Inbox<E> {
    sender: Mutex<Sender<E>>,
    waker: Arc<dyn Fn() + Send + Sync>,
}

impl<E> Inbox<E> {
    /// A new queue: the sink for workers and the receiver for the consumer.
    pub fn channel(waker: Arc<dyn Fn() + Send + Sync>) -> (Self, Receiver<E>) {
        let (sender, receiver) = channel();
        (
            Self {
                sender: Mutex::new(sender),
                waker,
            },
            receiver,
        )
    }
}

impl<E: Send> EventSink<E> for Inbox<E> {
    fn send(&self, event: E) {
        // A dropped receiver means the consumer left; the event is moot.
        let sent = self
            .sender
            .lock()
            .is_ok_and(|sender| sender.send(event).is_ok());
        if sent {
            (self.waker)();
        }
    }
}

/// `done` of `total` steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    pub done: usize,
    pub total: usize,
}

impl Progress {
    pub fn new(done: usize, total: usize) -> Self {
        Self { done, total }
    }

    /// 0.0 to 1.0; an empty job counts as finished.
    pub fn fraction(&self) -> f32 {
        if self.total == 0 {
            1.0
        } else {
            self.done as f32 / self.total as f32
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn cancel_token_is_shared_across_clones() {
        let original = CancelToken::new();
        let clone = original.clone();
        assert!(!original.is_cancelled() && !clone.is_cancelled());
        clone.cancel();
        assert!(original.is_cancelled());
        assert!(clone.is_cancelled());
        assert!(!CancelToken::new().is_cancelled());
    }

    #[test]
    fn inbox_delivers_in_order_and_calls_waker() {
        let wakes = Arc::new(AtomicUsize::new(0));
        let waker = wakes.clone();
        let (inbox, receiver) = Inbox::channel(Arc::new(move || {
            waker.fetch_add(1, Ordering::SeqCst);
        }));
        for value in 0..5 {
            inbox.send(value);
        }
        assert_eq!(wakes.load(Ordering::SeqCst), 5);
        let got: Vec<i32> = receiver.try_iter().collect();
        assert_eq!(got, vec![0, 1, 2, 3, 4]);
    }

    #[test]
    fn check_returns_cancelled_error() {
        let token = CancelToken::new();
        assert!(token.check().is_ok());
        token.cancel();
        assert!(matches!(token.check(), Err(Error::Cancelled)));
    }
}
