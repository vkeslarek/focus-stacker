//! A `Dispatch` that records the commands a widget sends instead of running them.

use gpui_kit::{App, Window};
use stacker_core::api::Command;
use stacker_ui::dispatch::Dispatch;
use std::cell::RefCell;
use std::rc::Rc;

/// The commands a widget dispatched, in order.
pub type CommandLog = Rc<RefCell<Vec<Command>>>;

/// Builds the `Dispatch` a widget test hands to the widget under test.
pub struct CommandRecorder;

impl CommandRecorder {
    /// A `Dispatch` that appends every command to the returned log.
    pub fn recording() -> (Dispatch, CommandLog) {
        let log: CommandLog = Rc::default();
        let sink = log.clone();
        let dispatch: Dispatch =
            Rc::new(move |command, _: &mut Window, _: &mut App| sink.borrow_mut().push(command));
        (dispatch, log)
    }
}
