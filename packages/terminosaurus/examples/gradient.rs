//! Example: 2D RGB gradient using custom render_fn.
//!
//! Demonstrates the render_fn callback for custom rendering with per-character colors.
//! The gradient automatically fills the entire terminal using the content box dimensions.
//!
//! Run with: cargo run -p terminosaurus --example gradient

use simili_react::{
    component, div, Color, DivProps, Length, RenderChar,
    RenderFn, Style, VNode,
};
use terminosaurus::{EventLoop, EventLoopConfig, TerminalRenderer};

fn app(_props: &()) -> VNode {
    // Create a render function that generates a 2D color gradient
    // Uses content_width and content_height to properly scale the gradient
    let gradient_render = RenderFn::new(|row, _column, count, content_width, content_height| {
        (0..count)
            .map(|col| {
                // Normalize row and column to 0.0-1.0 range using actual content box size
                let x_ratio = col as f32 / content_width.max(1) as f32;
                let y_ratio = row as f32 / content_height.max(1) as f32;

                // Create a smooth gradient:
                // - Red increases from left to right
                // - Green increases from top to bottom
                // - Blue is based on diagonal (creates a nice effect)
                let r = (x_ratio * 255.0) as u8;
                let g = (y_ratio * 255.0) as u8;
                let b = (((x_ratio + y_ratio) / 2.0) * 200.0 + 55.0) as u8;

                // Use a space with background color for solid color blocks
                RenderChar::new(' ').with_bg(Color::rgb(r, g, b))
            })
            .collect()
    });

    div(
        DivProps {
            style: Style {
                width: Length::Percent(100.0),
                height: Length::Percent(100.0),
                ..Default::default()
            },
            render_fn: Some(gradient_render),
            ..Default::default()
        },
        vec![],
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
