use layouting::Dimension;
use view::{Cx, Element, Kind, NodeId, SizeProperty, StyleProp, Styled, ViewSeq};

use super::compact::use_sidebar_compact;

use crate::util::spring;

const SIDEBAR_WIDTH: f32 = 260.0;
/// The column's width in compact mode: a row's icon pill with the column's padding around it.
pub(super) const COMPACT_WIDTH: f32 = 56.0;
/// The width a row has in compact mode, inside the column's padding.
pub(super) const COMPACT_ROW_WIDTH: f32 = COMPACT_WIDTH - 2.0 * SIDEBAR_PADDING;
const SIDEBAR_PADDING: f32 = 12.0;
const GROUP_GAP: f32 = 6.0;

/// The kind behind the sidebar's menu column.
pub struct SidebarMenuKind<Menus> {
    menus: Menus,
}

impl<Menus: ViewSeq> Kind for SidebarMenuKind<Menus> {
    const NAME: &'static str = "kit_sidebar_menu";

    fn mount(self, cx: &mut Cx, node: NodeId) {
        for prop in [
            StyleProp::FlexDirection(layouting::FlexDirection::Column),
            StyleProp::Shrink(0.0),
        ] {
            cx.set_default_style(node, prop);
        }
        let compact = use_sidebar_compact(cx);
        cx.bind_style(node, move |runtime| {
            let width = if compact.get(runtime) {
                COMPACT_WIDTH
            } else {
                SIDEBAR_WIDTH
            };
            StyleProp::Size(SizeProperty::Width, Dimension::Length(width))
        });
        cx.set_children(node, self.menus);
    }
}

pub(super) fn menu_column<Menus: ViewSeq>(menus: Menus) -> Element<SidebarMenuKind<Menus>> {
    Element::new(SidebarMenuKind { menus })
        .p(SIDEBAR_PADDING)
        .gap(GROUP_GAP)
        .transition(spring::smooth())
}
