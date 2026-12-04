use view::{Cx, Element, IntoProp, Kind, NodeId, Prop, StyleProp, Styled, ViewSeq, bind};

use super::compact::use_sidebar_compact;
use crate::{
    kit::{INTER_FAMILY, TEXT_SIZE, use_theme},
    stack::vstack,
    text::text,
    util::{spring, themed::themed},
};

const LABEL_INDENT: f32 = 10.0;
const LABEL_TEXT_SIZE: f32 = TEXT_SIZE - 2.0;
const LABEL_HEIGHT: f32 = 26.0;
const LABEL_GAP: f32 = 2.0;
const ITEM_GAP: f32 = 4.0;
/// The caption's height in compact mode, the same as a separator's.
const COMPACT_HEIGHT: f32 = 12.0;
const HAIRLINE_HEIGHT: f32 = 1.0;

/// The kind behind [`sidebar_section`].
pub struct SidebarSectionKind<Items> {
    label: Prop<String>,
    items: Items,
}

impl<Items: ViewSeq> Kind for SidebarSectionKind<Items> {
    const NAME: &'static str = "kit_sidebar_section";

    fn mount(self, cx: &mut Cx, node: NodeId) {
        let theme = use_theme(cx);
        cx.set_default_style(node, view::StyleProp::Gap(Some(LABEL_GAP), Some(LABEL_GAP)));
        cx.set_default_style(
            node,
            view::StyleProp::FlexDirection(layouting::FlexDirection::Column),
        );
        let compact = use_sidebar_compact(cx);
        // In compact mode the caption has no room for its text: the text fades out at its natural
        // width, clipped, and a hairline fades in where the caption was.
        let caption_text = text(self.label)
            .text_size(LABEL_TEXT_SIZE)
            .font_medium()
            .font_family(INTER_FAMILY)
            .text_color(themed(theme, |theme| theme.sidebar.subitem_text))
            .truncate()
            .shrink(0.0)
            .opacity(bind(
                move |runtime| if compact.get(runtime) { 0.0 } else { 1.0 },
            ))
            .transition(spring::smooth());
        let hairline = vstack(())
            .h(HAIRLINE_HEIGHT)
            .w_full()
            .absolute()
            .top((COMPACT_HEIGHT - HAIRLINE_HEIGHT) / 2.0)
            .left(0.0)
            .bg(themed(theme, |theme| theme.sidebar.separator))
            .opacity(bind(
                move |runtime| if compact.get(runtime) { 1.0 } else { 0.0 },
            ))
            .transition(spring::smooth());
        let caption = vstack((caption_text, hairline))
            .h(bind(move |runtime| {
                if compact.get(runtime) {
                    COMPACT_HEIGHT
                } else {
                    LABEL_HEIGHT
                }
            }))
            .px(LABEL_INDENT)
            .shrink(0.0)
            .transition(spring::smooth());
        let rows = vstack(self.items).gap(ITEM_GAP);
        let caption = cx.build(caption);
        cx.bind_style(caption, move |runtime| {
            StyleProp::Overflow(if compact.get(runtime) {
                layouting::Overflow::Clip
            } else {
                layouting::Overflow::Visible
            })
        });
        let children = vec![caption, cx.build(rows)];
        cx.adopt_children(node, children);
    }
}

/// A muted caption over a block of rows; the caption is not a row, so it never hovers or selects.
pub fn sidebar_section<Items: ViewSeq>(
    label: impl IntoProp<String>,
    items: Items,
) -> Element<SidebarSectionKind<Items>> {
    Element::new(SidebarSectionKind {
        label: label.into_prop(),
        items,
    })
}
