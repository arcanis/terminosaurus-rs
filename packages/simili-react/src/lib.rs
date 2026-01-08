use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::collections::HashMap;
use std::future::Future;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

pub use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};
pub use tokio_util::sync::CancellationToken;

#[cfg(test)]
pub mod test_renderer;

#[cfg(test)]
mod tests;

// ============================================================================
// Context System
// ============================================================================

thread_local! {
    /// Stack of context values, keyed by TypeId.
    /// Each context type has its own stack, allowing nested providers to shadow outer ones.
    static CONTEXT_STACK: RefCell<HashMap<TypeId, Vec<Rc<dyn Any>>>> = RefCell::new(HashMap::new());

    /// Pending layout effects to be executed after layout computation.
    /// Each entry is a (NodeRef, callback) pair.
    static PENDING_LAYOUT_EFFECTS: RefCell<Vec<PendingLayoutEffect>> = RefCell::new(Vec::new());
}

/// A pending layout effect waiting to be executed after layout.
struct PendingLayoutEffect {
    node_ref: NodeRef,
    callback: Box<dyn FnOnce(&LayoutInfo)>,
}

/// Pushes a context value onto the stack for a given type.
fn push_context_value(type_id: TypeId, value: Rc<dyn Any>) {
    CONTEXT_STACK.with(|stack| {
        let mut stack = stack.borrow_mut();
        let type_stack = stack.entry(type_id).or_insert_with(Vec::new);
        type_stack.push(value);
    });
}

/// Pops a context value from the stack for a given type.
fn pop_context_value(type_id: TypeId) {
    CONTEXT_STACK.with(|stack| {
        let mut stack = stack.borrow_mut();
        if let Some(type_stack) = stack.get_mut(&type_id) {
            type_stack.pop();
        }
    });
}

/// Retrieves the current context value for a given type.
/// 
/// Returns `None` if no provider for this type exists in the current component tree.
/// 
/// # Example
/// ```ignore
/// #[derive(Clone)]
/// struct Theme {
///     primary_color: String,
/// }
/// 
/// fn themed_button(_props: &()) -> VNode {
///     let theme = use_context::<Theme>().expect("Theme must be provided");
///     text(format!("Button with color: {}", theme.primary_color))
/// }
/// ```
pub fn use_context<T: Clone + 'static>() -> Option<T> {
    CONTEXT_STACK.with(|stack| {
        let stack = stack.borrow();
        stack
            .get(&TypeId::of::<T>())
            .and_then(|type_stack| type_stack.last())
            .and_then(|value| value.downcast_ref::<T>())
            .cloned()
    })
}

/// Wraps children with a context provider, making `value` available to all descendants
/// via `use_context::<T>()`.
/// 
/// Context providers can be nested, with inner providers shadowing outer ones for the
/// same type.
/// 
/// # Example
/// ```ignore
/// #[derive(Clone)]
/// struct Theme {
///     primary_color: String,
/// }
/// 
/// fn app(_props: &()) -> VNode {
///     let theme = Theme { primary_color: "blue".to_string() };
///     
///     with_context(theme, div(
///         DivProps::default(),
///         vec![
///             VChild::new(component((), themed_button)),
///             VChild::new(component((), themed_text)),
///         ],
///     ))
/// }
/// 
/// fn themed_button(_props: &()) -> VNode {
///     let theme = use_context::<Theme>().unwrap();
///     text(format!("Color: {}", theme.primary_color))
/// }
/// ```
pub fn with_context<T: 'static>(value: T, children: VNode) -> VNode {
    VNode::ContextProvider(ContextProvider {
        type_id: TypeId::of::<T>(),
        value: Rc::new(value),
        children: Box::new(children),
    })
}

/// Internal representation of a context provider node.
#[derive(Clone)]
pub struct ContextProvider {
    type_id: TypeId,
    value: Rc<dyn Any>,
    children: Box<VNode>,
}

// ============================================================================
// Event Types
// ============================================================================

/// Key code for keyboard events.
/// Re-exports crossterm's KeyCode for compatibility.
pub use crossterm::event::KeyCode;
pub use crossterm::event::KeyModifiers;
pub use crossterm::event::MouseButton;

/// Keyboard event containing the key code and modifiers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyEvent {
    pub code: KeyCode,
    pub modifiers: KeyModifiers,
}

impl KeyEvent {
    pub fn new(code: KeyCode, modifiers: KeyModifiers) -> Self {
        Self { code, modifiers }
    }
}

/// Mouse event containing position and button information.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MouseEvent {
    pub x: u16,
    pub y: u16,
    pub button: MouseButton,
    pub modifiers: KeyModifiers,
}

impl MouseEvent {
    pub fn new(x: u16, y: u16, button: MouseButton, modifiers: KeyModifiers) -> Self {
        Self { x, y, button, modifiers }
    }
}

// ============================================================================
// Callback Type
// ============================================================================

/// A generic wrapper for callback functions that can be passed to elements.
///
/// The type parameter `T` specifies the argument type passed to the callback:
/// - `Callback<()>` - callback with no arguments (e.g., on_click, on_focus)
/// - `Callback<KeyEvent>` - callback receiving keyboard events (e.g., on_keydown)
/// - `Callback<MouseEvent>` - callback receiving mouse events
///
/// Callbacks are compared by Rc pointer identity.
pub struct Callback<T = ()>(Rc<dyn Fn(&T)>);

impl<T> Clone for Callback<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T> Callback<T> {
    pub fn new(f: impl Fn(&T) + 'static) -> Self {
        Self(Rc::new(f))
    }

    pub fn call(&self, arg: &T) {
        (self.0)(arg)
    }
}

impl<T> std::fmt::Debug for Callback<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Callback(...)")
    }
}

impl<T> PartialEq for Callback<T> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl<T> Eq for Callback<T> {}

/// A single character with optional foreground and background colors.
#[derive(Clone, Debug, Default)]
pub struct RenderChar {
    pub char: char,
    pub fg: Option<Color>,
    pub bg: Option<Color>,
}

impl RenderChar {
    pub fn new(char: char) -> Self {
        Self { char, fg: None, bg: None }
    }

    pub fn with_fg(mut self, color: Color) -> Self {
        self.fg = Some(color);
        self
    }

    pub fn with_bg(mut self, color: Color) -> Self {
        self.bg = Some(color);
        self
    }
}

/// A custom render function that can be used to render custom content.
/// Called with (row, column, count, content_width, content_height) where:
/// - row: 0-indexed row within the content box
/// - column: 0-indexed column within the content box  
/// - count: number of character cells to return
/// - content_width: total width of the content box
/// - content_height: total height of the content box
/// Returns a Vec of RenderChar to render at that position, allowing per-character colors.
#[derive(Clone)]
pub struct RenderFn(Rc<dyn Fn(usize, usize, usize, usize, usize) -> Vec<RenderChar>>);

impl RenderFn {
    pub fn new(f: impl Fn(usize, usize, usize, usize, usize) -> Vec<RenderChar> + 'static) -> Self {
        Self(Rc::new(f))
    }

    /// Calls the render function to get characters for the given slice.
    pub fn call(&self, row: usize, column: usize, count: usize, content_width: usize, content_height: usize) -> Vec<RenderChar> {
        (self.0)(row, column, count, content_width, content_height)
    }
}

impl std::fmt::Debug for RenderFn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RenderFn(...)")
    }
}

impl PartialEq for RenderFn {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for RenderFn {}

// ============================================================================
// Style Types for CSS-like Layout
// ============================================================================

/// Length value that can be absolute, percentage, or auto.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Length {
    #[default]
    Auto,
    Px(f32),
    Percent(f32),
}

/// Flexbox direction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FlexDirection {
    #[default]
    Row,
    Column,
    RowReverse,
    ColumnReverse,
}

/// Alignment on the main axis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum JustifyContent {
    #[default]
    FlexStart,
    FlexEnd,
    Center,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

/// Alignment on the cross axis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AlignItems {
    FlexStart,
    FlexEnd,
    Center,
    #[default]
    Stretch,
    Baseline,
}

/// Self alignment override on the cross axis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AlignSelf {
    #[default]
    Auto,
    FlexStart,
    FlexEnd,
    Center,
    Stretch,
    Baseline,
}

/// Position type for an element.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Position {
    #[default]
    Relative,
    Absolute,
}

/// Display type for an element.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Display {
    /// Block layout - children are laid out vertically, each taking full width.
    #[default]
    Block,
    /// Flexbox layout - children are laid out according to flex properties.
    Flex,
    /// Element is not rendered.
    None,
}

/// Overflow behavior.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Overflow {
    #[default]
    Visible,
    Hidden,
    Scroll,
}

/// Background clip behavior (similar to CSS background-clip).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BackgroundClip {
    /// Background extends to the outside edge of the border.
    #[default]
    BorderBox,
    /// Background extends to the outside edge of the padding (not under border).
    PaddingBox,
    /// Background extends only to the content area (not under padding or border).
    ContentBox,
}

/// White space handling mode (similar to CSS white-space).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WhiteSpace {
    /// Collapse whitespace, wrap text at container boundaries.
    #[default]
    Normal,
    /// Preserve whitespace and newlines, no wrapping.
    Pre,
    /// Preserve whitespace and newlines, wrap at container boundaries.
    PreWrap,
    /// Collapse whitespace, no wrapping (single line).
    NoWrap,
    /// Collapse whitespace but preserve newlines, wrap at container boundaries.
    PreLine,
}

/// Word breaking behavior (similar to CSS overflow-wrap).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OverflowWrap {
    /// Only break at allowed break points (between words).
    #[default]
    Normal,
    /// Break words if they don't fit in the container.
    BreakWord,
}

/// Text alignment (similar to CSS text-align).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextAlign {
    #[default]
    Left,
    Right,
    Center,
    Justify,
}

/// RGB color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// Create a color from a hex value (e.g., 0xFF5500).
    pub const fn hex(value: u32) -> Self {
        Self {
            r: ((value >> 16) & 0xFF) as u8,
            g: ((value >> 8) & 0xFF) as u8,
            b: (value & 0xFF) as u8,
        }
    }

    // Common colors
    pub const BLACK: Color = Color::rgb(0, 0, 0);
    pub const WHITE: Color = Color::rgb(255, 255, 255);
    pub const RED: Color = Color::rgb(255, 0, 0);
    pub const GREEN: Color = Color::rgb(0, 255, 0);
    pub const BLUE: Color = Color::rgb(0, 0, 255);
    pub const YELLOW: Color = Color::rgb(255, 255, 0);
    pub const CYAN: Color = Color::rgb(0, 255, 255);
    pub const MAGENTA: Color = Color::rgb(255, 0, 255);
    pub const GRAY: Color = Color::rgb(128, 128, 128);
    pub const DARK_GRAY: Color = Color::rgb(64, 64, 64);
    pub const LIGHT_GRAY: Color = Color::rgb(192, 192, 192);
}

/// Border style using terminal box-drawing characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BorderStyle {
    /// Single line border: ─ │ ┌ ┐ └ ┘
    Single,
    /// Double line border: ═ ║ ╔ ╗ ╚ ╝
    Double,
    /// Heavy (thick) line border: ━ ┃ ┏ ┓ ┗ ┛
    Heavy,
    /// Rounded corners with single line: ─ │ ╭ ╮ ╰ ╯
    Rounded,
}

impl BorderStyle {
    /// Returns the box-drawing characters for this border style.
    /// Order: (horizontal, vertical, top_left, top_right, bottom_left, bottom_right)
    pub fn chars(&self) -> BorderChars {
        match self {
            BorderStyle::Single => BorderChars {
                horizontal: '─',
                vertical: '│',
                top_left: '┌',
                top_right: '┐',
                bottom_left: '└',
                bottom_right: '┘',
            },
            BorderStyle::Double => BorderChars {
                horizontal: '═',
                vertical: '║',
                top_left: '╔',
                top_right: '╗',
                bottom_left: '╚',
                bottom_right: '╝',
            },
            BorderStyle::Heavy => BorderChars {
                horizontal: '━',
                vertical: '┃',
                top_left: '┏',
                top_right: '┓',
                bottom_left: '┗',
                bottom_right: '┛',
            },
            BorderStyle::Rounded => BorderChars {
                horizontal: '─',
                vertical: '│',
                top_left: '╭',
                top_right: '╮',
                bottom_left: '╰',
                bottom_right: '╯',
            },
        }
    }
}

/// Box-drawing characters for a border style.
#[derive(Clone, Copy, Debug)]
pub struct BorderChars {
    pub horizontal: char,
    pub vertical: char,
    pub top_left: char,
    pub top_right: char,
    pub bottom_left: char,
    pub bottom_right: char,
}

/// Edge values for margin, padding, and insets.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Edges {
    pub top: Length,
    pub right: Length,
    pub bottom: Length,
    pub left: Length,
}

impl Edges {
    pub fn all(value: Length) -> Self {
        Self {
            top: value,
            right: value,
            bottom: value,
            left: value,
        }
    }

    pub fn horizontal(value: Length) -> Self {
        Self {
            left: value,
            right: value,
            ..Default::default()
        }
    }

    pub fn vertical(value: Length) -> Self {
        Self {
            top: value,
            bottom: value,
            ..Default::default()
        }
    }

    pub fn up(value: Length) -> Self {
        Self {
            top: value,
            ..Default::default()
        }
    }

    pub fn down(value: Length) -> Self {
        Self {
            bottom: value,
            ..Default::default()
        }
    }

    pub fn left(value: Length) -> Self {
        Self {
            left: value,
            ..Default::default()
        }
    }

    pub fn right(value: Length) -> Self {
        Self {
            right: value,
            ..Default::default()
        }
    }
}

/// CSS-like style properties for layout.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Style {
    // Display & positioning
    pub display: Display,
    pub position: Position,
    pub overflow: Overflow,

    // Dimensions
    pub width: Length,
    pub height: Length,
    pub min_width: Length,
    pub min_height: Length,
    pub max_width: Length,
    pub max_height: Length,

    // Flexbox container properties
    pub flex_direction: FlexDirection,
    pub justify_content: JustifyContent,
    pub align_items: AlignItems,
    pub flex_wrap: bool,
    pub gap: f32,
    pub row_gap: Option<f32>,
    pub column_gap: Option<f32>,

    // Flexbox item properties
    pub flex_grow: f32,
    pub flex_shrink: f32,
    pub flex_basis: Length,
    pub align_self: AlignSelf,

    // Spacing
    pub margin: Edges,
    pub padding: Edges,

    // Insets (for absolute positioning)
    pub inset: Edges,

    // Visual properties
    pub background_color: Option<Color>,
    pub background_clip: BackgroundClip,
    pub color: Option<Color>,

    // Border
    pub border: Option<BorderStyle>,
    pub border_color: Option<Color>,

    // Text layout properties
    pub white_space: WhiteSpace,
    pub overflow_wrap: OverflowWrap,
    pub text_align: TextAlign,
}

/// Props for a div element, including event handlers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DivProps {
    pub id: Option<String>,
    pub class: Option<String>,
    pub style: Style,
    /// Callback when the element is clicked.
    pub on_click: Option<Callback<MouseEvent>>,
    /// Callback when the mouse enters the element.
    pub on_mouse_enter: Option<Callback<MouseEvent>>,
    /// Callback when the mouse leaves the element.
    pub on_mouse_leave: Option<Callback<MouseEvent>>,
    /// Custom render function for rendering content.
    /// Called with (row, column, count) to get characters for each slice of the content box.
    pub render_fn: Option<RenderFn>,
    /// Tab index for focus ordering. Elements with tab_index can receive keyboard focus.
    /// Lower values are focused first. Elements with the same tab_index are focused
    /// in document order.
    pub tab_index: Option<i32>,
    /// Callback for key down events when this element is focused.
    /// Receives the KeyEvent as a parameter.
    pub on_keydown: Option<Callback<KeyEvent>>,
    /// Callback for key up events when this element is focused.
    /// Receives the KeyEvent as a parameter.
    pub on_keyup: Option<Callback<KeyEvent>>,
    /// Callback when this element gains focus.
    pub on_focus: Option<Callback>,
    /// Callback when this element loses focus.
    pub on_blur: Option<Callback>,
    /// Reference to this node for accessing layout information.
    /// The renderer will populate this ref with layout info after layout computation.
    pub node_ref: Option<NodeRef>,
    /// Cursor offset within the text content of this node.
    /// Used for text input components to track cursor position.
    /// The renderer will use this to compute cursor x/y position.
    pub cursor_offset: Option<usize>,
}

pub trait Renderer {
    fn create_div(&mut self, props: &DivProps) -> usize;
    fn update_div(&mut self, node_id: usize, props: &DivProps);

    fn create_text(&mut self, content: &str) -> usize;
    fn update_text(&mut self, node_id: usize, content: &str);

    fn append_child(&mut self, parent_id: usize, child_id: usize);
    fn insert_before(&mut self, parent_id: usize, new_child_id: usize, next_child_id: usize);
    fn remove_child(&mut self, parent_id: usize, child_id: usize);
}

// ============================================================================
// Virtual DOM Types
// ============================================================================

pub type Key = String;

#[derive(Clone)]
pub enum VNode {
    Text(String),
    Element(VElement),
    Component(VComponent),
    Fragment(Vec<VChild>),
    ContextProvider(ContextProvider),
    Empty,
}

#[derive(Clone)]
pub struct VChild {
    pub key: Option<Key>,
    pub node: VNode,
}

impl VChild {
    pub fn new(node: VNode) -> Self {
        Self { key: None, node }
    }

    pub fn with_key(key: impl Into<Key>, node: VNode) -> Self {
        Self {
            key: Some(key.into()),
            node,
        }
    }
}

impl From<VNode> for VChild {
    fn from(node: VNode) -> Self {
        VChild::new(node)
    }
}

impl From<&str> for VChild {
    fn from(s: &str) -> Self {
        VChild::new(VNode::Text(s.to_string()))
    }
}

impl From<String> for VChild {
    fn from(s: String) -> Self {
        VChild::new(VNode::Text(s))
    }
}

#[derive(Clone)]
pub struct VElement {
    pub tag: ElementTag,
    pub props: DivProps,
    pub children: Vec<VChild>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ElementTag {
    Div,
}

#[derive(Clone)]
pub struct VComponent {
    pub component_type: ComponentTypeId,
    pub props: Rc<dyn Any>,
    pub render_fn: Rc<dyn Fn(&dyn Any) -> VNode>,
}

pub type ComponentTypeId = usize;

// ============================================================================
// Hook System with Thread-Local Storage
// ============================================================================

thread_local! {
    static RENDER_CONTEXT: RefCell<Option<RenderContext>> = const { RefCell::new(None) };
}

struct RenderContext {
    component_id: ComponentInstanceId,
    hook_index: usize,
    hooks: Rc<RefCell<Vec<Box<dyn Any>>>>,
    pending_updates: Rc<RefCell<Vec<ComponentInstanceId>>>,
    /// Thread-safe pending updates for use by SyncState
    sync_pending_updates: Arc<Mutex<Vec<ComponentInstanceId>>>,
    update_notifier: UnboundedSender<()>,
}

type ComponentInstanceId = usize;

pub struct State<T: Clone + 'static> {
    /// Snapshot of the value at the time this State was created (during render).
    /// This ensures callbacks that capture State see the value from their render.
    snapshot: T,
    /// Reference to the actual current value (for update operations).
    value: Rc<RefCell<T>>,
    setter: Rc<dyn Fn(T)>,
}

impl<T: Clone + 'static> State<T> {
    pub fn get(&self) -> T {
        self.snapshot.clone()
    }

    pub fn set(&self, value: T) {
        (self.setter)(value);
    }

    /// Updates the state using the current value (not the snapshot).
    /// This ensures update always works with the latest value, even in
    /// callbacks that were created in previous renders.
    pub fn update(&self, f: impl FnOnce(&T) -> T) {
        let current = self.value.borrow();
        let new_value = f(&current);
        drop(current); // Release borrow before calling setter
        self.set(new_value);
    }
}

impl<T: Clone + 'static> Clone for State<T> {
    fn clone(&self) -> Self {
        Self {
            snapshot: self.snapshot.clone(),
            value: self.value.clone(),
            setter: self.setter.clone(),
        }
    }
}

struct StateHook<T> {
    value: Rc<RefCell<T>>,
}

// ============================================================================
// Thread-safe State for Effects
// ============================================================================

/// Thread-safe state for use across threads (e.g., in effects).
/// Unlike `State`, `SyncState` can be safely passed to background threads.
pub struct SyncState<T: Clone + Send + 'static> {
    /// Snapshot of the value at the time this SyncState was created (during render).
    snapshot: T,
    /// Reference to the actual current value (for update operations).
    value: Arc<Mutex<T>>,
    setter: Arc<dyn Fn(T) + Send + Sync>,
}

impl<T: Clone + Send + 'static> SyncState<T> {
    pub fn get(&self) -> T {
        self.snapshot.clone()
    }

    pub fn set(&self, value: T) {
        (self.setter)(value);
    }

    /// Updates the state using the current value (not the snapshot).
    /// This ensures update always works with the latest value, even in
    /// callbacks or effects that were created in previous renders.
    pub fn update(&self, f: impl FnOnce(&T) -> T) {
        let current = self.value.lock().unwrap();
        let new_value = f(&current);
        drop(current); // Release lock before calling setter
        self.set(new_value);
    }
}

impl<T: Clone + Send + 'static> Clone for SyncState<T> {
    fn clone(&self) -> Self {
        Self {
            snapshot: self.snapshot.clone(),
            value: self.value.clone(),
            setter: self.setter.clone(),
        }
    }
}

// Marker trait implementations for SyncState
unsafe impl<T: Clone + Send + 'static> Send for SyncState<T> {}
unsafe impl<T: Clone + Send + 'static> Sync for SyncState<T> {}

struct SyncStateHook<T: Send> {
    value: Arc<Mutex<T>>,
}

/// Creates a thread-safe state that can be used in effects running in background threads.
/// This is similar to `use_state` but produces a `SyncState` that is `Send + Sync`.
///
/// # Example
/// ```ignore
/// let time = use_sync_state(|| get_current_time());
///
/// use_effect(
///     |token| {
///         let time = time.clone();
///         async move {
///             while !token.is_cancelled() {
///                 tokio::time::sleep(Duration::from_secs(1)).await;
///                 time.set(get_current_time());
///             }
///         }
///     },
///     (),
/// );
///
/// text(format!("Time: {}", time.get()))
/// ```
pub fn use_sync_state<T: Clone + Send + 'static>(initial: impl FnOnce() -> T) -> SyncState<T> {
    RENDER_CONTEXT.with(|ctx| {
        let mut ctx_ref = ctx.borrow_mut();
        let ctx = ctx_ref
            .as_mut()
            .expect("use_sync_state must be called during render");

        let hook_index = ctx.hook_index;
        ctx.hook_index += 1;

        let mut hooks = ctx.hooks.borrow_mut();
        let component_id = ctx.component_id;
        let sync_pending_updates = ctx.sync_pending_updates.clone();
        let update_notifier = ctx.update_notifier.clone();

        // Initialize or retrieve existing state
        if hook_index >= hooks.len() {
            let value = Arc::new(Mutex::new(initial()));
            hooks.push(Box::new(SyncStateHook {
                value: value.clone(),
            }));
        }

        let hook = hooks[hook_index]
            .downcast_ref::<SyncStateHook<T>>()
            .expect("Hook type mismatch - hooks must be called in the same order");

        // Create an immutable snapshot of the current value for this render.
        let snapshot = hook.value.lock().unwrap().clone();
        let value_cell = hook.value.clone();

        let setter: Arc<dyn Fn(T) + Send + Sync> = Arc::new(move |new_value: T| {
            *value_cell.lock().unwrap() = new_value;
            sync_pending_updates.lock().unwrap().push(component_id);
            // Notify the render loop that updates are pending.
            let _ = update_notifier.send(());
        });

        SyncState {
            snapshot,
            value: hook.value.clone(),
            setter,
        }
    })
}

// ============================================================================
// Node References and Layout Info
// ============================================================================

/// Information about a single line of text in a TextLayout.
#[derive(Clone, Debug, Default)]
pub struct TextLineInfo {
    /// The text content of this line.
    pub text: String,
    /// The character offset where this line starts in the source text.
    pub start_offset: usize,
    /// The character offset where this line ends in the source text (exclusive).
    pub end_offset: usize,
}

/// Information about the text layout of a node.
/// Used to convert between cursor offset and (x, y) position.
#[derive(Clone, Debug, Default)]
pub struct TextLayoutInfo {
    /// The lines of text after layout.
    pub lines: Vec<TextLineInfo>,
    /// Total number of columns (width of widest line).
    pub column_count: usize,
    /// Total number of rows (lines).
    pub row_count: usize,
}

impl TextLayoutInfo {
    /// Converts a cursor offset to (x, y) position.
    /// Returns (column, row) where the cursor should be displayed.
    pub fn offset_to_position(&self, offset: usize) -> (usize, usize) {
        for (row, line) in self.lines.iter().enumerate() {
            // Check if offset falls within this line (inclusive of end for cursor positioning)
            if offset >= line.start_offset && offset <= line.end_offset {
                let col = offset - line.start_offset;
                return (col, row);
            }
            // Check if offset is in the gap between this line and next (e.g., on a newline)
            // In this case, position cursor at end of current line
            if row + 1 < self.lines.len() {
                let next_line = &self.lines[row + 1];
                if offset > line.end_offset && offset < next_line.start_offset {
                    let col = line.end_offset - line.start_offset;
                    return (col, row);
                }
            }
        }

        // Offset is past the end, return end of last line
        if let Some(last_line) = self.lines.last() {
            let col = last_line.end_offset - last_line.start_offset;
            (col, self.lines.len().saturating_sub(1))
        } else {
            (0, 0)
        }
    }

    /// Converts an (x, y) position to cursor offset.
    /// Clamps the position to valid bounds.
    pub fn position_to_offset(&self, x: usize, y: usize) -> usize {
        if self.lines.is_empty() {
            return 0;
        }

        // Clamp row to valid range
        let row = y.min(self.lines.len().saturating_sub(1));
        let line = &self.lines[row];

        // Clamp column to line length
        let line_len = line.end_offset - line.start_offset;
        let col = x.min(line_len);

        line.start_offset + col
    }
}

/// Layout information for a node.
#[derive(Clone, Debug, Default)]
pub struct LayoutInfo {
    /// X position of the node.
    pub x: f32,
    /// Y position of the node.
    pub y: f32,
    /// Width of the node.
    pub width: f32,
    /// Height of the node.
    pub height: f32,
    /// Text layout information (only present for nodes with text content).
    pub text_layout: Option<TextLayoutInfo>,
}

/// Inner data for a NodeRef, shared between clones.
#[derive(Default)]
struct NodeRefInner {
    /// The node ID assigned by the renderer.
    node_id: Option<usize>,
    /// Layout information, populated after layout computation.
    layout_info: Option<LayoutInfo>,
}

/// A reference to a DOM node, providing access to layout information.
///
/// Create with `use_node_ref()` and pass to a div via the `node_ref` prop.
/// After layout is computed, the ref will contain layout information
/// that can be queried during event handlers.
#[derive(Clone, Default)]
pub struct NodeRef {
    inner: Rc<RefCell<NodeRefInner>>,
}

impl NodeRef {
    /// Creates a new NodeRef.
    pub fn new() -> Self {
        Self {
            inner: Rc::new(RefCell::new(NodeRefInner::default())),
        }
    }

    /// Gets the node ID (set by the renderer).
    pub fn node_id(&self) -> Option<usize> {
        self.inner.borrow().node_id
    }

    /// Sets the node ID (called by the renderer).
    pub fn set_node_id(&self, id: usize) {
        self.inner.borrow_mut().node_id = Some(id);
    }

    /// Gets a clone of the layout information.
    pub fn layout_info(&self) -> Option<LayoutInfo> {
        self.inner.borrow().layout_info.clone()
    }

    /// Sets the layout information (called by the renderer after layout).
    pub fn set_layout_info(&self, info: LayoutInfo) {
        self.inner.borrow_mut().layout_info = Some(info);
    }

    /// Gets the text layout info, if available.
    pub fn text_layout(&self) -> Option<TextLayoutInfo> {
        self.inner.borrow().layout_info.as_ref()?.text_layout.clone()
    }
}

impl std::fmt::Debug for NodeRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let inner = self.inner.borrow();
        f.debug_struct("NodeRef")
            .field("node_id", &inner.node_id)
            .field("has_layout", &inner.layout_info.is_some())
            .finish()
    }
}

impl PartialEq for NodeRef {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.inner, &other.inner)
    }
}

struct NodeRefHook {
    node_ref: NodeRef,
}

/// Creates a node reference that can be attached to a div to access its layout information.
///
/// # Example
/// ```ignore
/// let node_ref = use_node_ref();
///
/// // In keydown handler, can query layout:
/// let on_keydown = Callback::new(move |event: &KeyEvent| {
///     if let Some(text_layout) = node_ref.text_layout() {
///         let (x, y) = text_layout.offset_to_position(cursor_offset);
///         // Use position for up/down navigation
///     }
/// });
///
/// div(DivProps {
///     node_ref: Some(node_ref),
///     on_keydown: Some(on_keydown),
///     ..Default::default()
/// }, children)
/// ```
pub fn use_node_ref() -> NodeRef {
    RENDER_CONTEXT.with(|ctx| {
        let mut ctx_ref = ctx.borrow_mut();
        let ctx = ctx_ref
            .as_mut()
            .expect("use_node_ref must be called during render");

        let hook_index = ctx.hook_index;
        ctx.hook_index += 1;

        let mut hooks = ctx.hooks.borrow_mut();

        // Initialize or retrieve existing ref
        if hook_index >= hooks.len() {
            hooks.push(Box::new(NodeRefHook {
                node_ref: NodeRef::new(),
            }));
        }

        let hook = hooks[hook_index]
            .downcast_ref::<NodeRefHook>()
            .expect("Hook type mismatch - hooks must be called in the same order");

        hook.node_ref.clone()
    })
}

pub fn use_state<T: Clone + 'static>(initial: impl FnOnce() -> T) -> State<T> {
    RENDER_CONTEXT.with(|ctx| {
        let mut ctx_ref = ctx.borrow_mut();
        let ctx = ctx_ref
            .as_mut()
            .expect("use_state must be called during render");

        let hook_index = ctx.hook_index;
        ctx.hook_index += 1;

        let mut hooks = ctx.hooks.borrow_mut();
        let component_id = ctx.component_id;
        let pending_updates = ctx.pending_updates.clone();
        let update_notifier = ctx.update_notifier.clone();

        // Initialize or retrieve existing state
        if hook_index >= hooks.len() {
            let value = Rc::new(RefCell::new(initial()));
            hooks.push(Box::new(StateHook {
                value: value.clone(),
            }));
        }

        let hook = hooks[hook_index]
            .downcast_ref::<StateHook<T>>()
            .expect("Hook type mismatch - hooks must be called in the same order");

        // Create an immutable snapshot of the current value for this render.
        // Old callbacks that captured this State will see this snapshot,
        // not future values.
        let snapshot = hook.value.borrow().clone();
        let value_cell = hook.value.clone();

        let setter = Rc::new(move |new_value: T| {
            *value_cell.borrow_mut() = new_value;
            pending_updates.borrow_mut().push(component_id);
            // Notify the render loop that updates are pending.
            // Ignore send errors (receiver may be dropped).
            let _ = update_notifier.send(());
        });

        State {
            snapshot,
            value: hook.value.clone(),
            setter,
        }
    })
}

struct CallbackHook<T, D> {
    callback: Callback<T>,
    deps: D,
}

// ============================================================================
// Effect Hook
// ============================================================================

struct EffectHook<D> {
    deps: D,
    /// CancellationToken to cancel the currently running effect (if any)
    cancellation_token: Option<CancellationToken>,
}

impl<D> Drop for EffectHook<D> {
    fn drop(&mut self) {
        // Cancel the effect when the hook is dropped (e.g., component unmounts)
        if let Some(token) = self.cancellation_token.take() {
            token.cancel();
        }
    }
}

/// Runs an async effect with cleanup support, maintaining identity across renders.
/// 
/// The effect is started on the first render and restarted when dependencies change.
/// When dependencies change or the component is removed, the previous effect is
/// cancelled via the `CancellationToken`.
///
/// The effect function receives a `CancellationToken` from tokio-util that can be used
/// to check for cancellation or await cancellation.
///
/// # Example with polling cancellation
/// ```ignore
/// let time = use_sync_state(|| get_current_time());
///
/// use_effect(
///     |token| {
///         let time = time.clone();
///         async move {
///             while !token.is_cancelled() {
///                 tokio::time::sleep(Duration::from_secs(1)).await;
///                 time.set(get_current_time());
///             }
///         }
///     },
///     (), // empty deps - run once
/// );
/// ```
///
/// # Example with select on cancellation
/// ```ignore
/// use_effect(
///     |token| {
///         let time = time.clone();
///         async move {
///             loop {
///                 tokio::select! {
///                     _ = token.cancelled() => break,
///                     _ = tokio::time::sleep(Duration::from_secs(1)) => {
///                         time.set(get_current_time());
///                     }
///                 }
///             }
///         }
///     },
///     (),
/// );
/// ```
pub fn use_effect<F, Fut, D>(make_effect: F, deps: D)
where
    F: FnOnce(CancellationToken) -> Fut + Send + 'static,
    Fut: Future<Output = ()> + Send + 'static,
    D: PartialEq + Clone + 'static,
{
    RENDER_CONTEXT.with(|ctx| {
        let mut ctx_ref = ctx.borrow_mut();
        let ctx = ctx_ref
            .as_mut()
            .expect("use_effect must be called during render");

        let hook_index = ctx.hook_index;
        ctx.hook_index += 1;

        let mut hooks = ctx.hooks.borrow_mut();

        // Initialize hook on first render
        if hook_index >= hooks.len() {
            hooks.push(Box::new(EffectHook {
                deps: deps.clone(),
                cancellation_token: None,
            }));
        }

        let hook = hooks[hook_index]
            .downcast_mut::<EffectHook<D>>()
            .expect("Hook type mismatch - hooks must be called in the same order");

        // Run effect if first render or deps changed
        let should_run = hook.cancellation_token.is_none() || hook.deps != deps;

        if should_run {
            // Cancel previous effect if any
            if let Some(token) = hook.cancellation_token.take() {
                token.cancel();
            }

            // Create new cancellation token for this effect
            let token = CancellationToken::new();
            hook.cancellation_token = Some(token.clone());
            hook.deps = deps;

            // Create and spawn the effect using tokio::spawn
            let future = make_effect(token);
            tokio::spawn(future);
        }
    })
}

/// Returns a memoized callback that remains stable across re-renders.
/// The callback is recreated only when the dependencies change.
///
/// This hook is generic over the callback argument type, so it works with
/// any callback type: `Callback<()>`, `Callback<MouseEvent>`, `Callback<KeyEvent>`, etc.
///
/// # Example
/// ```ignore
/// let count = use_state(|| 0);
/// let on_click = use_callback(
///     {
///         let count = count.clone();
///         move |_: &MouseEvent| count.update(|n| n + 1)
///     },
///     count.get(), // dependency - callback recreated when count changes
/// );
/// ```
pub fn use_callback<T: 'static, D: PartialEq + Clone + 'static>(
    f: impl Fn(&T) + 'static,
    deps: D,
) -> Callback<T> {
    RENDER_CONTEXT.with(|ctx| {
        let mut ctx_ref = ctx.borrow_mut();
        let ctx = ctx_ref
            .as_mut()
            .expect("use_callback must be called during render");

        let hook_index = ctx.hook_index;
        ctx.hook_index += 1;

        let mut hooks = ctx.hooks.borrow_mut();

        // Initialize hook on first render
        if hook_index >= hooks.len() {
            hooks.push(Box::new(CallbackHook {
                callback: Callback::new(f),
                deps,
            }));
            let hook = hooks[hook_index]
                .downcast_ref::<CallbackHook<T, D>>()
                .expect("Hook type mismatch");
            return hook.callback.clone();
        }

        // Check if dependencies changed
        let hook = hooks[hook_index]
            .downcast_mut::<CallbackHook<T, D>>()
            .expect("Hook type mismatch - hooks must be called in the same order");

        if hook.deps != deps {
            // Dependencies changed - recreate callback
            hook.callback = Callback::new(f);
            hook.deps = deps;
        }

        hook.callback.clone()
    })
}

// ============================================================================
// Layout Effects
// ============================================================================

struct LayoutEffectHook<D> {
    deps: D,
}

/// Registers a layout effect that will be called after layout computation.
///
/// Unlike `use_effect`, layout effects run synchronously after layout is computed
/// but before rendering to the terminal. This is useful for reading layout information
/// and making updates based on it (like cursor positioning in text inputs).
///
/// The callback receives a reference to the node's `LayoutInfo` after layout.
/// If the callback updates state, it will trigger a re-render and layout effects
/// will run again until the render is stable.
///
/// # Example
/// ```ignore
/// let cursor_pos = use_state(|| (0, 0));
/// let node_ref = use_node_ref();
///
/// use_layout_effect(
///     node_ref.clone(),
///     {
///         let cursor_pos = cursor_pos.clone();
///         move |layout: &LayoutInfo| {
///             if let Some(text_layout) = &layout.text_layout {
///                 let pos = text_layout.offset_to_position(cursor_offset);
///                 cursor_pos.set(pos);
///             }
///         }
///     },
///     cursor_offset, // dependency - effect runs when this changes
/// );
/// ```
pub fn use_layout_effect<F, D>(node_ref: NodeRef, callback: F, deps: D)
where
    F: FnOnce(&LayoutInfo) + 'static,
    D: PartialEq + Clone + 'static,
{
    RENDER_CONTEXT.with(|ctx| {
        let mut ctx_ref = ctx.borrow_mut();
        let ctx = ctx_ref
            .as_mut()
            .expect("use_layout_effect must be called during render");

        let hook_index = ctx.hook_index;
        ctx.hook_index += 1;

        let mut hooks = ctx.hooks.borrow_mut();

        // Initialize hook on first render
        if hook_index >= hooks.len() {
            hooks.push(Box::new(LayoutEffectHook { deps: deps.clone() }));
        }

        let hook = hooks[hook_index]
            .downcast_mut::<LayoutEffectHook<D>>()
            .expect("Hook type mismatch - hooks must be called in the same order");

        // Run effect if first render or deps changed
        let should_run = hook.deps != deps;
        hook.deps = deps;

        // Always register the effect on first render, or if deps changed
        if should_run || hook_index >= hooks.len() - 1 {
            // Register this layout effect to be called after layout
            PENDING_LAYOUT_EFFECTS.with(|effects| {
                effects.borrow_mut().push(PendingLayoutEffect {
                    node_ref,
                    callback: Box::new(callback),
                });
            });
        }
    });
}

/// Runs all pending layout effects with their layout info.
/// Returns true if any effects were run (and might have updated state).
pub fn run_pending_layout_effects() -> bool {
    let effects: Vec<PendingLayoutEffect> = PENDING_LAYOUT_EFFECTS.with(|effects| {
        effects.borrow_mut().drain(..).collect()
    });

    let had_effects = !effects.is_empty();

    for effect in effects {
        if let Some(layout_info) = effect.node_ref.layout_info() {
            (effect.callback)(&layout_info);
        }
    }

    had_effects
}

/// Clears all pending layout effects without running them.
/// Used when a render cycle is aborted or reset.
pub fn clear_pending_layout_effects() {
    PENDING_LAYOUT_EFFECTS.with(|effects| {
        effects.borrow_mut().clear();
    });
}

// ============================================================================
// Fiber / Instance Tree
// ============================================================================

struct FiberNode {
    // The virtual node that created this fiber
    vnode_type: FiberType,

    // Rendered node ID in the actual renderer (for elements/text)
    node_id: Option<usize>,

    // For components: their hooks state
    hooks: Option<Rc<RefCell<Vec<Box<dyn Any>>>>>,

    // For elements: their children fibers
    children: Vec<FiberChild>,

    // Component-specific data
    component_data: Option<ComponentData>,
}

#[derive(Clone)]
struct ComponentData {
    component_type: ComponentTypeId,
    props: Rc<dyn Any>,
    render_fn: Rc<dyn Fn(&dyn Any) -> VNode>,
}

struct FiberChild {
    key: Option<Key>,
    fiber: FiberNode,
}

#[derive(Clone, PartialEq)]
enum FiberType {
    Text(String),
    Element(ElementTag, DivProps),
    Component(ComponentTypeId),
    Fragment,
    ContextProvider(TypeId),
    Empty,
}

// ============================================================================
// Reconciler
// ============================================================================

pub struct App {
    root_fiber: Option<FiberNode>,
    root_id: usize,
    pending_updates: Rc<RefCell<Vec<ComponentInstanceId>>>,
    /// Thread-safe pending updates (for use with SyncState from background threads)
    sync_pending_updates: Arc<Mutex<Vec<ComponentInstanceId>>>,
    next_component_id: ComponentInstanceId,
    update_sender: UnboundedSender<()>,
    update_receiver: UnboundedReceiver<()>,
}

impl App {
    /// Creates a new App.
    pub fn new(root_id: usize) -> Self {
        let (update_sender, update_receiver) = unbounded_channel();
        Self {
            root_fiber: None,
            root_id,
            pending_updates: Rc::new(RefCell::new(Vec::new())),
            sync_pending_updates: Arc::new(Mutex::new(Vec::new())),
            next_component_id: 0,
            update_sender,
            update_receiver,
        }
    }

    /// Returns a clone of the update sender for external async event sources.
    /// 
    /// This can be used to integrate with other async systems (like crossterm events)
    /// that need to wake up the render loop.
    pub fn update_sender(&self) -> UnboundedSender<()> {
        self.update_sender.clone()
    }

    /// Returns a mutable reference to the update receiver.
    /// 
    /// This is used by the event loop to wait for updates asynchronously.
    pub fn update_receiver(&mut self) -> &mut UnboundedReceiver<()> {
        &mut self.update_receiver
    }

    pub fn render(&mut self, renderer: &mut dyn Renderer, vnode: VNode) {
        let root_id = self.root_id;
        let old_fiber = self.root_fiber.take();
        let new_fiber = self.reconcile_node(renderer, root_id, old_fiber, &vnode, true);
        self.root_fiber = new_fiber;
    }

    pub fn update(&mut self, renderer: &mut dyn Renderer) {
        // Process pending updates from both regular and sync sources
        let mut updates: Vec<_> = self.pending_updates.borrow_mut().drain(..).collect();
        updates.extend(self.sync_pending_updates.lock().unwrap().drain(..));

        if updates.is_empty() {
            return;
        }

        // For now, we do a full re-render from root for simplicity
        // A more sophisticated implementation would track which components need updating
        // Extract component data first to avoid borrow conflict
        let component_data = self
            .root_fiber
            .as_ref()
            .and_then(|f| f.component_data.clone());

        if let Some(component_data) = component_data {
            let vnode = VNode::Component(VComponent {
                component_type: component_data.component_type,
                props: component_data.props.clone(),
                render_fn: component_data.render_fn.clone(),
            });
            let root_id = self.root_id;
            let old_fiber = self.root_fiber.take();
            let new_fiber = self.reconcile_node(renderer, root_id, old_fiber, &vnode, true);
            self.root_fiber = new_fiber;
        }
    }

    pub fn has_pending_updates(&self) -> bool {
        !self.pending_updates.borrow().is_empty()
            || !self.sync_pending_updates.lock().unwrap().is_empty()
    }

    /// Asynchronously waits for pending updates.
    /// Returns immediately if updates are already pending.
    pub async fn wait_for_updates(&mut self) {
        // If we already have pending updates, return immediately
        if self.has_pending_updates() {
            return;
        }

        // Wait asynchronously until we receive a notification
        let _ = self.update_receiver.recv().await;

        // Drain any additional notifications that accumulated
        while self.update_receiver.try_recv().is_ok() {}
    }

    /// Runs the async render loop, waiting between renders until state changes occur.
    /// 
    /// This function will:
    /// 1. Perform an initial render
    /// 2. Wait asynchronously for state changes (no busy loop)
    /// 3. Re-render when changes occur
    /// 4. Repeat until `should_continue` returns false
    /// 
    /// # Example
    /// ```ignore
    /// let mut app = App::new(0);
    /// app.run_loop(&mut renderer, component((), my_root), || true).await;
    /// ```
    pub async fn run_loop(
        &mut self,
        renderer: &mut dyn Renderer,
        root: VNode,
        mut should_continue: impl FnMut() -> bool,
    ) {
        // Initial render
        self.render(renderer, root.clone());

        while should_continue() {
            self.wait_for_updates().await;
            self.render(renderer, root.clone());
        }
    }

    fn reconcile_node(
        &mut self,
        renderer: &mut dyn Renderer,
        parent_id: usize,
        old_fiber: Option<FiberNode>,
        vnode: &VNode,
        is_root: bool,
    ) -> Option<FiberNode> {
        match vnode {
            VNode::Empty => {
                // Remove old fiber if it exists
                if let Some(old) = old_fiber {
                    self.remove_fiber(renderer, parent_id, &old);
                }
                Some(FiberNode {
                    vnode_type: FiberType::Empty,
                    node_id: None,
                    hooks: None,
                    children: vec![],
                    component_data: None,
                })
            }

            VNode::Text(text) => {
                self.reconcile_text(renderer, parent_id, old_fiber, text, is_root)
            }

            VNode::Element(element) => {
                self.reconcile_element(renderer, parent_id, old_fiber, element, is_root)
            }

            VNode::Component(component) => {
                self.reconcile_component(renderer, parent_id, old_fiber, component, is_root)
            }

            VNode::Fragment(children) => {
                self.reconcile_fragment(renderer, parent_id, old_fiber, children)
            }

            VNode::ContextProvider(provider) => {
                self.reconcile_context_provider(renderer, parent_id, old_fiber, provider, is_root)
            }
        }
    }

    fn reconcile_context_provider(
        &mut self,
        renderer: &mut dyn Renderer,
        parent_id: usize,
        old_fiber: Option<FiberNode>,
        provider: &ContextProvider,
        is_root: bool,
    ) -> Option<FiberNode> {
        // Push the context value onto the stack
        push_context_value(provider.type_id, provider.value.clone());

        // Get the old child fiber if this was also a context provider
        let old_child = if let Some(old) = &old_fiber {
            if matches!(old.vnode_type, FiberType::ContextProvider(_)) {
                old.children.first().map(|c| c.fiber.clone())
            } else {
                // Different type - remove old and start fresh
                self.remove_fiber(renderer, parent_id, old);
                None
            }
        } else {
            None
        };

        // Reconcile the children
        let child_fiber = self.reconcile_node(renderer, parent_id, old_child, &provider.children, is_root);

        // Pop the context value from the stack
        pop_context_value(provider.type_id);

        Some(FiberNode {
            vnode_type: FiberType::ContextProvider(provider.type_id),
            node_id: None,
            hooks: None,
            children: child_fiber
                .map(|f| vec![FiberChild { key: None, fiber: f }])
                .unwrap_or_default(),
            component_data: None,
        })
    }

    fn reconcile_text(
        &mut self,
        renderer: &mut dyn Renderer,
        parent_id: usize,
        old_fiber: Option<FiberNode>,
        text: &str,
        is_root: bool,
    ) -> Option<FiberNode> {
        // Check if we can reuse the old fiber
        if let Some(old) = &old_fiber {
            if let FiberType::Text(old_text) = &old.vnode_type {
                // Same type, update if needed
                let node_id = old.node_id.unwrap();
                if old_text != text {
                    renderer.update_text(node_id, text);
                }
                return Some(FiberNode {
                    vnode_type: FiberType::Text(text.to_string()),
                    node_id: Some(node_id),
                    hooks: None,
                    children: vec![],
                    component_data: None,
                });
            }
        }

        // Different type or no old fiber - create new
        if let Some(old) = old_fiber {
            self.remove_fiber(renderer, parent_id, &old);
        }

        let node_id = renderer.create_text(text);
        if !is_root {
            renderer.append_child(parent_id, node_id);
        }

        Some(FiberNode {
            vnode_type: FiberType::Text(text.to_string()),
            node_id: Some(node_id),
            hooks: None,
            children: vec![],
            component_data: None,
        })
    }

    fn reconcile_element(
        &mut self,
        renderer: &mut dyn Renderer,
        parent_id: usize,
        old_fiber: Option<FiberNode>,
        element: &VElement,
        is_root: bool,
    ) -> Option<FiberNode> {
        // Check if we can reuse the old fiber
        let (node_id, old_children) = if let Some(old) = &old_fiber {
            if let FiberType::Element(old_tag, ref old_props) = old.vnode_type {
                if old_tag == element.tag {
                    // Same element type, check if props changed
                    let node_id = old.node_id.unwrap();
                    if old_props != &element.props {
                        renderer.update_div(node_id, &element.props);
                    }
                    (node_id, Some(&old_fiber))
                } else {
                    // Different tag - remove old and create new
                    self.remove_fiber(renderer, parent_id, old);
                    let node_id = renderer.create_div(&element.props);
                    if !is_root {
                        renderer.append_child(parent_id, node_id);
                    }
                    (node_id, None)
                }
            } else {
                // Different type (not an element) - remove old and create new
                self.remove_fiber(renderer, parent_id, old);
                let node_id = renderer.create_div(&element.props);
                if !is_root {
                    renderer.append_child(parent_id, node_id);
                }
                (node_id, None)
            }
        } else {
            // No old fiber - create new
            let node_id = renderer.create_div(&element.props);
            if !is_root {
                renderer.append_child(parent_id, node_id);
            }
            (node_id, None)
        };

        // Reconcile children
        let old_children_vec = old_children
            .and_then(|f| f.as_ref().map(|f| &f.children))
            .cloned()
            .unwrap_or_default();

        let new_children =
            self.reconcile_children(renderer, node_id, old_children_vec, &element.children);

        Some(FiberNode {
            vnode_type: FiberType::Element(element.tag, element.props.clone()),
            node_id: Some(node_id),
            hooks: None,
            children: new_children,
            component_data: None,
        })
    }

    fn reconcile_component(
        &mut self,
        renderer: &mut dyn Renderer,
        parent_id: usize,
        old_fiber: Option<FiberNode>,
        component: &VComponent,
        _is_root: bool,
    ) -> Option<FiberNode> {
        // Check if we can reuse the old fiber's hooks
        let (hooks, old_child) = if let Some(old) = &old_fiber {
            if old.vnode_type == FiberType::Component(component.component_type) {
                // Same component type - reuse hooks
                (
                    old.hooks.clone().unwrap_or_else(|| {
                        Rc::new(RefCell::new(Vec::new()))
                    }),
                    old.children.first().map(|c| c.fiber.clone()),
                )
            } else {
                // Different component - remove old and start fresh
                self.remove_fiber(renderer, parent_id, old);
                (Rc::new(RefCell::new(Vec::new())), None)
            }
        } else {
            (Rc::new(RefCell::new(Vec::new())), None)
        };

        // Allocate component ID for this instance
        let component_id = self.next_component_id;
        self.next_component_id += 1;

        // Set up render context for hooks
        RENDER_CONTEXT.with(|ctx| {
            *ctx.borrow_mut() = Some(RenderContext {
                component_id,
                hook_index: 0,
                hooks: hooks.clone(),
                pending_updates: self.pending_updates.clone(),
                sync_pending_updates: self.sync_pending_updates.clone(),
                update_notifier: self.update_sender.clone(),
            });
        });

        // Render the component
        let rendered_vnode = (component.render_fn)(component.props.as_ref());

        // Clear render context
        RENDER_CONTEXT.with(|ctx| {
            *ctx.borrow_mut() = None;
        });

        // Reconcile the rendered output
        let child_fiber = self.reconcile_node(renderer, parent_id, old_child, &rendered_vnode, false);

        // Handle old fiber cleanup for component type change
        if let Some(old) = old_fiber {
            if old.vnode_type != FiberType::Component(component.component_type) {
                // Already removed above
            }
        }

        Some(FiberNode {
            vnode_type: FiberType::Component(component.component_type),
            node_id: None,
            hooks: Some(hooks),
            children: child_fiber
                .map(|f| {
                    vec![FiberChild {
                        key: None,
                        fiber: f,
                    }]
                })
                .unwrap_or_default(),
            component_data: Some(ComponentData {
                component_type: component.component_type,
                props: component.props.clone(),
                render_fn: component.render_fn.clone(),
            }),
        })
    }

    fn reconcile_fragment(
        &mut self,
        renderer: &mut dyn Renderer,
        parent_id: usize,
        old_fiber: Option<FiberNode>,
        children: &[VChild],
    ) -> Option<FiberNode> {
        let old_children = old_fiber.map(|f| f.children).unwrap_or_default();
        let new_children = self.reconcile_children(renderer, parent_id, old_children, children);

        Some(FiberNode {
            vnode_type: FiberType::Fragment,
            node_id: None,
            hooks: None,
            children: new_children,
            component_data: None,
        })
    }

    fn reconcile_children(
        &mut self,
        renderer: &mut dyn Renderer,
        parent_id: usize,
        old_children: Vec<FiberChild>,
        new_children: &[VChild],
    ) -> Vec<FiberChild> {
        // Build a map of old children by key, tracking their original index
        let mut old_by_key: HashMap<Key, (usize, FiberChild)> = HashMap::new();
        let mut old_by_index: Vec<Option<FiberChild>> = Vec::new();

        for (idx, child) in old_children.into_iter().enumerate() {
            if let Some(key) = &child.key {
                old_by_key.insert(key.clone(), (idx, child));
            } else {
                old_by_index.push(Some(child));
            }
        }

        let mut result = Vec::new();
        let mut unkeyed_index = 0;

        // First pass: match children, tracking old indices for reordering
        // Each entry: (key, old_fiber, old_index_if_reused, vchild)
        let mut new_fibers: Vec<(Option<Key>, Option<FiberNode>, Option<usize>, VChild)> = Vec::new();

        for new_child in new_children {
            let (old_fiber, old_idx) = if let Some(key) = &new_child.key {
                if let Some((idx, child)) = old_by_key.remove(key) {
                    (Some(child.fiber), Some(idx))
                } else {
                    (None, None)
                }
            } else {
                // Find next unkeyed old child
                let mut found = None;
                let mut found_idx = None;
                while unkeyed_index < old_by_index.len() {
                    if old_by_index[unkeyed_index].is_some() {
                        let old = old_by_index[unkeyed_index].take();
                        found_idx = Some(unkeyed_index);
                        unkeyed_index += 1;
                        found = old.map(|c| c.fiber);
                        break;
                    }
                    unkeyed_index += 1;
                }
                (found, found_idx)
            };

            new_fibers.push((new_child.key.clone(), old_fiber, old_idx, new_child.clone()));
        }

        // Remove unused old children
        for (_, (_, child)) in old_by_key {
            self.remove_fiber(renderer, parent_id, &child.fiber);
        }
        for child in old_by_index.into_iter().flatten() {
            self.remove_fiber(renderer, parent_id, &child.fiber);
        }

        // Second pass: reconcile children and determine which need repositioning
        // We use the "last placed index" algorithm: if a node's old index is less than
        // the last placed index, it needs to be moved.
        let mut last_placed_index: usize = 0;
        let mut reconciled: Vec<(Option<Key>, FiberNode, bool)> = Vec::new(); // (key, fiber, needs_move)

        for (key, old_fiber, old_idx, new_child) in new_fibers {
            let is_new = old_fiber.is_none();
            let fiber = self.reconcile_node_without_append(renderer, parent_id, old_fiber, &new_child.node);

            if let Some(fiber) = fiber {
                let needs_move = if is_new {
                    true // New nodes always need to be inserted
                } else if let Some(idx) = old_idx {
                    if idx < last_placed_index {
                        true // Node was before the last placed node, needs to move
                    } else {
                        last_placed_index = idx;
                        false // Node is already in correct relative order
                    }
                } else {
                    true
                };

                reconciled.push((key, fiber, needs_move));
            }
        }

        // Third pass: emit positioning operations
        // We iterate backwards to find the "next sibling" for insert_before
        let mut next_sibling_id: Option<usize> = None;

        for (key, fiber, needs_move) in reconciled.into_iter().rev() {
            let node_ids = self.get_fiber_node_ids(&fiber);

            if needs_move {
                for &node_id in &node_ids {
                    if let Some(next_id) = next_sibling_id {
                        renderer.insert_before(parent_id, node_id, next_id);
                    } else {
                        renderer.append_child(parent_id, node_id);
                    }
                }
            }

            // Update next_sibling_id to the first node of this fiber
            if let Some(&first_id) = node_ids.first() {
                next_sibling_id = Some(first_id);
            }

            result.push(FiberChild { key, fiber });
        }

        // Reverse result since we iterated backwards
        result.reverse();
        result
    }

    /// Reconciles a node without appending it to the parent (used for children reconciliation
    /// where we handle positioning separately).
    fn reconcile_node_without_append(
        &mut self,
        renderer: &mut dyn Renderer,
        parent_id: usize,
        old_fiber: Option<FiberNode>,
        vnode: &VNode,
    ) -> Option<FiberNode> {
        match vnode {
            VNode::Empty => {
                if let Some(old) = old_fiber {
                    self.remove_fiber(renderer, parent_id, &old);
                }
                Some(FiberNode {
                    vnode_type: FiberType::Empty,
                    node_id: None,
                    hooks: None,
                    children: vec![],
                    component_data: None,
                })
            }

            VNode::Text(text) => {
                // Check if we can reuse the old fiber
                if let Some(old) = &old_fiber {
                    if let FiberType::Text(old_text) = &old.vnode_type {
                        let node_id = old.node_id.unwrap();
                        if old_text != text {
                            renderer.update_text(node_id, text);
                        }
                        return Some(FiberNode {
                            vnode_type: FiberType::Text(text.to_string()),
                            node_id: Some(node_id),
                            hooks: None,
                            children: vec![],
                            component_data: None,
                        });
                    }
                }

                // Different type or no old fiber - create new (but don't append)
                if let Some(old) = old_fiber {
                    self.remove_fiber(renderer, parent_id, &old);
                }

                let node_id = renderer.create_text(text);
                Some(FiberNode {
                    vnode_type: FiberType::Text(text.to_string()),
                    node_id: Some(node_id),
                    hooks: None,
                    children: vec![],
                    component_data: None,
                })
            }

            VNode::Element(element) => {
                let (node_id, old_children) = if let Some(old) = &old_fiber {
                    if let FiberType::Element(old_tag, ref old_props) = old.vnode_type {
                        if old_tag == element.tag {
                            let node_id = old.node_id.unwrap();
                            if old_props != &element.props {
                                renderer.update_div(node_id, &element.props);
                            }
                            (node_id, Some(&old_fiber))
                        } else {
                            self.remove_fiber(renderer, parent_id, old);
                            let node_id = renderer.create_div(&element.props);
                            (node_id, None)
                        }
                    } else {
                        self.remove_fiber(renderer, parent_id, old);
                        let node_id = renderer.create_div(&element.props);
                        (node_id, None)
                    }
                } else {
                    let node_id = renderer.create_div(&element.props);
                    (node_id, None)
                };

                let old_children_vec = old_children
                    .and_then(|f| f.as_ref().map(|f| &f.children))
                    .cloned()
                    .unwrap_or_default();

                let new_children =
                    self.reconcile_children(renderer, node_id, old_children_vec, &element.children);

                Some(FiberNode {
                    vnode_type: FiberType::Element(element.tag, element.props.clone()),
                    node_id: Some(node_id),
                    hooks: None,
                    children: new_children,
                    component_data: None,
                })
            }

            VNode::Component(component) => {
                self.reconcile_component(renderer, parent_id, old_fiber, component, false)
            }

            VNode::Fragment(children) => {
                self.reconcile_fragment(renderer, parent_id, old_fiber, children)
            }

            VNode::ContextProvider(provider) => {
                self.reconcile_context_provider(renderer, parent_id, old_fiber, provider, false)
            }
        }
    }

    /// Returns all DOM node IDs associated with a fiber (used for reordering).
    fn get_fiber_node_ids(&self, fiber: &FiberNode) -> Vec<usize> {
        match &fiber.vnode_type {
            FiberType::Empty => vec![],
            FiberType::Text(_) | FiberType::Element(..) => {
                fiber.node_id.map(|id| vec![id]).unwrap_or_default()
            }
            FiberType::Component(_) | FiberType::Fragment | FiberType::ContextProvider(_) => {
                let mut ids = Vec::new();
                for child in &fiber.children {
                    ids.extend(self.get_fiber_node_ids(&child.fiber));
                }
                ids
            }
        }
    }

    fn remove_fiber(&self, renderer: &mut dyn Renderer, parent_id: usize, fiber: &FiberNode) {
        match &fiber.vnode_type {
            FiberType::Empty => {}
            FiberType::Text(_) | FiberType::Element(..) => {
                if let Some(node_id) = fiber.node_id {
                    renderer.remove_child(parent_id, node_id);
                }
            }
            FiberType::Component(_) | FiberType::Fragment | FiberType::ContextProvider(_) => {
                // Remove all child fibers
                for child in &fiber.children {
                    self.remove_fiber(renderer, parent_id, &child.fiber);
                }
            }
        }
    }
}

// ============================================================================
// Clone implementations for FiberNode
// ============================================================================

impl Clone for FiberNode {
    fn clone(&self) -> Self {
        Self {
            vnode_type: self.vnode_type.clone(),
            node_id: self.node_id,
            hooks: self.hooks.clone(),
            children: self.children.clone(),
            component_data: self.component_data.clone(),
        }
    }
}

impl Clone for FiberChild {
    fn clone(&self) -> Self {
        Self {
            key: self.key.clone(),
            fiber: self.fiber.clone(),
        }
    }
}

// ============================================================================
// Helper Functions for Creating VNodes
// ============================================================================

pub fn text(content: impl Into<String>) -> VNode {
    VNode::Text(content.into())
}

pub fn div(props: DivProps, children: Vec<VChild>) -> VNode {
    VNode::Element(VElement {
        tag: ElementTag::Div,
        props,
        children,
    })
}

pub fn fragment(children: Vec<VChild>) -> VNode {
    VNode::Fragment(children)
}

pub fn empty() -> VNode {
    VNode::Empty
}

/// Create a component VNode.
/// `props` are the component's props.
/// `render` is the render function that takes props and returns a VNode.
/// 
/// The component type ID is derived from the function pointer address,
/// so each unique function automatically gets a unique ID.
pub fn component<P: 'static + Clone>(props: P, render: fn(&P) -> VNode) -> VNode {
    // Use the function pointer address as the component type ID
    let type_id = render as usize;
    
    VNode::Component(VComponent {
        component_type: type_id,
        props: Rc::new(props),
        render_fn: Rc::new(move |any_props| {
            let props = any_props.downcast_ref::<P>().unwrap();
            render(props)
        }),
    })
}

