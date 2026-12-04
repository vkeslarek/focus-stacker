//! The Frames step: per group the analysis progress, then one row per frame
//! with its thumbnail, classification, the metric values that decided it and
//! an include switch (WIZ-01 AC 2-4, OUT-01).

use crate::bridge::CoreBridge;
use gpui_kit::component::progress::Progress;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, Entity, InteractiveElement, IntoElement, ObjectFit, ParentElement, RenderOnce,
    SharedString, StatefulInteractiveElement, Styled, StyledImage, TestSupportExt, Window, div,
    img, px,
};
use stacker_core::library::{GroupId, ItemState};
use stacker_core::outlier::classify::FrameClass;
use stacker_core::wizard::{AnalysisState, WizardFrame, WizardGroup};

/// Words for a class; the labels of the UI, the classes are the core's.
fn class_text(class: FrameClass) -> &'static str {
    match class {
        FrameClass::Included => "Included",
        FrameClass::Suspect => "Suspect",
        FrameClass::Excluded => "Excluded",
    }
}

/// What a frame row says: the class, then the deciding metric values (or the
/// decoder's message). Empty before the analysis is done.
pub fn frame_summary(frame: &WizardFrame) -> String {
    let Some(class) = frame.class else {
        return String::new();
    };
    let mut text = class_text(class).to_owned();
    if let Some(error) = &frame.decode_error {
        text.push_str(&format!(" - could not be decoded: {error}"));
    }
    if !frame.deciding.is_empty() {
        let metrics: Vec<String> = frame
            .deciding
            .iter()
            .map(|m| format!("{} {:.3}", m.metric.label(), m.value))
            .collect();
        text.push_str(" - ");
        text.push_str(&metrics.join(", "));
    }
    text
}

/// Id of the row of `item` in `group`.
pub fn frame_row_id(group: GroupId, index: usize) -> SharedString {
    format!("frame-{}-{index}", group.0).into()
}

/// Id of the include switch of the same row.
pub fn frame_toggle_id(group: GroupId, index: usize) -> SharedString {
    format!("frame-toggle-{}-{index}", group.0).into()
}

#[derive(IntoElement)]
pub struct FramesStep {
    bridge: Entity<CoreBridge>,
}

impl FramesStep {
    pub fn new(bridge: Entity<CoreBridge>) -> Self {
        FramesStep { bridge }
    }

    fn frame_row(
        &self,
        group: GroupId,
        index: usize,
        frame: &WizardFrame,
        cx: &mut App,
    ) -> AnyElement {
        let (name, picture) = {
            let item = self.bridge.read(cx).library().item(frame.item).cloned();
            let name: SharedString = item
                .as_ref()
                .map(|i| i.file_name.clone())
                .unwrap_or_default()
                .into();
            let picture = match item.as_ref().map(|i| &i.state) {
                Some(ItemState::Ready(thumb)) => {
                    let image = self
                        .bridge
                        .update(cx, |b, _| b.thumb_image(frame.item, thumb));
                    Some(img(image).object_fit(ObjectFit::Contain).size_full())
                }
                _ => None,
            };
            (name, picture)
        };
        let summary: SharedString = frame_summary(frame).into();
        let colour = match frame.class {
            Some(FrameClass::Excluded) => cx.theme().danger,
            Some(FrameClass::Suspect) => cx.theme().warning,
            _ => cx.theme().foreground,
        };
        let toggle = {
            let bridge = self.bridge.clone();
            let item = frame.item;
            move |on: &bool, _: &mut Window, cx: &mut App| {
                let on = *on;
                bridge.update(cx, |b, cx| b.toggle_frame(group, item, on, cx));
            }
        };
        h_flex()
            .id(frame_row_id(group, index))
            .test_support()
            .aria_label(summary.clone())
            .gap_3()
            .items_center()
            .p_2()
            .rounded_md()
            .border_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .w(px(72.))
                    .h(px(48.))
                    .rounded_sm()
                    .overflow_hidden()
                    .bg(cx.theme().muted)
                    .when_some(picture, |this, picture| this.child(picture)),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(div().text_sm().truncate().child(name))
                    .child(div().text_xs().text_color(colour).child(summary)),
            )
            .child(
                Switch::new(frame_toggle_id(group, index))
                    .checked(frame.included)
                    .on_click(toggle),
            )
            .into_any_element()
    }

    fn group_block(&self, group: &WizardGroup, cx: &mut App) -> AnyElement {
        let g = group.id.0;
        let name: SharedString = group.name.clone().into();
        let included = group.frames.iter().filter(|f| f.included).count();
        let status: SharedString = match &group.analysis {
            AnalysisState::Done => format!("{included} of {} frames on", group.frames.len()),
            AnalysisState::Failed(m) => format!("Analysis failed: {m}"),
            _ => "Analysing frames".to_owned(),
        }
        .into();
        let progress = match &group.analysis {
            AnalysisState::Pending => Some(0.0),
            AnalysisState::Running(f) => Some(*f),
            _ => None,
        };
        let rows: Vec<AnyElement> = if group.analysis == AnalysisState::Done {
            group
                .frames
                .iter()
                .enumerate()
                .map(|(i, f)| self.frame_row(group.id, i, f, cx))
                .collect()
        } else {
            Vec::new()
        };
        v_flex()
            .id(("wizard-group", g))
            .test_support()
            .aria_label(name.clone())
            .gap_2()
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .child(name),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(status),
                    ),
            )
            .when_some(progress, |this, fraction| {
                this.child(Progress::new(("analysis-progress", g)).value(fraction * 100.0))
            })
            .children(rows)
            .into_any_element()
    }
}

impl RenderOnce for FramesStep {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let groups: Vec<WizardGroup> = self
            .bridge
            .read(cx)
            .session()
            .wizard()
            .map(|w| w.groups().to_vec())
            .unwrap_or_default();
        v_flex()
            .id("frames-step")
            .test_support()
            .gap_5()
            .children(groups.iter().map(|g| self.group_block(g, cx)))
    }
}
