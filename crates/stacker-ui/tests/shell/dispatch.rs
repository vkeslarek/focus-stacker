//! T43: effects reach the platform, tones map one to one (API AC 6).

use stacker_core::api::{Effect, Tone};
use stacker_ui::dispatch::{EffectRouter, ToneMap};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use ui_kit::theme::Tone as KitTone;

/// Effects reach the platform (reveal and open) and each core tone maps to its kit tone.
#[test]
fn dispatch_runs_effects_and_maps_tones() {
    // A reveal goes to the file manager, an open to the system handler.
    let calls = RefCell::new(Vec::<(&str, PathBuf)>::new());
    let reveal = |path: &Path| calls.borrow_mut().push(("reveal", path.to_path_buf()));
    let open = |path: &Path| calls.borrow_mut().push(("open", path.to_path_buf()));
    EffectRouter::route(&Effect::RevealPath("/a/out.tif".into()), reveal, open);
    EffectRouter::route(&Effect::OpenPath("/a".into()), reveal, open);
    assert_eq!(
        *calls.borrow(),
        vec![
            ("reveal", PathBuf::from("/a/out.tif")),
            ("open", PathBuf::from("/a")),
        ]
    );

    for (core, kit) in [
        (Tone::Neutral, KitTone::Neutral),
        (Tone::Muted, KitTone::Muted),
        (Tone::Accent, KitTone::Accent),
        (Tone::Success, KitTone::Success),
        (Tone::Warning, KitTone::Warning),
        (Tone::Danger, KitTone::Danger),
    ] {
        assert_eq!(ToneMap::of(core), kit);
    }
}
