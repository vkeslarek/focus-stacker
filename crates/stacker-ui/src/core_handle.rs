//! The gpui side of the core facade: an entity that owns `api::Stacker`,
//! forwards `Command`s to it and pumps its worker events into view updates.
//! It adds no rules of its own (AD-002). Views are cached per `revision()`.

use crate::application::ApplicationShell;
use crate::dispatch::EffectRouter;
use crate::thumbnails::ThumbnailCache;
use gpui_kit::{Context, EventEmitter, RenderImage, Task};
use stacker_core::api::{
    ApiError, BatchBarView, BrowserView, Command, Confirmation, DragPreview, GroupId, ItemId,
    Outcome, PreferencesView, Stacker, WizardView,
};
use std::sync::Arc;

/// Emitted whenever the core's views may have changed.
pub struct CoreChanged;

/// The views of one revision, built on first use.
#[derive(Default)]
struct ViewCache {
    revision: Option<u64>,
    browser: Option<BrowserView>,
    wizard: Option<Option<WizardView>>,
    batch_bar: Option<Option<BatchBarView>>,
    confirmation: Option<Option<Confirmation>>,
    preferences: Option<PreferencesView>,
}

impl ViewCache {
    /// Drops every view unless it was built for `revision`.
    fn synchronise(&mut self, revision: u64) {
        if self.revision != Some(revision) {
            *self = ViewCache {
                revision: Some(revision),
                ..ViewCache::default()
            };
        }
    }
}

pub struct CoreHandle {
    stacker: Stacker,
    thumbnails: ThumbnailCache,
    cache: ViewCache,
    /// Awaits the core's waker; dropped with the handle.
    _pump: Task<()>,
}

impl EventEmitter<CoreChanged> for CoreHandle {}

impl CoreHandle {
    pub fn new(cx: &mut Context<Self>) -> Self {
        // One pending wake-up is enough: `pump` drains every queued event.
        let (wake, woken) = async_channel::bounded::<()>(1);
        let stacker = Stacker::new(Arc::new(move || {
            let _ = wake.try_send(());
        }));
        let pump = cx.spawn(async move |this, cx| {
            while woken.recv().await.is_ok() {
                let alive = this.update(cx, |this, cx| {
                    if this.stacker.pump() {
                        cx.emit(CoreChanged);
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        });
        CoreHandle {
            stacker,
            thumbnails: ThumbnailCache::default(),
            cache: ViewCache::default(),
            _pump: pump,
        }
    }

    /// Runs `command` on the core and tells the views. A refused command
    /// returns its error and changes nothing.
    pub fn execute(
        &mut self,
        command: Command,
        cx: &mut Context<Self>,
    ) -> Result<Outcome, ApiError> {
        // Item ids restart in a new folder, so its thumbnails are new images.
        let theme = match &command {
            Command::SetTheme(choice) => Some(*choice),
            _ => None,
        };
        let navigates = matches!(
            command,
            Command::OpenFolder(_)
                | Command::OpenParent
                | Command::OpenSubfolder(_)
                | Command::Confirm
        );
        let result = self.stacker.execute(command);
        if result.is_ok() && navigates {
            self.thumbnails.clear();
        }
        if result.is_err() {
            // A refused command leaves the revision alone, but a folder that
            // cannot be opened still sets the alert: rebuild the views.
            self.cache = ViewCache::default();
        }
        if let (Ok(_), Some(choice)) = (&result, theme) {
            ApplicationShell::apply_theme(choice, cx);
        }
        cx.emit(CoreChanged);
        cx.notify();
        result
    }

    /// `execute`, then runs the platform `Effect` the core asked for.
    pub fn dispatch(
        &mut self,
        command: Command,
        cx: &mut Context<Self>,
    ) -> Result<Outcome, ApiError> {
        let outcome = self.execute(command, cx)?;
        if let Outcome::Effect(effect) = &outcome {
            EffectRouter::run(effect, cx);
        }
        Ok(outcome)
    }

    fn fresh(&mut self) {
        self.cache.synchronise(self.stacker.revision());
    }

    pub fn browser(&mut self) -> &BrowserView {
        self.fresh();
        let stacker = &self.stacker;
        self.cache.browser.get_or_insert_with(|| stacker.browser())
    }

    pub fn wizard(&mut self) -> Option<&WizardView> {
        self.fresh();
        let stacker = &self.stacker;
        self.cache
            .wizard
            .get_or_insert_with(|| stacker.wizard())
            .as_ref()
    }

    pub fn batch_bar(&mut self) -> Option<&BatchBarView> {
        self.fresh();
        let stacker = &self.stacker;
        self.cache
            .batch_bar
            .get_or_insert_with(|| stacker.batch_bar())
            .as_ref()
    }

    pub fn confirmation(&mut self) -> Option<&Confirmation> {
        self.fresh();
        let stacker = &self.stacker;
        self.cache
            .confirmation
            .get_or_insert_with(|| stacker.confirmation())
            .as_ref()
    }

    pub fn preferences(&mut self) -> &PreferencesView {
        self.fresh();
        let stacker = &self.stacker;
        self.cache
            .preferences
            .get_or_insert_with(|| stacker.preferences())
    }

    pub fn drag_preview(&self, dragged: ItemId, target: GroupId) -> DragPreview {
        self.stacker.drag_preview(dragged, target)
    }

    /// The gpui image of a ready thumbnail, converted once per item.
    pub fn image(&mut self, item: ItemId) -> Option<Arc<RenderImage>> {
        let stacker = &self.stacker;
        self.thumbnails
            .get_or_load(item, || stacker.thumbnail(item))
    }
}
