use std::time::Duration;

use reactive::Signal;
use view::{Cx, Listener, NodeId};

/// How long the scrollbar stays after the last scroll.
const LINGER: Duration = Duration::from_millis(900);

/// When a scroll container's scrollbars show: while the pointer is over it, while a thumb is
/// dragged, and for a moment after it scrolls.
#[derive(Clone, Copy)]
pub(super) struct Activity {
    hovered: Signal<bool>,
    pub(super) dragging: Signal<bool>,
    /// Where along its track the thumb was when it was grabbed.
    pub(super) grab: Signal<f32>,
    recent: Signal<bool>,
    /// Counts scroll events, so the linger timer can tell a newer one arrived.
    scrolls: Signal<u64>,
    timer_running: Signal<bool>,
}

impl Activity {
    pub(super) fn new(cx: &mut Cx) -> Self {
        Self {
            hovered: cx.signal(false),
            dragging: cx.signal(false),
            grab: cx.signal(0.0),
            recent: cx.signal(false),
            scrolls: cx.signal(0),
            timer_running: cx.signal(false),
        }
    }

    /// Whether the scrollbars should show now.
    pub(super) fn is_active(self, runtime: &mut reactive::Runtime) -> bool {
        self.hovered.get(runtime) || self.dragging.get(runtime) || self.recent.get(runtime)
    }

    /// Follows `node`'s pointer and scroll events.
    pub(super) fn watch(self, cx: &mut Cx, node: NodeId) {
        cx.add_listener(
            node,
            Listener::PointerEnter(Box::new(move |cx, _| self.hovered.set(cx, true))),
        );
        cx.add_listener(
            node,
            Listener::PointerLeave(Box::new(move |cx, _| self.hovered.set(cx, false))),
        );
        cx.add_listener(
            node,
            Listener::Scroll(Box::new(move |cx, _| self.scrolled(cx))),
        );
    }

    /// Records a scroll: the bars show, and hide again `LINGER` after the last one.
    pub(super) fn scrolled(self, cx: &mut Cx) {
        let count = self.scrolls.get(cx);
        self.scrolls.set(cx, count + 1);
        if !self.recent.get(cx) {
            self.recent.set(cx, true);
        }
        if !self.timer_running.get(cx) {
            self.timer_running.set(cx, true);
            self.linger(cx, None, count + 1);
        }
    }

    /// Waits frame by frame; restarts the wait whenever another scroll was counted.
    fn linger(self, cx: &mut Cx, began: Option<Duration>, seen: u64) {
        cx.request_animation_frame(move |cx, now| {
            let scrolls = self.scrolls.with_untracked(cx, |count| *count);
            let (began, seen) = if scrolls != seen {
                (now, scrolls)
            } else {
                (began.unwrap_or(now), seen)
            };
            if now.saturating_sub(began) >= LINGER {
                self.recent.set(cx, false);
                self.timer_running.set(cx, false);
            } else {
                self.linger(cx, Some(began), seen);
            }
        });
    }
}
