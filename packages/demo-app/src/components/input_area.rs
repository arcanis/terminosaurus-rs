//! Input area component with placeholder and submit button.

use simili_react::{
    BackgroundClip, BorderStyle, Callback, Color, DivProps, FlexDirection, Length, MouseEvent,
    Style, VChild, VNode, div, text, use_state,
};
use simili_redux::use_dispatch;

use crate::store::{Action, AppState};

/// Input area at the bottom of the chat.
pub fn input_area(_props: &()) -> VNode {
    let dispatch = use_dispatch::<AppState, Action>();
    let button_hovered = use_state(|| false);

    let on_send = {
        let dispatch = dispatch.clone();
        Callback::<MouseEvent>::new(move |_: &MouseEvent| {
            dispatch(Action::SendMessage)
        })
    };

    let on_enter = {
        let button_hovered = button_hovered.clone();
        Callback::<MouseEvent>::new(move |_: &MouseEvent| {
            button_hovered.set(true)
        })
    };

    let on_leave = {
        let button_hovered = button_hovered.clone();
        Callback::<MouseEvent>::new(move |_: &MouseEvent| {
            button_hovered.set(false)
        })
    };

    div(
        DivProps {
            style: Style {
                flex_direction: FlexDirection::Row,
                flex_grow: 0.0,
                flex_shrink: 0.0,
                flex_basis: Length::Auto,
                align_items: simili_react::AlignItems::Stretch,
                background_color: Some(Color::hex(0x16213e)),
                ..Default::default()
            },
            ..Default::default()
        },
        vec![
            // Input placeholder (since we don't have editable input yet)
            VChild::new(div(
                DivProps {
                    style: Style {
                        flex_grow: 1.0,
                        background_color: Some(Color::hex(0x1a1a2e)),
                        border: Some(BorderStyle::Single),
                        border_color: Some(Color::hex(0x0f3460)),
                        color: Some(Color::hex(0x666666)),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                vec![VChild::new(text("Type a message... (input not yet implemented)"))],
            )),
            // Send button
            VChild::new(send_button(
                on_send,
                button_hovered.get(),
                on_enter,
                on_leave,
            )),
        ],
    )
}

/// Send button component.
fn send_button(
    on_click: Callback<MouseEvent>,
    is_hovered: bool,
    on_mouse_enter: Callback<MouseEvent>,
    on_mouse_leave: Callback<MouseEvent>,
) -> VNode {
    let bg_color = if is_hovered {
        Color::hex(0x00cc6a) // Brighter green on hover
    } else {
        Color::hex(0x00ff88) // Normal green
    };

    let border_style = if is_hovered {
        BorderStyle::Double
    } else {
        BorderStyle::Single
    };

    div(
        DivProps {
            style: Style {
                flex_grow: 0.0,
                flex_shrink: 0.0,
                flex_basis: Length::Auto,
                background_clip: BackgroundClip::PaddingBox,
                color: Some(bg_color),
                border: Some(border_style),
                border_color: Some(bg_color),
                padding: simili_react::Edges::horizontal(Length::Px(1.0)),
                ..Default::default()
            },
            on_click: Some(on_click),
            on_mouse_enter: Some(on_mouse_enter),
            on_mouse_leave: Some(on_mouse_leave),
            ..Default::default()
        },
        vec![VChild::new(text(" Send "))],
    )
}
