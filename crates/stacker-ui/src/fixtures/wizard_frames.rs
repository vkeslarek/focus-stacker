//! The wizard's Frames step.

use super::shared::{act, button, file, frames_text, steps};
use stacker_core::api::*;

pub(super) fn wizard_frames(group_sizes: &[u32], error_group: Option<usize>) -> WizardView {
    let mut next = 1;
    let mut groups = Vec::new();
    for (i, &n) in group_sizes.iter().enumerate() {
        let title = format!("Group {}", i + 1);
        let bad = error_group == Some(i);
        let cards = (next..next + n)
            .map(|k| FrameCardView {
                item: ItemId(k),
                index_label: format!("#{:02}", k - next + 1),
                name: file(k),
                on: !bad || k == next,
                broken: None,
                enabled: true,
                accessible_label: file(k),
            })
            .collect();
        groups.push(FrameGroupView {
            group: GroupId(i as u32 + 1),
            title: title.clone(),
            summary: if bad {
                format!("{} · 1 on", frames_text(n as usize))
            } else {
                format!("{} · {n} on", frames_text(n as usize))
            },
            error: bad.then(|| format!("{title} needs at least 2 frames")),
            quick_actions: vec![
                act("All on", true),
                act("All off", true),
                act("Invert", true),
            ],
            frames: cards,
        });
        next += n;
    }
    let total: u32 = group_sizes.iter().sum();
    let message = match error_group {
        Some(i) => MessageView {
            text: format!("Group {} needs at least 2 frames", i + 1),
            tone: Tone::Danger,
            kind: MessageKind::Error,
        },
        None => MessageView {
            text: format!("{} will be stacked.", frames_text(total as usize)),
            tone: Tone::Muted,
            kind: MessageKind::Info,
        },
    };
    WizardView {
        title: "Focus stacking".into(),
        subtitle: format!(
            "{} · {} · 16-bit TIFF",
            if group_sizes.len() == 1 {
                "1 group".to_owned()
            } else {
                format!("{} groups", group_sizes.len())
            },
            frames_text(total as usize)
        ),
        steps: steps(1),
        step: WizardStep::Frames,
        minimized: false,
        header_action: HeaderAction::Close(act("Close", true)),
        body: WizardBody::Frames(FramesView {
            intro: "Frames are in focus order, near to far, and all start on. Switch off any you already know are bad; outliers are also checked automatically after alignment.".into(),
            groups,
        }),
        footer: FooterView {
            message: Some(message),
            buttons: vec![
                button(FooterAction::Next, "Next", error_group.is_none(), Emphasis::Primary),
            ],
        },
    }
}
