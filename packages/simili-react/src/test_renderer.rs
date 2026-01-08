use std::collections::HashMap;

use crate::{Callback, DivProps, MouseEvent, Renderer, Style};

/// Comparable version of DivProps for use in test assertions.
/// Converts Option<Callback> to bool to allow equality comparison.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct CmpDivProps {
    pub id: Option<String>,
    pub class: Option<String>,
    pub style: Style,
    pub has_on_click: bool,
    pub has_on_mouse_enter: bool,
    pub has_on_mouse_leave: bool,
    pub has_render_fn: bool,
}

impl From<&DivProps> for CmpDivProps {
    fn from(props: &DivProps) -> Self {
        Self {
            id: props.id.clone(),
            class: props.class.clone(),
            style: props.style.clone(),
            has_on_click: props.on_click.is_some(),
            has_on_mouse_enter: props.on_mouse_enter.is_some(),
            has_on_mouse_leave: props.on_mouse_leave.is_some(),
            has_render_fn: props.render_fn.is_some(),
        }
    }
}

impl From<DivProps> for CmpDivProps {
    fn from(props: DivProps) -> Self {
        Self::from(&props)
    }
}

impl PartialEq<CmpDivProps> for DivProps {
    fn eq(&self, other: &CmpDivProps) -> bool {
        CmpDivProps::from(self) == *other
    }
}

impl PartialEq<DivProps> for CmpDivProps {
    fn eq(&self, other: &DivProps) -> bool {
        *self == CmpDivProps::from(other)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    CreateDiv { id: usize, props: CmpDivProps },
    UpdateDiv { node_id: usize, props: CmpDivProps },
    CreateText { id: usize, content: String },
    UpdateText { node_id: usize, content: String },
    AppendChild { parent_id: usize, child_id: usize },
    InsertBefore { parent_id: usize, new_child_id: usize, next_child_id: usize },
    RemoveChild { parent_id: usize, child_id: usize },
}

#[derive(Clone)]
pub struct DivData {
    pub props: DivProps,
}

impl DivData {
    pub fn on_click(&self) -> Option<&Callback<MouseEvent>> {
        self.props.on_click.as_ref()
    }
}

#[derive(Clone)]
pub enum TestNode {
    Div(DivData),
    Text(String),
}

pub struct TestRenderer {
    nodes: HashMap<usize, TestNode>,
    next_id: usize,
    children: HashMap<usize, Vec<usize>>,
    operations: Vec<Op>,
}

impl TestRenderer {
    pub fn new() -> Self {
        let mut renderer = Self {
            nodes: HashMap::new(),
            next_id: 1,
            children: HashMap::new(),
            operations: Vec::new(),
        };
        // Create root node
        renderer.nodes.insert(
            0,
            TestNode::Div(DivData {
                props: DivProps::default(),
            }),
        );
        renderer.children.insert(0, Vec::new());
        renderer
    }

    /// Returns the currently stored operations and clears the internal list.
    pub fn take(&mut self) -> Vec<Op> {
        std::mem::take(&mut self.operations)
    }

    /// Find a div by its `id` prop and return a reference to trigger events.
    pub fn div_by_id(&self, id: &str) -> Option<&DivData> {
        for node in self.nodes.values() {
            if let TestNode::Div(data) = node {
                if data.props.id.as_deref() == Some(id) {
                    return Some(data);
                }
            }
        }
        None
    }

    fn alloc_id(&mut self) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        id
    }
}

impl Default for TestRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl Renderer for TestRenderer {
    fn create_div(&mut self, props: &DivProps) -> usize {
        let id = self.alloc_id();
        self.nodes.insert(
            id,
            TestNode::Div(DivData {
                props: props.clone(),
            }),
        );
        self.children.insert(id, Vec::new());
        self.operations.push(Op::CreateDiv {
            id,
            props: props.into(),
        });
        id
    }

    fn update_div(&mut self, node_id: usize, props: &DivProps) {
        self.nodes.insert(
            node_id,
            TestNode::Div(DivData {
                props: props.clone(),
            }),
        );
        self.operations.push(Op::UpdateDiv {
            node_id,
            props: props.into(),
        });
    }

    fn create_text(&mut self, content: &str) -> usize {
        let id = self.alloc_id();
        self.nodes.insert(id, TestNode::Text(content.to_string()));
        self.operations.push(Op::CreateText {
            id,
            content: content.to_string(),
        });
        id
    }

    fn update_text(&mut self, node_id: usize, content: &str) {
        self.nodes
            .insert(node_id, TestNode::Text(content.to_string()));
        self.operations.push(Op::UpdateText {
            node_id,
            content: content.to_string(),
        });
    }

    fn append_child(&mut self, parent_id: usize, child_id: usize) {
        self.children.entry(parent_id).or_default().push(child_id);
        self.operations
            .push(Op::AppendChild { parent_id, child_id });
    }

    fn insert_before(&mut self, parent_id: usize, new_child_id: usize, next_child_id: usize) {
        let children = self.children.entry(parent_id).or_default();
        if let Some(pos) = children.iter().position(|&id| id == next_child_id) {
            children.insert(pos, new_child_id);
        }
        self.operations.push(Op::InsertBefore {
            parent_id,
            new_child_id,
            next_child_id,
        });
    }

    fn remove_child(&mut self, parent_id: usize, child_id: usize) {
        if let Some(children) = self.children.get_mut(&parent_id) {
            children.retain(|&id| id != child_id);
        }
        self.operations
            .push(Op::RemoveChild { parent_id, child_id });
    }
}
