//! Root application component.

use simili_react::{
    use_effect, AlignItems, AlignSelf, BorderStyle, Color, DivProps, FlexDirection, Length, Style,
    VChild, VNode, component, div,
};
use simili_redux::{use_dispatch, with_store, Store};

use crate::store::{reducer, Action, AppState, RANDOM_MESSAGES};

use super::channel_list::channel_list;
use super::input_area::input_area;
use super::message_panel::message_panel;
use super::participant_list::participant_list;

/// The root app component that provides the store and layouts the UI.
pub fn app(_props: &()) -> VNode {
    let store = Store::new(AppState::default(), reducer);

    with_store(store, component((), chat_layout))
}

/// The main chat layout with three columns.
fn chat_layout(_props: &()) -> VNode {
    let dispatch = use_dispatch::<AppState, Action>();

    // Background task to progressively add messages
    use_effect(
        {
            let dispatch = dispatch.clone();
            move |_cancellation| async move {
                let mut message_index = 0;
                loop {
                    // Wait 2-5 seconds between messages
                    let delay = 2000 + (message_index * 500) % 3000;
                    tokio::time::sleep(tokio::time::Duration::from_millis(delay as u64)).await;

                    // Pick a random message
                    let (sender, content) = RANDOM_MESSAGES[message_index % RANDOM_MESSAGES.len()];
                    dispatch(Action::AddMessage {
                        sender: sender.to_string(),
                        content: content.to_string(),
                    });

                    message_index += 1;
                }
            }
        },
        (),
    );

    div(
        DivProps {
            style: Style {
                flex_direction: FlexDirection::Column,
                width: Length::Percent(100.0),
                height: Length::Percent(100.0),
                background_color: Some(Color::hex(0x1a1a2e)),
                ..Default::default()
            },
            ..Default::default()
        },
        vec![
            // Header bar
            VChild::new(header()),
            // Main content area (channels | messages | participants)
            VChild::new(div(
                DivProps {
                    style: Style {
                        flex_direction: FlexDirection::Row,
                        flex_grow: 1.0,
                        flex_shrink: 1.0,
                        flex_basis: Length::Percent(0.0),
                        width: Length::Percent(100.0),
                        align_items: AlignItems::Stretch,
                        ..Default::default()
                    },
                    ..Default::default()
                },
                vec![
                    // Channel list (left sidebar)
                    VChild::new(component((), channel_list)),
                    // Messages panel (center)
                    VChild::new(component((), message_panel)),
                    // Participant list (right sidebar)
                    VChild::new(component((), participant_list)),
                ],
            )),
            // Input area (bottom)
            VChild::new(component((), input_area)),
        ],
    )
}

/// Header bar with app title and status.
fn header() -> VNode {
    div(
        DivProps {
            style: Style {
                flex_direction: FlexDirection::Row,
                flex_grow: 0.0,
                flex_shrink: 0.0,
                flex_basis: Length::Auto,
                justify_content: simili_react::JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                padding: simili_react::Edges::horizontal(Length::Px(1.0)),
                background_color: Some(Color::hex(0x16213e)),
                border: Some(BorderStyle::Single),
                border_color: Some(Color::hex(0x0f3460)),
                align_self: AlignSelf::Stretch,
                width: Length::Percent(100.0),
                height: Length::Px(3.0),
                ..Default::default()
            },
            ..Default::default()
        },
        vec![
            VChild::new(div(
                DivProps {
                    style: Style {
                        color: Some(Color::hex(0xe94560)),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                vec![VChild::new(simili_react::text("TerminoChat"))],
            )),
            VChild::new(div(
                DivProps {
                    style: Style {
                        color: Some(Color::hex(0x00ff88)),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                vec![VChild::new(simili_react::text("● Connected"))],
            )),
        ],
    )
}

