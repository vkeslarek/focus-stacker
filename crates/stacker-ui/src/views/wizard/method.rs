//! The Method step: transform mode, fusion method and the parameters of the
//! selected method, bound to the wizard's `StackSettings` (WIZ-01 AC 5-6).
//! The ranges and defaults are the core's; the controls only edit a copy of
//! the settings and hand it back.

use crate::bridge::CoreBridge;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::slider::{Slider, SliderEvent, SliderState};
use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement,
    Render, SharedString, StatefulInteractiveElement, Styled, TestSupportExt, Window, div, px,
};
use stacker_core::align::model::TransformMode;
use stacker_core::stack::settings::{DepthMapParams, MethodChoice, PyramidParams, StackSettings};
use stacker_core::wizard::Wizard;

fn transform_text(mode: TransformMode) -> (&'static str, &'static str, &'static str) {
    // (element id, label, one-line hint)
    match mode {
        TransformMode::Auto => (
            "transform-auto",
            "Auto",
            "Picks the simplest model that fits each pair",
        ),
        TransformMode::Reposition => (
            "transform-reposition",
            "Reposition",
            "Moves frames only, no scaling",
        ),
        TransformMode::ScaleTranslation => (
            "transform-scale-translation",
            "Scale + translation",
            "Shift and focus breathing",
        ),
        TransformMode::Similarity => (
            "transform-similarity",
            "Similarity",
            "Shift, scale and rotation",
        ),
        TransformMode::Perspective => (
            "transform-perspective",
            "Perspective",
            "Full perspective, for handheld sequences",
        ),
    }
}

fn method_text(method: MethodChoice) -> (&'static str, &'static str, &'static str) {
    match method {
        MethodChoice::DepthMap => (
            "method-depth-map",
            "Depth map",
            "Picks the sharpest frame per pixel, smoothed; best for smooth surfaces",
        ),
        MethodChoice::Pyramid => (
            "method-pyramid",
            "Pyramid",
            "Blends the sharpest detail of every frame; best for fine, busy detail",
        ),
    }
}

// SPEC_DEVIATION: transform mode, fusion method and activity window are rows of
// selectable buttons, not gpui-component `Select` dropdowns (T69 "Reuses").
// Reason: with 5, 2 and 3 options a visible row needs one click instead of two,
// and the selection is directly observable by the headless tests; `Slider` is
// used for the continuous parameters as the task says.
/// A button in a row of exclusive choices. The wrapper `id` reports the label
/// and whether the choice is selected.
fn choice(
    id: &'static str,
    label: &'static str,
    selected: bool,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .test_support()
        .aria_label(label)
        .aria_selected(selected)
        .child(
            Button::new(SharedString::from(format!("{id}-button")))
                .label(label)
                .when(selected, |b| b.primary())
                .when(!selected, |b| b.secondary())
                .on_click(move |_, window, cx| on_click(window, cx)),
        )
        .into_any_element()
}

/// A labelled parameter: the wrapper `id` reports the label and the value.
fn param(id: &'static str, label: &'static str, value: String, control: AnyElement) -> AnyElement {
    let value: SharedString = value.into();
    v_flex()
        .id(id)
        .test_support()
        .aria_label(label)
        .aria_value(value.clone())
        .gap_1()
        .child(
            h_flex()
                .justify_between()
                .child(div().text_sm().child(label))
                .child(
                    div()
                        .text_sm()
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .child(value),
                ),
        )
        .child(control)
        .into_any_element()
}

pub struct MethodStep {
    bridge: Entity<CoreBridge>,
    radius: Entity<SliderState>,
    transition: Entity<SliderState>,
    levels: Entity<SliderState>,
}

impl MethodStep {
    pub fn new(bridge: Entity<CoreBridge>, cx: &mut Context<Self>) -> Self {
        cx.observe(&bridge, |_, _, cx| cx.notify()).detach();
        let settings = settings_of(&bridge, cx);
        let radius = cx.new(|_| {
            SliderState::new()
                .min(*DepthMapParams::RADIUS_RANGE.start() as f32)
                .max(*DepthMapParams::RADIUS_RANGE.end() as f32)
                .step(1.0)
                .default_value(settings.depth_map.smoothing_radius as f32)
        });
        let transition = cx.new(|_| {
            SliderState::new()
                .min(*DepthMapParams::TRANSITION_RANGE.start())
                .max(*DepthMapParams::TRANSITION_RANGE.end())
                .step(0.1)
                .default_value(settings.depth_map.transition_width)
        });
        let levels = cx.new(|_| {
            SliderState::new()
                .min(*PyramidParams::LEVELS_RANGE.start() as f32)
                .max(*PyramidParams::LEVELS_RANGE.end() as f32)
                .step(1.0)
                .default_value(settings.pyramid.levels as f32)
        });
        cx.subscribe(&radius, |this, _, e: &SliderEvent, cx| {
            if let SliderEvent::Change(v) = e {
                let r = v.start().round() as u32;
                this.edit(cx, |s| s.depth_map.smoothing_radius = r);
            }
        })
        .detach();
        cx.subscribe(&transition, |this, _, e: &SliderEvent, cx| {
            if let SliderEvent::Change(v) = e {
                let w = (v.start() * 10.0).round() / 10.0;
                this.edit(cx, |s| s.depth_map.transition_width = w);
            }
        })
        .detach();
        cx.subscribe(&levels, |this, _, e: &SliderEvent, cx| {
            if let SliderEvent::Change(v) = e {
                let n = v.start().round() as u32;
                this.edit(cx, |s| s.pyramid.levels = n);
            }
        })
        .detach();
        MethodStep {
            bridge,
            radius,
            transition,
            levels,
        }
    }

    /// Hands an edited copy of the settings back to the wizard.
    fn edit(&self, cx: &mut Context<Self>, f: impl FnOnce(&mut StackSettings)) {
        let mut settings = settings_of(&self.bridge, cx);
        f(&mut settings);
        self.bridge.update(cx, |b, cx| b.set_settings(settings, cx));
    }

    fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.edit(cx, StackSettings::reset_method_params);
        let defaults = settings_of(&self.bridge, cx);
        self.radius.update(cx, |s, cx| {
            s.set_value(defaults.depth_map.smoothing_radius as f32, window, cx)
        });
        self.transition.update(cx, |s, cx| {
            s.set_value(defaults.depth_map.transition_width, window, cx)
        });
        self.levels.update(cx, |s, cx| {
            s.set_value(defaults.pyramid.levels as f32, window, cx)
        });
    }
}

fn settings_of(bridge: &Entity<CoreBridge>, cx: &App) -> StackSettings {
    bridge
        .read(cx)
        .session()
        .wizard()
        .map(|w| *w.settings())
        .unwrap_or_default()
}

/// The slider in its own element, so a test can reach the track.
fn slider(id: &'static str, state: &Entity<SliderState>, label: &'static str) -> AnyElement {
    div()
        .id(id)
        .test_support()
        .w_full()
        .child(Slider::new(state).accessibility_label(label))
        .into_any_element()
}

impl Render for MethodStep {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _ = window;
        let settings = settings_of(&self.bridge, cx);
        let this = cx.entity();

        let modes = Wizard::TRANSFORM_MODES.iter().map(|&mode| {
            let (id, label, _) = transform_text(mode);
            let this = this.clone();
            choice(id, label, settings.transform == mode, move |_, cx| {
                this.update(cx, |t, cx| t.edit(cx, |s| s.transform = mode));
            })
        });
        let hint = transform_text(settings.transform).2;
        let methods = Wizard::METHODS.iter().map(|&method| {
            let (id, label, _) = method_text(method);
            let this = this.clone();
            choice(id, label, settings.method == method, move |_, cx| {
                this.update(cx, |t, cx| t.edit(cx, |s| s.method = method));
            })
        });
        let method_hint = method_text(settings.method).2;

        let params: Vec<AnyElement> = match settings.method {
            MethodChoice::DepthMap => vec![
                param(
                    "param-smoothing-radius",
                    "Smoothing radius",
                    format!("{} px", settings.depth_map.smoothing_radius),
                    slider("slider-smoothing-radius", &self.radius, "Smoothing radius"),
                ),
                param(
                    "param-transition-width",
                    "Transition width",
                    format!("{:.1} frames", settings.depth_map.transition_width),
                    slider(
                        "slider-transition-width",
                        &self.transition,
                        "Transition width",
                    ),
                ),
            ],
            MethodChoice::Pyramid => {
                let windows = PyramidParams::ACTIVITY_WINDOWS.iter().map(|&n| {
                    let this = this.clone();
                    let (id, label): (&'static str, &'static str) = match n {
                        3 => ("activity-window-3", "3 px"),
                        5 => ("activity-window-5", "5 px"),
                        _ => ("activity-window-7", "7 px"),
                    };
                    choice(
                        id,
                        label,
                        settings.pyramid.activity_window == n,
                        move |_, cx| {
                            this.update(cx, |t, cx| t.edit(cx, |s| s.pyramid.activity_window = n));
                        },
                    )
                });
                vec![
                    param(
                        "param-pyramid-levels",
                        "Pyramid levels",
                        settings.pyramid.levels.to_string(),
                        slider("slider-pyramid-levels", &self.levels, "Pyramid levels"),
                    ),
                    param(
                        "param-activity-window",
                        "Activity window",
                        format!("{} px", settings.pyramid.activity_window),
                        h_flex().gap_2().children(windows).into_any_element(),
                    ),
                ]
            }
        };

        let section = |title: &'static str| {
            div()
                .text_xs()
                .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                .text_color(cx.theme().muted_foreground)
                .child(title.to_uppercase())
        };
        let muted = cx.theme().muted_foreground;
        v_flex()
            .id("method-step")
            .test_support()
            .gap_5()
            .child(
                v_flex()
                    .gap_2()
                    .child(section("Alignment"))
                    .child(h_flex().flex_wrap().gap_2().children(modes))
                    .child(div().text_sm().text_color(muted).child(hint)),
            )
            .child(
                v_flex()
                    .gap_2()
                    .child(section("Fusion method"))
                    .child(h_flex().gap_2().children(methods))
                    .child(div().text_sm().text_color(muted).child(method_hint)),
            )
            .child(
                v_flex()
                    .gap_3()
                    .child(
                        h_flex()
                            .items_center()
                            .justify_between()
                            .child(section("Parameters"))
                            .child(
                                Button::new("method-reset")
                                    .label("Reset to defaults")
                                    .ghost()
                                    .on_click(
                                        cx.listener(|this, _, window, cx| this.reset(window, cx)),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .max_w(px(420.))
                            .child(v_flex().gap_4().children(params)),
                    ),
            )
    }
}
