//! The whole shell over a real core, in a headless window.

use gpui_kit::AppContext as _;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, App, Bounds, Entity, Point, TestAppContext, Window, WindowBounds,
    WindowOptions, px, size,
};
use stacker_core::api::{
    ApiError, BrowserView, Command, GroupId, ItemId, Outcome, SectionKey, SelectMode, TileState,
};
use stacker_ui::application::ApplicationShell;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::{SyntheticFolder, TemporaryFolder};

/// Opens the shell on a folder and drives it the way the tests need.
pub struct ShellHarness;

impl ShellHarness {
    /// Opens the shell on `folder` in a headless 1024 x 700 window, dark theme.
    pub fn open(
        cx: &mut TestAppContext,
        folder: &Path,
    ) -> (AnyWindowHandle, Entity<ApplicationShell>) {
        cx.update(ApplicationShell::install);
        // Worker threads are real; the test scheduler must wait for them.
        cx.executor().allow_parking();
        let folder = folder.to_path_buf();
        cx.update(|cx| {
            let mut shell = None;
            let (window, _) = gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds {
                        origin: Point::default(),
                        size: size(px(1024.), px(700.)),
                    })),
                    ..stacker_ui::ApplicationWindow::options()
                },
                cx,
                |_, cx| {
                    let entity = cx.new(|cx| ApplicationShell::new(&folder, cx));
                    shell = Some(entity.clone());
                    entity
                },
            )
            .expect("open headless window");
            (window, shell.unwrap())
        })
    }

    /// Opens the shell on the working folder in a headless 1024 x 700 window. Unlike `open`, it
    /// does not install the application first and does not wait for the worker threads.
    pub fn open_on_working_folder(
        cx: &mut TestAppContext,
    ) -> (AnyWindowHandle, Entity<ApplicationShell>) {
        cx.update(|cx| {
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: Point::default(),
                    size: size(px(1024.), px(700.)),
                })),
                ..stacker_ui::ApplicationWindow::options()
            };
            let mut shell = None;
            let (window, _) = gpui_kit::open_window(options, cx, |_, cx| {
                let entity = cx.new(|cx| ApplicationShell::new(Path::new("."), cx));
                shell = Some(entity.clone());
                entity
            })
            .expect("open headless window");
            (window, shell.unwrap())
        })
    }

    /// Renders one frame of `window`.
    pub fn draw(cx: &mut TestAppContext, window: AnyWindowHandle) {
        cx.update_window(window, |_, window, cx| window.render_frame(cx))
            .unwrap();
    }

    /// The folder the toolbar of `view` shows as the current crumb.
    pub fn current_folder(view: &BrowserView) -> PathBuf {
        view.toolbar
            .crumbs
            .iter()
            .find(|crumb| crumb.current)
            .map(|crumb| crumb.path.clone())
            .expect("a current crumb")
    }

    /// The folder the shell shows as the current crumb.
    pub fn current_folder_of(cx: &mut TestAppContext, shell: &Entity<ApplicationShell>) -> PathBuf {
        Self::current_folder(&Self::browser_view(cx, shell))
    }

    /// Runs `action` on the window after a fresh frame.
    pub fn with_window<Output>(
        cx: &mut TestAppContext,
        window: AnyWindowHandle,
        action: impl FnOnce(&mut Window, &mut App) -> Output,
    ) -> Output {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            action(window, cx)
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
        let start = Instant::now();
        cx.run_until_parked();
        while !done(cx) {
            assert!(start.elapsed() < Duration::from_secs(60), "timeout: {what}");
            std::thread::sleep(Duration::from_millis(5));
            cx.run_until_parked();
        }
    }

    /// The browser view the shell draws from.
    pub fn browser_view(cx: &mut TestAppContext, shell: &Entity<ApplicationShell>) -> BrowserView {
        let handle = shell.read_with(cx, |shell, _| shell.handle().clone());
        handle.update(cx, |handle, _| handle.browser().clone())
    }

    /// Sends `command` as a gesture would and returns the core's answer.
    pub fn command(
        cx: &mut TestAppContext,
        shell: &Entity<ApplicationShell>,
        command: Command,
    ) -> Result<Outcome, ApiError> {
        let handle = shell.read_with(cx, |shell, _| shell.handle().clone());
        handle.update(cx, |handle, cx| handle.dispatch(command, cx))
    }

    /// No tile is loading.
    pub fn thumbnails_ready(cx: &mut TestAppContext, shell: &Entity<ApplicationShell>) -> bool {
        Self::browser_view(cx, shell)
            .sections
            .iter()
            .flat_map(|section| &section.tiles)
            .all(|tile| !matches!(tile.state, TileState::Loading))
    }

    /// The groups' ids, in order.
    pub fn group_ids(view: &BrowserView) -> Vec<GroupId> {
        view.sections
            .iter()
            .filter_map(|section| match section.key {
                SectionKey::Group(group) => Some(group),
                SectionKey::Ungrouped => None,
            })
            .collect()
    }

    /// The items of `group`, in order.
    pub fn members(view: &BrowserView, group: GroupId) -> Vec<ItemId> {
        view.sections
            .iter()
            .find(|section| section.key == SectionKey::Group(group))
            .map(|section| section.tiles.iter().map(|tile| tile.item).collect())
            .unwrap_or_default()
    }

    /// The ungrouped items, in order.
    pub fn ungrouped(view: &BrowserView) -> Vec<ItemId> {
        view.sections
            .iter()
            .find(|section| section.key == SectionKey::Ungrouped)
            .map(|section| section.tiles.iter().map(|tile| tile.item).collect())
            .unwrap_or_default()
    }

    /// Groups the items `first..=last` through the shell's core.
    pub fn group_items(
        cx: &mut TestAppContext,
        shell: &Entity<ApplicationShell>,
        first: u32,
        last: u32,
    ) {
        for (item, mode) in [(first, SelectMode::Single), (last, SelectMode::Range)] {
            Self::command(
                cx,
                shell,
                Command::SelectItem {
                    item: ItemId(item),
                    mode,
                },
            )
            .expect("the item selects");
        }
        Self::command(cx, shell, Command::NewGroupFromSelection).expect("the group is made");
    }

    /// `groups` brackets of `frames` frames in a fresh folder, opened in a shell,
    /// thumbnails ready, one group each (made by hand, so grouping is not involved).
    pub fn with_groups(
        cx: &mut TestAppContext,
        name: &str,
        groups: usize,
        frames: usize,
    ) -> (
        AnyWindowHandle,
        Entity<ApplicationShell>,
        PathBuf,
        Vec<GroupId>,
    ) {
        let folder = TemporaryFolder::create(name);
        for group in 0..groups {
            SyntheticFolder::write_bracket(
                &folder,
                &format!("g{group}_"),
                frames,
                1_000 + 1_000 * group as i64,
            );
        }
        let (window, shell) = Self::open(cx, &folder);
        Self::settle(cx, "thumbnails", |cx| Self::thumbnails_ready(cx, &shell));
        for group in 0..groups {
            Self::group_items(
                cx,
                &shell,
                (group * frames) as u32,
                (group * frames + frames - 1) as u32,
            );
        }
        let ids = Self::group_ids(&Self::browser_view(cx, &shell));
        (window, shell, folder, ids)
    }

    /// `groups` brackets of four 480 x 320 frames (large enough for the outlier
    /// metrics), one group each, thumbnails ready. The frames of group `corrupt` stop decoding
    /// once the thumbnails are in, so the batch is what meets the error.
    pub fn with_big_groups(
        cx: &mut TestAppContext,
        name: &str,
        groups: usize,
        corrupt: Option<usize>,
    ) -> (
        AnyWindowHandle,
        Entity<ApplicationShell>,
        PathBuf,
        Vec<GroupId>,
    ) {
        let folder = TemporaryFolder::create(name);
        SyntheticFolder::write_big_groups(&folder, groups);
        let (window, shell) = Self::open(cx, &folder);
        Self::settle(cx, "thumbnails", |cx| Self::thumbnails_ready(cx, &shell));
        for group in 0..groups {
            Self::group_items(cx, &shell, (group * 4) as u32, (group * 4 + 3) as u32);
        }
        let ids = Self::group_ids(&Self::browser_view(cx, &shell));
        if let Some(group) = corrupt {
            SyntheticFolder::corrupt_group(&folder, group);
        }
        (window, shell, folder, ids)
    }
}
