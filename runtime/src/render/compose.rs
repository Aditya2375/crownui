use geometry::{CornerRadii, Point, Rect, Tilt, Transform, Vector};
use graphics::{BoundaryId, CompositeOp, Composition, LayerProps};
use view::NodeKey;

use super::{
    Painted,
    tree::{RenderNode, RenderTree},
};

/// A top-layer subtree waiting to paint after the rest of the tree, outside its ancestors' clips.
struct TopLayer {
    key: NodeKey,
    parent_transform: Transform,
    parent_opacity: f32,
}

struct Composer<'a> {
    tree: &'a mut RenderTree,
    ops: Vec<CompositeOp>,
    top_layers: Vec<TopLayer>,
}

/// Walks the tree in paint order: each node is a layer placed by its frame, transform and opacity;
/// its own boundary draws first, then children inside its clip and scroll offset. Top-layer
/// subtrees paint last, in window space, so no ancestor clips them.
pub(crate) fn compose(tree: &mut RenderTree, clear_color: geometry::Color) -> Composition {
    let capacity = tree.nodes.len() * 3;
    tree.tick += 1;
    let mut composer = Composer {
        tree,
        ops: Vec::with_capacity(capacity),
        top_layers: Vec::new(),
    };
    if let Some(root) = composer.tree.root {
        composer.compose_node(root, Transform::IDENTITY, 1.0, 1.0, None);
    }
    let mut next = 0;
    while let Some(&TopLayer {
        key,
        parent_transform,
        parent_opacity,
    }) = composer.top_layers.get(next)
    {
        composer.ops.push(CompositeOp::PushLayer(LayerProps {
            transform: parent_transform,
            opacity: parent_opacity,
            ..LayerProps::default()
        }));
        composer.compose_node(key, parent_transform, parent_opacity, 1.0, None);
        composer.ops.push(CompositeOp::PopLayer);
        next += 1;
    }
    Composition {
        clear_color,
        ops: composer.ops,
    }
}

/// Where `node` sits in its parent: its frame, transform and transform origin, then its
/// perspective turn about that origin when it is not flat.
fn placement(node: &RenderNode) -> (Transform, Option<Tilt>) {
    let values = node.values.current();
    let frame = node.frame.current();
    let offset = Transform::translate(frame.origin.to_vector() + values.translate);
    let origin = Point::new(
        frame.size.width * node.visual.origin.x,
        frame.size.height * node.visual.origin.y,
    );
    let tilt = Tilt {
        pitch: values.rotate_x.to_radians(),
        yaw: values.rotate_y.to_radians(),
        distance: node.visual.perspective,
        pivot: offset.apply(origin),
    };
    let tilt = (!tilt.is_flat()).then_some(tilt);
    if values.scale == Vector::new(1.0, 1.0) && values.rotate == 0.0 {
        return (offset, tilt);
    }
    let transform = Transform::scale(values.scale.x, values.scale.y)
        .then(Transform::rotate(values.rotate.to_radians()))
        .about(origin)
        .then(offset);
    (transform, tilt)
}

/// Where `painted`, in a node's own coordinates, lands in its parent's once placed.
fn placed(painted: Painted, (transform, tilt): (Transform, Option<Tilt>)) -> Painted {
    let moved = painted.transformed(transform);
    tilt.map_or(moved, |tilt| moved.tilted(tilt))
}

impl Composer<'_> {
    /// Whether anything painted inside `key`'s subtree blurs its backdrop. Top-layer children
    /// paint elsewhere, so they do not count.
    fn has_backdrop_below(&self, key: NodeKey) -> bool {
        let mut pending: Vec<NodeKey> = self
            .tree
            .nodes
            .get(&key)
            .map(|node| node.children.clone())
            .unwrap_or_default();
        while let Some(child) = pending.pop() {
            let Some(node) = self.tree.nodes.get(&child) else {
                continue;
            };
            if node.visual.top_layer || node.visual.hidden {
                continue;
            }
            if node.values.current().backdrop_blur > 0.0 {
                return true;
            }
            pending.extend(node.children.iter().copied());
        }
        false
    }

    /// Where `child` draws in its parent's coordinates when, unchanged since it was last composed,
    /// it draws nothing inside `visible`, the part of its parent's content an ancestor's clip lets
    /// through: a row scrolled out of view.
    fn outside(&self, child: NodeKey, visible: Rect) -> Option<Painted> {
        let node = self.tree.nodes.get(&child)?;
        let painted = placed(node.subtree?, placement(node));
        (painted.clipped(visible) == Painted::Nothing).then_some(painted)
    }

    /// Composes `key`'s subtree, of which ancestors' clips let through `visible` (in its parent's
    /// content coordinates, `None` when unbounded); returns where it draws in its parent's
    /// coordinates.
    fn compose_node(
        &mut self,
        key: NodeKey,
        parent_transform: Transform,
        parent_opacity: f32,
        carried_opacity: f32,
        visible: Option<Rect>,
    ) -> Painted {
        let top_layers = self.top_layers.len();
        let painted = self.compose_subtree(
            key,
            parent_transform,
            parent_opacity,
            carried_opacity,
            visible,
        );
        let Some(node) = self.tree.nodes.get_mut(&key) else {
            return Painted::Nothing;
        };
        node.subtree = (self.top_layers.len() == top_layers).then_some(painted);
        node.cached_at = self.tree.tick;
        placed(painted, placement(node))
    }

    /// Composes `key`'s subtree; returns where it draws in its own coordinates.
    fn compose_subtree(
        &mut self,
        key: NodeKey,
        parent_transform: Transform,
        parent_opacity: f32,
        carried_opacity: f32,
        visible: Option<Rect>,
    ) -> Painted {
        let Some(node) = self.tree.nodes.get(&key) else {
            return Painted::Nothing;
        };
        if node.visual.hidden {
            return Painted::Nothing;
        }
        let values = node.values.current();
        if values.opacity <= 0.0 {
            return Painted::Nothing;
        }
        let size = node.frame.current().size;
        let (placement, tilt) = placement(node);
        let opacity = values.opacity.min(1.0);
        let effective = opacity * carried_opacity;
        // A fading ancestor of a backdrop blur must not isolate it in an offscreen layer: the
        // blur would sample that empty layer and not the window behind. Such a node hands its
        // opacity down instead, so each layer below fades by itself and the blurred plate blends
        // the window content at that opacity.
        let hands_down =
            effective < 1.0 && values.backdrop_blur <= 0.0 && self.has_backdrop_below(key);
        let own_shape = (Rect::new(Point::ZERO, size), values.radii);
        let backdrop = (values.backdrop_blur > 0.0).then_some(values.backdrop_blur);
        self.ops.push(CompositeOp::PushLayer(LayerProps {
            transform: placement,
            transform_as_image: node.visual.will_change_transform,
            tilt,
            opacity: if hands_down { 1.0 } else { effective },
            clip: backdrop.map(|_| own_shape),
            backdrop_blur: backdrop,
            node: Some(BoundaryId(key.0)),
        }));
        let mut painted = Painted::Nothing;
        if node.has_list {
            if hands_down {
                self.ops.push(CompositeOp::PushLayer(LayerProps {
                    opacity: effective,
                    ..LayerProps::default()
                }));
            }
            self.ops.push(CompositeOp::Draw(BoundaryId(key.0)));
            if hands_down {
                self.ops.push(CompositeOp::PopLayer);
            }
            painted = node.painted;
        }
        if !node.children.is_empty() {
            let clip = node.visual.clip.then_some(own_shape);
            let scrolled = values.content_offset != Vector::ZERO;
            let scroll = Transform::translate(-values.content_offset);
            let clip_layer = (clip.is_some() || scrolled).then(|| {
                self.ops.push(CompositeOp::PushLayer(LayerProps {
                    clip,
                    ..LayerProps::default()
                }));
                self.ops.len() - 1
            });
            if scrolled {
                self.ops.push(CompositeOp::PushLayer(LayerProps {
                    transform: scroll,
                    ..LayerProps::default()
                }));
            }
            let children_transform = scroll.then(placement).then(parent_transform);
            let children_visible = children_visible(
                visible.filter(|_| tilt.is_none()),
                placement,
                clip,
                values.content_offset,
            );
            let children_opacity = opacity * parent_opacity;
            let mut children: Vec<NodeKey> = node.children.clone();
            let z_index = |child: &NodeKey| {
                self.tree
                    .nodes
                    .get(child)
                    .map_or(0, |child| child.visual.z_index)
            };
            if children.iter().any(|child| z_index(child) != 0) {
                children.sort_by_key(z_index);
            }
            let mut children_painted = Painted::Nothing;
            for child in children {
                if self
                    .tree
                    .nodes
                    .get(&child)
                    .is_some_and(|child| child.visual.top_layer)
                {
                    self.top_layers.push(TopLayer {
                        key: child,
                        parent_transform: children_transform,
                        parent_opacity: children_opacity,
                    });
                } else if let Some(skipped) =
                    children_visible.and_then(|visible| self.outside(child, visible))
                {
                    children_painted = children_painted.union(skipped);
                } else {
                    children_painted = children_painted.union(self.compose_node(
                        child,
                        children_transform,
                        children_opacity,
                        if hands_down { effective } else { 1.0 },
                        children_visible,
                    ));
                }
            }
            let mut children_painted = children_painted.transformed(scroll);
            if let Some((rect, radii)) = clip {
                if let Some(index) = clip_layer {
                    self.ops[index] = CompositeOp::PushLayer(LayerProps {
                        clip: needed_clip(children_painted, rect, radii),
                        ..LayerProps::default()
                    });
                }
                children_painted = children_painted.clipped(rect);
            }
            if scrolled {
                self.ops.push(CompositeOp::PopLayer);
            }
            if clip_layer.is_some() {
                self.ops.push(CompositeOp::PopLayer);
            }
            painted = painted.union(children_painted);
        }
        self.ops.push(CompositeOp::PopLayer);
        painted
    }
}

/// What of a node's content can show: what its ancestors let through, moved into the node by
/// its `placement` when that only translates, cut by its own `clip`, then moved by its scroll
/// `offset` into its children's coordinates.
fn children_visible(
    visible: Option<Rect>,
    placement: Transform,
    clip: Option<(Rect, CornerRadii)>,
    offset: Vector,
) -> Option<Rect> {
    let [a, b, c, d, x, y] = placement.matrix;
    let inherited = visible
        .filter(|_| (a, b, c, d) == (1.0, 0.0, 0.0, 1.0))
        .map(|visible| visible.translate(Vector::new(-x, -y)));
    let own = match (inherited, clip) {
        (Some(inherited), Some((rect, _))) => {
            Some(inherited.intersection(rect).unwrap_or(Rect::ZERO))
        }
        (None, Some((rect, _))) => Some(rect),
        (inherited, None) => inherited,
    };
    own.map(|rect| rect.translate(offset))
}

/// The cheapest clip that shows `children` as clipping them to `rect` with `radii` would: none
/// when they stay inside the rectangle and out of its rounded corners, a plain rectangle when
/// they only stay out of the corners (a rounded clip costs an offscreen layer).
fn needed_clip(children: Painted, rect: Rect, radii: CornerRadii) -> Option<(Rect, CornerRadii)> {
    if !radii.is_zero() && !children.clears_corners(rect, radii) {
        Some((rect, radii))
    } else if children.inside(rect) {
        None
    } else {
        Some((rect, CornerRadii::ZERO))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CARD: Rect = Rect::from_xywh(0.0, 0.0, 300.0, 200.0);
    const ROUNDED: CornerRadii = CornerRadii::uniform(12.0);

    #[test]
    fn content_clear_of_the_corners_and_inside_needs_no_clip() {
        let rows = Painted::rect(Rect::from_xywh(32.0, 32.0, 236.0, 136.0));
        assert_eq!(needed_clip(rows, CARD, ROUNDED), None);
    }

    #[test]
    fn content_clear_of_the_corners_but_overflowing_is_cut_by_a_rectangle() {
        let scrolled = Painted::rect(Rect::from_xywh(32.0, -400.0, 236.0, 900.0));
        assert_eq!(
            needed_clip(scrolled, CARD, ROUNDED),
            Some((CARD, CornerRadii::ZERO))
        );
    }

    #[test]
    fn content_in_a_corner_keeps_the_rounded_clip_even_when_inside() {
        let fill = Painted::rect(CARD);
        assert_eq!(needed_clip(fill, CARD, ROUNDED), Some((CARD, ROUNDED)));
    }
}

#[cfg(test)]
mod culling_tests {
    use std::time::Duration;

    use geometry::{Size, rgb};
    use graphics::RecordingRenderer;
    use view::{RenderOp, Visual};

    use super::*;

    const VIEWPORT: NodeKey = NodeKey(1);
    const SHOWN: NodeKey = NodeKey(2);
    const SCROLLED_AWAY: NodeKey = NodeKey(3);

    fn draws(composition: &Composition, key: NodeKey) -> bool {
        composition
            .ops
            .contains(&CompositeOp::Draw(BoundaryId(key.0)))
    }

    #[test]
    fn content_scrolled_out_of_a_clip_is_left_out_once_known_and_back_when_it_moves() {
        let mut tree = RenderTree::default();
        let mut renderer = RecordingRenderer::default();
        let row = |key, y| {
            [
                RenderOp::Frame(
                    key,
                    Rect::new(Point::new(0.0, y), Size::new(100.0, 40.0)),
                    None,
                ),
                RenderOp::Visual(
                    key,
                    Visual {
                        background: Some(rgb(0x3b82f6)),
                        ..Visual::default()
                    },
                    None,
                ),
            ]
        };
        let mut ops = vec![
            RenderOp::SetRoot(VIEWPORT),
            RenderOp::SetChildren(VIEWPORT, vec![SHOWN, SCROLLED_AWAY]),
            RenderOp::Frame(VIEWPORT, Rect::from_xywh(0.0, 0.0, 100.0, 100.0), None),
            RenderOp::Visual(
                VIEWPORT,
                Visual {
                    clip: true,
                    ..Visual::default()
                },
                None,
            ),
        ];
        ops.extend(row(SHOWN, 0.0));
        ops.extend(row(SCROLLED_AWAY, 500.0));
        tree.apply(ops, Duration::ZERO, &mut renderer);
        let (first, _) = tree.prepare(Duration::ZERO, &mut renderer);
        assert!(draws(&first, SHOWN) && draws(&first, SCROLLED_AWAY));
        let (second, _) = tree.prepare(Duration::ZERO, &mut renderer);
        assert!(draws(&second, SHOWN) && !draws(&second, SCROLLED_AWAY));
        tree.apply(row(SCROLLED_AWAY, 50.0), Duration::ZERO, &mut renderer);
        let (third, _) = tree.prepare(Duration::ZERO, &mut renderer);
        assert!(draws(&third, SCROLLED_AWAY));
    }
    const PANEL: NodeKey = NodeKey(10);
    const PLATE: NodeKey = NodeKey(11);
    const ROWS: NodeKey = NodeKey(12);

    /// A panel at `opacity` holding a glass plate (a blurred backdrop, itself holding rows) when
    /// `glass`, or a plain plate when not.
    fn panel(opacity: f32, glass: bool) -> Composition {
        let mut tree = RenderTree::default();
        let mut renderer = RecordingRenderer::default();
        let visual = |opacity, backdrop_blur| Visual {
            background: Some(rgb(0x3b82f6)),
            opacity,
            backdrop_blur,
            ..Visual::default()
        };
        let frame = Rect::from_xywh(0.0, 0.0, 100.0, 100.0);
        tree.apply(
            [
                RenderOp::SetRoot(PANEL),
                RenderOp::SetChildren(PANEL, vec![PLATE]),
                RenderOp::SetChildren(PLATE, vec![ROWS]),
                RenderOp::Frame(PANEL, frame, None),
                RenderOp::Visual(PANEL, visual(opacity, 0.0), None),
                RenderOp::Frame(PLATE, frame, None),
                RenderOp::Visual(PLATE, visual(1.0, if glass { 8.0 } else { 0.0 }), None),
                RenderOp::Frame(ROWS, frame, None),
                RenderOp::Visual(ROWS, visual(1.0, 0.0), None),
            ],
            Duration::ZERO,
            &mut renderer,
        );
        tree.prepare(Duration::ZERO, &mut renderer).0
    }

    fn layer_of(composition: &Composition, key: NodeKey) -> LayerProps {
        composition
            .ops
            .iter()
            .find_map(|op| match op {
                CompositeOp::PushLayer(props) if props.node == Some(BoundaryId(key.0)) => {
                    Some(*props)
                }
                _ => None,
            })
            .expect("the node has a layer")
    }

    /// The opacity of every open layer around the op at `index`.
    fn enclosing_opacities(composition: &Composition, index: usize) -> Vec<f32> {
        let mut open = Vec::new();
        for op in &composition.ops[..index] {
            match op {
                CompositeOp::PushLayer(props) => open.push(props.opacity),
                CompositeOp::PopLayer => {
                    open.pop();
                }
                _ => {}
            }
        }
        open
    }

    #[test]
    fn a_fading_panel_does_not_isolate_the_glass_plate_inside_it() {
        let composition = panel(0.5, true);
        assert_eq!(layer_of(&composition, PANEL).opacity, 1.0);
        let plate = layer_of(&composition, PLATE);
        assert_eq!(plate.backdrop_blur, Some(8.0));
        assert_eq!(
            plate.opacity, 0.5,
            "the plate fades the blurred backdrop itself"
        );
        let index = composition
            .ops
            .iter()
            .position(
                |op| matches!(op, CompositeOp::PushLayer(props) if props.backdrop_blur.is_some()),
            )
            .expect("a blur layer");
        assert!(
            enclosing_opacities(&composition, index)
                .iter()
                .all(|opacity| *opacity == 1.0),
            "an offscreen opacity layer would hide the window from the blur"
        );
    }

    #[test]
    fn the_panels_own_drawing_and_the_plates_content_still_fade() {
        let composition = panel(0.5, true);
        let draw = composition
            .ops
            .iter()
            .position(|op| *op == CompositeOp::Draw(BoundaryId(PANEL.0)))
            .expect("the panel draws");
        assert_eq!(enclosing_opacities(&composition, draw).last(), Some(&0.5));
        assert_eq!(layer_of(&composition, ROWS).opacity, 1.0);
        let rows = composition
            .ops
            .iter()
            .position(|op| *op == CompositeOp::Draw(BoundaryId(ROWS.0)))
            .expect("the rows draw");
        let faded: f32 = enclosing_opacities(&composition, rows).iter().product();
        assert_eq!(faded, 0.5);
    }

    #[test]
    fn a_panel_without_glass_fades_as_one_layer() {
        let composition = panel(0.5, false);
        assert_eq!(layer_of(&composition, PANEL).opacity, 0.5);
        assert_eq!(layer_of(&composition, PLATE).opacity, 1.0);
    }

    #[test]
    fn a_settled_panel_composes_as_before() {
        let composition = panel(1.0, true);
        assert_eq!(layer_of(&composition, PANEL).opacity, 1.0);
        assert_eq!(layer_of(&composition, PLATE).opacity, 1.0);
    }

    #[test]
    fn a_turned_node_is_seen_in_perspective_about_its_origin() {
        let mut tree = RenderTree::default();
        let mut renderer = RecordingRenderer::default();
        tree.apply(
            [
                RenderOp::SetRoot(VIEWPORT),
                RenderOp::Frame(VIEWPORT, Rect::from_xywh(10.0, 20.0, 100.0, 40.0), None),
                RenderOp::Visual(
                    VIEWPORT,
                    Visual {
                        background: Some(rgb(0x3b82f6)),
                        rotate_x: 30.0,
                        perspective: 400.0,
                        ..Visual::default()
                    },
                    None,
                ),
            ],
            Duration::ZERO,
            &mut renderer,
        );
        let (composition, _) = tree.prepare(Duration::ZERO, &mut renderer);
        let tilts: Vec<Tilt> = composition
            .ops
            .iter()
            .filter_map(|op| match op {
                CompositeOp::PushLayer(props) => props.tilt,
                _ => None,
            })
            .collect();
        assert_eq!(
            tilts,
            [Tilt {
                pitch: 30_f32.to_radians(),
                yaw: 0.0,
                distance: 400.0,
                pivot: Point::new(60.0, 40.0),
            }]
        );
    }

    #[test]
    fn a_node_that_will_change_its_transform_is_moved_as_an_image() {
        let mut tree = RenderTree::default();
        let mut renderer = RecordingRenderer::default();
        tree.apply(
            [
                RenderOp::SetRoot(VIEWPORT),
                RenderOp::Frame(VIEWPORT, Rect::from_xywh(0.0, 0.0, 100.0, 40.0), None),
                RenderOp::Visual(
                    VIEWPORT,
                    Visual {
                        background: Some(rgb(0x3b82f6)),
                        scale: Vector::new(0.5, 0.75),
                        will_change_transform: true,
                        ..Visual::default()
                    },
                    None,
                ),
            ],
            Duration::ZERO,
            &mut renderer,
        );
        let (composition, _) = tree.prepare(Duration::ZERO, &mut renderer);
        let as_image = composition
            .ops
            .iter()
            .any(|op| matches!(op, CompositeOp::PushLayer(props) if props.transform_as_image));
        assert!(as_image, "{composition}");
    }
}
