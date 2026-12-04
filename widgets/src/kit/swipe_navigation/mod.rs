mod bubble;
mod kind;
mod state;

pub use kind::SwipeNavigationKind;
pub use state::SwipeDirection;

use view::{Cx, Element, IntoProp, View};

/// Wraps `content` so a two-finger horizontal swipe over it goes back or forward, like a browser.
///
/// A round arrow bubble follows the swipe in from the matching edge, resisting more the further it
/// goes, and fills with the accent color once letting go would navigate. Letting go past that
/// point calls `on_navigate`; letting go before it springs the bubble back. A swipe toward a
/// direction with no history (`can_back` / `can_forward` false) still moves the bubble, dimmed and
/// with more resistance, and never navigates. Vertical and diagonal swipes keep scrolling the
/// content, and a notched wheel never starts the gesture.
///
/// `on_navigate` must be `Copy`, like the click handlers that only capture signals.
pub fn swipe_navigation<V: View>(
    content: V,
    can_back: impl IntoProp<bool>,
    can_forward: impl IntoProp<bool>,
    on_navigate: impl Fn(&mut Cx, SwipeDirection) + Copy + 'static,
) -> Element<SwipeNavigationKind<V, impl Fn(&mut Cx, SwipeDirection) + Copy + 'static>> {
    Element::new(SwipeNavigationKind {
        content,
        can_back: can_back.into_prop(),
        can_forward: can_forward.into_prop(),
        on_navigate,
    })
}
