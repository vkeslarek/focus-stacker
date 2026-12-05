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
