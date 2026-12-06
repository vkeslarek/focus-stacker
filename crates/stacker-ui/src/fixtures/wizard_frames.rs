//! The wizard's Frames step.

use super::shared::ViewParts;
use stacker_core::api::*;

/// Builder of the wizard's Frames step.
pub(super) struct FramesFixtures;

impl FramesFixtures {
    /// The Frames step with one group of each size in `group_sizes`; `error_group` is the
    /// index of a group left with a single frame on.
    pub(super) fn wizard(group_sizes: &[u32], error_group: Option<usize>) -> WizardView {
        let mut next = 1;
        let mut groups = Vec::new();
        for (index, &size) in group_sizes.iter().enumerate() {
            groups.push(Self::group(index, size, next, error_group == Some(index)));
            next += size;
        }
        let total: u32 = group_sizes.iter().sum();
        WizardView {
            title: "Focus stacking".into(),
            subtitle: format!(
                "{} · {} · 16-bit TIFF",
                if group_sizes.len() == 1 {
                    "1 group".to_owned()
                } else {
                    format!("{} groups", group_sizes.len())
                },
                ViewParts::frames_text(total as usize)
            ),
            steps: ViewParts::steps(1),
            step: WizardStep::Frames,
            minimized: false,
            header_action: HeaderAction::Close(ViewParts::action("Close", true)),
            body: WizardBody::Frames(FramesView {
                introduction: "Frames are in focus order, near to far, and all start on. Switch off any you already know are bad; outliers are also checked automatically after alignment.".into(),
                groups,
            }),
            footer: FooterView {
                message: Some(Self::message(error_group, total)),
                buttons: vec![ViewParts::footer_button(
                    FooterAction::Next,
                    "Next",
                    error_group.is_none(),
                    Emphasis::Primary,
                )],
            },
        }
    }

    /// The group at `index` of `size` frames numbered from `next`; `bad` leaves only its first frame on.
    fn group(index: usize, size: u32, next: u32, bad: bool) -> FrameGroupView {
        let title = format!("Group {}", index + 1);
        let cards = (next..next + size)
            .map(|number| FrameCardView {
                item: ItemId(number),
                index_label: format!("#{:02}", number - next + 1),
                name: ViewParts::file_name(number),
                on: !bad || number == next,
                broken: None,
                enabled: true,
                accessible_label: ViewParts::file_name(number),
            })
            .collect();
        FrameGroupView {
            group: GroupId(index as u32 + 1),
            title: title.clone(),
            summary: if bad {
                format!("{} · 1 on", ViewParts::frames_text(size as usize))
            } else {
                format!("{} · {size} on", ViewParts::frames_text(size as usize))
            },
            error: bad.then(|| format!("{title} needs at least 2 frames")),
            quick_actions: vec![
                ViewParts::action("All on", true),
                ViewParts::action("All off", true),
                ViewParts::action("Invert", true),
            ],
            frames: cards,
        }
    }

    /// The footer message: the blocked group, else how many frames will be stacked.
    fn message(error_group: Option<usize>, total: u32) -> MessageView {
        match error_group {
            Some(index) => MessageView {
                text: format!("Group {} needs at least 2 frames", index + 1),
                tone: Tone::Danger,
                kind: MessageKind::Error,
            },
            None => MessageView {
                text: format!(
                    "{} will be stacked.",
                    ViewParts::frames_text(total as usize)
                ),
                tone: Tone::Muted,
                kind: MessageKind::Information,
            },
        }
    }
}
