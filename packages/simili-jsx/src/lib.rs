//! JSX-like macros for simili-react.
//!
//! This crate provides ergonomic macros for building UI components:
//!
//! - `t!{expr}` - Creates a text node
//! - `c!{div prop=value { children }}` - Creates a component with props
//! - `div!{prop=value { children }}` - Shorthand for `c!{div ...}`
//!
//! # Value Shortcuts
//!
//! For Length properties, you can use shorthand syntax:
//! - `10` → `Length::Px(10.0)`
//! - `10 %` → `Length::Percent(10.0)`
//!
//! For Color properties:
//! - `#0xRRGGBB` → `Color::hex(0xRRGGBB)`
//!
//! # Example
//!
//! ```ignore
//! use simili_jsx::{div, t, c};
//!
//! div!{
//!     on_click={Some(on_click)}
//!     border={BorderStyle::Rounded}
//!     padding_left={1}
//!     padding_right={2}
//!     width={50 %}
//!     border_color={#0x2980B9}
//!     {
//!         t!{"Hello"}
//!         t!{"World"}
//!     }
//! }
//! ```

pub use simili_react;

/// Creates a text VNode.
///
/// # Examples
///
/// ```ignore
/// // String literal
/// t!{"Hello, World!"}
///
/// // Expression
/// t!{format!("Count: {}", count)}
/// ```
#[macro_export]
macro_rules! t {
    { $text:expr } => {
        $crate::simili_react::text($text)
    };
}

/// Internal macro to convert a value to Length.
/// - Integer/float literals → Length::Px
/// - `value %` → Length::Percent
/// - Other expressions → pass through
#[doc(hidden)]
#[macro_export]
macro_rules! __to_length {
    // Percent: literal followed by %
    ($val:literal %) => {
        $crate::simili_react::Length::Percent($val as f32)
    };
    // Plain integer/float literal → Px
    ($val:literal) => {
        $crate::simili_react::Length::Px($val as f32)
    };
    // Pass through other expressions
    ($val:expr) => {
        $val
    };
}

/// Internal macro to convert a value to Option<Color>.
/// - `#0xRRGGBB` → Some(Color::hex(...))
/// - Other expressions → pass through
#[doc(hidden)]
#[macro_export]
macro_rules! __to_color {
    // Hex color: # followed by hex literal
    (# $hex:literal) => {
        Some($crate::simili_react::Color::hex($hex))
    };
    // Pass through other expressions
    ($($val:tt)+) => {
        $($val)+
    };
}

/// Internal macro that applies a single property to style or props.
/// Uses value conversion macros for appropriate property types.
#[doc(hidden)]
#[macro_export]
macro_rules! __apply_prop {
    // ========== Length properties (use __to_length!) ==========
    ($style:ident, $props:ident, width, $($value:tt)+) => {
        $style.width = $crate::__to_length!($($value)+);
    };
    ($style:ident, $props:ident, height, $($value:tt)+) => {
        $style.height = $crate::__to_length!($($value)+);
    };
    ($style:ident, $props:ident, min_width, $($value:tt)+) => {
        $style.min_width = $crate::__to_length!($($value)+);
    };
    ($style:ident, $props:ident, min_height, $($value:tt)+) => {
        $style.min_height = $crate::__to_length!($($value)+);
    };
    ($style:ident, $props:ident, max_width, $($value:tt)+) => {
        $style.max_width = $crate::__to_length!($($value)+);
    };
    ($style:ident, $props:ident, max_height, $($value:tt)+) => {
        $style.max_height = $crate::__to_length!($($value)+);
    };
    ($style:ident, $props:ident, flex_basis, $($value:tt)+) => {
        $style.flex_basis = $crate::__to_length!($($value)+);
    };
    // Margin
    ($style:ident, $props:ident, margin_top, $($value:tt)+) => {
        $style.margin.top = $crate::__to_length!($($value)+);
    };
    ($style:ident, $props:ident, margin_right, $($value:tt)+) => {
        $style.margin.right = $crate::__to_length!($($value)+);
    };
    ($style:ident, $props:ident, margin_bottom, $($value:tt)+) => {
        $style.margin.bottom = $crate::__to_length!($($value)+);
    };
    ($style:ident, $props:ident, margin_left, $($value:tt)+) => {
        $style.margin.left = $crate::__to_length!($($value)+);
    };
    // Padding
    ($style:ident, $props:ident, padding_top, $($value:tt)+) => {
        $style.padding.top = $crate::__to_length!($($value)+);
    };
    ($style:ident, $props:ident, padding_right, $($value:tt)+) => {
        $style.padding.right = $crate::__to_length!($($value)+);
    };
    ($style:ident, $props:ident, padding_bottom, $($value:tt)+) => {
        $style.padding.bottom = $crate::__to_length!($($value)+);
    };
    ($style:ident, $props:ident, padding_left, $($value:tt)+) => {
        $style.padding.left = $crate::__to_length!($($value)+);
    };
    // Inset
    ($style:ident, $props:ident, inset_top, $($value:tt)+) => {
        $style.inset.top = $crate::__to_length!($($value)+);
    };
    ($style:ident, $props:ident, inset_right, $($value:tt)+) => {
        $style.inset.right = $crate::__to_length!($($value)+);
    };
    ($style:ident, $props:ident, inset_bottom, $($value:tt)+) => {
        $style.inset.bottom = $crate::__to_length!($($value)+);
    };
    ($style:ident, $props:ident, inset_left, $($value:tt)+) => {
        $style.inset.left = $crate::__to_length!($($value)+);
    };

    // ========== Color properties (use __to_color!) ==========
    ($style:ident, $props:ident, background_color, $($value:tt)+) => {
        $style.background_color = $crate::__to_color!($($value)+);
    };
    ($style:ident, $props:ident, color, $($value:tt)+) => {
        $style.color = $crate::__to_color!($($value)+);
    };
    ($style:ident, $props:ident, border_color, $($value:tt)+) => {
        $style.border_color = $crate::__to_color!($($value)+);
    };

    // ========== Non-converted style properties ==========
    ($style:ident, $props:ident, display, $value:expr) => { $style.display = $value; };
    ($style:ident, $props:ident, position, $value:expr) => { $style.position = $value; };
    ($style:ident, $props:ident, overflow, $value:expr) => { $style.overflow = $value; };
    ($style:ident, $props:ident, flex_direction, $value:expr) => { $style.flex_direction = $value; };
    ($style:ident, $props:ident, justify_content, $value:expr) => { $style.justify_content = $value; };
    ($style:ident, $props:ident, align_items, $value:expr) => { $style.align_items = $value; };
    ($style:ident, $props:ident, flex_wrap, $value:expr) => { $style.flex_wrap = $value; };
    ($style:ident, $props:ident, gap, $value:expr) => { $style.gap = $value; };
    ($style:ident, $props:ident, row_gap, $value:expr) => { $style.row_gap = $value; };
    ($style:ident, $props:ident, column_gap, $value:expr) => { $style.column_gap = $value; };
    ($style:ident, $props:ident, flex_grow, $value:expr) => { $style.flex_grow = $value; };
    ($style:ident, $props:ident, flex_shrink, $value:expr) => { $style.flex_shrink = $value; };
    ($style:ident, $props:ident, align_self, $value:expr) => { $style.align_self = $value; };
    ($style:ident, $props:ident, margin, $value:expr) => { $style.margin = $value; };
    ($style:ident, $props:ident, padding, $value:expr) => { $style.padding = $value; };
    ($style:ident, $props:ident, inset, $value:expr) => { $style.inset = $value; };
    ($style:ident, $props:ident, background_clip, $value:expr) => { $style.background_clip = $value; };
    ($style:ident, $props:ident, border, $value:expr) => { $style.border = Some($value); };
    ($style:ident, $props:ident, white_space, $value:expr) => { $style.white_space = $value; };
    ($style:ident, $props:ident, overflow_wrap, $value:expr) => { $style.overflow_wrap = $value; };
    ($style:ident, $props:ident, text_align, $value:expr) => { $style.text_align = $value; };

    // ========== Props properties ==========
    ($style:ident, $props:ident, id, $value:expr) => { $props.id = $value; };
    ($style:ident, $props:ident, class, $value:expr) => { $props.class = $value; };
    ($style:ident, $props:ident, on_click, $value:expr) => { $props.on_click = $value; };
    ($style:ident, $props:ident, on_mouse_enter, $value:expr) => { $props.on_mouse_enter = $value; };
    ($style:ident, $props:ident, on_mouse_leave, $value:expr) => { $props.on_mouse_leave = $value; };
    ($style:ident, $props:ident, render_fn, $value:expr) => { $props.render_fn = $value; };
    ($style:ident, $props:ident, tab_index, $value:expr) => { $props.tab_index = $value; };
    ($style:ident, $props:ident, on_keydown, $value:expr) => { $props.on_keydown = $value; };
    ($style:ident, $props:ident, on_keyup, $value:expr) => { $props.on_keyup = $value; };
    ($style:ident, $props:ident, on_focus, $value:expr) => { $props.on_focus = $value; };
    ($style:ident, $props:ident, on_blur, $value:expr) => { $props.on_blur = $value; };
    ($style:ident, $props:ident, node_ref, $value:expr) => { $props.node_ref = $value; };
    ($style:ident, $props:ident, cursor_offset, $value:expr) => { $props.cursor_offset = $value; };
}

/// Internal macro that parses props and applies them.
/// Uses a TT muncher pattern.
#[doc(hidden)]
#[macro_export]
macro_rules! __parse_and_apply {
    // Terminal case: no more tokens
    ($style:ident, $props:ident, $children:ident,) => {};

    // Property case: name = { tokens }
    // We pass all tokens inside braces to __apply_prop which handles conversion
    ($style:ident, $props:ident, $children:ident,
        $name:ident = { $($value:tt)+ } $($rest:tt)*
    ) => {
        $crate::__apply_prop!($style, $props, $name, $($value)+);
        $crate::__parse_and_apply!($style, $props, $children, $($rest)*);
    };

    // Children block case: { child1 child2 ... }
    ($style:ident, $props:ident, $children:ident,
        { $( $child:expr )* }
    ) => {
        $( $children.push($crate::simili_react::VChild::new($child)); )*
    };
}

/// Creates a div VNode with JSX-like syntax.
///
/// Style properties are automatically detected and placed in the `style` field.
/// Event handlers and other props go directly on DivProps.
///
/// # Value Shortcuts
///
/// For Length properties:
/// - `padding_left={10}` → `Length::Px(10.0)`
/// - `width={50 %}` → `Length::Percent(50.0)`
///
/// For Color properties:
/// - `border_color={#0x2980B9}` → `Some(Color::hex(0x2980B9))`
///
/// # Examples
///
/// ```ignore
/// // Simple div with style shortcuts
/// div!{
///     padding_left={1}
///     padding_right={2}
///     width={100 %}
///     border_color={#0xFF5500}
/// }
///
/// // Div with event handler and children
/// div!{
///     on_click={Some(on_click)}
///     border={BorderStyle::Rounded}
///     {
///         t!{"Hello"}
///         t!{"World"}
///     }
/// }
/// ```
#[macro_export]
macro_rules! div {
    { $($tokens:tt)* } => {{
        #[allow(unused_mut)]
        let mut __style = $crate::simili_react::Style::default();
        #[allow(unused_mut)]
        let mut __props = $crate::simili_react::DivProps::default();
        #[allow(unused_mut)]
        let mut __children: Vec<$crate::simili_react::VChild> = Vec::new();

        $crate::__parse_and_apply!(__style, __props, __children, $($tokens)*);

        __props.style = __style;
        $crate::simili_react::div(__props, __children)
    }};
}

/// Creates a VNode for any element type with JSX-like syntax.
///
/// This is a more general macro that can be used for different element types.
/// Currently only `div` is supported.
///
/// # Examples
///
/// ```ignore
/// c!{div
///     padding={Edges::all(Length::Px(1.0))}
///     {
///         t!{"Hello"}
///     }
/// }
/// ```
#[macro_export]
macro_rules! c {
    // div with props and children
    { div $($tokens:tt)* } => {
        $crate::div!{ $($tokens)* }
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use simili_react::{BorderStyle, Color, Edges, JustifyContent, Length, VNode};

    #[test]
    fn test_t_macro_string_literal() {
        let node = t!{"Hello, World!"};
        match node {
            VNode::Text(text) => assert_eq!(text, "Hello, World!"),
            _ => panic!("Expected Text node"),
        }
    }

    #[test]
    fn test_t_macro_expression() {
        let count = 42;
        let node = t!{format!("Count: {}", count)};
        match node {
            VNode::Text(text) => assert_eq!(text, "Count: 42"),
            _ => panic!("Expected Text node"),
        }
    }

    #[test]
    fn test_div_macro_empty() {
        let node = div!{};
        match node {
            VNode::Element(el) => {
                assert!(el.children.is_empty());
            }
            _ => panic!("Expected Element node"),
        }
    }

    #[test]
    fn test_div_macro_with_style_props() {
        let node = div!{
            justify_content={JustifyContent::Center}
            padding={Edges::horizontal(Length::Px(1.0))}
        };
        match node {
            VNode::Element(el) => {
                assert_eq!(el.props.style.justify_content, JustifyContent::Center);
                assert_eq!(el.props.style.padding, Edges::horizontal(Length::Px(1.0)));
            }
            _ => panic!("Expected Element node"),
        }
    }

    #[test]
    fn test_div_macro_with_border() {
        let node = div!{
            border={BorderStyle::Rounded}
            border_color={#0x2980B9}
        };
        match node {
            VNode::Element(el) => {
                assert_eq!(el.props.style.border, Some(BorderStyle::Rounded));
                assert_eq!(el.props.style.border_color, Some(Color::hex(0x2980B9)));
            }
            _ => panic!("Expected Element node"),
        }
    }

    #[test]
    fn test_div_macro_with_children() {
        let node = div!{
            padding={Edges::all(Length::Px(1.0))}
            {
                t!{"Hello"}
                t!{"World"}
            }
        };
        match node {
            VNode::Element(el) => {
                assert_eq!(el.children.len(), 2);
            }
            _ => panic!("Expected Element node"),
        }
    }

    #[test]
    fn test_c_macro_div() {
        let node = c!{div
            justify_content={JustifyContent::Center}
            {
                t!{"Test"}
            }
        };
        match node {
            VNode::Element(el) => {
                assert_eq!(el.props.style.justify_content, JustifyContent::Center);
                assert_eq!(el.children.len(), 1);
            }
            _ => panic!("Expected Element node"),
        }
    }

    #[test]
    fn test_div_macro_mixed_order() {
        // Test that props can be in any order
        let node = div!{
            on_click={None}
            border={BorderStyle::Rounded}
            padding={Edges::horizontal(Length::Px(1.0))}
            justify_content={JustifyContent::Center}
        };
        match node {
            VNode::Element(el) => {
                assert_eq!(el.props.style.border, Some(BorderStyle::Rounded));
                assert_eq!(el.props.style.justify_content, JustifyContent::Center);
                assert_eq!(el.props.style.padding, Edges::horizontal(Length::Px(1.0)));
                assert!(el.props.on_click.is_none());
            }
            _ => panic!("Expected Element node"),
        }
    }

    #[test]
    fn test_div_macro_padding_shortcuts() {
        let node = div!{
            padding_left={Length::Px(1.0)}
            padding_right={Length::Px(2.0)}
        };
        match node {
            VNode::Element(el) => {
                assert_eq!(el.props.style.padding.left, Length::Px(1.0));
                assert_eq!(el.props.style.padding.right, Length::Px(2.0));
                assert_eq!(el.props.style.padding.top, Length::Auto);
                assert_eq!(el.props.style.padding.bottom, Length::Auto);
            }
            _ => panic!("Expected Element node"),
        }
    }

    #[test]
    fn test_div_macro_margin_shortcuts() {
        let node = div!{
            margin_top={Length::Px(5.0)}
            margin_bottom={Length::Px(10.0)}
        };
        match node {
            VNode::Element(el) => {
                assert_eq!(el.props.style.margin.top, Length::Px(5.0));
                assert_eq!(el.props.style.margin.bottom, Length::Px(10.0));
                assert_eq!(el.props.style.margin.left, Length::Auto);
                assert_eq!(el.props.style.margin.right, Length::Auto);
            }
            _ => panic!("Expected Element node"),
        }
    }

    #[test]
    fn test_div_macro_inset_shortcuts() {
        let node = div!{
            inset_top={Length::Px(0.0)}
            inset_left={Length::Px(5.0)}
        };
        match node {
            VNode::Element(el) => {
                assert_eq!(el.props.style.inset.top, Length::Px(0.0));
                assert_eq!(el.props.style.inset.left, Length::Px(5.0));
            }
            _ => panic!("Expected Element node"),
        }
    }

    #[test]
    fn test_div_macro_all_padding_shortcuts() {
        let node = div!{
            padding_top={Length::Px(1.0)}
            padding_right={Length::Px(2.0)}
            padding_bottom={Length::Px(3.0)}
            padding_left={Length::Px(4.0)}
        };
        match node {
            VNode::Element(el) => {
                assert_eq!(el.props.style.padding.top, Length::Px(1.0));
                assert_eq!(el.props.style.padding.right, Length::Px(2.0));
                assert_eq!(el.props.style.padding.bottom, Length::Px(3.0));
                assert_eq!(el.props.style.padding.left, Length::Px(4.0));
            }
            _ => panic!("Expected Element node"),
        }
    }

    #[test]
    fn test_div_macro_shortcut_with_base() {
        // Test that shortcuts can override base padding
        let node = div!{
            padding={Edges::all(Length::Px(10.0))}
            padding_left={Length::Px(5.0)}
        };
        match node {
            VNode::Element(el) => {
                // padding_left should override the left value from padding
                assert_eq!(el.props.style.padding.left, Length::Px(5.0));
                assert_eq!(el.props.style.padding.top, Length::Px(10.0));
                assert_eq!(el.props.style.padding.right, Length::Px(10.0));
                assert_eq!(el.props.style.padding.bottom, Length::Px(10.0));
            }
            _ => panic!("Expected Element node"),
        }
    }

    // ========== New tests for value shortcuts ==========

    #[test]
    fn test_length_integer_shortcut() {
        let node = div!{
            padding_left={10}
            padding_right={20}
        };
        match node {
            VNode::Element(el) => {
                assert_eq!(el.props.style.padding.left, Length::Px(10.0));
                assert_eq!(el.props.style.padding.right, Length::Px(20.0));
            }
            _ => panic!("Expected Element node"),
        }
    }

    #[test]
    fn test_length_float_shortcut() {
        let node = div!{
            padding_left={10.5}
            width={100.0}
        };
        match node {
            VNode::Element(el) => {
                assert_eq!(el.props.style.padding.left, Length::Px(10.5));
                assert_eq!(el.props.style.width, Length::Px(100.0));
            }
            _ => panic!("Expected Element node"),
        }
    }

    #[test]
    fn test_length_percent_shortcut() {
        let node = div!{
            width={50 %}
            height={100 %}
        };
        match node {
            VNode::Element(el) => {
                assert_eq!(el.props.style.width, Length::Percent(50.0));
                assert_eq!(el.props.style.height, Length::Percent(100.0));
            }
            _ => panic!("Expected Element node"),
        }
    }

    #[test]
    fn test_length_mixed_shortcuts() {
        let node = div!{
            width={100 %}
            height={50}
            padding_left={10}
            margin_top={25 %}
        };
        match node {
            VNode::Element(el) => {
                assert_eq!(el.props.style.width, Length::Percent(100.0));
                assert_eq!(el.props.style.height, Length::Px(50.0));
                assert_eq!(el.props.style.padding.left, Length::Px(10.0));
                assert_eq!(el.props.style.margin.top, Length::Percent(25.0));
            }
            _ => panic!("Expected Element node"),
        }
    }

    #[test]
    fn test_length_explicit_still_works() {
        // Explicit Length::Px should still work
        let node = div!{
            width={Length::Px(100.0)}
            height={Length::Percent(50.0)}
        };
        match node {
            VNode::Element(el) => {
                assert_eq!(el.props.style.width, Length::Px(100.0));
                assert_eq!(el.props.style.height, Length::Percent(50.0));
            }
            _ => panic!("Expected Element node"),
        }
    }

    #[test]
    fn test_color_hex_shortcut() {
        let node = div!{
            border_color={#0x2980B9}
            background_color={#0xFF5500}
        };
        match node {
            VNode::Element(el) => {
                assert_eq!(el.props.style.border_color, Some(Color::hex(0x2980B9)));
                assert_eq!(el.props.style.background_color, Some(Color::hex(0xFF5500)));
            }
            _ => panic!("Expected Element node"),
        }
    }

    #[test]
    fn test_color_explicit_still_works() {
        let node = div!{
            border_color={Some(Color::hex(0x123456))}
            color={Some(Color::RED)}
        };
        match node {
            VNode::Element(el) => {
                assert_eq!(el.props.style.border_color, Some(Color::hex(0x123456)));
                assert_eq!(el.props.style.color, Some(Color::RED));
            }
            _ => panic!("Expected Element node"),
        }
    }

    #[test]
    fn test_color_none_still_works() {
        let node = div!{
            border_color={None}
        };
        match node {
            VNode::Element(el) => {
                assert_eq!(el.props.style.border_color, None);
            }
            _ => panic!("Expected Element node"),
        }
    }
}
