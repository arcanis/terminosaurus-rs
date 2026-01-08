//! Channel list sidebar component.

use simili_react::{
    AlignSelf, BorderStyle, Callback, Color, DivProps, FlexDirection, Length, MouseEvent, Style,
    VChild, VNode, component, div, text, use_state,
};
use simili_redux::{use_dispatch, use_selector};

use crate::store::{Action, AppState, Channel};

/// Channel list sidebar showing available channels.
pub fn channel_list(_props: &()) -> VNode {
    let channels = use_selector::<AppState, Action, _, _>(|state| state.channels.clone());
    let selected = use_selector::<AppState, Action, _, _>(|state| state.selected_channel);

    div(
        DivProps {
            style: Style {
                flex_direction: FlexDirection::Column,
                width: Length::Px(20.0),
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
                vec![VChild::new(text("CHANNELS"))],
            )),
            // Channel items
            VChild::new(div(
                DivProps {
                    style: Style {
                        flex_direction: FlexDirection::Column,
                        flex_grow: 1.0,
                        ..Default::default()
                    },
                    ..Default::default()
                },
                channels
                    .iter()
                    .enumerate()
                    .map(|(index, channel)| {
                        VChild::new(component(
                            ChannelItemProps {
                                channel: channel.clone(),
                                index,
                                is_selected: index == selected,
                            },
                            channel_item,
                        ))
                    })
                    .collect(),
            )),
        ],
    )
}

#[derive(Clone)]
struct ChannelItemProps {
    channel: Channel,
    index: usize,
    is_selected: bool,
}

/// A single channel item in the list.
fn channel_item(props: &ChannelItemProps) -> VNode {
    let dispatch = use_dispatch::<AppState, Action>();
    let hovered = use_state(|| false);

    let index = props.index;
    let on_click = {
        let dispatch = dispatch.clone();
        Callback::<MouseEvent>::new(move |_: &MouseEvent| {
            dispatch(Action::SelectChannel(index))
        })
    };

    let on_enter = {
        let hovered = hovered.clone();
        Callback::<MouseEvent>::new(move |_: &MouseEvent| {
            hovered.set(true)
        })
    };

    let on_leave = {
        let hovered = hovered.clone();
        Callback::<MouseEvent>::new(move |_: &MouseEvent| {
            hovered.set(false)
        })
    };

    let bg_color = if props.is_selected {
        Some(Color::hex(0x0f3460))
    } else if hovered.get() {
        Some(Color::hex(0x1a1a3e))
    } else {
        None
    };

    let text_color = if props.is_selected {
        Color::hex(0x00ff88)
    } else {
        Color::hex(0xcccccc)
    };

    // Format channel name with unread count
    let display = if props.channel.unread > 0 {
        format!("{} ({})", props.channel.name, props.channel.unread)
    } else {
        props.channel.name.clone()
    };

    div(
        DivProps {
            style: Style {
                padding: simili_react::Edges::horizontal(Length::Px(1.0)),
                background_color: bg_color,
                color: Some(text_color),
                ..Default::default()
            },
            on_click: Some(on_click),
            on_mouse_enter: Some(on_enter),
            on_mouse_leave: Some(on_leave),
            ..Default::default()
        },
        vec![VChild::new(text(display))],
    )
}

