//! Example: Button that changes text on click.
//!
//! Run with: cargo run -p terminosaurus --example button_click

use simili_react::{
    BorderStyle, Color, DivProps, Edges, JustifyContent, Length, Style, VChild, VNode, component, div, text, use_callback, use_state
};
use terminosaurus::{EventLoop, EventLoopConfig, TerminalRenderer};

const MESSAGES: &[&str] = &[
    "Click me!",
    "Clicked once!",
    "Clicked twice!",
    "Keep going...",
    "You're persistent!",
    "Almost there...",
    "One more time!",
    "Okay, you win!",
];

fn app(_props: &()) -> VNode {
    let click_count
        = use_state(|| 0usize);

    let on_click = use_callback({
        let click_count = click_count.clone();
        move || click_count.update(|n| n + 1)
    }, ());

    let message_index
        = click_count.get().min(MESSAGES.len() - 1);
    let message
        = MESSAGES[message_index];

    div(
        DivProps {
            on_click: Some(on_click),
            style: Style {
                border: Some(BorderStyle::Rounded),
                border_color: Some(Color::hex(0x2980B9)),
                padding: Edges::horizontal(Length::Px(1.0)),
                justify_content: JustifyContent::Center,
                ..Default::default()
            },
            ..Default::default()
        },
        vec![
            VChild::new(text(message.to_string())),
        ],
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
