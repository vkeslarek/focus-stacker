//! The gpui side of the core `Session`: an entity that owns it, forwards
//! gestures to it and pumps its worker events into view updates. It adds no
//! rules of its own (AD-002).

use crate::thumb_image::ThumbCache;
use gpui_kit::{Context, RenderImage, Task};
use stacker_core::image::Rgba8;
use stacker_core::library::{EditError, EditOp, GroupId, ItemId, Library, SelectMode};
use stacker_core::session::{GroupOutcome, NavOutcome, Session, SessionError};
use stacker_core::stack::settings::StackSettings;
use stacker_core::wizard::WizardError;
use std::path::Path;
use std::sync::Arc;

pub struct CoreBridge {
    session: Session,
    thumbs: ThumbCache,
    /// Awaits the session's waker; dropped with the bridge.
    _pump: Task<()>,
}

impl CoreBridge {
    pub fn new(cx: &mut Context<Self>) -> Self {
        // One pending wake-up is enough: `pump` drains every queued event.
        let (wake, woken) = async_channel::bounded::<()>(1);
        let session = Session::new(Arc::new(move || {
            let _ = wake.try_send(());
        }));
        let pump = cx.spawn(async move |this, cx| {
            while woken.recv().await.is_ok() {
                let alive = this.update(cx, |this, cx| {
                    if this.session.pump() {
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        });
        CoreBridge {
            session,
            thumbs: ThumbCache::default(),
            _pump: pump,
        }
    }

    pub fn session(&self) -> &Session {
        &self.session
    }

    pub fn library(&self) -> &Library {
        self.session.library()
    }

    /// The gpui image of a ready thumbnail, converted once per item.
    pub fn thumb_image(&mut self, id: ItemId, thumb: &Rgba8) -> Arc<RenderImage> {
        self.thumbs.get_or_convert(id, thumb)
    }

    pub fn open_dir(&mut self, dir: &Path, cx: &mut Context<Self>) -> NavOutcome {
        let outcome = self.session.open_dir(dir);
        if outcome == NavOutcome::Opened {
            self.thumbs.clear();
        }
        cx.notify();
        outcome
    }

    pub fn edit(&mut self, op: EditOp, cx: &mut Context<Self>) -> Result<(), EditError> {
        let result = self.session.edit(op);
        cx.notify();
        result
    }

    pub fn select_item(&mut self, id: ItemId, mode: SelectMode, cx: &mut Context<Self>) {
        self.session.select_item(id, mode);
        cx.notify();
    }

    pub fn select_group(&mut self, group: GroupId, on: bool, cx: &mut Context<Self>) {
        self.session.select_group(group, on);
        cx.notify();
    }

    pub fn lock_groups(&mut self, ids: &[GroupId], cx: &mut Context<Self>) {
        self.session.lock_groups(ids);
        cx.notify();
    }

    pub fn unlock_group(&mut self, id: GroupId, cx: &mut Context<Self>) {
        self.session.unlock_group(id);
        cx.notify();
    }

    pub fn group_automatically(&mut self, cx: &mut Context<Self>) -> GroupOutcome {
        let outcome = self.session.group_automatically();
        cx.notify();
        outcome
    }

    pub fn confirm_regroup(&mut self, cx: &mut Context<Self>) {
        self.session.confirm_regroup();
        cx.notify();
    }

    // The wizard gestures: each forwards to the core and notifies the views.

    /// Opens the wizard for the selected groups.
    pub fn open_wizard(&mut self, cx: &mut Context<Self>) -> Result<(), SessionError> {
        let result = self.session.open_wizard();
        cx.notify();
        result
    }

    pub fn toggle_frame(&mut self, group: GroupId, item: ItemId, on: bool, cx: &mut Context<Self>) {
        if let Some(w) = self.session.wizard_mut() {
            w.toggle(group, item, on);
        }
        cx.notify();
    }

    /// Puts an excluded frame of a done group back for the next re-fuse, or
    /// takes it out again; nothing runs until `refuse`. Returns whether the
    /// frame can be re-included.
    pub fn reinclude(
        &mut self,
        group: GroupId,
        item: ItemId,
        on: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let ok = self
            .session
            .wizard_mut()
            .is_some_and(|w| w.set_reinclude(group, item, on));
        cx.notify();
        ok
    }

    /// Fuses a done group again from its kept alignment, overwriting its TIFF.
    pub fn refuse(&mut self, group: GroupId, cx: &mut Context<Self>) -> Result<(), SessionError> {
        let result = self.session.refuse(group);
        cx.notify();
        result
    }

    pub fn wizard_next(&mut self, cx: &mut Context<Self>) -> Result<(), WizardError> {
        let result = match self.session.wizard_mut() {
            Some(w) => w.next(),
            None => Ok(()),
        };
        cx.notify();
        result
    }

    pub fn wizard_back(&mut self, cx: &mut Context<Self>) -> Result<(), WizardError> {
        let result = match self.session.wizard_mut() {
            Some(w) => w.back(),
            None => Ok(()),
        };
        cx.notify();
        result
    }

    pub fn set_settings(&mut self, settings: StackSettings, cx: &mut Context<Self>) {
        if let Some(w) = self.session.wizard_mut() {
            w.set_settings(settings);
        }
        cx.notify();
    }

    pub fn start_processing(&mut self, cx: &mut Context<Self>) -> Result<(), SessionError> {
        let result = self.session.start_processing();
        cx.notify();
        result
    }

    pub fn cancel_batch(&mut self, cx: &mut Context<Self>) {
        self.session.cancel_batch();
        cx.notify();
    }

    pub fn close_wizard(&mut self, cx: &mut Context<Self>) -> Result<(), SessionError> {
        let result = self.session.close_wizard();
        cx.notify();
        result
    }

    /// The answer to a `ConfirmCancelBatch` outcome of `open_dir`.
    pub fn resolve_navigation(
        &mut self,
        cancel_batch: bool,
        cx: &mut Context<Self>,
    ) -> Option<NavOutcome> {
        let outcome = self.session.resolve_navigation(cancel_batch);
        if outcome == Some(NavOutcome::Opened) {
            self.thumbs.clear();
        }
        cx.notify();
        outcome
    }
}
