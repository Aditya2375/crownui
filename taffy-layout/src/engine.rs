use std::collections::HashSet;

use geometry::Size;
use layouting::{LayoutEngine, LayoutStyle, MeasureInput, NodeLayout};
use taffy::{AlignItems, FlexDirection, NodeId, TaffyTree, compute_leaf_layout};

use crate::{
    TaffyNode,
    convert::{measure_input, node_layout, root_available_space, taffy_size, taffy_style},
    measured_leaf::MeasuredLeaf,
    util::node_result::debug_assert_node_ok,
};

/// A [`LayoutEngine`] running taffy's flexbox and grid algorithms.
///
/// Rounding is disabled: layouts stay in fractional logical pixels so the framework can snap
/// them to device pixels at the actual scale factor.
pub struct TaffyEngine {
    tree: TaffyTree<MeasuredLeaf>,
    /// Nodes that asked to keep their content size across a column parent's cross axis.
    fit_cross: HashSet<NodeId>,
}

impl TaffyEngine {
    /// Creates an empty engine.
    pub fn new() -> Self {
        let mut tree = TaffyTree::new();
        tree.disable_rounding();
        Self {
            tree,
            fit_cross: HashSet::new(),
        }
    }

    /// Number of live nodes.
    pub fn node_count(&self) -> usize {
        self.tree.total_node_count()
    }

    /// Gives a `fit_cross` node `align-self: flex-start` while its parent is a column without an
    /// explicit `align-items`, and no override otherwise.
    fn resolve_fit_cross(&mut self, node: NodeId) {
        if !self.fit_cross.contains(&node) {
            return;
        }
        let in_plain_column = self.tree.parent(node).is_some_and(|parent| {
            self.tree.style(parent).is_ok_and(|style| {
                style.align_items.is_none()
                    && matches!(
                        style.flex_direction,
                        FlexDirection::Column | FlexDirection::ColumnReverse
                    )
            })
        });
        let Ok(current) = self.tree.style(node) else {
            return;
        };
        let wanted = in_plain_column.then_some(AlignItems::FLEX_START);
        if current.align_self != wanted {
            let mut style = current.clone();
            style.align_self = wanted;
            debug_assert_node_ok(self.tree.set_style(node, style));
        }
    }

    fn track_fit_cross(&mut self, node: NodeId, style: &LayoutStyle) {
        if style.fit_cross && style.align_self.is_none() {
            self.fit_cross.insert(node);
        } else {
            self.fit_cross.remove(&node);
        }
    }
}

impl Default for TaffyEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl LayoutEngine for TaffyEngine {
    type Node = TaffyNode;

    fn create_node(&mut self, layout: &LayoutStyle, measured: bool) -> TaffyNode {
        let style = taffy_style(layout);
        let created = if measured {
            self.tree.new_leaf_with_context(style, MeasuredLeaf)
        } else {
            self.tree.new_leaf(style)
        };
        match created {
            Ok(node_id) => {
                self.track_fit_cross(node_id, layout);
                TaffyNode(node_id)
            }
            Err(error) => unreachable!("taffy leaf insertion is infallible: {error}"),
        }
    }

    fn set_style(&mut self, node: TaffyNode, style: &LayoutStyle) {
        debug_assert_node_ok(self.tree.set_style(node.0, taffy_style(style)));
        self.track_fit_cross(node.0, style);
        self.resolve_fit_cross(node.0);
        let children = self.tree.children(node.0).unwrap_or_default();
        for child in children {
            self.resolve_fit_cross(child);
        }
    }

    fn set_children(&mut self, node: TaffyNode, children: &[TaffyNode]) {
        let child_ids: Vec<_> = children.iter().map(|child| child.0).collect();
        debug_assert_node_ok(self.tree.set_children(node.0, &child_ids));
        for child in child_ids {
            self.resolve_fit_cross(child);
        }
    }

    fn remove_node(&mut self, node: TaffyNode) {
        self.fit_cross.remove(&node.0);
        debug_assert_node_ok(self.tree.set_node_context(node.0, None));
        debug_assert_node_ok(self.tree.remove(node.0));
    }

    fn mark_dirty(&mut self, node: TaffyNode) {
        debug_assert_node_ok(self.tree.mark_dirty(node.0));
    }

    fn compute_layout<M>(&mut self, root: TaffyNode, available: Size, mut measure: M)
    where
        M: FnMut(TaffyNode, MeasureInput) -> Size,
    {
        let computed = self.tree.compute_layout_with_measure(
            root.0,
            root_available_space(available),
            |inputs, node_id, context, style| {
                let axis = inputs.axis;
                compute_leaf_layout(
                    inputs,
                    style,
                    |_, _| 0.0,
                    |known, available_space| match context {
                        Some(MeasuredLeaf) => taffy_size(measure(
                            TaffyNode(node_id),
                            measure_input(known, available_space, axis),
                        )),
                        None => taffy::Size::ZERO,
                    },
                )
            },
        );
        debug_assert_node_ok(computed);
    }

    fn layout(&self, node: TaffyNode) -> NodeLayout {
        self.tree
            .layout(node.0)
            .map(node_layout)
            .unwrap_or_default()
    }
}
