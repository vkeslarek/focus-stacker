//! A real core over a folder, driven directly by the tests.

use gpui_kit::{App, Window};
use stacker_core::api::{
    ApiError, Command, FramesView, GroupId, ItemId, Outcome, SectionKey, SelectMode, Stacker,
    TileState, WizardBody, WizardView,
};
use stacker_ui::dispatch::Dispatch;
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A real core over a folder, shared with the closures a widget calls.
#[derive(Clone)]
pub struct Core(pub Rc<RefCell<Stacker>>);

impl Core {
    /// A core that has opened `folder`.
    pub fn open(folder: &Path) -> Core {
        let mut stacker = Stacker::new(Arc::new(|| {}));
        stacker
            .execute(Command::OpenFolder(folder.to_path_buf()))
            .expect("the folder opens");
        Core(Rc::new(RefCell::new(stacker)))
    }

    /// Runs `command` on the core.
    pub fn run(&self, command: Command) -> Result<Outcome, ApiError> {
        self.0.borrow_mut().execute(command)
    }

    /// A `Dispatch` that runs each command on this core; a refused one changes nothing.
    pub fn dispatch(&self) -> Dispatch {
        let core = self.clone();
        Rc::new(move |command, _: &mut Window, _: &mut App| {
            let _ = core.run(command);
        })
    }

    /// Pumps the worker events until `done` holds; fails after 60 s.
    pub fn settle(&self, what: &str, done: impl Fn(&Stacker) -> bool) {
        let start = Instant::now();
        loop {
            self.0.borrow_mut().pump();
            if done(&self.0.borrow()) {
                return;
            }
            assert!(start.elapsed() < Duration::from_secs(60), "timeout: {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Waits until no tile is loading.
    pub fn settle_thumbnails(&self) {
        self.settle("thumbnails", |stacker| {
            stacker
                .browser()
                .sections
                .iter()
                .flat_map(|section| &section.tiles)
                .all(|tile| !matches!(tile.state, TileState::Loading))
        });
    }

    /// Groups each `(first, last)` range, checks the new groups and opens the wizard.
    pub fn open_wizard(&self, ranges: &[(u32, u32)]) {
        for (index, &(first, last)) in ranges.iter().enumerate() {
            self.group(first, last);
            self.run(Command::SetGroupChecked {
                group: GroupId(index as u32 + 1),
                checked: true,
            })
            .expect("the group checks");
        }
        self.run(Command::OpenWizard).expect("the wizard opens");
    }

    /// The wizard the core shows now.
    pub fn wizard(&self) -> WizardView {
        self.0.borrow().wizard().expect("the wizard is open")
    }

    /// The Frames step of the wizard.
    pub fn frames(&self) -> FramesView {
        match self.wizard().body {
            WizardBody::Frames(frames) => frames,
            other => panic!("the Frames step shows, not {other:?}"),
        }
    }

    /// The items of the group numbered `group`, in order.
    pub fn group_members(&self, group: u32) -> Vec<ItemId> {
        self.0
            .borrow()
            .browser()
            .sections
            .iter()
            .find(|section| section.key == SectionKey::Group(GroupId(group)))
            .map(|section| section.tiles.iter().map(|tile| tile.item).collect())
            .unwrap_or_default()
    }

    /// Groups the items `first..=last` into one group.
    pub fn group(&self, first: u32, last: u32) {
        for (item, mode) in [(first, SelectMode::Single), (last, SelectMode::Range)] {
            self.run(Command::SelectItem {
                item: ItemId(item),
                mode,
            })
            .expect("the item selects");
        }
        self.run(Command::NewGroupFromSelection)
            .expect("the group is made");
    }
}
