//! Terminal renderer with Taffy-powered layout.

use std::collections::{HashMap, HashSet};
use std::io::{self, Write};

use crossterm::{
    cursor,
    event::{self, EventStream, MouseEventKind},
    execute,
    style::{self, SetBackgroundColor, SetForegroundColor},
    terminal::{self, ClearType},
};
use futures::StreamExt;
use monospace_layout::TextLayout;
use simili_react::{
    run_pending_layout_effects, AlignItems, AlignSelf, App, BackgroundClip, Callback, Color,
    Display, DivProps, Edges, FlexDirection, JustifyContent, KeyEvent, LayoutInfo, Length,
    MouseButton, MouseEvent, Overflow, OverflowWrap, Position, Renderer, Style, TextAlign,
    TextLayoutInfo, TextLineInfo, VNode, WhiteSpace,
};
use taffy::{prelude::*, TaffyTree};

use crate::buffer::{Buffer, Cell, optimize_changes};
use crate::events::InputEvent;

// ============================================================================
// Taffy Style Conversion
// ============================================================================

/// Convert our Length to Taffy's Dimension.
fn length_to_dimension(length: Length) -> Dimension {
    match length {
        Length::Auto => Dimension::Auto,
        Length::Px(v) => Dimension::Length(v),
        Length::Percent(v) => Dimension::Percent(v / 100.0),
    }
}

/// Convert our Length to Taffy's LengthPercentageAuto.
fn length_to_lpa(length: Length) -> LengthPercentageAuto {
    match length {
        Length::Auto => LengthPercentageAuto::Auto,
        Length::Px(v) => LengthPercentageAuto::Length(v),
        Length::Percent(v) => LengthPercentageAuto::Percent(v / 100.0),
    }
}

/// Convert our Length to Taffy's LengthPercentageAuto for margins.
/// Unlike general length_to_lpa, this treats Auto as 0 to prevent
/// unexpected centering behavior (margin: auto causes centering in flexbox).
fn length_to_lpa_margin(length: Length) -> LengthPercentageAuto {
    match length {
        // For margins, Auto should be 0, not auto (which causes centering)
        Length::Auto => LengthPercentageAuto::Length(0.0),
        Length::Px(v) => LengthPercentageAuto::Length(v),
        Length::Percent(v) => LengthPercentageAuto::Percent(v / 100.0),
    }
}

/// Convert Edges to Taffy Rect for margins (treats Auto as 0).
fn edges_to_rect_margin(edges: &Edges) -> Rect<LengthPercentageAuto> {
    Rect {
        top: length_to_lpa_margin(edges.top),
        right: length_to_lpa_margin(edges.right),
        bottom: length_to_lpa_margin(edges.bottom),
        left: length_to_lpa_margin(edges.left),
    }
}

/// Convert our Length to Taffy's LengthPercentage (for padding/gap which don't support auto).
fn length_to_lp(length: Length) -> LengthPercentage {
    match length {
        Length::Auto => LengthPercentage::Length(0.0),
        Length::Px(v) => LengthPercentage::Length(v),
        Length::Percent(v) => LengthPercentage::Percent(v / 100.0),
    }
}

/// Convert our Edges to Taffy's Rect<LengthPercentageAuto>.
fn edges_to_rect_lpa(edges: &Edges) -> Rect<LengthPercentageAuto> {
    Rect {
        top: length_to_lpa(edges.top),
        right: length_to_lpa(edges.right),
        bottom: length_to_lpa(edges.bottom),
        left: length_to_lpa(edges.left),
    }
}

/// Convert our Style to Taffy's Style.
fn style_to_taffy(style: &Style) -> taffy::Style {
    // Calculate padding, adding 1 for border on each side if border is present
    let border_size = if style.border.is_some() { 1.0 } else { 0.0 };
    let padding = Rect {
        top: add_length_px(length_to_lp(style.padding.top), border_size),
        right: add_length_px(length_to_lp(style.padding.right), border_size),
        bottom: add_length_px(length_to_lp(style.padding.bottom), border_size),
        left: add_length_px(length_to_lp(style.padding.left), border_size),
    };

    taffy::Style {
        display: match style.display {
            Display::Block => taffy::Display::Block,
            Display::Flex => taffy::Display::Flex,
            Display::None => taffy::Display::None,
        },
        position: match style.position {
            Position::Relative => taffy::Position::Relative,
            Position::Absolute => taffy::Position::Absolute,
        },
        overflow: taffy::Point {
            x: match style.overflow {
                Overflow::Visible => taffy::Overflow::Visible,
                Overflow::Hidden => taffy::Overflow::Hidden,
                Overflow::Scroll => taffy::Overflow::Scroll,
            },
            y: match style.overflow {
                Overflow::Visible => taffy::Overflow::Visible,
                Overflow::Hidden => taffy::Overflow::Hidden,
                Overflow::Scroll => taffy::Overflow::Scroll,
            },
        },
        size: Size {
            width: length_to_dimension(style.width),
            height: length_to_dimension(style.height),
        },
        min_size: Size {
            width: length_to_dimension(style.min_width),
            height: length_to_dimension(style.min_height),
        },
        max_size: Size {
            width: length_to_dimension(style.max_width),
            height: length_to_dimension(style.max_height),
        },
        flex_direction: match style.flex_direction {
            FlexDirection::Row => taffy::FlexDirection::Row,
            FlexDirection::Column => taffy::FlexDirection::Column,
            FlexDirection::RowReverse => taffy::FlexDirection::RowReverse,
            FlexDirection::ColumnReverse => taffy::FlexDirection::ColumnReverse,
        },
        flex_wrap: if style.flex_wrap {
            taffy::FlexWrap::Wrap
        } else {
            taffy::FlexWrap::NoWrap
        },
        justify_content: Some(match style.justify_content {
            JustifyContent::FlexStart => taffy::JustifyContent::FlexStart,
            JustifyContent::FlexEnd => taffy::JustifyContent::FlexEnd,
            JustifyContent::Center => taffy::JustifyContent::Center,
            JustifyContent::SpaceBetween => taffy::JustifyContent::SpaceBetween,
            JustifyContent::SpaceAround => taffy::JustifyContent::SpaceAround,
            JustifyContent::SpaceEvenly => taffy::JustifyContent::SpaceEvenly,
        }),
        align_items: Some(match style.align_items {
            AlignItems::FlexStart => taffy::AlignItems::FlexStart,
            AlignItems::FlexEnd => taffy::AlignItems::FlexEnd,
            AlignItems::Center => taffy::AlignItems::Center,
            AlignItems::Stretch => taffy::AlignItems::Stretch,
            AlignItems::Baseline => taffy::AlignItems::Baseline,
        }),
        // Ensure flex lines stretch to fill the container (important for single-line flex)
        align_content: Some(taffy::AlignContent::Stretch),
        align_self: match style.align_self {
            AlignSelf::Auto => None,
            AlignSelf::FlexStart => Some(taffy::AlignSelf::FlexStart),
            AlignSelf::FlexEnd => Some(taffy::AlignSelf::FlexEnd),
            AlignSelf::Center => Some(taffy::AlignSelf::Center),
            AlignSelf::Stretch => Some(taffy::AlignSelf::Stretch),
            AlignSelf::Baseline => Some(taffy::AlignSelf::Baseline),
        },
        flex_grow: style.flex_grow,
        flex_shrink: style.flex_shrink,
        flex_basis: length_to_dimension(style.flex_basis),
        gap: Size {
            width: LengthPercentage::Length(style.column_gap.unwrap_or(style.gap)),
            height: LengthPercentage::Length(style.row_gap.unwrap_or(style.gap)),
        },
        margin: edges_to_rect_margin(&style.margin),
        padding,
        inset: edges_to_rect_lpa(&style.inset),
        ..Default::default()
    }
}

/// Add a fixed pixel value to a LengthPercentage.
fn add_length_px(lp: LengthPercentage, px: f32) -> LengthPercentage {
    match lp {
        LengthPercentage::Length(l) => LengthPercentage::Length(l + px),
        LengthPercentage::Percent(p) => {
            // For percentage, we can't easily add pixels, so just use the percentage
            // This is a limitation - borders with percentage padding might be slightly off
            if px > 0.0 {
                // Return a length that's at least the border size
                LengthPercentage::Length(px)
            } else {
                LengthPercentage::Percent(p)
            }
        }
    }
}

/// Configures a TextLayout based on text layout settings.
/// Returns `true` if any setting changed that requires a relayout.
fn configure_text_layout(text_layout: &mut TextLayout, settings: &TextLayoutSettings) -> bool {
    let mut needs_relayout = false;

    // Configure based on white-space property
    match settings.white_space {
        WhiteSpace::Normal => {
            needs_relayout |= text_layout.set_soft_wrap(true);
            needs_relayout |= text_layout.set_collapse_whitespaces(true);
            needs_relayout |= text_layout.set_demote_newlines(false);
            needs_relayout |= text_layout.set_preserve_leading_spaces(false);
            needs_relayout |= text_layout.set_preserve_trailing_spaces(false);
        }
        WhiteSpace::Pre => {
            needs_relayout |= text_layout.set_soft_wrap(false);
            needs_relayout |= text_layout.set_collapse_whitespaces(false);
            needs_relayout |= text_layout.set_demote_newlines(false);
            needs_relayout |= text_layout.set_preserve_leading_spaces(true);
            needs_relayout |= text_layout.set_preserve_trailing_spaces(true);
        }
        WhiteSpace::PreWrap => {
            needs_relayout |= text_layout.set_soft_wrap(true);
            needs_relayout |= text_layout.set_collapse_whitespaces(false);
            needs_relayout |= text_layout.set_demote_newlines(false);
            needs_relayout |= text_layout.set_preserve_leading_spaces(true);
            needs_relayout |= text_layout.set_preserve_trailing_spaces(true);
        }
        WhiteSpace::NoWrap => {
            needs_relayout |= text_layout.set_soft_wrap(false);
            needs_relayout |= text_layout.set_collapse_whitespaces(true);
            needs_relayout |= text_layout.set_demote_newlines(true);
            needs_relayout |= text_layout.set_preserve_leading_spaces(false);
            needs_relayout |= text_layout.set_preserve_trailing_spaces(false);
        }
        WhiteSpace::PreLine => {
            needs_relayout |= text_layout.set_soft_wrap(true);
            needs_relayout |= text_layout.set_collapse_whitespaces(true);
            needs_relayout |= text_layout.set_demote_newlines(false);
            needs_relayout |= text_layout.set_preserve_leading_spaces(false);
            needs_relayout |= text_layout.set_preserve_trailing_spaces(false);
        }
    }

    // Configure word breaking based on overflow-wrap
    match settings.overflow_wrap {
        OverflowWrap::Normal => {
            needs_relayout |= text_layout.set_allow_word_breaks(false);
        }
        OverflowWrap::BreakWord => {
            needs_relayout |= text_layout.set_allow_word_breaks(true);
        }
    }

    // Configure text alignment
    match settings.text_align {
        TextAlign::Justify => {
            needs_relayout |= text_layout.set_justify_text(true);
        }
        _ => {
            needs_relayout |= text_layout.set_justify_text(false);
        }
    }

    needs_relayout
}

// ============================================================================
// Terminal Node
// ============================================================================

/// Text layout settings inherited from the parent element.
#[derive(Clone, Debug, Default)]
pub struct TextLayoutSettings {
    pub white_space: WhiteSpace,
    pub overflow_wrap: OverflowWrap,
    pub text_align: TextAlign,
}

/// A node in the terminal renderer's tree.
pub struct TerminalNode {
    /// The Taffy node ID for layout calculations.
    taffy_id: NodeId,
    /// The props for this node (for divs).
    props: Option<DivProps>,
    /// Text content (for text nodes).
    text: Option<String>,
    /// Text layout engine for computing multi-line text.
    text_layout: Option<TextLayout>,
    /// Text layout settings (from parent style).
    text_settings: TextLayoutSettings,
    /// Child node IDs in order.
    children: Vec<usize>,
    /// Parent node ID.
    parent: Option<usize>,
    /// Current scroll position (horizontal, vertical).
    scroll_offset: (f32, f32),
    /// Cursor offset within text content (for focusable text nodes).
    cursor_offset: Option<usize>,
}

/// Layout result for a node.
#[derive(Clone, Copy, Debug, Default)]
pub struct LayoutRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    /// Total scrollable content width (content may exceed visible width).
    pub content_width: f32,
    /// Total scrollable content height (content may exceed visible height).
    pub content_height: f32,
}

/// A clipping rectangle that limits where content can be drawn.
#[derive(Clone, Copy, Debug)]
pub struct ClipRect {
    pub min_x: f32,
    pub min_y: f32,
    pub max_x: f32,
    pub max_y: f32,
}

impl ClipRect {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            min_x: x,
            min_y: y,
            max_x: x + width,
            max_y: y + height,
        }
    }

    /// Returns the intersection of this clip rect with another.
    pub fn intersect(&self, other: &ClipRect) -> ClipRect {
        ClipRect {
            min_x: self.min_x.max(other.min_x),
            min_y: self.min_y.max(other.min_y),
            max_x: self.max_x.min(other.max_x),
            max_y: self.max_y.min(other.max_y),
        }
    }

    /// Returns true if the clip rect has positive area.
    pub fn is_valid(&self) -> bool {
        self.max_x > self.min_x && self.max_y > self.min_y
    }

    /// Returns true if a point is inside the clip rect.
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.min_x && x < self.max_x && y >= self.min_y && y < self.max_y
    }
}

// ============================================================================
// Terminal Renderer
// ============================================================================

/// A terminal renderer that uses Taffy for layout.
pub struct TerminalRenderer {
    /// Taffy layout tree. Stores our node ID as context for measure functions.
    taffy: TaffyTree<usize>,
    /// Our node storage, keyed by our internal node ID.
    pub(crate) nodes: HashMap<usize, TerminalNode>,
    /// Next available node ID.
    next_id: usize,
    /// Root node ID in the terminal (always 0).
    pub(crate) root_id: usize,
    /// Terminal size in columns and rows.
    terminal_size: (u16, u16),
    /// Whether layout needs to be recomputed.
    layout_dirty: bool,
    /// Cached layout results.
    layout_cache: HashMap<usize, LayoutRect>,
    /// Set of node IDs currently under the mouse cursor.
    /// Used to detect mouse enter/leave events.
    hovered_nodes: HashSet<usize>,
    /// Currently focused node ID (if any).
    focused_node: Option<usize>,
    /// List of focusable node IDs, sorted by (tab_index, document_order).
    /// Updated when nodes are added, removed, or their tab_index changes.
    focus_list: Vec<usize>,
    /// Whether the focus list needs to be rebuilt.
    focus_list_dirty: bool,
}

impl TerminalRenderer {
    pub fn new() -> Self {
        let mut taffy = TaffyTree::new();

        // Create root taffy node with flex container properties
        // This ensures children are properly positioned
        let root_taffy_id = taffy
            .new_leaf_with_context(
                taffy::Style {
                    display: taffy::Display::Flex,
                    size: Size {
                        width: Dimension::Percent(1.0),
                        height: Dimension::Percent(1.0),
                    },
                    // Stretch children to fill the root by default
                    align_items: Some(taffy::AlignItems::Stretch),
                    justify_content: Some(taffy::JustifyContent::FlexStart),
                    ..Default::default()
                },
                0, // root node ID
            )
            .unwrap();

        let mut nodes = HashMap::new();
        nodes.insert(
            0,
            TerminalNode {
                taffy_id: root_taffy_id,
                props: Some(DivProps::default()),
                text: None,
                text_layout: None,
                text_settings: TextLayoutSettings::default(),
                children: Vec::new(),
                parent: None,
                scroll_offset: (0.0, 0.0),
                cursor_offset: None,
            },
        );

        // Get terminal size
        let terminal_size = terminal::size().unwrap_or((80, 24));

        Self {
            taffy,
            nodes,
            next_id: 1,
            root_id: 0,
            terminal_size,
            layout_dirty: true,
            layout_cache: HashMap::new(),
            hovered_nodes: HashSet::new(),
            focused_node: None,
            focus_list: Vec::new(),
            focus_list_dirty: true,
        }
    }

    /// Updates the terminal size.
    pub fn set_size(&mut self, columns: u16, rows: u16) {
        if self.terminal_size != (columns, rows) {
            self.terminal_size = (columns, rows);
            self.layout_dirty = true;
        }
    }

    /// Computes layout for all nodes.
    pub fn compute_layout(&mut self) {
        if !self.layout_dirty {
            return;
        }

        // Update text settings for all text nodes from their parent's current styles
        self.update_text_settings();

        let root_node = self.nodes.get(&self.root_id).unwrap();
        let available = Size {
            width: AvailableSpace::Definite(self.terminal_size.0 as f32),
            height: AvailableSpace::Definite(self.terminal_size.1 as f32),
        };

        // Use compute_layout_with_measure to handle text node sizing
        self.taffy
            .compute_layout_with_measure(
                root_node.taffy_id,
                available,
                |known_dimensions, available_space, _node_id, node_context, _style| {
                    // Get our node ID from context
                    let Some(our_node_id) = node_context else {
                        // No context - return known dimensions or zero
                        return Size {
                            width: known_dimensions.width.unwrap_or(0.0),
                            height: known_dimensions.height.unwrap_or(0.0),
                        };
                    };
                    let our_node_id = *our_node_id;

                    // Get the node
                    let Some(node) = self.nodes.get_mut(&our_node_id) else {
                        return Size {
                            width: known_dimensions.width.unwrap_or(0.0),
                            height: known_dimensions.height.unwrap_or(0.0),
                        };
                    };

                    // Only text nodes need custom measuring
                    // For non-text nodes (divs), just return known dimensions - Taffy handles the rest
                    let Some(ref mut text_layout) = node.text_layout else {
                        return Size {
                            width: known_dimensions.width.unwrap_or(0.0),
                            height: known_dimensions.height.unwrap_or(0.0),
                        };
                    };

                    // Configure text layout based on settings
                    let settings = &node.text_settings;
                    let mut needs_relayout = configure_text_layout(text_layout, settings);

                    // Determine available width for wrapping
                    let available_width = match available_space.width {
                        AvailableSpace::Definite(w) => w as usize,
                        AvailableSpace::MinContent => 1,
                        AvailableSpace::MaxContent => usize::MAX,
                    };

                    // Set columns for text layout
                    needs_relayout |= text_layout.set_columns(available_width);
                    if needs_relayout {
                        text_layout.apply_configuration();
                    }

                    // Return computed size
                    let width = known_dimensions.width.unwrap_or(text_layout.column_count() as f32);
                    let height = known_dimensions.height.unwrap_or(text_layout.row_count() as f32);

                    Size { width, height }
                },
            )
            .unwrap();

        // Cache layout results
        self.layout_cache.clear();
        let _ = self.cache_layout_recursive(self.root_id, 0.0, 0.0);

        // Populate NodeRefs with layout information
        self.populate_node_refs();

        self.layout_dirty = false;
    }

    fn cache_layout_recursive(&mut self, node_id: usize, parent_x: f32, parent_y: f32) -> (f32, f32) {
        // First, get the taffy layout to know the final width
        let taffy_id = self.nodes.get(&node_id).unwrap().taffy_id;
        let taffy_layout = self.taffy.layout(taffy_id).unwrap();
        let taffy_x = taffy_layout.location.x;
        let taffy_y = taffy_layout.location.y;
        let taffy_width = taffy_layout.size.width;
        let taffy_height = taffy_layout.size.height;

        // For text nodes, re-configure the TextLayout with the final width from Taffy
        // This ensures the text is laid out correctly for the actual assigned width
        let node = self.nodes.get_mut(&node_id).unwrap();
        if let Some(ref mut text_layout) = node.text_layout {
            let final_width = taffy_width as usize;
            let mut needs_relayout = configure_text_layout(text_layout, &node.text_settings);
            needs_relayout |= text_layout.set_columns(final_width);
            if needs_relayout {
                text_layout.apply_configuration();
            }
        }

        // Now get immutable reference to read values
        let node = self.nodes.get(&node_id).unwrap();

        // Copy values we need from borrows before recursing
        let scroll_offset = node.scroll_offset;
        let children: Vec<usize> = node.children.clone();

        // For text nodes, get the intrinsic size from TextLayout (now properly configured)
        let (intrinsic_width, intrinsic_height) = if let Some(ref text_layout) = node.text_layout {
            (
                text_layout.column_count() as f32,
                text_layout.row_count() as f32,
            )
        } else {
            (taffy_width, taffy_height)
        };

        let x = parent_x + taffy_x;
        let y = parent_y + taffy_y;

        // Get border size for this node (affects content area calculation)
        let border_size = node
            .props
            .as_ref()
            .and_then(|p| p.style.border)
            .map(|_| 1.0)
            .unwrap_or(0.0);

        // Initialize content size - for nodes with borders, this represents
        // the content area size (visible height inside borders)
        let visible_width = (taffy_width - 2.0 * border_size).max(0.0);
        let visible_height = (taffy_height - 2.0 * border_size).max(0.0);
        let mut content_width = visible_width.max(intrinsic_width);
        let mut content_height = visible_height.max(intrinsic_height);

        // Recursively layout children to get their content bounds
        for child_id in children {
            // Child positions are offset by parent's scroll position for rendering
            let (child_content_width, child_content_height) = self.cache_layout_recursive(
                child_id,
                x - scroll_offset.0,
                y - scroll_offset.1,
            );

            // Get child's layout to determine its extent within this container
            if let Some(child_layout) = self.layout_cache.get(&child_id) {
                // Child's position relative to content area (inside borders, without scroll)
                // Subtract border offset to get position relative to content area
                let child_rel_x = child_layout.x - x + scroll_offset.0 - border_size;
                let child_rel_y = child_layout.y - y + scroll_offset.1 - border_size;

                // The content extends to the end of the child
                content_width = content_width.max(child_rel_x + child_content_width);
                content_height = content_height.max(child_rel_y + child_content_height);
            }
        }

        self.layout_cache.insert(
            node_id,
            LayoutRect {
                x,
                y,
                width: taffy_width,
                height: taffy_height,
                content_width,
                content_height,
            },
        );

        (content_width, content_height)
    }

    /// Gets the layout for a node.
    pub fn get_layout(&self, node_id: usize) -> Option<LayoutRect> {
        self.layout_cache.get(&node_id).copied()
    }

    /// Performs hit testing to find the node at a given position.
    /// Returns the deepest node containing the position.
    pub fn hit_test(&self, x: f32, y: f32) -> Option<usize> {
        self.hit_test_recursive(self.root_id, x, y)
    }

    fn hit_test_recursive(&self, node_id: usize, x: f32, y: f32) -> Option<usize> {
        let layout = self.layout_cache.get(&node_id)?;

        // Check if point is within this node's bounds
        if x < layout.x
            || x >= layout.x + layout.width
            || y < layout.y
            || y >= layout.y + layout.height
        {
            return None;
        }

        // Check children in reverse order (last child is on top)
        let node = self.nodes.get(&node_id)?;
        for &child_id in node.children.iter().rev() {
            if let Some(hit) = self.hit_test_recursive(child_id, x, y) {
                return Some(hit);
            }
        }

        // No child hit, return this node
        Some(node_id)
    }

    /// Triggers on_click for the node at the given position.
    /// Walks up the tree until it finds a node with an on_click handler.
    /// Also sets focus to the first focusable element clicked.
    pub fn dispatch_click(&mut self, event: &MouseEvent) -> bool {
        let x = event.x as f32;
        let y = event.y as f32;

        // First pass: find the focusable element and click handler in the click path
        let mut current = self.hit_test(x, y);
        let mut focus_target: Option<usize> = None;
        let mut click_callback: Option<Callback<MouseEvent>> = None;

        while let Some(node_id) = current {
            if let Some(node) = self.nodes.get(&node_id) {
                if let Some(props) = &node.props {
                    // Record the first focusable element
                    if focus_target.is_none() && props.tab_index.is_some() {
                        focus_target = Some(node_id);
                    }

                    // Record the first click handler
                    if click_callback.is_none() {
                        if let Some(callback) = &props.on_click {
                            click_callback = Some(callback.clone());
                        }
                    }
                }
                current = node.parent;
            } else {
                break;
            }
        }

        // Set focus if we found a focusable element
        if let Some(focus_id) = focus_target {
            self.set_focus(Some(focus_id));
        }

        // Call the click handler if we found one
        if let Some(callback) = click_callback {
            callback.call(event);
            return true;
        }

        false
    }

    /// Updates hover state and dispatches mouse enter/leave events.
    /// Returns true if any callbacks were fired.
    pub fn update_hover(&mut self, event: &MouseEvent) -> bool {
        let x = event.x as f32;
        let y = event.y as f32;

        // Collect all nodes under the mouse position (from deepest to root)
        let mut new_hovered: HashSet<usize> = HashSet::new();
        let mut current = self.hit_test(x, y);

        while let Some(node_id) = current {
            new_hovered.insert(node_id);
            current = self.nodes.get(&node_id).and_then(|n| n.parent);
        }

        // Find nodes that were entered (in new but not in old)
        let entered: Vec<usize> = new_hovered
            .difference(&self.hovered_nodes)
            .copied()
            .collect();

        // Find nodes that were left (in old but not in new)
        let left: Vec<usize> = self.hovered_nodes
            .difference(&new_hovered)
            .copied()
            .collect();

        let mut fired = false;

        // Fire mouse leave events (for nodes we left)
        for node_id in left {
            if let Some(node) = self.nodes.get(&node_id) {
                if let Some(props) = &node.props {
                    if let Some(callback) = &props.on_mouse_leave {
                        callback.call(event);
                        fired = true;
                    }
                }
            }
        }

        // Fire mouse enter events (for nodes we entered)
        for node_id in entered {
            if let Some(node) = self.nodes.get(&node_id) {
                if let Some(props) = &node.props {
                    if let Some(callback) = &props.on_mouse_enter {
                        callback.call(event);
                        fired = true;
                    }
                }
            }
        }

        // Update the hovered set
        self.hovered_nodes = new_hovered;

        fired
    }

    /// Clears hover state (e.g., when mouse leaves the terminal).
    /// Fires mouse leave events for all currently hovered nodes.
    pub fn clear_hover(&mut self) -> bool {
        let mut fired = false;

        // Create a synthetic mouse event for leave callbacks
        let synthetic_event = MouseEvent::new(0, 0, MouseButton::Left, crossterm::event::KeyModifiers::NONE);

        for node_id in std::mem::take(&mut self.hovered_nodes) {
            if let Some(node) = self.nodes.get(&node_id) {
                if let Some(props) = &node.props {
                    if let Some(callback) = &props.on_mouse_leave {
                        callback.call(&synthetic_event);
                        fired = true;
                    }
                }
            }
        }

        fired
    }

    /// Gets the click callback for a node (if it has one).
    pub fn get_callback(&self, node_id: usize) -> Option<Callback<MouseEvent>> {
        self.nodes
            .get(&node_id)
            .and_then(|n| n.props.as_ref())
            .and_then(|p| p.on_click.clone())
    }

    /// Handles scroll events at the given position.
    /// Returns true if scrolling occurred and layout needs to be recomputed.
    pub fn dispatch_scroll(&mut self, x: f32, y: f32, delta_x: f32, delta_y: f32) -> bool {
        // Find the scrollable node at this position
        let mut current = self.hit_test(x, y);

        while let Some(node_id) = current {
            // Check if this node is scrollable
            let layout = match self.layout_cache.get(&node_id) {
                Some(l) => *l,
                None => {
                    current = self.nodes.get(&node_id).and_then(|n| n.parent);
                    continue;
                }
            };

            let node = match self.nodes.get(&node_id) {
                Some(n) => n,
                None => break,
            };

            // Check if node has scrollable overflow
            let is_scrollable = node
                .props
                .as_ref()
                .map(|p| p.style.overflow == Overflow::Scroll || p.style.overflow == Overflow::Hidden)
                .unwrap_or(false);

            // Account for border when computing visible area
            let border_size = node
                .props
                .as_ref()
                .and_then(|p| p.style.border)
                .map(|_| 1.0)
                .unwrap_or(0.0);

            // Visible content area (inside borders)
            let visible_width = (layout.width - 2.0 * border_size).max(0.0);
            let visible_height = (layout.height - 2.0 * border_size).max(0.0);

            // Check if content exceeds visible area (scrollable content)
            let has_scroll_content = layout.content_height > visible_height
                || layout.content_width > visible_width;

            if is_scrollable && has_scroll_content {
                // Get the current scroll offset
                let (scroll_x, scroll_y) = node.scroll_offset;

                // Compute new scroll position with clamping
                let max_scroll_x = (layout.content_width - visible_width).max(0.0);
                let max_scroll_y = (layout.content_height - visible_height).max(0.0);

                let new_scroll_x = (scroll_x + delta_x).clamp(0.0, max_scroll_x);
                let new_scroll_y = (scroll_y + delta_y).clamp(0.0, max_scroll_y);

                // Update scroll offset if changed
                if new_scroll_x != scroll_x || new_scroll_y != scroll_y {
                    if let Some(node) = self.nodes.get_mut(&node_id) {
                        node.scroll_offset = (new_scroll_x, new_scroll_y);
                    }
                    self.layout_dirty = true;
                    return true;
                }

                // Even if we didn't scroll, we found the scrollable container
                return false;
            }

            current = node.parent;
        }

        false
    }

    /// Gets the scroll offset for a node.
    pub fn get_scroll_offset(&self, node_id: usize) -> Option<(f32, f32)> {
        self.nodes.get(&node_id).map(|n| n.scroll_offset)
    }

    /// Sets the scroll offset for a node.
    pub fn set_scroll_offset(&mut self, node_id: usize, scroll_x: f32, scroll_y: f32) {
        if let Some(node) = self.nodes.get_mut(&node_id) {
            node.scroll_offset = (scroll_x, scroll_y);
            self.layout_dirty = true;
        }
    }

    // ========================================================================
    // Focus Management
    // ========================================================================

    /// Rebuilds the focus list by collecting all focusable nodes and sorting them
    /// by (tab_index, document_order).
    fn rebuild_focus_list(&mut self) {
        if !self.focus_list_dirty {
            return;
        }

        self.focus_list.clear();

        // Collect focusable nodes with their tab_index and document order
        let mut focusable: Vec<(usize, i32, usize)> = Vec::new(); // (node_id, tab_index, doc_order)
        self.collect_focusable_nodes(self.root_id, &mut focusable, &mut 0);

        // Sort by (tab_index, document_order)
        focusable.sort_by(|a, b| {
            a.1.cmp(&b.1).then(a.2.cmp(&b.2))
        });

        // Extract just the node IDs
        self.focus_list = focusable.into_iter().map(|(id, _, _)| id).collect();
        self.focus_list_dirty = false;
    }

    /// Recursively collects focusable nodes in document order.
    fn collect_focusable_nodes(
        &self,
        node_id: usize,
        result: &mut Vec<(usize, i32, usize)>,
        doc_order: &mut usize,
    ) {
        let node = match self.nodes.get(&node_id) {
            Some(n) => n,
            None => return,
        };

        // Check if this node is focusable (has a tab_index)
        if let Some(props) = &node.props {
            if let Some(tab_index) = props.tab_index {
                result.push((node_id, tab_index, *doc_order));
            }
        }

        *doc_order += 1;

        // Recurse into children
        for &child_id in &node.children {
            self.collect_focusable_nodes(child_id, result, doc_order);
        }
    }

    /// Gets the currently focused node ID.
    pub fn get_focused_node(&self) -> Option<usize> {
        self.focused_node
    }

    /// Sets focus to a specific node.
    /// Fires on_blur for the previously focused node and on_focus for the new node.
    /// Returns true if focus changed.
    pub fn set_focus(&mut self, node_id: Option<usize>) -> bool {
        if self.focused_node == node_id {
            return false;
        }

        // Fire on_blur for the old focused node
        if let Some(old_id) = self.focused_node {
            if let Some(node) = self.nodes.get(&old_id) {
                if let Some(props) = &node.props {
                    if let Some(callback) = &props.on_blur {
                        callback.call(&());
                    }
                }
            }
        }

        self.focused_node = node_id;

        // Fire on_focus for the new focused node
        if let Some(new_id) = node_id {
            if let Some(node) = self.nodes.get(&new_id) {
                if let Some(props) = &node.props {
                    if let Some(callback) = &props.on_focus {
                        callback.call(&());
                    }
                }
            }
        }

        true
    }

    /// Focuses the next element in the focus list.
    /// If no element is focused, focuses the first focusable element.
    /// Returns true if focus changed.
    pub fn focus_next(&mut self) -> bool {
        self.rebuild_focus_list();

        if self.focus_list.is_empty() {
            return false;
        }

        let next_id = match self.focused_node {
            None => self.focus_list.first().copied(),
            Some(current) => {
                let current_idx = self.focus_list.iter().position(|&id| id == current);
                match current_idx {
                    Some(idx) => {
                        let next_idx = (idx + 1) % self.focus_list.len();
                        Some(self.focus_list[next_idx])
                    }
                    None => self.focus_list.first().copied(),
                }
            }
        };

        self.set_focus(next_id)
    }

    /// Focuses the previous element in the focus list.
    /// If no element is focused, focuses the last focusable element.
    /// Returns true if focus changed.
    pub fn focus_prev(&mut self) -> bool {
        self.rebuild_focus_list();

        if self.focus_list.is_empty() {
            return false;
        }

        let prev_id = match self.focused_node {
            None => self.focus_list.last().copied(),
            Some(current) => {
                let current_idx = self.focus_list.iter().position(|&id| id == current);
                match current_idx {
                    Some(idx) => {
                        let prev_idx = if idx == 0 {
                            self.focus_list.len() - 1
                        } else {
                            idx - 1
                        };
                        Some(self.focus_list[prev_idx])
                    }
                    None => self.focus_list.last().copied(),
                }
            }
        };

        self.set_focus(prev_id)
    }

    /// Dispatches a key down event to the currently focused element.
    /// Returns true if the event was handled.
    pub fn dispatch_keydown(&self, event: &KeyEvent) -> bool {
        if let Some(node_id) = self.focused_node {
            if let Some(node) = self.nodes.get(&node_id) {
                if let Some(props) = &node.props {
                    if let Some(callback) = &props.on_keydown {
                        callback.call(event);
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Dispatches a key up event to the currently focused element.
    /// Returns true if the event was handled.
    pub fn dispatch_keyup(&self, event: &KeyEvent) -> bool {
        if let Some(node_id) = self.focused_node {
            if let Some(node) = self.nodes.get(&node_id) {
                if let Some(props) = &node.props {
                    if let Some(callback) = &props.on_keyup {
                        callback.call(event);
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Marks the focus list as needing to be rebuilt.
    /// Called when nodes are added, removed, or their tab_index changes.
    fn mark_focus_list_dirty(&mut self) {
        self.focus_list_dirty = true;
    }

    /// Updates text settings for all text nodes from their parent's current styles.
    /// Called at the start of compute_layout to ensure text settings reflect current styles.
    fn update_text_settings(&mut self) {
        // Collect text node IDs and their parent IDs
        let text_nodes: Vec<(usize, Option<usize>)> = self
            .nodes
            .iter()
            .filter(|(_, node)| node.text_layout.is_some())
            .map(|(&id, node)| (id, node.parent))
            .collect();

        // Update text settings for each text node from parent's style
        for (node_id, parent_id) in text_nodes {
            let text_settings = parent_id
                .and_then(|pid| self.nodes.get(&pid))
                .and_then(|parent| parent.props.as_ref())
                .map(|props| TextLayoutSettings {
                    white_space: props.style.white_space,
                    overflow_wrap: props.style.overflow_wrap,
                    text_align: props.style.text_align,
                })
                .unwrap_or_default();

            if let Some(node) = self.nodes.get_mut(&node_id) {
                node.text_settings = text_settings;
            }
        }
    }

    /// Populates all NodeRefs with their layout information after layout computation.
    fn populate_node_refs(&self) {
        for (&node_id, node) in &self.nodes {
            // Only process nodes with a node_ref in their props
            let node_ref = match node.props.as_ref().and_then(|p| p.node_ref.as_ref()) {
                Some(r) => r,
                None => continue,
            };

            // Get the cached layout for this node
            let layout_rect = match self.layout_cache.get(&node_id) {
                Some(l) => l,
                None => continue,
            };

            // Build text layout info if this node has text content
            // We look for text layout in the first child that's a text node
            let text_layout_info = self.build_text_layout_info_for_node(node_id);

            // Create and set the LayoutInfo
            let layout_info = LayoutInfo {
                x: layout_rect.x,
                y: layout_rect.y,
                width: layout_rect.width,
                height: layout_rect.height,
                text_layout: text_layout_info,
            };

            node_ref.set_layout_info(layout_info);
        }
    }

    /// Builds TextLayoutInfo for a node by looking at its text descendants.
    /// Searches recursively through children to find the first text node.
    fn build_text_layout_info_for_node(&self, node_id: usize) -> Option<TextLayoutInfo> {
        self.find_text_layout_recursive(node_id)
    }

    /// Recursively searches for a text layout in a node or its descendants.
    fn find_text_layout_recursive(&self, node_id: usize) -> Option<TextLayoutInfo> {
        let node = self.nodes.get(&node_id)?;

        // If this node has text_layout directly, use it
        if let Some(ref text_layout) = node.text_layout {
            return Some(self.text_layout_to_info(text_layout));
        }

        // Otherwise, search recursively through children
        for &child_id in &node.children {
            if let Some(info) = self.find_text_layout_recursive(child_id) {
                return Some(info);
            }
        }

        None
    }

    /// Converts a TextLayout to TextLayoutInfo.
    /// Uses the TextLayout's character_index_for_row to get correct offsets
    /// that account for newlines and other characters.
    fn text_layout_to_info(&self, text_layout: &TextLayout) -> TextLayoutInfo {
        let row_count = text_layout.row_count();
        let mut lines = Vec::with_capacity(row_count);

        for row in 0..row_count {
            let text = text_layout.line(row);
            // Use character_index_for_row to get the correct starting offset
            // This properly accounts for newlines between lines
            let start_offset = text_layout.character_index_for_row(row);
            let char_count = text.chars().count();

            lines.push(TextLineInfo {
                text,
                start_offset,
                end_offset: start_offset + char_count,
            });
        }

        TextLayoutInfo {
            lines,
            column_count: text_layout.column_count(),
            row_count,
        }
    }

    fn alloc_id(&mut self) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        id
    }
}

impl Default for TerminalRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl Renderer for TerminalRenderer {
    fn create_div(&mut self, props: &DivProps) -> usize {
        let id = self.alloc_id();

        let taffy_style = style_to_taffy(&props.style);
        let taffy_id = self.taffy.new_leaf_with_context(taffy_style, id).unwrap();

        // Mark focus list dirty if this node is focusable
        if props.tab_index.is_some() {
            self.mark_focus_list_dirty();
        }

        // Set node_ref's node_id if present
        if let Some(ref node_ref) = props.node_ref {
            node_ref.set_node_id(id);
        }

        self.nodes.insert(
            id,
            TerminalNode {
                taffy_id,
                props: Some(props.clone()),
                text: None,
                text_layout: None,
                text_settings: TextLayoutSettings::default(),
                children: Vec::new(),
                parent: None,
                scroll_offset: (0.0, 0.0),
                cursor_offset: props.cursor_offset,
            },
        );

        self.layout_dirty = true;
        id
    }

    fn update_div(&mut self, node_id: usize, props: &DivProps) {
        // Check if tab_index changed (focusability changed) before mutable borrow
        let tab_index_changed = self
            .nodes
            .get(&node_id)
            .and_then(|n| n.props.as_ref())
            .map(|old_props| old_props.tab_index != props.tab_index)
            .unwrap_or(false);

        if tab_index_changed {
            self.mark_focus_list_dirty();
        }

        // Update node_ref's node_id if present
        if let Some(ref node_ref) = props.node_ref {
            node_ref.set_node_id(node_id);
        }

        if let Some(node) = self.nodes.get_mut(&node_id) {
            let taffy_style = style_to_taffy(&props.style);
            self.taffy.set_style(node.taffy_id, taffy_style).unwrap();
            node.props = Some(props.clone());
            node.cursor_offset = props.cursor_offset;
            self.layout_dirty = true;
        }
    }

    fn create_text(&mut self, content: &str) -> usize {
        let id = self.alloc_id();

        // Create text layout engine
        let mut text_layout = TextLayout::new();
        text_layout.set_source(content);

        // Text nodes use a measure function to compute their size dynamically
        let taffy_style = taffy::Style {
            ..Default::default()
        };

        let taffy_id = self.taffy.new_leaf_with_context(taffy_style, id).unwrap();

        self.nodes.insert(
            id,
            TerminalNode {
                taffy_id,
                props: None,
                text: Some(content.to_string()),
                text_layout: Some(text_layout),
                text_settings: TextLayoutSettings::default(),
                children: Vec::new(),
                parent: None,
                scroll_offset: (0.0, 0.0),
                cursor_offset: None,
            },
        );

        self.layout_dirty = true;
        id
    }

    fn update_text(&mut self, node_id: usize, content: &str) {
        if let Some(node) = self.nodes.get_mut(&node_id) {
            node.text = Some(content.to_string());

            // Update text layout
            if let Some(ref mut text_layout) = node.text_layout {
                text_layout.set_source(content);
            } else {
                let mut text_layout = TextLayout::new();
                text_layout.set_source(content);
                node.text_layout = Some(text_layout);
            }

            // Mark the Taffy node as dirty to force remeasurement
            let _ = self.taffy.mark_dirty(node.taffy_id);

            self.layout_dirty = true;
        }
    }

    fn append_child(&mut self, parent_id: usize, child_id: usize) {
        let parent_taffy_id = self.nodes.get(&parent_id).map(|n| n.taffy_id);
        let child_taffy_id = self.nodes.get(&child_id).map(|n| n.taffy_id);

        if let (Some(parent_taffy_id), Some(child_taffy_id)) = (parent_taffy_id, child_taffy_id) {
            // Check if child is already in Taffy's children list
            let already_child = self.taffy.children(parent_taffy_id)
                .map(|children| children.contains(&child_taffy_id))
                .unwrap_or(false);

            if !already_child {
                // Update Taffy tree only if not already a child
                self.taffy.add_child(parent_taffy_id, child_taffy_id).unwrap();
            }

            // Update our tree - remove from old position first to avoid duplicates
            if let Some(parent) = self.nodes.get_mut(&parent_id) {
                parent.children.retain(|&id| id != child_id);
                parent.children.push(child_id);
            }
            if let Some(child) = self.nodes.get_mut(&child_id) {
                child.parent = Some(parent_id);
            }

            self.layout_dirty = true;
        }
    }

    fn insert_before(&mut self, parent_id: usize, new_child_id: usize, next_child_id: usize) {
        let parent_taffy_id = self.nodes.get(&parent_id).map(|n| n.taffy_id);

        if let Some(parent_taffy_id) = parent_taffy_id {
            // First, update our children list
            let children_to_set = if let Some(parent) = self.nodes.get_mut(&parent_id) {
                if let Some(_pos) = parent.children.iter().position(|&id| id == next_child_id) {
                    // Remove from old position if already in children
                    parent.children.retain(|&id| id != new_child_id);
                    // Insert at new position
                    let insert_pos = parent
                        .children
                        .iter()
                        .position(|&id| id == next_child_id)
                        .unwrap_or(0);
                    parent.children.insert(insert_pos, new_child_id);

                    // Clone the children list for Taffy update
                    Some(parent.children.clone())
                } else {
                    None
                }
            } else {
                None
            };

            // Update Taffy with the new children order
            if let Some(children) = children_to_set {
                let taffy_children: Vec<NodeId> = children
                    .iter()
                    .filter_map(|&id| self.nodes.get(&id).map(|n| n.taffy_id))
                    .collect();

                self.taffy
                    .set_children(parent_taffy_id, &taffy_children)
                    .unwrap();
            }

            if let Some(child) = self.nodes.get_mut(&new_child_id) {
                child.parent = Some(parent_id);
            }

            self.layout_dirty = true;
        }
    }

    fn remove_child(&mut self, parent_id: usize, child_id: usize) {
        let parent_taffy_id = self.nodes.get(&parent_id).map(|n| n.taffy_id);
        let child_taffy_id = self.nodes.get(&child_id).map(|n| n.taffy_id);

        // Check if this child (or any descendant) was focused and needs cleanup
        let child_is_focusable = self
            .nodes
            .get(&child_id)
            .and_then(|n| n.props.as_ref())
            .and_then(|p| p.tab_index)
            .is_some();

        if child_is_focusable {
            self.mark_focus_list_dirty();

            // If this node was focused, clear focus
            if self.focused_node == Some(child_id) {
                self.focused_node = None;
            }
        }

        if let (Some(parent_taffy_id), Some(child_taffy_id)) = (parent_taffy_id, child_taffy_id) {
            // Remove from Taffy
            self.taffy
                .remove_child(parent_taffy_id, child_taffy_id)
                .unwrap();

            // Remove from our tree
            if let Some(parent) = self.nodes.get_mut(&parent_id) {
                parent.children.retain(|&id| id != child_id);
            }
            if let Some(child) = self.nodes.get_mut(&child_id) {
                child.parent = None;
            }

            self.layout_dirty = true;
        }
    }
}

// ============================================================================
// Event Loop
// ============================================================================

/// Configuration for the event loop.
#[derive(Clone, Debug)]
pub struct EventLoopConfig {
    /// Whether to enable mouse support.
    pub mouse: bool,
}

impl Default for EventLoopConfig {
    fn default() -> Self {
        Self {
            mouse: true,
        }
    }
}

/// Event-driven render loop for the terminal.
///
/// The event loop:
/// 1. Asynchronously waits for terminal input events or state updates
/// 2. Dispatches events to the appropriate handlers (hit testing for clicks)
/// 3. Checks for pending state updates
/// 4. Re-renders when needed
///
/// Uses double-buffering for optimized rendering - only changed cells are redrawn.
/// 
/// The event loop runs on the Tokio runtime and uses `tokio::select!` to efficiently
/// wait for either terminal events or state change notifications.
pub struct EventLoop {
    config: EventLoopConfig,
    running: bool,
    /// The current frame's buffer.
    current_buffer: Buffer,
    /// The previous frame's buffer (for diffing).
    previous_buffer: Buffer,
}

impl EventLoop {
    pub fn new(config: EventLoopConfig) -> Self {
        // Start with minimal buffers; they'll be resized when we know terminal size
        Self {
            config,
            running: false,
            current_buffer: Buffer::new(1, 1),
            previous_buffer: Buffer::new(1, 1),
        }
    }

    /// Performs a complete render cycle including layout effects.
    ///
    /// This loops until the render is stable:
    /// 1. Render components (registers layout effects)
    /// 2. Compute layout
    /// 3. Run layout effects (may update state)
    /// 4. If state was updated, go back to step 1
    /// 5. Once stable, render to buffer
    ///
    /// Returns after rendering to the buffer. Caller should flush the buffer.
    fn render_with_layout_effects(
        &mut self,
        app: &mut App,
        renderer: &mut TerminalRenderer,
        root: &VNode,
    ) {
        const MAX_ITERATIONS: usize = 10; // Prevent infinite loops

        for _ in 0..MAX_ITERATIONS {
            // Render or update
            if app.has_pending_updates() {
                app.update(renderer);
            } else {
                app.render(renderer, root.clone());
            }

            // Compute layout and populate NodeRefs
            renderer.compute_layout();

            // Run layout effects - they may update state
            run_pending_layout_effects();

            // If no updates pending, we're stable
            if !app.has_pending_updates() {
                break;
            }
        }

        // Final render to buffer
        self.render_to_buffer(renderer);
    }

    /// Runs the async event loop with the given app and root component.
    ///
    /// This will:
    /// 1. Initialize the terminal (raw mode, alternate screen)
    /// 2. Perform the initial render
    /// 3. Enter the async event loop, processing input and re-rendering as needed
    /// 4. Clean up the terminal on exit
    ///
    /// This method uses Tokio's async runtime and `select!` to efficiently wait
    /// for either terminal events (via crossterm's EventStream) or state change
    /// notifications from effects.
    pub async fn run(
        &mut self,
        app: &mut App,
        renderer: &mut TerminalRenderer,
        root: VNode,
    ) -> io::Result<()> {
        // Setup terminal
        terminal::enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(
            stdout,
            terminal::EnterAlternateScreen,
            cursor::Hide,
        )?;

        if self.config.mouse {
            execute!(stdout, event::EnableMouseCapture)?;
        }

        self.running = true;

        // Update terminal size after entering alternate screen (may differ from normal screen)
        if let Ok((cols, rows)) = terminal::size() {
            renderer.set_size(cols, rows);
            self.current_buffer.resize(cols, rows);
            self.previous_buffer.resize(cols, rows);
        }

        // Initial render - force full redraw by clearing the screen first
        execute!(stdout, terminal::Clear(ClearType::All))?;
        self.render_with_layout_effects(app, renderer, &root);
        self.flush_buffer(&mut stdout)?;

        // Create async event stream for terminal events
        let mut event_stream = EventStream::new();

        // Event loop using tokio::select! to wait for either terminal events or state updates
        while self.running {
            tokio::select! {
                // Wait for terminal events
                maybe_event = event_stream.next() => {
                    if let Some(Ok(event)) = maybe_event {
                        let input_event = InputEvent::from(event);
                        self.handle_event(&input_event, app, renderer, &root, &mut stdout)?;
                    }
                }
                // Wait for state update notifications
                _ = app.update_receiver().recv() => {
                    // State was updated from an effect, process the update
                    if app.has_pending_updates() {
                        self.render_with_layout_effects(app, renderer, &root);
                        self.flush_buffer(&mut stdout)?;
                    }
                }
            }
        }

        // Cleanup terminal
        if self.config.mouse {
            execute!(stdout, event::DisableMouseCapture)?;
        }
        execute!(
            stdout,
            cursor::Show,
            terminal::LeaveAlternateScreen,
        )?;
        terminal::disable_raw_mode()?;

        Ok(())
    }

    /// Handles a terminal input event.
    fn handle_event(
        &mut self,
        input_event: &InputEvent,
        app: &mut App,
        renderer: &mut TerminalRenderer,
        root: &VNode,
        stdout: &mut io::Stdout,
    ) -> io::Result<()> {
        match input_event {
            InputEvent::Key(key) => {
                // Handle Tab key for focus cycling
                if key.code == crossterm::event::KeyCode::Tab {
                    if key.modifiers.contains(crossterm::event::KeyModifiers::SHIFT) {
                        renderer.focus_prev();
                    } else {
                        renderer.focus_next();
                    }
                    return Ok(());
                }

                // Quit on Ctrl+C or Escape (only if not handled by focused element)
                if key.code == crossterm::event::KeyCode::Esc
                    || (key.code == crossterm::event::KeyCode::Char('c')
                        && key.modifiers.contains(crossterm::event::KeyModifiers::CONTROL))
                {
                    self.running = false;
                    return Ok(());
                }

                // Dispatch key event to focused element
                let simili_key_event = KeyEvent::new(key.code, key.modifiers);
                renderer.dispatch_keydown(&simili_key_event);
            }
            InputEvent::Mouse(mouse) => {
                let x = mouse.position.column;
                let y = mouse.position.row;

                match mouse.kind {
                    MouseEventKind::Down(button) => {
                        // Create mouse event and dispatch click
                        let event = MouseEvent::new(x, y, button, mouse.modifiers);
                        renderer.dispatch_click(&event);
                    }
                    MouseEventKind::Moved | MouseEventKind::Drag(_) => {
                        // Create mouse event and update hover state
                        let event = MouseEvent::new(x, y, MouseButton::Left, mouse.modifiers);
                        renderer.update_hover(&event);
                    }
                    MouseEventKind::ScrollUp => {
                        // Scroll up (negative delta)
                        if renderer.dispatch_scroll(x as f32, y as f32, 0.0, -3.0) {
                            self.render_with_layout_effects(app, renderer, root);
                            self.flush_buffer(stdout)?;
                        }
                    }
                    MouseEventKind::ScrollDown => {
                        // Scroll down (positive delta)
                        if renderer.dispatch_scroll(x as f32, y as f32, 0.0, 3.0) {
                            self.render_with_layout_effects(app, renderer, root);
                            self.flush_buffer(stdout)?;
                        }
                    }
                    MouseEventKind::ScrollLeft => {
                        // Scroll left (negative delta)
                        if renderer.dispatch_scroll(x as f32, y as f32, -3.0, 0.0) {
                            self.render_with_layout_effects(app, renderer, root);
                            self.flush_buffer(stdout)?;
                        }
                    }
                    MouseEventKind::ScrollRight => {
                        // Scroll right (positive delta)
                        if renderer.dispatch_scroll(x as f32, y as f32, 3.0, 0.0) {
                            self.render_with_layout_effects(app, renderer, root);
                            self.flush_buffer(stdout)?;
                        }
                    }
                    _ => {}
                }
            }
            InputEvent::Resize(resize) => {
                renderer.set_size(resize.columns, resize.rows);
                self.current_buffer.resize(resize.columns, resize.rows);
                self.previous_buffer.resize(resize.columns, resize.rows);
                // Force full redraw on resize
                execute!(stdout, terminal::Clear(ClearType::All))?;
                // Recompute layout and render with new size
                self.render_with_layout_effects(app, renderer, root);
                self.flush_buffer(stdout)?;
            }
            InputEvent::Quit => {
                self.running = false;
            }
            InputEvent::FocusLost => {
                // Clear hover state when focus is lost
                renderer.clear_hover();
            }
            _ => {}
        }

        // Process any pending state updates after handling the event
        if app.has_pending_updates() {
            self.render_with_layout_effects(app, renderer, root);
            self.flush_buffer(stdout)?;
        }

        Ok(())
    }

    /// Renders the current state to the cell buffer.
    fn render_to_buffer(&mut self, renderer: &TerminalRenderer) {
        // Clear the current buffer
        self.current_buffer.clear();

        // Create initial clip rect covering the entire terminal
        let clip = ClipRect::new(
            0.0,
            0.0,
            self.current_buffer.width() as f32,
            self.current_buffer.height() as f32,
        );

        // Render all nodes to the buffer
        self.render_node_to_buffer(renderer, renderer.root_id, None, None, clip);
    }

    /// Renders a node and its children to the buffer.
    fn render_node_to_buffer(
        &mut self,
        renderer: &TerminalRenderer,
        node_id: usize,
        inherited_fg: Option<Color>,
        inherited_bg: Option<Color>,
        clip: ClipRect,
    ) {
        // Early exit if clip rect is invalid
        if !clip.is_valid() {
            return;
        }

        let node = match renderer.nodes.get(&node_id) {
            Some(n) => n,
            None => return,
        };

        let layout = match renderer.get_layout(node_id) {
            Some(l) => l,
            None => return,
        };

        // Get style properties from props
        let (node_bg, node_fg, border, border_color, overflow, background_clip, padding) =
            if let Some(props) = &node.props {
                (
                    props.style.background_color,
                    props.style.color,
                    props.style.border,
                    props.style.border_color,
                    props.style.overflow,
                    props.style.background_clip,
                    props.style.padding,
                )
            } else {
                (
                    None,
                    None,
                    None,
                    None,
                    Overflow::Visible,
                    BackgroundClip::BorderBox,
                    Edges::default(),
                )
            };

        // Effective colors (inherit from parent if not set)
        let effective_fg = node_fg.or(inherited_fg);
        let effective_bg = node_bg.or(inherited_bg);

        let x = layout.x;
        let y = layout.y;
        let width = layout.width;
        let height = layout.height;

        // For text nodes, use intrinsic size for visibility check since the text content
        // may be larger than the Taffy-constrained layout size (important for scrolling)
        let effective_height = if let Some(ref text_layout) = node.text_layout {
            text_layout.row_count() as f32
        } else {
            height
        };

        // Compute the visible area (intersection of node bounds and clip rect)
        let node_clip = ClipRect::new(x, y, width, effective_height);
        let visible = clip.intersect(&node_clip);

        if !visible.is_valid() {
            return; // Node is completely outside the clip rect
        }

        // Fill background if this node has a background color
        if node_bg.is_some() {
            let cell = Cell::default().with_bg(node_bg);
            let border_size = if border.is_some() { 1.0 } else { 0.0 };

            // Compute background area based on background_clip
            let (bg_x, bg_y, bg_w, bg_h) = match background_clip {
                BackgroundClip::BorderBox => {
                    // Background extends to outside edge of border (full node area)
                    (x, y, width, height)
                }
                BackgroundClip::PaddingBox => {
                    // Background extends to outside edge of padding (inside border)
                    (
                        x + border_size,
                        y + border_size,
                        (width - 2.0 * border_size).max(0.0),
                        (height - 2.0 * border_size).max(0.0),
                    )
                }
                BackgroundClip::ContentBox => {
                    // Background extends only to content area (inside border and padding)
                    let padding_top = match padding.top {
                        Length::Px(v) => v,
                        _ => 0.0,
                    };
                    let padding_right = match padding.right {
                        Length::Px(v) => v,
                        _ => 0.0,
                    };
                    let padding_bottom = match padding.bottom {
                        Length::Px(v) => v,
                        _ => 0.0,
                    };
                    let padding_left = match padding.left {
                        Length::Px(v) => v,
                        _ => 0.0,
                    };
                    (
                        x + border_size + padding_left,
                        y + border_size + padding_top,
                        (width - 2.0 * border_size - padding_left - padding_right).max(0.0),
                        (height - 2.0 * border_size - padding_top - padding_bottom).max(0.0),
                    )
                }
            };

            if bg_w > 0.0 && bg_h > 0.0 {
                self.fill_rect_clipped(
                    bg_x as u16,
                    bg_y as u16,
                    bg_w as u16,
                    bg_h as u16,
                    cell,
                    &visible,
                );
            }
        }

        // Draw border if present (borders are drawn at node bounds, clipped)
        if let Some(border_style) = border {
            let chars = border_style.chars();
            let border_fg = border_color.or(effective_fg);
            // Only use node's background for border cells if background_clip is BorderBox
            let border_bg = match background_clip {
                BackgroundClip::BorderBox => node_bg,
                BackgroundClip::PaddingBox | BackgroundClip::ContentBox => inherited_bg,
            };

            // Only draw border if we have enough space
            if width >= 2.0 && height >= 2.0 {
                let xi = x as u16;
                let yi = y as u16;
                let wi = width as u16;
                let hi = height as u16;

                // Top edge
                self.set_clipped(xi, yi, Cell::new(chars.top_left).with_fg(border_fg).with_bg(border_bg), &visible);
                for col in (xi + 1)..(xi + wi - 1) {
                    self.set_clipped(col, yi, Cell::new(chars.horizontal).with_fg(border_fg).with_bg(border_bg), &visible);
                }
                self.set_clipped(xi + wi - 1, yi, Cell::new(chars.top_right).with_fg(border_fg).with_bg(border_bg), &visible);

                // Bottom edge
                self.set_clipped(xi, yi + hi - 1, Cell::new(chars.bottom_left).with_fg(border_fg).with_bg(border_bg), &visible);
                for col in (xi + 1)..(xi + wi - 1) {
                    self.set_clipped(col, yi + hi - 1, Cell::new(chars.horizontal).with_fg(border_fg).with_bg(border_bg), &visible);
                }
                self.set_clipped(xi + wi - 1, yi + hi - 1, Cell::new(chars.bottom_right).with_fg(border_fg).with_bg(border_bg), &visible);

                // Left and right edges
                for row in (yi + 1)..(yi + hi - 1) {
                    self.set_clipped(xi, row, Cell::new(chars.vertical).with_fg(border_fg).with_bg(border_bg), &visible);
                    self.set_clipped(xi + wi - 1, row, Cell::new(chars.vertical).with_fg(border_fg).with_bg(border_bg), &visible);
                }
            }
        }

        // Render custom content if render_fn is set
        if let Some(props) = &node.props {
            if let Some(render_fn) = &props.render_fn {
                // Compute content box (inside border)
                let border_size = if border.is_some() { 1 } else { 0 };
                let content_x = x as i32 + border_size;
                let content_y = y as i32 + border_size;
                let content_width = (width as i32 - 2 * border_size).max(0) as usize;
                let content_height = (height as i32 - 2 * border_size).max(0) as usize;

                // Call render_fn for each row of the content box
                for row in 0..content_height {
                    let screen_y = content_y + row as i32;
                    if screen_y >= 0 && content_x >= 0 {
                        let chars = render_fn.call(row, 0, content_width, content_width, content_height);
                        // Write each character with its own colors
                        for (col, render_char) in chars.into_iter().enumerate() {
                            let screen_x = content_x + col as i32;
                            if screen_x >= 0 && clip.contains(screen_x as f32, screen_y as f32) {
                                let fg = render_char.fg.or(effective_fg);
                                let bg = render_char.bg.or(effective_bg);
                                self.current_buffer.set(
                                    screen_x as u16,
                                    screen_y as u16,
                                    Cell::new(render_char.char).with_fg(fg).with_bg(bg),
                                );
                            }
                        }
                    }
                }
            }
        }

        // Render text content if present
        if let Some(ref text_layout) = node.text_layout {
            // For text nodes, use the inherited clip rect directly instead of the node's layout bounds,
            // because the text's intrinsic size may be larger than the layout size (for scrollable content)
            let base_x = x as i32;
            let base_y = y as i32;
            for row in 0..text_layout.row_count() {
                let line = text_layout.line(row);
                // Use i32 arithmetic to handle negative y values from scrolling,
                // then convert to u16 only if the line is within valid screen bounds
                let line_y = base_y + row as i32;
                if base_x >= 0 && line_y >= 0 {
                    self.write_str_clipped(base_x as u16, line_y as u16, &line, effective_fg, effective_bg, &clip);
                }
            }
        } else if let Some(text) = &node.text {
            // Fallback for text without layout (shouldn't happen)
            let text_x = x as i32;
            let text_y = y as i32;
            if text_x >= 0 && text_y >= 0 {
                self.write_str_clipped(text_x as u16, text_y as u16, text, effective_fg, effective_bg, &clip);
            }
        }

        // Compute clip rect for children
        let children_clip = if overflow == Overflow::Hidden || overflow == Overflow::Scroll {
            // For hidden/scroll overflow, clip children to this node's content area
            // Account for border
            let border_size = if border.is_some() { 1.0 } else { 0.0 };
            let content_clip = ClipRect::new(
                x + border_size,
                y + border_size,
                (width - 2.0 * border_size).max(0.0),
                (height - 2.0 * border_size).max(0.0),
            );
            clip.intersect(&content_clip)
        } else {
            clip
        };

        // Render children with the appropriate clip rect
        let children: Vec<usize> = node.children.clone();
        for child_id in children {
            self.render_node_to_buffer(renderer, child_id, effective_fg, effective_bg, children_clip);
        }
    }

    /// Sets a cell at the given position if it's within the clip rect.
    fn set_clipped(&mut self, x: u16, y: u16, cell: Cell, clip: &ClipRect) {
        if clip.contains(x as f32, y as f32) {
            self.current_buffer.set(x, y, cell);
        }
    }

    /// Fills a rectangle, clipped to the clip rect.
    fn fill_rect_clipped(
        &mut self,
        x: u16,
        y: u16,
        width: u16,
        height: u16,
        cell: Cell,
        clip: &ClipRect,
    ) {
        for row in y..(y + height) {
            for col in x..(x + width) {
                if clip.contains(col as f32, row as f32) {
                    self.current_buffer.set(col, row, cell);
                }
            }
        }
    }

    /// Writes a string at the given position, clipped to the clip rect.
    fn write_str_clipped(
        &mut self,
        x: u16,
        y: u16,
        text: &str,
        fg: Option<Color>,
        bg: Option<Color>,
        clip: &ClipRect,
    ) {
        // Check if the row is within the clip rect
        if (y as f32) < clip.min_y || (y as f32) >= clip.max_y {
            return;
        }

        // Write each character, clipped
        for (i, ch) in text.chars().enumerate() {
            let char_x = x + i as u16;
            if (char_x as f32) >= clip.min_x && (char_x as f32) < clip.max_x {
                self.current_buffer.set(char_x, y, Cell::new(ch).with_fg(fg).with_bg(bg));
            }
        }
    }

    /// Flushes the buffer to the terminal, only writing changed cells.
    fn flush_buffer(&mut self, stdout: &mut io::Stdout) -> io::Result<()> {
        // Compute the diff between current and previous buffers
        let diff = self.current_buffer.diff(&self.previous_buffer);
        let spans = optimize_changes(diff.changes());

        // Track current style to minimize style change commands
        let mut current_fg: Option<Color> = None;
        let mut current_bg: Option<Color> = None;

        for span in spans {
            // Update foreground color if changed
            if span.fg != current_fg {
                let color = match span.fg {
                    Some(c) => style::Color::Rgb { r: c.r, g: c.g, b: c.b },
                    None => style::Color::Reset,
                };
                execute!(stdout, SetForegroundColor(color))?;
                current_fg = span.fg;
            }

            // Update background color if changed
            if span.bg != current_bg {
                let color = match span.bg {
                    Some(c) => style::Color::Rgb { r: c.r, g: c.g, b: c.b },
                    None => style::Color::Reset,
                };
                execute!(stdout, SetBackgroundColor(color))?;
                current_bg = span.bg;
            }

            // Move cursor and write the span
            execute!(stdout, cursor::MoveTo(span.x, span.y))?;
            write!(stdout, "{}", span.text)?;
        }

        // Reset colors at the end
        if current_fg.is_some() {
            execute!(stdout, SetForegroundColor(style::Color::Reset))?;
        }
        if current_bg.is_some() {
            execute!(stdout, SetBackgroundColor(style::Color::Reset))?;
        }

        stdout.flush()?;

        // Swap buffers: current becomes previous for next frame
        std::mem::swap(&mut self.current_buffer, &mut self.previous_buffer);

        Ok(())
    }

    /// Stops the event loop.
    pub fn stop(&mut self) {
        self.running = false;
    }
}

impl Default for EventLoop {
    fn default() -> Self {
        Self::new(EventLoopConfig::default())
    }
}

