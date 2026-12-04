use view::{Cx, Kind, NodeId, Prop, StyleProp, View};

use super::attach::{TooltipOptions, TooltipSide, attach};
use crate::util::shared_prop::shared_prop;

/// The kind behind [`tooltip`](super::tooltip).
pub struct TooltipKind<V> {
    pub(super) label: Prop<String>,
    pub(super) content: V,
    pub(super) start_visible: bool,
}

impl<V: View> Kind for TooltipKind<V> {
    const NAME: &'static str = "kit_tooltip";

    fn mount(self, cx: &mut Cx, node: NodeId) {
        let label = shared_prop(cx, self.label);
        cx.set_default_style(node, StyleProp::Position(layouting::Position::Relative));
        let anchor = cx.build(self.content);
        let overlay = attach(
            cx,
            node,
            label,
            TooltipOptions {
                side: TooltipSide::Below,
                enabled: None,
                on_keyboard_focus: false,
                start_visible: self.start_visible,
            },
        );
        cx.adopt_children(node, vec![anchor, overlay]);
    }
}
