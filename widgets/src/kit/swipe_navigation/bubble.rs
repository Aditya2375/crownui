use geometry::{Color, Size, WHITE};
use reactive::Signal;
use semantics::Role;
use view::{Element, Semantic, Styled, bind};

use super::state::{Shown, SwipeDirection};
use crate::{
    kit::{Theme, icon::tinted_icon, icons},
    stack::{StackKind, vstack},
    svg::SvgKind,
    util::spring,
};

/// The bubble's diameter.
pub(super) const SIZE: f32 = 44.0;
const ICON_SIZE: f32 = 20.0;
const ICON_INSET: f32 = (SIZE - ICON_SIZE) / 2.0;
/// The opacity of a bubble that has nowhere to go.
const DEAD_END_OPACITY: f32 = 0.5;

fn icon_color(
    theme: Signal<Theme>,
    shown: Signal<Shown>,
) -> impl Fn(&mut reactive::Runtime) -> Color {
    move |runtime| {
        if shown.get(runtime).armed {
            WHITE
        } else {
            theme.with(runtime, |theme| theme.text.icon)
        }
    }
}

fn arrow(
    body: &'static str,
    direction: SwipeDirection,
    theme: Signal<Theme>,
    shown: Signal<Shown>,
) -> Element<SvgKind> {
    tinted_icon(body, 2.0, bind(icon_color(theme, shown)))
        .size(ICON_SIZE)
        // Decoration: the swipe has no accessible name of its own, so the icons stay out of the
        // semantics tree.
        .role(Role::Group)
        .absolute()
        .top(ICON_INSET)
        .left(ICON_INSET)
        .opacity(bind(move |runtime| {
            if shown.get(runtime).direction == direction {
                1.0
            } else {
                0.0
            }
        }))
}

/// The round arrow that follows the swipe: in from the left edge for back, from the right for
/// forward, vertically centered. It is never a hit target.
pub(super) fn bubble(
    theme: Signal<Theme>,
    shown: Signal<Shown>,
    container: Signal<Size>,
) -> Element<StackKind<(Element<SvgKind>, Element<SvgKind>)>> {
    vstack((
        arrow(icons::ARROW_LEFT, SwipeDirection::Back, theme, shown),
        arrow(icons::ARROW_RIGHT, SwipeDirection::Forward, theme, shown),
    ))
    .absolute()
    .size(SIZE)
    .rounded(SIZE / 2.0)
    .top(bind(move |runtime| {
        (container.get(runtime).height - SIZE) / 2.0
    }))
    .left(bind(move |runtime| {
        let shown = shown.get(runtime);
        match shown.direction {
            SwipeDirection::Back => shown.offset - SIZE,
            SwipeDirection::Forward => container.get(runtime).width - shown.offset,
        }
    }))
    .bg(bind(move |runtime| {
        if shown.get(runtime).armed {
            theme.with(runtime, |theme| theme.accent.start)
        } else {
            theme.with(runtime, |theme| theme.control.track)
        }
    }))
    .opacity(bind(move |runtime| {
        let shown = shown.get(runtime);
        let fade = if shown.visible {
            shown.progress.max(0.25)
        } else {
            0.0
        };
        if shown.available {
            fade
        } else {
            fade * DEAD_END_OPACITY
        }
    }))
    .pointer_events_none()
    .transition(spring::smooth())
}
