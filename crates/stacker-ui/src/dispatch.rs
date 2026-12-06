//! How a screen talks back to the core: the `Dispatch` callback, the runner
//! of platform `Effect`s and the one mapping between the crates' tones.

use gpui_kit::{App, RenderImage, Window};
use stacker_core::api::{self, Command, Effect, ItemId};
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

/// Sends a gesture's `Command` to the core.
pub type Dispatch = Rc<dyn Fn(Command, &mut Window, &mut App)>;

/// The gpui image of an item's ready thumbnail.
pub type Images = Rc<dyn Fn(ItemId, &mut App) -> Option<Arc<RenderImage>>>;

/// Performs the platform actions the core asks for.
pub struct EffectRouter;

impl EffectRouter {
    /// Routes an `Effect` to the platform action that performs it. A platform
    /// failure is not the core's business, so nothing is reported back.
    pub fn route(
        effect: &Effect,
        reveal_path: impl FnOnce(&Path),
        open_with_system: impl FnOnce(&Path),
    ) {
        match effect {
            Effect::RevealPath(path) => reveal_path(path),
            Effect::OpenPath(path) => open_with_system(path),
        }
    }

    /// Runs `effect` on the platform (`App::reveal_path`, `App::open_with_system`).
    pub fn run(effect: &Effect, cx: &App) {
        Self::route(
            effect,
            |path| cx.reveal_path(path),
            |path| cx.open_with_system(path),
        );
    }
}

/// The mapping between the core's tones and the kit's.
pub struct ToneMap;

impl ToneMap {
    /// The kit's tone of the core's `tone`: the one mapping between the two.
    pub fn of(tone: api::Tone) -> ui_kit::theme::Tone {
        use ui_kit::theme::Tone;
        match tone {
            api::Tone::Neutral => Tone::Neutral,
            api::Tone::Muted => Tone::Muted,
            api::Tone::Accent => Tone::Accent,
            api::Tone::Success => Tone::Success,
            api::Tone::Warning => Tone::Warning,
            api::Tone::Danger => Tone::Danger,
        }
    }
}
