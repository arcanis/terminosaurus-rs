//! Example: A live clock display.
//!
//! Run with: cargo run -p terminosaurus --example clock

use std::time::Duration;

use chrono::Local;
use simili_react::{
    BorderStyle, Color, DivProps, Edges, Length, Style, VChild, VNode, component, div, text, use_effect, use_sync_state
};
use terminosaurus::{EventLoop, EventLoopConfig, TerminalRenderer};

fn app(_props: &()) -> VNode {
    let time
        = use_sync_state(|| Local::now().format("%H:%M:%S").to_string());

    use_effect({
        let time = time.clone();

        move |token| async move {
            while !token.is_cancelled() {
                tokio::time::sleep(Duration::from_secs(1)).await;
                time.set(Local::now().format("%H:%M:%S").to_string());
            }
        }
    }, ());

    div(
        DivProps {
            style: Style {
                border: Some(BorderStyle::Heavy),
                border_color: Some(Color::hex(0xE74C3C)),
                padding: Edges::horizontal(Length::Px(1.0)),
                ..Default::default()
            },
            ..Default::default()
        },
        vec![VChild::new(text(time.get().to_string()))],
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

