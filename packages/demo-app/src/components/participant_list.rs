//! Participant list sidebar component.

use simili_react::{
    div, text, AlignSelf, BorderStyle, Color, DivProps, FlexDirection, Length, Style, VChild, VNode,
};
use simili_redux::use_selector;

use crate::store::{Action, AppState};

/// Participant list sidebar showing users in the current channel.
pub fn participant_list(_props: &()) -> VNode {
    let participants = use_selector::<AppState, Action, _, _>(|state| state.participants.clone());

    div(
        DivProps {
            style: Style {
                flex_direction: FlexDirection::Column,
                width: Length::Px(18.0),
                align_self: AlignSelf::Stretch,
                background_color: Some(Color::hex(0x16213e)),
                border: Some(BorderStyle::Single),
                border_color: Some(Color::hex(0x0f3460)),
                ..Default::default()
            },
            ..Default::default()
        },
        vec![
            // Section header
            VChild::new(div(
                DivProps {
                    style: Style {
                        padding: simili_react::Edges::all(Length::Px(1.0)),
                        color: Some(Color::hex(0x888888)),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                vec![VChild::new(text(format!("USERS ({})", participants.len())))],
            )),
            // Participant items
            VChild::new(div(
                DivProps {
                    style: Style {
                        flex_direction: FlexDirection::Column,
                        flex_grow: 1.0,
                        padding: simili_react::Edges::horizontal(Length::Px(1.0)),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                participants
                    .iter()
                    .map(|participant| {
                        // Determine prefix based on status
                        let prefix = if participant.is_op {
                            "@"
                        } else if participant.is_voice {
                            "+"
                        } else {
                            " "
                        };

                        // Color based on status
                        let color = if participant.is_op {
                            Color::hex(0xe94560) // Red for ops
                        } else if participant.is_voice {
                            Color::hex(0x00ff88) // Green for voice
                        } else {
                            Color::hex(0xaaaaaa) // Gray for regular
                        };

                        VChild::new(div(
                            DivProps {
                                style: Style {
                                    color: Some(color),
                                    ..Default::default()
                                },
                                ..Default::default()
                            },
                            vec![VChild::new(text(format!("{}{}", prefix, participant.name)))],
                        ))
                    })
                    .collect(),
            )),
        ],
    )
}

