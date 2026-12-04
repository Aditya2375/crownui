use gesture::{OverscrollChange, OverscrollDirection, OverscrollProgress, OverscrollStep};

/// Which way a swipe navigates.
pub type SwipeDirection = OverscrollDirection;

/// What the bubble looks like right now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Shown {
    pub(super) direction: SwipeDirection,
    /// How far the bubble is in from its edge, in logical pixels; negative values hide it past
    /// the edge, and values past the container's width send it out the far side.
    pub(super) offset: f32,
    pub(super) progress: f32,
    pub(super) armed: bool,
    pub(super) available: bool,
    pub(super) visible: bool,
}

impl Shown {
    pub(super) const HIDDEN: Self = Self {
        direction: SwipeDirection::Back,
        offset: 0.0,
        progress: 0.0,
        armed: false,
        available: true,
        visible: false,
    };

    fn following(progress: OverscrollProgress) -> Self {
        Self {
            direction: progress.direction,
            offset: progress.offset,
            progress: progress.progress,
            armed: progress.armed,
            available: progress.available,
            visible: true,
        }
    }

    /// The state after `step`, given the container's `width`, and the direction to navigate in.
    pub(super) fn after(self, step: OverscrollStep, width: f32) -> (Self, Option<SwipeDirection>) {
        match step.change {
            Some(OverscrollChange::Progress(progress)) => (Self::following(progress), None),
            // The bubble leaves the way the swipe went.
            Some(OverscrollChange::Navigate(direction)) => (
                Self {
                    direction,
                    offset: width,
                    progress: 0.0,
                    visible: false,
                    ..self
                },
                Some(direction),
            ),
            Some(OverscrollChange::Cancel) => (
                Self {
                    offset: 0.0,
                    progress: 0.0,
                    armed: false,
                    visible: false,
                    ..self
                },
                None,
            ),
            None => (self, None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(change: Option<OverscrollChange>) -> OverscrollStep {
        OverscrollStep {
            consumed: change.is_some(),
            change,
        }
    }

    #[test]
    fn progress_shows_the_bubble_and_navigate_sends_it_out_the_far_side() {
        let progress = OverscrollProgress {
            direction: SwipeDirection::Forward,
            offset: 30.0,
            progress: 1.0,
            armed: true,
            available: true,
        };
        let (shown, navigate) =
            Shown::HIDDEN.after(step(Some(OverscrollChange::Progress(progress))), 400.0);
        assert!(shown.visible && shown.armed);
        assert_eq!(navigate, None);
        let (gone, navigate) = shown.after(
            step(Some(OverscrollChange::Navigate(SwipeDirection::Forward))),
            400.0,
        );
        assert_eq!(navigate, Some(SwipeDirection::Forward));
        assert_eq!((gone.offset, gone.visible), (400.0, false));
    }

    #[test]
    fn cancel_springs_back_and_an_unchanged_step_keeps_the_state() {
        let progress = OverscrollProgress {
            direction: SwipeDirection::Back,
            offset: 20.0,
            progress: 0.4,
            armed: false,
            available: true,
        };
        let (shown, _) =
            Shown::HIDDEN.after(step(Some(OverscrollChange::Progress(progress))), 400.0);
        let (back, navigate) = shown.after(step(Some(OverscrollChange::Cancel)), 400.0);
        assert_eq!((back.offset, back.visible, navigate), (0.0, false, None));
        assert_eq!(back.after(step(None), 400.0), (back, None));
    }
}
