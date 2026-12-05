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

// ---- Folders of synthetic frames and the wizard through the shell ----

use stacker_core::api::WizardView;
use std::path::{Path, PathBuf};

/// An empty directory under `CARGO_TARGET_TMPDIR` (on disk, not in `/tmp`).
pub fn temp_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// `n` identical 96 x 64 frames one second apart (one group when grouped).
pub fn bracket(dir: &Path, prefix: &str, n: usize, base_time: i64) -> Vec<PathBuf> {
    use stacker_core::testkit::files;
    (0..n)
        .map(|i| {
            let path = dir.join(format!("{prefix}{i}.png"));
            files::write_scene(&path, 7, 96, 64).unwrap();
            files::set_mtime(&path, base_time + i as i64).unwrap();
            path
        })
        .collect()
}

/// `groups` brackets of `frames` frames in a fresh folder, opened in a shell,
/// thumbnails ready, one group each (made by hand, so grouping is not involved).
pub fn shell_with_groups(
    cx: &mut TestAppContext,
    name: &str,
    groups: usize,
    frames: usize,
) -> (AnyWindowHandle, Entity<AppShell>, PathBuf, Vec<GroupId>) {
    let dir = temp_dir(name);
    for g in 0..groups {
        bracket(&dir, &format!("g{g}_"), frames, 1_000 + 1_000 * g as i64);
    }
    let (window, shell) = open_shell(cx, &dir);
    settle(cx, "thumbnails", |cx| thumbs_ready(cx, &shell));
    for g in 0..groups {
        group_items(
            cx,
            &shell,
            (g * frames) as u32,
            (g * frames + frames - 1) as u32,
        );
    }
    let ids = group_ids(&browser_view(cx, &shell));
    (window, shell, dir, ids)
}

/// `groups` brackets of four 480 x 320 frames (large enough for the outlier
/// metrics), one group each, thumbnails ready.
pub fn shell_with_big_groups(
    cx: &mut TestAppContext,
    name: &str,
    groups: usize,
    corrupt: Option<usize>,
) -> (AnyWindowHandle, Entity<AppShell>, PathBuf, Vec<GroupId>) {
    use stacker_core::testkit::files;
    let dir = temp_dir(name);
    for g in 0..groups {
        for i in 0..4 {
            let path = dir.join(format!("g{g}_{i}.png"));
            files::write_scene(&path, 7, 480, 320).unwrap();
            files::set_mtime(&path, 1_000 * (g as i64 + 1) + i as i64).unwrap();
        }
    }
    let (window, shell) = open_shell(cx, &dir);
    settle(cx, "thumbnails", |cx| thumbs_ready(cx, &shell));
    for g in 0..groups {
        group_items(cx, &shell, (g * 4) as u32, (g * 4 + 3) as u32);
    }
    let ids = group_ids(&browser_view(cx, &shell));
    // The files of this group stop decoding once the thumbnails are in, so
    // the batch is what meets the error.
    if let Some(g) = corrupt {
        for i in 0..4 {
            std::fs::write(dir.join(format!("g{g}_{i}.png")), b"not an image at all").unwrap();
        }
    }
    (window, shell, dir, ids)
}

/// Checks `ids` and presses "Focus stacking".
pub fn open_wizard_shell(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    shell: &Entity<AppShell>,
    ids: &[GroupId],
) {
    for &group in ids {
        command(
            cx,
            shell,
            Command::SetGroupChecked {
                group,
                checked: true,
            },
        )
        .unwrap();
    }
    with_window(cx, window, |w, cx| w.click("focus-stacking", cx));
    cx.run_until_parked();
}

/// The wizard the shell draws, if any.
pub fn wizard_view(cx: &mut TestAppContext, shell: &Entity<AppShell>) -> Option<WizardView> {
    let handle = shell.read_with(cx, |s, _| s.handle().clone());
    handle.update(cx, |h, _| h.wizard().cloned())
}

/// Switches every decodable frame on, so Next never depends on a toggle a
/// test left off.
pub fn all_frames_on(cx: &mut TestAppContext, shell: &Entity<AppShell>) {
    let Some(WizardView {
        body: stacker_core::api::WizardBody::Frames(frames),
        ..
    }) = wizard_view(cx, shell)
    else {
        return;
    };
    for group in frames.groups {
        for card in group.frames {
            if !card.on && card.enabled && card.broken.is_none() {
                command(
                    cx,
                    shell,
                    Command::SetFrameOn {
                        group: group.group,
                        item: card.item,
                        on: true,
                    },
                )
                .unwrap();
            }
        }
    }
}

// ---- Wizard helpers ----

use gpui_kit::ElementId;

/// `(root, name)` as one id.
pub fn at(root: impl Into<ElementId>, name: &'static str) -> ElementId {
    (root.into(), name).into()
}

/// The switch of frame `item`.
pub fn frame_switch(item: ItemId) -> ElementId {
    at(("frame", item.0), "switch")
}

/// The stepper entry `n`.
pub fn step_id(n: usize) -> ElementId {
    let name: &'static str = Box::leak(format!("step-{n}").into_boxed_str());
    at("wizard-stepper", name)
}

/// The frames of the wizard's first group, as the Frames step lists them.
pub fn first_group_frames(
    cx: &mut TestAppContext,
    shell: &Entity<AppShell>,
) -> (GroupId, Vec<stacker_core::api::FrameCardView>) {
    let Some(WizardView {
        body: stacker_core::api::WizardBody::Frames(frames),
        ..
    }) = wizard_view(cx, shell)
    else {
        panic!("the Frames step");
    };
    let g = frames.groups.into_iter().next().expect("a group");
    (g.group, g.frames)
}

/// Whether the dialog is open.
pub fn wizard_open(cx: &mut TestAppContext, window: AnyWindowHandle) -> bool {
    with_window(cx, window, |w, _| w.try_find("wizard-dialog").is_some())
}

/// Every file name in `dir`, sorted.
pub fn file_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Every `.tif` below `dir`.
pub fn tiffs(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for entry in std::fs::read_dir(d).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                todo.push(path);
            } else if matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("tif" | "tiff")
            ) {
                found.push(path);
            }
        }
    }
    found
}

/// The Processing view, if the wizard is there.
pub fn processing_view(
    cx: &mut TestAppContext,
    shell: &Entity<AppShell>,
) -> Option<stacker_core::api::ProcessingView> {
    match wizard_view(cx, shell)?.body {
        stacker_core::api::WizardBody::Processing(p) => Some(p),
        _ => None,
    }
}

/// The batch is over: the footer offers Close.
pub fn batch_finished(cx: &mut TestAppContext, shell: &Entity<AppShell>) -> bool {
    wizard_view(cx, shell).is_some_and(|w| {
        matches!(w.body, stacker_core::api::WizardBody::Processing(_))
            && w.footer
                .buttons
                .iter()
                .any(|b| b.action == stacker_core::api::FooterAction::Close)
    })
}

/// Scrolls the wizard body until `id` lies inside it.
pub fn reveal(w: &mut Window, id: impl Into<ElementId>, cx: &mut App) {
    use gpui_kit::{ScrollDelta, point, px};
    let id = id.into();
    for _ in 0..40 {
        let target = w.find(id.clone()).bounds();
        let body = w.find("wizard-body").bounds();
        let (top, bottom) = (target.origin.y, target.origin.y + target.size.height);
        let dy = if top < body.origin.y {
            px(120.0)
        } else if bottom > body.origin.y + body.size.height {
            px(-120.0)
        } else {
            return;
        };
        w.scroll("wizard-body", ScrollDelta::Pixels(point(px(0.0), dy)), cx);
    }
    panic!("{id:?} stays out of the wizard body");
}

/// Clicks `id` after scrolling it into the wizard body.
pub fn body_click(w: &mut Window, id: impl Into<ElementId>, cx: &mut App) {
    let id = id.into();
    reveal(w, id.clone(), cx);
    w.click(id, cx);
}
