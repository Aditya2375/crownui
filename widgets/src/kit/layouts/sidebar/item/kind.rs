use graphics::FontWeight;
use layouting::{Align, Dimension, Display, FlexDirection, Overflow, Position};
use view::{AnyView, Cx, Edges, Kind, NodeId, Prop, SizeProperty, StyleProp, Styled, bind};

use super::{
    super::{compact::use_sidebar_compact, menu::COMPACT_ROW_WIDTH},
    layers::{fixed_icon, hover_wash, leading_icon, selected_pill},
    variant::{
        HORIZONTAL_PADDING, ICON_GAP, LEADING_STROKE, SidebarItemVariant, TRAILING_GAP,
        TRAILING_SIZE, TRAILING_STROKE, TRAILING_TEXT_SIZE,
    },
};
use crate::{
    kit::{
        INTER_FAMILY,
        tooltip::{TooltipOptions, TooltipSide, attach},
        use_theme,
    },
    stack::hstack,
    text::text,
    util::{interaction::Interaction, shared_prop::shared_prop, spring, themed::themed},
};

/// The kind behind [`sidebar_item`](super::sidebar_item) and its siblings.
pub struct SidebarItemKind {
    pub(super) variant: SidebarItemVariant,
    pub(super) label: Prop<String>,
    pub(super) icon: Option<&'static str>,
    pub(super) trailing_icon: Option<&'static str>,
    pub(super) trailing_text: Option<Prop<String>>,
    pub(super) trailing: Option<AnyView>,
    pub(super) selected: Prop<bool>,
}

impl Kind for SidebarItemKind {
    const NAME: &'static str = "kit_sidebar_item";

    fn mount(self, cx: &mut Cx, node: NodeId) {
        let theme = use_theme(cx);
        let disabled = cx.observe_disabled(node);
        let interaction = Interaction::track(cx, node);
        let variant = self.variant;
        let compact = use_sidebar_compact(cx);
        let label = shared_prop(cx, self.label);
        let selected = match self.selected {
            Prop::Static(value) => cx.memo(move |_| value),
            Prop::Dynamic(mut compute) => cx.memo(move |runtime| compute(runtime)),
        };

        cx.set_role(node, variant.role());
        for prop in [
            StyleProp::FlexDirection(FlexDirection::Row),
            StyleProp::AlignItems(Align::Center),
            StyleProp::Position(Position::Relative),
            StyleProp::Size(SizeProperty::Height, Dimension::Length(variant.height())),
            StyleProp::Padding(Edges::Left, variant.leading_padding()),
            StyleProp::Padding(Edges::Right, HORIZONTAL_PADDING),
            StyleProp::Shrink(0.0),
            StyleProp::TextSize(variant.text_size()),
            StyleProp::FontFamily(INTER_FAMILY.to_owned()),
            StyleProp::FontWeight(FontWeight::MEDIUM),
        ] {
            cx.set_default_style(node, prop);
        }
        cx.bind_style(node, move |runtime| {
            let chosen = selected.get(runtime);
            theme.with(runtime, |theme| {
                StyleProp::TextColor(variant.text_color(&theme.sidebar, chosen))
            })
        });
        // Compact mode keeps only the icon: the row narrows to an icon pill, the icon stays
        // centered in it, and the rest is clipped away and faded.
        let (leading, icon_size) = (variant.leading_padding(), variant.icon_size());
        cx.bind_style(node, move |runtime| {
            let inset = if compact.get(runtime) {
                (COMPACT_ROW_WIDTH - icon_size) / 2.0
            } else {
                leading
            };
            StyleProp::Padding(Edges::Left, inset)
        });
        cx.bind_style(node, move |runtime| {
            let inset = if compact.get(runtime) {
                0.0
            } else {
                HORIZONTAL_PADDING
            };
            StyleProp::Padding(Edges::Right, inset)
        });
        cx.bind_style(node, move |runtime| {
            StyleProp::Overflow(if compact.get(runtime) {
                Overflow::Clip
            } else {
                Overflow::Visible
            })
        });
        if variant == SidebarItemVariant::Subitem {
            cx.bind_style(node, move |runtime| {
                StyleProp::Display(if compact.get(runtime) {
                    Display::None
                } else {
                    Display::Flex
                })
            });
        }
        if variant.has_pill() {
            cx.bind_checked(node, move |runtime| selected.get(runtime));
        }

        let mut layers = Vec::with_capacity(6);
        if variant.has_pill() {
            layers.push(cx.build(hover_wash(theme, move |runtime| {
                interaction.is_hovered(runtime) && !disabled.get(runtime) && !selected.get(runtime)
            })));
            layers.push(cx.build(selected_pill(theme, selected)));
        }
        if let Some(body) = self.icon {
            let size = variant.icon_size();
            layers.push(match variant {
                SidebarItemVariant::Brand => {
                    cx.build(fixed_icon(theme, body, size, LEADING_STROKE, |theme| {
                        theme.sidebar.brand_text
                    }))
                }
                _ => cx.build(leading_icon(theme, body, size, LEADING_STROKE, selected)),
            });
        }
        let label_gap = if self.icon.is_some() { ICON_GAP } else { 0.0 };
        // The label keeps its natural width while compact, clipped by the row, so the text does
        // not reflow while the column narrows.
        let shown = move |runtime: &mut reactive::Runtime| {
            if compact.get(runtime) { 0.0 } else { 1.0 }
        };
        layers.push(
            cx.build(
                text(bind(move |runtime| label.get(runtime)))
                    .truncate()
                    .grow(1.0)
                    .shrink(bind(shown))
                    .min_w(0.0)
                    .ml(label_gap)
                    .opacity(bind(shown))
                    .transition(spring::smooth()),
            ),
        );
        if self.trailing_text.is_some() || self.trailing.is_some() {
            let caption = self.trailing_text.map(|caption| {
                text(caption)
                    .text_size(TRAILING_TEXT_SIZE)
                    .text_color(themed(theme, |theme| theme.text.muted))
            });
            layers.push(
                cx.build(
                    hstack((caption, self.trailing))
                        .items_center()
                        .gap(TRAILING_GAP)
                        .shrink(0.0)
                        .ml(TRAILING_GAP)
                        .opacity(bind(shown))
                        .transition(spring::smooth()),
                ),
            );
        }
        if let Some(body) = self.trailing_icon {
            layers.push(
                cx.build(
                    fixed_icon(theme, body, TRAILING_SIZE, TRAILING_STROKE, |theme| {
                        theme.sidebar.icon
                    })
                    .opacity(bind(shown))
                    .transition(spring::smooth()),
                ),
            );
        }
        if variant != SidebarItemVariant::Subitem {
            layers.push(attach(
                cx,
                node,
                label,
                TooltipOptions {
                    side: TooltipSide::Right,
                    enabled: Some(compact),
                    on_keyboard_focus: true,
                    start_visible: false,
                },
            ));
        }
        cx.adopt_children(node, layers);
    }
}
