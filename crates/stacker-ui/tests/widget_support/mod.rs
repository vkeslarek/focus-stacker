//! Shared helpers of the widget tests: a headless window around a built
//! element and a `Dispatch` that records the commands it receives.
#![allow(dead_code)]

use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, Entity, Point, Render, TestAppContext,
    Window, WindowBounds, WindowOptions, px, size,
};
use stacker_core::api::{ApiError, Command, ItemId, Outcome, SelectMode, Stacker, TileState};
use stacker_ui::dispatch::Dispatch;
use std::cell::RefCell;
use std::rc::Rc;
use ui_kit::theme::Mode;

type Build = dyn Fn(&mut Window, &mut Context<Probe>) -> AnyElement;

/// A view that draws whatever its closure builds on every frame.
pub struct Probe(Box<Build>);

impl Render for Probe {
    fn render(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl gpui_kit::IntoElement {
        (self.0)(window, cx)
    }
}

/// Opens a dark-themed headless window of `width` x `height` drawing `build`.
pub fn open_probe(
    cx: &mut TestAppContext,
    width: f32,
    height: f32,
    build: impl Fn(&mut Window, &mut Context<Probe>) -> AnyElement + 'static,
) -> (gpui_kit::AnyWindowHandle, Entity<Probe>) {
    cx.update(|cx| ui_kit::init(cx, Mode::Dark));
    cx.update(|cx| {
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: Point::default(),
                    size: size(px(width), px(height)),
                })),
                ..Default::default()
            },
            cx,
            move |_, cx| cx.new(|_| Probe(Box::new(build))),
        )
        .expect("open test window")
    })
}

/// The commands a widget dispatched, in order.
pub type Log = Rc<RefCell<Vec<Command>>>;

/// A `Dispatch` that appends every command to the returned log.
pub fn recorder() -> (Dispatch, Log) {
    let log: Log = Rc::default();
    let sink = log.clone();
    let dispatch: Dispatch =
        Rc::new(move |command, _: &mut Window, _: &mut App| sink.borrow_mut().push(command));
    (dispatch, log)
}

/// A real core over a folder, shared with the closures a widget calls.
#[derive(Clone)]
pub struct Core(pub Rc<RefCell<Stacker>>);

impl Core {
    /// A core that has opened `dir`.
    pub fn open(dir: &std::path::Path) -> Core {
        let mut stacker = Stacker::new(std::sync::Arc::new(|| {}));
        stacker
            .execute(Command::OpenFolder(dir.to_path_buf()))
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
        let start = std::time::Instant::now();
        loop {
            self.0.borrow_mut().pump();
            if done(&self.0.borrow()) {
                return;
            }
            assert!(
                start.elapsed() < std::time::Duration::from_secs(60),
                "timeout: {what}"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    /// Waits until no tile is loading.
    pub fn settle_thumbnails(&self) {
        self.settle("thumbnails", |s| {
            s.browser()
                .sections
                .iter()
                .flat_map(|section| &section.tiles)
                .all(|t| !matches!(t.state, TileState::Loading))
        });
    }

    /// Groups each `(first, last)` range, checks the new groups and opens the wizard.
    pub fn open_wizard(&self, ranges: &[(u32, u32)]) {
        for (n, &(first, last)) in ranges.iter().enumerate() {
            self.group(first, last);
            self.run(Command::SetGroupChecked {
                group: stacker_core::api::GroupId(n as u32 + 1),
                checked: true,
            })
            .expect("the group checks");
        }
        self.run(Command::OpenWizard).expect("the wizard opens");
    }

    /// The wizard the core shows now.
    pub fn wizard(&self) -> stacker_core::api::WizardView {
        self.0.borrow().wizard().expect("the wizard is open")
    }

    /// The Frames step of the wizard.
    pub fn frames(&self) -> stacker_core::api::FramesView {
        match self.wizard().body {
            stacker_core::api::WizardBody::Frames(frames) => frames,
            other => panic!("the Frames step shows, not {other:?}"),
        }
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

// ---- The whole shell over a real core ----

use gpui_kit::AnyWindowHandle;
use gpui_kit::test::TestWindowExt as _;
use stacker_core::api::{BrowserView, GroupId, SectionKey};
use stacker_ui::app::AppShell;

/// Opens the shell on `dir` in a headless 1024 x 700 window, dark theme.
pub fn open_shell(
    cx: &mut TestAppContext,
    dir: &std::path::Path,
) -> (AnyWindowHandle, Entity<AppShell>) {
    cx.update(stacker_ui::app::install);
    // Worker threads are real; the test scheduler must wait for them.
    cx.executor().allow_parking();
    let dir = dir.to_path_buf();
    cx.update(|cx| {
        let mut shell = None;
        let (window, _) = gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: Point::default(),
                    size: size(px(1024.), px(700.)),
                })),
                ..stacker_ui::window_options()
            },
            cx,
            |_, cx| {
                let entity = cx.new(|cx| AppShell::new(&dir, cx));
                shell = Some(entity.clone());
                entity
            },
        )
        .expect("open headless window");
        (window, shell.unwrap())
    })
}

/// Runs `f` on the window after a fresh frame.
pub fn with_window<R>(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    f: impl FnOnce(&mut Window, &mut App) -> R,
) -> R {
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        f(w, cx)
    })
    .unwrap()
}

/// Pumps the executor (and so the core's worker events) until `done` holds;
/// fails after 60 s.
pub fn settle(
    cx: &mut TestAppContext,
    what: &str,
    mut done: impl FnMut(&mut TestAppContext) -> bool,
) {
    let start = std::time::Instant::now();
    cx.run_until_parked();
    while !done(cx) {
        assert!(
            start.elapsed() < std::time::Duration::from_secs(60),
            "timeout: {what}"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
        cx.run_until_parked();
    }
}

/// The browser view the shell draws from.
pub fn browser_view(cx: &mut TestAppContext, shell: &Entity<AppShell>) -> BrowserView {
    let handle = shell.read_with(cx, |s, _| s.handle().clone());
    handle.update(cx, |h, _| h.browser().clone())
}

/// Sends `command` as a gesture would and returns the core's answer.
pub fn command(
    cx: &mut TestAppContext,
    shell: &Entity<AppShell>,
    command: Command,
) -> Result<Outcome, ApiError> {
    let handle = shell.read_with(cx, |s, _| s.handle().clone());
    handle.update(cx, |h, cx| h.dispatch(command, cx))
}

/// No tile is loading.
pub fn thumbs_ready(cx: &mut TestAppContext, shell: &Entity<AppShell>) -> bool {
    browser_view(cx, shell)
        .sections
        .iter()
        .flat_map(|s| &s.tiles)
        .all(|t| !matches!(t.state, TileState::Loading))
}

/// The groups' ids, in order.
pub fn group_ids(view: &BrowserView) -> Vec<GroupId> {
    view.sections
        .iter()
        .filter_map(|s| match s.key {
            SectionKey::Group(g) => Some(g),
            SectionKey::Ungrouped => None,
        })
        .collect()
}

/// The items of group `g`, in order.
pub fn members(view: &BrowserView, g: GroupId) -> Vec<ItemId> {
    view.sections
        .iter()
        .find(|s| s.key == SectionKey::Group(g))
        .map(|s| s.tiles.iter().map(|t| t.item).collect())
        .unwrap_or_default()
}

/// The ungrouped items, in order.
pub fn ungrouped(view: &BrowserView) -> Vec<ItemId> {
    view.sections
        .iter()
        .find(|s| s.key == SectionKey::Ungrouped)
        .map(|s| s.tiles.iter().map(|t| t.item).collect())
        .unwrap_or_default()
}

/// Groups the items `first..=last` through the shell's core.
pub fn group_items(cx: &mut TestAppContext, shell: &Entity<AppShell>, first: u32, last: u32) {
    for (item, mode) in [(first, SelectMode::Single), (last, SelectMode::Range)] {
        command(
            cx,
            shell,
            Command::SelectItem {
                item: ItemId(item),
                mode,
            },
        )
        .expect("the item selects");
    }
    command(cx, shell, Command::NewGroupFromSelection).expect("the group is made");
}
