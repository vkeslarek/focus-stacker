//! One fixture state in a window of a given size, for the running pictures.
//!
//! `cargo run -p stacker-ui --features fixtures --example screens -- --state
//! WizFrames --size 1440x900 --theme dark`. `--state` is an artboard name
//! (see `Artboard::name`), `--size` defaults to the artboard's canvas size,
//! `--theme` to the artboard's theme.

use gpui_kit::{
    AppContext as _, Bounds, Context, Entity, IntoElement, ParentElement as _, Point, Render,
    Styled as _, Window, WindowBounds, WindowOptions, div, point, px, size,
};
use stacker_core::api::{GroupId, ThemeChoice};
use stacker_ui::app::AppShell;
use stacker_ui::dispatch::{Dispatch, Images};
use stacker_ui::fixtures::{Artboard, Fixture, fixture};
use stacker_ui::screens::{BrowserScreen, BrowserState, ConfirmDialog, DragState, StackingWizard};
use std::rc::Rc;

/// Draws a fixture the way the shell draws the core's views; commands go
/// nowhere and no thumbnail is decoded.
struct Screens {
    fixture: Fixture,
    state: Option<BrowserState>,
    wizard: Option<Entity<StackingWizard>>,
}

impl Render for Screens {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dispatch: Dispatch = Rc::new(|_, _, _| {});
        let images: Images = Rc::new(|_, _| None);
        let f = self.fixture.clone();
        let state = match &self.state {
            Some(state) => state.clone(),
            None => {
                let state = BrowserState::new(&f.browser.status, dispatch.clone(), window, cx);
                self.state = Some(state.clone());
                state
            }
        };
        let drag = f.drag.clone().map(|preview| DragState {
            preview,
            group: GroupId(2),
            position: point(px(600.0), px(300.0)),
        });
        let screen = BrowserScreen::new(&f.browser, &state, images.clone(), dispatch.clone())
            .batch_bar(f.batch_bar.as_ref())
            .drag(drag.as_ref());
        let mut root = div().relative().size_full().child(screen);
        if let Some(view) = f.wizard.as_ref().filter(|w| !w.minimized) {
            let modal = match &self.wizard {
                Some(modal) => modal.clone(),
                None => {
                    let modal = cx.new(|cx| StackingWizard::new(images, dispatch.clone(), cx));
                    self.wizard = Some(modal.clone());
                    modal
                }
            };
            modal.update(cx, |modal, cx| modal.set_view(view, window, cx));
            root = root.child(modal);
        }
        if let Some(asked) = &f.confirmation {
            root = root.child(ConfirmDialog::new(asked, dispatch));
        }
        root
    }
}

/// The value after `flag`.
fn arg(flag: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|a| a == flag)
        .and_then(|i| args.get(i + 1).cloned())
}

fn usage(why: &str) -> ! {
    let names: Vec<_> = Artboard::ALL.iter().map(|a| a.name()).collect();
    eprintln!(
        "{why}\nusage: screens --state <{}> [--size WxH] [--theme dark|light]",
        names.join("|")
    );
    std::process::exit(2)
}

fn main() {
    let artboard = arg("--state")
        .map(|n| Artboard::from_name(&n).unwrap_or_else(|| usage(&format!("unknown state {n}"))))
        .unwrap_or_else(|| usage("--state is required"));
    let (width, height) = match arg("--size") {
        Some(s) => s
            .split_once('x')
            .and_then(|(w, h)| Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?)))
            .unwrap_or_else(|| usage(&format!("bad size {s}"))),
        None => artboard.size(),
    };
    let fixture = fixture(artboard);
    let theme = match arg("--theme").as_deref() {
        Some("dark") => ThemeChoice::Dark,
        Some("light") => ThemeChoice::Light,
        Some(other) => usage(&format!("bad theme {other}")),
        None => fixture.theme,
    };
    gpui_kit::application().run(move |cx| {
        AppShell::install(cx);
        AppShell::apply_theme(theme, cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Point::default(),
                size: size(px(width as f32), px(height as f32)),
            })),
            ..stacker_ui::AppWindow::options()
        };
        gpui_kit::open_window(options, cx, move |_, cx| {
            cx.new(|_| Screens {
                fixture,
                state: None,
                wizard: None,
            })
        })
        .expect("open the window");
    });
}
