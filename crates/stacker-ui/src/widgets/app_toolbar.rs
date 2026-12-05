//! `AppToolbar`: Up, the path, Open folder…, Group Automatically with its
//! progress, Focus stacking with its badge, and Preferences (SCRB-01, Browser
//! AC 24, 27).

use crate::dispatch::Dispatch;
use gpui_kit::{
    App, AppContext as _, IntoElement, ParentElement as _, PathPromptOptions, RenderOnce,
    Styled as _, Window, div, px,
};
use stacker_core::api::{Command, GroupButtonView, ToolbarView};
use std::rc::Rc;
use ui_kit::theme::ActiveTokens as _;
use ui_kit::{Breadcrumb, Button, ButtonVariant, Divider, Icon, IconButton, IconName, Toolbar};

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

/// Asks for a folder and dispatches `OpenFolder` with the one chosen. A
/// cancelled picker changes nothing.
pub fn pick_folder(dispatch: Dispatch, window: &mut Window, cx: &mut App) {
    let chosen = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: Some("Open folder".into()),
    });
    let handle = window.window_handle();
    cx.spawn(async move |cx| {
        if let Ok(Ok(Some(paths))) = chosen.await
            && let Some(dir) = paths.into_iter().next()
        {
            let _ = cx.update_window(handle, |_, window, cx| {
                dispatch(Command::OpenFolder(dir), window, cx);
            });
        }
    })
    .detach();
}

/// The top bar of the browser.
///
/// IDs: `toolbar`, `up`, `path` (crumbs `(path, "crumb-i")`), `open-folder`,
/// `group-automatically`, `focus-stacking`, `preferences`.
#[derive(IntoElement)]
pub struct AppToolbar {
    view: ToolbarView,
    dispatch: Dispatch,
    on_preferences: Option<Handler>,
}

impl AppToolbar {
    /// A toolbar over `view`.
    pub fn new(view: &ToolbarView, dispatch: Dispatch) -> Self {
        Self {
            view: view.clone(),
            dispatch,
            on_preferences: None,
        }
    }

    /// Calls `handler` when the user presses Preferences (the screen owns the dialog).
    pub fn on_preferences(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_preferences = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for AppToolbar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = cx.tokens().palette;
        let view = self.view;
        let dispatch = self.dispatch;

        let logo = div()
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .size(px(32.0))
            .rounded(px(9.0))
            .bg(p.accent_fill)
            .child(Icon::new(IconName::Layers).color(p.on_fill));

        let up = {
            let dispatch = dispatch.clone();
            IconButton::new("up", IconName::ArrowUp, view.up.label.clone())
                .disabled(!view.up.enabled)
                .on_click(move |_, window, cx| dispatch(Command::OpenParent, window, cx))
        };

        let paths: Vec<_> = view.crumbs.iter().map(|c| c.path.clone()).collect();
        let crumbs = {
            let dispatch = dispatch.clone();
            Breadcrumb::new("path", view.crumbs.iter().map(|c| c.label.clone())).on_navigate(
                move |i, window, cx| {
                    if let Some(path) = paths.get(i) {
                        dispatch(Command::OpenFolder(path.clone()), window, cx);
                    }
                },
            )
        };

        let open_folder = {
            let dispatch = dispatch.clone();
            Button::new("open-folder", view.open_folder_label.clone())
                .icon(IconName::Folder)
                .on_click(move |_, window, cx| pick_folder(dispatch.clone(), window, cx))
        };

        let group = {
            let dispatch = dispatch.clone();
            match &view.group_button {
                GroupButtonView::Idle { label, emphasized } => {
                    Button::new("group-automatically", label.clone())
                        .icon(IconName::GridAuto)
                        .variant(if *emphasized {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Secondary
                        })
                        .on_click(move |_, window, cx| {
                            dispatch(Command::GroupAutomatically, window, cx)
                        })
                }
                GroupButtonView::Running {
                    label,
                    value_text,
                    fraction,
                } => Button::new("group-automatically", format!("{label} {value_text}"))
                    .icon(IconName::Arc)
                    .progress(*fraction)
                    .disabled(true),
            }
        };

        let stack = view.stack_action.as_ref().map(|action| {
            let dispatch = dispatch.clone();
            Button::new("focus-stacking", action.label.clone())
                .icon(IconName::Layers)
                .variant(ButtonVariant::Primary)
                .badge(action.count)
                .on_click(move |_, window, cx| dispatch(Command::OpenWizard, window, cx))
        });

        let on_preferences = self.on_preferences;
        let preferences = IconButton::new(
            "preferences",
            IconName::Sliders,
            view.preferences_label.clone(),
        )
        .on_click(move |_, window, cx| {
            if let Some(handler) = &on_preferences {
                handler(window, cx);
            }
        });

        let mut bar = Toolbar::new("toolbar")
            .leading(logo)
            .leading(Divider::vertical())
            .leading(up)
            .center(crumbs)
            .trailing(open_folder)
            .trailing(group);
        if let Some(stack) = stack {
            bar = bar.trailing(stack);
        }
        bar.trailing(Divider::vertical()).trailing(preferences)
    }
}
