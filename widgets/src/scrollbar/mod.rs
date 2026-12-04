//! The scrollbars drawn over a scroll container's edges when its content overflows.

mod activity;
mod metrics;

use geometry::{Size, Vector};
use reactive::{Runtime, Signal};
use view::{Cx, Element, Listeners, NodeId, ScrollHandle, Styled, View, bind, show};

use self::{activity::Activity, metrics::Bar};
use crate::{
    kit::{Theme, use_theme},
    stack::vstack,
    util::{anchored_popup::instant, color::scale_alpha},
};

/// How wide a scrollbar is.
const THICKNESS: f32 = 8.0;
/// Gap between a scrollbar and the container's edge.
const EDGE: f32 = 2.0;
/// Gap between a track's ends and the container's corners.
const END: f32 = 2.0;
/// Room left at the corner when both scrollbars show.
const CORNER: f32 = THICKNESS + EDGE;
const THUMB_ALPHA: f32 = 0.5;
const THUMB_ALPHA_DRAGGING: f32 = 0.8;
const FADE_MILLIS: u64 = 150;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Axis {
    Vertical,
    Horizontal,
}

/// Everything a scrollbar reads from its container.
#[derive(Clone, Copy)]
struct Source {
    handle: ScrollHandle,
    theme: Signal<Theme>,
    activity: Activity,
}

impl Source {
    /// The bar of `axis`, when that axis overflows. A track stops short of the corner when the
    /// other axis shows too.
    fn bar(self, runtime: &mut Runtime, axis: Axis) -> Option<Bar> {
        let viewport = self.handle.size().get(runtime);
        let content = self.handle.content_size().get(runtime);
        let along = |size: Size, axis: Axis| match axis {
            Axis::Vertical => size.height,
            Axis::Horizontal => size.width,
        };
        let other = match axis {
            Axis::Vertical => Axis::Horizontal,
            Axis::Horizontal => Axis::Vertical,
        };
        let bar = |axis: Axis, corner: f32| Bar {
            viewport: along(viewport, axis),
            content: along(content, axis),
            track: along(viewport, axis) - 2.0 * END - corner,
        };
        let other_overflows = bar(other, 0.0).overflows();
        let bar = bar(axis, if other_overflows { CORNER } else { 0.0 });
        bar.overflows().then_some(bar)
    }

    fn offset(self, runtime: &mut Runtime, axis: Axis) -> f32 {
        let offset = self.handle.offset().get(runtime);
        match axis {
            Axis::Vertical => offset.y,
            Axis::Horizontal => offset.x,
        }
    }

    fn scroll_to(self, cx: &mut Cx, axis: Axis, along: f32) {
        let offset = self.handle.offset().get(cx);
        let next = match axis {
            Axis::Vertical => Vector::new(offset.x, along),
            Axis::Horizontal => Vector::new(along, offset.y),
        };
        self.handle.scroll_to_offset(cx, next);
    }
}

/// Builds the scrollbars of the scroll container `node` to go over it as its last child,
/// following `handle`.
pub(crate) fn mount(cx: &mut Cx, node: NodeId, handle: ScrollHandle) -> NodeId {
    let activity = Activity::new(cx);
    activity.watch(cx, node);
    let source = Source {
        handle,
        theme: use_theme(cx),
        activity,
    };
    let overlay = show(
        bind(move |runtime| {
            let any = source.bar(runtime, Axis::Vertical).is_some()
                || source.bar(runtime, Axis::Horizontal).is_some();
            any && source.activity.is_active(runtime)
        }),
        move || bars(source),
        || vstack(()),
    )
    .absolute()
    .inset(0.0)
    .pointer_events_none();
    cx.build(overlay)
}

fn bars(source: Source) -> impl View {
    vstack((
        show(
            bind(move |runtime| source.bar(runtime, Axis::Vertical).is_some()),
            move || track(source, Axis::Vertical),
            || vstack(()),
        )
        .absolute()
        .inset(0.0)
        .pointer_events_none(),
        show(
            bind(move |runtime| source.bar(runtime, Axis::Horizontal).is_some()),
            move || track(source, Axis::Horizontal),
            || vstack(()),
        )
        .absolute()
        .inset(0.0)
        .pointer_events_none(),
    ))
    .absolute()
    // The scrolled content moves under the viewport, so the bars follow it by position: a
    // visual-only translation would leave their hit area behind.
    .top(bind(move |runtime| source.handle.offset().get(runtime).y))
    .left(bind(move |runtime| source.handle.offset().get(runtime).x))
    .w(bind(move |runtime| source.handle.size().get(runtime).width))
    .h(bind(move |runtime| {
        source.handle.size().get(runtime).height
    }))
    .pointer_events_none()
    .enter(|style| style.opacity(0.0))
    .exit(|style| style.opacity(0.0))
    .transition(motion::Curve::ease_out(FADE_MILLIS))
}

fn track(source: Source, axis: Axis) -> Element<impl view::Kind> {
    let length = move |runtime: &mut Runtime| {
        source
            .bar(runtime, axis)
            .map_or(0.0, |bar| bar.track.max(0.0))
    };
    let placed = vstack(thumb(source, axis))
        .absolute()
        .pointer_events_auto()
        .transition(instant());
    let placed = match axis {
        Axis::Vertical => placed.right(EDGE).top(END).w(THICKNESS).h(bind(length)),
        Axis::Horizontal => placed.bottom(EDGE).left(END).h(THICKNESS).w(bind(length)),
    };
    placed.on_click(move |cx, event| {
        let Some(bar) = source.bar(cx, axis) else {
            return;
        };
        let press = match axis {
            Axis::Vertical => event.position.y,
            Axis::Horizontal => event.position.x,
        };
        let offset = source.offset(cx, axis);
        source.scroll_to(cx, axis, bar.after_track_press(offset, press));
    })
}

fn thumb(source: Source, axis: Axis) -> Element<impl view::Kind> {
    let length = move |runtime: &mut Runtime| {
        source
            .bar(runtime, axis)
            .map_or(0.0, |bar| bar.thumb_length())
    };
    let start = move |runtime: &mut Runtime| {
        source
            .bar(runtime, axis)
            .map_or(0.0, |bar| bar.thumb_position(source.offset(runtime, axis)))
    };
    let color = move |runtime: &mut Runtime| {
        let muted = source.theme.with(runtime, |theme| theme.text.muted);
        let dragging = source.activity.dragging.get(runtime);
        scale_alpha(
            muted,
            if dragging {
                THUMB_ALPHA_DRAGGING
            } else {
                THUMB_ALPHA
            },
        )
    };
    let grabbed_at = source.activity.grab;
    let thumb = vstack(())
        .absolute()
        .rounded(THICKNESS / 2.0)
        .bg(bind(color))
        .transition(instant());
    // Placed by layout, not by a visual translation, so the hit area is where the thumb shows.
    let thumb = match axis {
        Axis::Vertical => thumb
            .left(0.0)
            .top(bind(start))
            .w(THICKNESS)
            .h(bind(length)),
        Axis::Horizontal => thumb
            .top(0.0)
            .left(bind(start))
            .h(THICKNESS)
            .w(bind(length)),
    };
    thumb
        .on_click(|_, event| event.stop_propagation())
        .on_drag_start(move |cx, event| {
            event.stop_propagation();
            let start = source
                .bar(cx, axis)
                .map_or(0.0, |bar| bar.thumb_position(source.offset(cx, axis)));
            grabbed_at.set(cx, start);
            source.activity.dragging.set(cx, true);
        })
        .on_drag(move |cx, event| {
            event.stop_propagation();
            let Some(bar) = source.bar(cx, axis) else {
                return;
            };
            let moved = match axis {
                Axis::Vertical => event.total.y,
                Axis::Horizontal => event.total.x,
            };
            let start = grabbed_at.get(cx);
            source.scroll_to(cx, axis, bar.offset_for_position(start + moved));
        })
        .on_drag_end(move |cx, _| source.activity.dragging.set(cx, false))
}
