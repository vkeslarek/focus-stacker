//! T53: the status bar and its Thumbnails slider (SCRB-01, Browser AC 19 and 20).
#![cfg(feature = "fixtures")]

mod widget_support;

use gpui_kit::test::{TestQueryExt, TestWindowExt};
use gpui_kit::{
    AppContext as _, Bounds, Context, Entity, IntoElement, ParentElement as _, Point, Render, Role,
    Styled as _, TestAppContext, Window, WindowBounds, WindowOptions, div, point, px, size,
};
use stacker_core::api::{ApiError, Command, Stacker, StatusView};
use stacker_ui::dispatch::Dispatch;
use stacker_ui::fixtures::{Artboard, fixture};
use stacker_ui::widgets::{AppStatusBar, GroupSection};
use std::cell::RefCell;
use std::rc::Rc;
use ui_kit::TileGridState;
use ui_kit::theme::Mode;

const WIDTH: f32 = 1384.0;

/// A status bar over a grid of tiles, both drawn from the core's views.
struct Host {
    core: Rc<RefCell<Stacker>>,
    status: Entity<AppStatusBar>,
    grid: TileGridState,
    dispatch: Dispatch,
}

impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let browser = self.core.borrow().browser();
        self.status
            .update(cx, |bar, cx| bar.set_view(&browser.status, window, cx));
        // Twenty-one ungrouped frames, as the Loading fixture lists them.
        let section = fixture(Artboard::Loading).browser.sections.remove(0);
        div()
            .size_full()
            .child(GroupSection::new(
                &section,
                &self.grid,
                px(WIDTH),
                browser.status.thumbnail_size,
                Rc::new(|_, _| None),
                self.dispatch.clone(),
            ))
            .child(self.status.clone())
    }
}

fn status_texts(view: &StatusView) -> Vec<String> {
    let mut texts = vec![view.summary.clone()];
    texts.extend(view.selection.clone());
    texts
}

#[gpui_kit::test]
fn thumbnail_slider_reflows_grid(cx: &mut TestAppContext) {
    cx.update(|cx| ui_kit::init(cx, Mode::Dark));
    // The core owns the range: 96 to 200 in steps of 4.
    let core = Rc::new(RefCell::new(Stacker::new(std::sync::Arc::new(|| {}))));
    let status = core.borrow().browser().status;
    assert_eq!(
        (
            status.thumbnail_min,
            status.thumbnail_max,
            status.thumbnail_step
        ),
        (96, 200, 4)
    );
    assert_eq!(status_texts(&status), vec![status.summary.clone()]);

    let sink = core.clone();
    let dispatch: Dispatch = Rc::new(move |command, _: &mut Window, _| {
        let result: Result<_, ApiError> = sink.borrow_mut().execute(command);
        result.unwrap();
    });
    let grid = TileGridState::new();
    let (host_core, host_grid, host_dispatch) = (core.clone(), grid.clone(), dispatch.clone());
    let window = cx.update(|cx| {
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: Point::default(),
                    size: size(px(1440.0), px(900.0)),
                })),
                ..Default::default()
            },
            cx,
            move |window, cx| {
                let initial = host_core.borrow().browser().status;
                let bar_dispatch = host_dispatch.clone();
                let status = cx.new(|cx| AppStatusBar::new(&initial, bar_dispatch, window, cx));
                cx.new(|_| Host {
                    core: host_core,
                    status,
                    grid: host_grid,
                    dispatch: host_dispatch,
                })
            },
        )
        .expect("open test window")
        .0
    });

    let slider_bounds = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, w, cx| {
            w.render_frame(cx);
            w.find_all_by_role(Role::Slider)
                .into_iter()
                .next()
                .expect("the slider")
                .bounds()
        })
        .unwrap()
    };
    let drag_to = |cx: &mut TestAppContext, from: f32, to: f32| {
        let b = slider_bounds(cx);
        let y = b.origin.y + b.size.height / 2.0;
        let x = |t: f32| b.origin.x + b.size.width * t;
        cx.update_window(window, |_, w, cx| {
            w.drag(point(x(from), y), point(x(to), y), cx);
            w.render_frame(cx);
            w.render_frame(cx);
        })
        .unwrap();
    };

    // The slider is named by its label and starts at the core's size.
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("thumbnails-label").label(), Some("Thumbnails"));
        assert_eq!(
            w.find("status-summary").label().map(str::to_owned),
            Some(status.summary.clone())
        );
    })
    .unwrap();
    assert_eq!(grid.columns(), 9, "132 px tiles: nine per 1384 px row");

    // To the right end: the largest size, fewer columns.
    drag_to(cx, 0.5, 1.0);
    assert_eq!(core.borrow().browser().status.thumbnail_size, 200);
    assert_eq!(grid.columns(), 6, "200 px tiles: six per row");

    // To the left end: the smallest size, more columns.
    drag_to(cx, 1.0, 0.0);
    assert_eq!(core.borrow().browser().status.thumbnail_size, 96);
    assert_eq!(grid.columns(), 12, "96 px tiles: twelve per row");

    // The core also clamps a command outside the range.
    core.borrow_mut()
        .execute(Command::SetThumbnailSize(10))
        .unwrap();
    assert_eq!(core.borrow().browser().status.thumbnail_size, 96);
    core.borrow_mut()
        .execute(Command::SetThumbnailSize(999))
        .unwrap();
    assert_eq!(core.borrow().browser().status.thumbnail_size, 200);
}
