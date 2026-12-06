//! One fixture state in a window of a given size, for the running pictures.
//!
//! `cargo run -p stacker-ui --features fixtures --example screens -- --state
//! WizardFrames --size 1440x900 --theme dark`. `--state` is an artboard name
//! (see `Artboard::name`), `--size` defaults to the artboard's canvas size,
//! `--theme` to the artboard's theme.

use gpui_kit::{
    AppContext as _, Bounds, Context, Entity, IntoElement, ParentElement as _, Point, Render,
    Styled as _, Window, WindowBounds, WindowOptions, div, point, px, size,
};
use stacker_core::api::{GroupId, ThemeChoice};
use stacker_ui::application::ApplicationShell;
use stacker_ui::dispatch::{Dispatch, Images};
use stacker_ui::fixtures::{Artboard, Fixture};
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
        let fixture = self.fixture.clone();
        let state = match &self.state {
            Some(state) => state.clone(),
            None => {
                let state =
                    BrowserState::new(&fixture.browser.status, dispatch.clone(), window, cx);
                self.state = Some(state.clone());
                state
            }
        };
        let drag = fixture.drag.clone().map(|preview| DragState {
            preview,
            group: GroupId(2),
            position: point(px(600.0), px(300.0)),
        });
        let screen = BrowserScreen::new(&fixture.browser, &state, images.clone(), dispatch.clone())
            .batch_bar(fixture.batch_bar.as_ref())
            .drag(drag.as_ref());
        let mut root = div().relative().size_full().child(screen);
        if let Some(view) = fixture.wizard.as_ref().filter(|wizard| !wizard.minimized) {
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
        if let Some(asked) = &fixture.confirmation {
            root = root.child(ConfirmDialog::new(asked, dispatch));
        }
        root
    }
}

/// The command line of the example.
struct Arguments;

impl Arguments {
    /// The value after `flag`.
    fn flag(flag: &str) -> Option<String> {
        let arguments: Vec<String> = std::env::args().collect();
        arguments
            .iter()
            .position(|argument| argument == flag)
            .and_then(|position| arguments.get(position + 1).cloned())
    }

    /// Prints `why` and the usage, then exits with status 2.
    fn usage(why: &str) -> ! {
        let names: Vec<_> = Artboard::ALL
            .iter()
            .map(|artboard| artboard.name())
            .collect();
        eprintln!(
            "{why}\nusage: screens --state <{}> [--size WxH] [--theme dark|light]",
            names.join("|")
        );
        std::process::exit(2)
    }
}

/// Opens one fixture artboard in a window and renders it, as the flags `--state`, `--size` and
/// `--theme` say.
fn main() {
    let artboard = Arguments::flag("--state")
        .map(|name| {
            Artboard::from_name(&name)
                .unwrap_or_else(|| Arguments::usage(&format!("unknown state {name}")))
        })
        .unwrap_or_else(|| Arguments::usage("--state is required"));
    let (width, height) = match Arguments::flag("--size") {
        Some(text) => text
            .split_once('x')
            .and_then(|(width, height)| {
                Some((width.parse::<u32>().ok()?, height.parse::<u32>().ok()?))
            })
            .unwrap_or_else(|| Arguments::usage(&format!("bad size {text}"))),
        None => artboard.size(),
    };
    let fixture = artboard.fixture();
    let theme = match Arguments::flag("--theme").as_deref() {
        Some("dark") => ThemeChoice::Dark,
        Some("light") => ThemeChoice::Light,
        Some(other) => Arguments::usage(&format!("bad theme {other}")),
        None => fixture.theme,
    };
    gpui_kit::application().run(move |cx| {
        ApplicationShell::install(cx);
        ApplicationShell::apply_theme(theme, cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Point::default(),
                size: size(px(width as f32), px(height as f32)),
            })),
            ..stacker_ui::ApplicationWindow::options()
        };
        let opened = gpui_kit::open_window(options, cx, move |_, cx| {
            cx.new(|_| Screens {
                fixture,
                state: None,
                wizard: None,
            })
        });
        if let Err(error) = opened {
            eprintln!("cannot open the screens window: {error}");
            cx.quit();
        }
    });
}
