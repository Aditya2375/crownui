use view::{Cx, Element, IntoProp, Kind, NodeId, Prop, StyleProp, Styled, ViewSeq};

use super::{
    card::{SidebarCardKind, content_card},
    compact::provide_compact,
    menu::{SidebarMenuKind, menu_column},
};
use crate::{
    kit::{FRAME_GLASS, frame_glass::frame_glass_tint},
    stack::{StackKind, hstack, vstack},
    util::spring,
};

pub(super) const LAYOUT_PADDING: f32 = 6.0;
const HEADER_GAP: f32 = 8.0;

type Shell<Menus, Body> = Element<SidebarShellKind<(Element<SidebarMenuKind<Menus>>, Body)>>;

/// The kind behind [`sidebar`] and [`sidebar_with_header`]: a row of frame glass, like the title
/// bar that the compositor draws, so the menu column and the toolbar read as the window's frame
/// around the card.
pub struct SidebarShellKind<Children> {
    children: Children,
    compact: Prop<bool>,
}

impl<Children: ViewSeq> Kind for SidebarShellKind<Children> {
    const NAME: &'static str = "kit_sidebar_shell";

    fn mount(self, cx: &mut Cx, node: NodeId) {
        cx.set_default_style(
            node,
            StyleProp::FlexDirection(layouting::FlexDirection::Row),
        );
        cx.set_default_style(node, StyleProp::Material(Some(FRAME_GLASS)));
        let mut tint = frame_glass_tint(cx);
        cx.bind_style(node, move |runtime| {
            StyleProp::Background(Some(tint(runtime)))
        });
        provide_compact(cx, self.compact);
        cx.set_children(node, self.children);
    }
}

fn shell<Menus: ViewSeq, Body: ViewSeq>(menus: Menus, body: Body) -> Shell<Menus, Body> {
    Element::new(SidebarShellKind {
        children: (menu_column(menus), body),
        compact: Prop::Static(false),
    })
    .w_full()
    .h_full()
    .p(LAYOUT_PADDING)
    .transition(spring::smooth())
}

/// Options of the sidebar layouts, chained before their modifiers.
pub trait SidebarOptions: Sized {
    /// Collapses the menu column to its icons while `compact` holds: the column springs to a
    /// narrow width, labels fade out, each row shows its label as a tooltip, and the content card
    /// grows into the freed space. Rows read the state through the shell, so the app does not
    /// change them; content of its own can follow it with [`use_sidebar_compact`].
    ///
    /// [`use_sidebar_compact`]: super::use_sidebar_compact
    fn compact(self, compact: impl IntoProp<bool>) -> Self;
}

impl<Children: ViewSeq> SidebarOptions for Element<SidebarShellKind<Children>> {
    fn compact(self, compact: impl IntoProp<bool>) -> Self {
        self.configure(|kind| kind.compact = compact.into_prop())
    }
}

type HeaderBody<Header, Content> = Element<
    StackKind<(
        Element<StackKind<Header>>,
        Element<SidebarCardKind<Content>>,
    )>,
>;

/// A menu column on the left and a rounded content card filling the rest.
pub fn sidebar<Menus: ViewSeq, Content: ViewSeq>(
    menus: Menus,
    content: Content,
) -> Shell<Menus, Element<SidebarCardKind<Content>>> {
    shell(menus, content_card(content))
}

/// [`sidebar`] with a toolbar row above the card, spaced from the window's top edge and from the
/// card by the layout's padding; for a window
/// with client-side decorations it is the title bar: lead `header` with a `title_bar_spacer()`
/// to drag the window by and end it with `window_controls()`.
pub fn sidebar_with_header<Menus: ViewSeq, Header: ViewSeq, Content: ViewSeq>(
    menus: Menus,
    header: Header,
    content: Content,
) -> Shell<Menus, HeaderBody<Header, Content>> {
    let toolbar = hstack(header).gap(HEADER_GAP);
    let body = vstack((toolbar, content_card(content)))
        .gap(LAYOUT_PADDING)
        .flex_1();
    shell(menus, body)
}
