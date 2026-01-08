//! Example: Button that changes text color on hover.
//!
//! Run with: cargo run -p terminosaurus --example button_hover

use simili_react::{
    BorderStyle, Callback, Color, DivProps, Edges, JustifyContent, Length, MouseEvent, Style, VChild, VNode, component, div, text, use_state
};
use terminosaurus::{EventLoop, EventLoopConfig, TerminalRenderer};

fn app(_props: &()) -> VNode {
    let is_hovered
        = use_state(|| false);

    let on_enter = {
        let is_hovered = is_hovered.clone();
        Callback::<MouseEvent>::new(move |_| is_hovered.set(true))
    };

    let on_leave = {
        let is_hovered = is_hovered.clone();
        Callback::<MouseEvent>::new(move |_| is_hovered.set(false))
    };

    // Colors change based on hover state
    let (border_color, label) = if is_hovered.get() {
        (Color::hex(0xE67E22), "Hovering!")
    } else {
        (Color::hex(0x8E44AD), "Hover over me")
    };

    div(
        DivProps {
            on_mouse_enter: Some(on_enter),
            on_mouse_leave: Some(on_leave),
            style: Style {
                border: Some(BorderStyle::Rounded),
                border_color: Some(border_color),
                padding: Edges::horizontal(Length::Px(1.0)),
                justify_content: JustifyContent::Center,
                ..Default::default()
            },
            ..Default::default()
        },
        vec![VChild::new(text(label.to_string()))],
    )
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let mut reactive_app
        = simili_react::App::new(0);
    let mut renderer
        = TerminalRenderer::new();
    let mut event_loop
        = EventLoop::new(EventLoopConfig::default());

    let root
        = component((), app);

    event_loop.run(&mut reactive_app, &mut renderer, root).await
}

