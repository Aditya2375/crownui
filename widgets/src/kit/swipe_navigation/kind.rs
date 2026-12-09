use std::time::Duration;

use geometry::Size;
use input::WheelEvent;
use reactive::{Memo, Signal, Store};
use view::{
    Cx, Kind, Listener, NodeId, OverscrollNavigation, OverscrollStep, Prop, StyleProp, Styled, View,
};

use super::{
    bubble::bubble,
    state::{Shown, SwipeDirection},
};
use crate::{kit::use_theme, stack::vstack, util::shared_prop::shared_prop};

/// A finger scroll that goes quiet for this long without its stop event has ended anyway.
const SILENCE: Duration = Duration::from_millis(100);

/// The kind behind [`swipe_navigation`](super::swipe_navigation).
pub struct SwipeNavigationKind<V, F> {
    pub(super) content: V,
    pub(super) can_back: Prop<bool>,
    pub(super) can_forward: Prop<bool>,
    pub(super) on_navigate: F,
}

/// The gesture's state, shared by the wheel handler and the silence timer.
#[derive(Clone, Copy)]
struct Swipe<F> {
    machine: Store<OverscrollNavigation>,
    shown: Signal<Shown>,
    container: Signal<Size>,
    generation: Store<u64>,
    can_back: Memo<bool>,
    can_forward: Memo<bool>,
    on_navigate: F,
}

impl<F: Fn(&mut Cx, SwipeDirection) + Copy + 'static> Swipe<F> {
    fn wheel(self, cx: &mut Cx, event: &WheelEvent) -> bool {
        let can_back = self.can_back.get(cx);
        let can_forward = self.can_forward.get(cx);
        let step = self
            .machine
            .update(cx, |machine| machine.wheel(event, can_back, can_forward));
        self.apply(cx, step);
        if self.machine.with(cx, |machine| machine.is_active()) {
            self.arm_silence(cx);
        }
        step.consumed
    }

    fn apply(self, cx: &mut Cx, step: OverscrollStep) {
        let width = self.container.with_untracked(cx, |size| size.width);
        let current = self.shown.with_untracked(cx, |shown| *shown);
        let (next, navigate) = current.after(step, width);
        if next != current {
            self.shown.set(cx, next);
        }
        if let Some(direction) = navigate {
            (self.on_navigate)(cx, direction);
        }
    }

    /// Ends the swipe when no event, stop included, arrives within [`SILENCE`].
    fn arm_silence(self, cx: &mut Cx) {
        let ticket = self.generation.update(cx, |generation| {
            *generation += 1;
            *generation
        });
        self.wait(cx, ticket, None);
    }

    fn wait(self, cx: &mut Cx, ticket: u64, started: Option<Duration>) {
        cx.request_animation_frame(move |cx, now| {
            if self.generation.with(cx, |current| *current != ticket) {
                return;
            }
            let started = started.unwrap_or(now);
            if now.saturating_sub(started) < SILENCE {
                self.wait(cx, ticket, Some(started));
                return;
            }
            let step = self.machine.update(cx, |machine| machine.release());
            self.apply(cx, step);
        });
    }
}

impl<V: View, F: Fn(&mut Cx, SwipeDirection) + Copy + 'static> Kind for SwipeNavigationKind<V, F> {
    const NAME: &'static str = "kit_swipe_navigation";

    fn mount(self, cx: &mut Cx, node: NodeId) {
        let theme = use_theme(cx);
        cx.set_default_style(node, StyleProp::Grow(1.0));
        cx.set_default_style(node, StyleProp::Shrink(1.0));
        cx.set_default_style(
            node,
            StyleProp::FlexDirection(layouting::FlexDirection::Column),
        );
        let container = cx.observe_size(node);
        let shown = cx.signal(Shown::HIDDEN);
        let swipe = Swipe {
            machine: cx.store(OverscrollNavigation::default()),
            shown,
            container,
            generation: cx.store(0),
            can_back: shared_prop(cx, self.can_back),
            can_forward: shared_prop(cx, self.can_forward),
            on_navigate: self.on_navigate,
        };
        cx.add_listener(
            node,
            Listener::Wheel(Box::new(move |cx, event| {
                let wheel = *event.detail();
                if swipe.wheel(cx, &wheel) {
                    event.prevent_default();
                }
            })),
        );
        let content = vstack(self.content).w_full().flex_1().min_h(0.0).min_w(0.0);
        cx.set_children(node, (content, bubble(theme, shown, container)));
    }
}
