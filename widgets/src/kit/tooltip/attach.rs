use reactive::Memo;
use view::{Cx, Listener, NodeId, Styled, bind, component, show};

use super::{
    bubble::tooltip_bubble,
    hover::HoverReveal,
    metrics::{BUBBLE_HEIGHT, GAP},
};
use crate::{
    stack::{hstack, vstack},
    util::anchored_popup::instant,
};

/// Which side of its anchor a tooltip's label hangs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TooltipSide {
    /// Centered under the anchor, or above it near the window's bottom edge.
    Below,
    /// To the right of the anchor, centered on its height.
    Right,
}

/// How [`attach`] drives a tooltip.
#[derive(Clone, Copy)]
pub(crate) struct TooltipOptions {
    pub(crate) side: TooltipSide,
    /// While this is false the tooltip never shows; `None` means always on.
    pub(crate) enabled: Option<Memo<bool>>,
    /// Also reveal at once when the anchor gets keyboard focus.
    pub(crate) on_keyboard_focus: bool,
    pub(crate) start_visible: bool,
}

/// Gives the node `anchor` a tooltip: wires the hover (and focus) listeners and returns the
/// overlay node holding the label, which the caller adopts as a child of `anchor`.
pub(crate) fn attach(
    cx: &mut Cx,
    anchor: NodeId,
    label: Memo<String>,
    options: TooltipOptions,
) -> NodeId {
    let reveal = HoverReveal::new(cx, anchor, options.start_visible);
    let size = cx.observe_size(anchor);
    let frame = reveal.frame;
    let side = options.side;
    let bubble = move || {
        component(move |cx| {
            let above = frame.with_untracked(cx, |frame| frame.flipped);
            tooltip_bubble(label, frame, above, side)
        })
    };
    let labels = hstack(show(reveal.visible, bubble, || vstack(())))
        .absolute()
        .items_start()
        .pointer_events_none()
        .transition(instant())
        .top_layer();
    let overlay = match side {
        TooltipSide::Below => labels
            .left(bind(move |runtime| -frame.get(runtime).left))
            .w(bind(move |runtime| frame.get(runtime).window_width))
            .top(bind(move |runtime| {
                if frame.get(runtime).flipped {
                    -(BUBBLE_HEIGHT + GAP)
                } else {
                    size.get(runtime).height + GAP
                }
            })),
        TooltipSide::Right => labels
            .left(bind(move |runtime| size.get(runtime).width + GAP))
            .top(bind(move |runtime| {
                (size.get(runtime).height - BUBBLE_HEIGHT) / 2.0
            })),
    };
    let overlay = cx.build(overlay);
    let enabled = move |cx: &mut Cx| options.enabled.is_none_or(|enabled| enabled.get(cx));
    let mut listeners = vec![
        Listener::PointerEnter(Box::new(move |cx, _| {
            if enabled(cx) {
                reveal.arm(cx);
            }
        })),
        Listener::PointerLeave(Box::new(move |cx, _| reveal.disarm(cx))),
        Listener::PointerDown(Box::new(move |cx, _| reveal.disarm(cx))),
    ];
    if options.on_keyboard_focus {
        listeners.push(Listener::Focus(Box::new(move |cx, event| {
            if event.visible && enabled(cx) {
                reveal.reveal(cx);
            }
        })));
        listeners.push(Listener::Blur(Box::new(move |cx, _| reveal.disarm(cx))));
    }
    for listener in listeners {
        cx.add_listener(anchor, listener);
    }
    overlay
}
