use input::{AxisSource, WheelDelta, WheelEvent};

/// How far the fingers must travel along the first part of a swipe before the gesture decides
/// whether it is horizontal.
pub const OVERSCROLL_LOCK_DISTANCE: f32 = 10.0;
/// A swipe is horizontal when its first `OVERSCROLL_LOCK_DISTANCE` pixels are at least this many
/// times longer across than down.
pub const OVERSCROLL_AXIS_RATIO: f32 = 2.0;
/// The swipe distance, in logical pixels, past which letting go navigates.
pub const OVERSCROLL_THRESHOLD: f32 = 100.0;
/// The furthest a bubble following the swipe travels, however far the fingers go.
pub const OVERSCROLL_MAX_OFFSET: f32 = 72.0;
/// The swipe distance over which the resistance builds: the offset reaches 63% of its maximum
/// after this much travel.
pub const OVERSCROLL_RESISTANCE: f32 = 80.0;
/// How much of the offset a swipe keeps when there is nowhere to navigate to.
pub const OVERSCROLL_DEAD_END_FACTOR: f32 = 0.4;

/// Which way a swipe navigates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverscrollDirection {
    /// Scrolling past the start: the history's previous entry.
    Back,
    /// Scrolling past the end: the history's next entry.
    Forward,
}

/// Where a swipe stands, for drawing it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverscrollProgress {
    /// The way the swipe goes.
    pub direction: OverscrollDirection,
    /// How far in from the edge the indicator sits, with resistance applied, in logical pixels.
    pub offset: f32,
    /// How far the swipe is toward committing, from 0 to 1.
    pub progress: f32,
    /// Whether letting go now navigates.
    pub armed: bool,
    /// Whether there is an entry to navigate to; a swipe with none never arms.
    pub available: bool,
}

/// What a wheel event changed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OverscrollChange {
    /// The swipe moved.
    Progress(OverscrollProgress),
    /// The fingers lifted past the threshold: navigate.
    Navigate(OverscrollDirection),
    /// The fingers lifted before the threshold, or the swipe cannot navigate: spring back.
    Cancel,
}

/// The result of feeding a wheel event to [`OverscrollNavigation`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverscrollStep {
    /// The swipe has taken the event: do not scroll with it.
    pub consumed: bool,
    /// What changed for the indicator, if anything.
    pub change: Option<OverscrollChange>,
}

impl OverscrollStep {
    const IGNORED: Self = Self {
        consumed: false,
        change: None,
    };
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
    Idle,
    /// Fingers are down and have not moved far enough to tell what the swipe is.
    Deciding {
        across: f32,
        down: f32,
    },
    /// The swipe is vertical, or diagonal: it belongs to scrolling until the fingers lift.
    Declined,
    Tracking {
        direction: OverscrollDirection,
        distance: f32,
        available: bool,
    },
}

/// Tunables of [`OverscrollNavigation`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverscrollConfig {
    /// See [`OVERSCROLL_LOCK_DISTANCE`].
    pub lock_distance: f32,
    /// See [`OVERSCROLL_AXIS_RATIO`].
    pub axis_ratio: f32,
    /// See [`OVERSCROLL_THRESHOLD`].
    pub threshold: f32,
    /// See [`OVERSCROLL_MAX_OFFSET`].
    pub max_offset: f32,
    /// See [`OVERSCROLL_RESISTANCE`].
    pub resistance: f32,
    /// See [`OVERSCROLL_DEAD_END_FACTOR`].
    pub dead_end_factor: f32,
}

impl Default for OverscrollConfig {
    fn default() -> Self {
        Self {
            lock_distance: OVERSCROLL_LOCK_DISTANCE,
            axis_ratio: OVERSCROLL_AXIS_RATIO,
            threshold: OVERSCROLL_THRESHOLD,
            max_offset: OVERSCROLL_MAX_OFFSET,
            resistance: OVERSCROLL_RESISTANCE,
            dead_end_factor: OVERSCROLL_DEAD_END_FACTOR,
        }
    }
}

/// Recognizes a two-finger horizontal swipe on a touchpad as "back" or "forward", like a browser.
///
/// Feed it every [`WheelEvent`] over the area with [`wheel`](Self::wheel). Only finger scrolling
/// takes part: a notched wheel or a continuous scroll never starts it. The first
/// [`lock_distance`](OverscrollConfig::lock_distance) pixels of a swipe decide it: mostly horizontal
/// ones are taken over, anything else is left to scrolling until the fingers lift. The compositor
/// ends a finger scroll with a `stop` event; when none comes (it can be lost), call
/// [`release`](Self::release) after a short silence.
///
/// Scrolling toward the start (negative `x`) goes back and scrolling toward the end goes forward,
/// the same as a page that is scrolled past its left or right edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverscrollNavigation {
    config: OverscrollConfig,
    state: State,
}

impl Default for OverscrollNavigation {
    fn default() -> Self {
        Self::new(OverscrollConfig::default())
    }
}

impl OverscrollNavigation {
    /// An idle recognizer.
    pub const fn new(config: OverscrollConfig) -> Self {
        Self {
            config,
            state: State::Idle,
        }
    }

    /// Whether the swipe has taken over the scrolling.
    pub fn is_tracking(&self) -> bool {
        matches!(self.state, State::Tracking { .. })
    }

    /// Whether a finger scroll is under way, whatever it turned out to be.
    pub fn is_active(&self) -> bool {
        self.state != State::Idle
    }

    /// Feeds one wheel event. `can_back` and `can_forward` say whether there is an entry to go to;
    /// a swipe toward a missing one still follows the fingers, with more resistance, and never
    /// navigates.
    pub fn wheel(
        &mut self,
        event: &WheelEvent,
        can_back: bool,
        can_forward: bool,
    ) -> OverscrollStep {
        if event.source != AxisSource::Finger {
            return OverscrollStep::IGNORED;
        }
        if event.stop {
            return self.release();
        }
        let WheelDelta::Pixels(delta) = event.delta else {
            return OverscrollStep::IGNORED;
        };
        match self.state {
            State::Idle => {
                self.state = State::Deciding {
                    across: 0.0,
                    down: 0.0,
                };
                self.wheel(event, can_back, can_forward)
            }
            State::Deciding { across, down } => {
                let across = across + delta.x;
                let down = down + delta.y;
                if across.abs().max(down.abs()) < self.config.lock_distance {
                    self.state = State::Deciding { across, down };
                    return OverscrollStep::IGNORED;
                }
                if across.abs() <= self.config.axis_ratio * down.abs() {
                    self.state = State::Declined;
                    return OverscrollStep::IGNORED;
                }
                let direction = direction_of(across);
                self.track(direction, across.abs(), can_back, can_forward)
            }
            State::Declined => OverscrollStep::IGNORED,
            State::Tracking {
                direction,
                distance,
                ..
            } => {
                let along = match direction {
                    OverscrollDirection::Back => -delta.x,
                    OverscrollDirection::Forward => delta.x,
                };
                self.track(
                    direction,
                    (distance + along).max(0.0),
                    can_back,
                    can_forward,
                )
            }
        }
    }

    /// The fingers lifted, or went quiet for long enough to count as lifted.
    pub fn release(&mut self) -> OverscrollStep {
        let state = std::mem::replace(&mut self.state, State::Idle);
        let State::Tracking {
            direction,
            distance,
            available,
        } = state
        else {
            return OverscrollStep::IGNORED;
        };
        let commits = available && distance >= self.config.threshold;
        OverscrollStep {
            consumed: true,
            change: Some(if commits {
                OverscrollChange::Navigate(direction)
            } else {
                OverscrollChange::Cancel
            }),
        }
    }

    fn track(
        &mut self,
        direction: OverscrollDirection,
        distance: f32,
        can_back: bool,
        can_forward: bool,
    ) -> OverscrollStep {
        let available = match direction {
            OverscrollDirection::Back => can_back,
            OverscrollDirection::Forward => can_forward,
        };
        self.state = State::Tracking {
            direction,
            distance,
            available,
        };
        let config = self.config;
        let reach = if available {
            config.max_offset
        } else {
            config.max_offset * config.dead_end_factor
        };
        OverscrollStep {
            consumed: true,
            change: Some(OverscrollChange::Progress(OverscrollProgress {
                direction,
                offset: reach * (1.0 - (-distance / config.resistance).exp()),
                progress: (distance / config.threshold).clamp(0.0, 1.0),
                armed: available && distance >= config.threshold,
                available,
            })),
        }
    }
}

fn direction_of(across: f32) -> OverscrollDirection {
    if across < 0.0 {
        OverscrollDirection::Back
    } else {
        OverscrollDirection::Forward
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use geometry::{Point, Vector};
    use input::Modifiers;

    use super::*;

    fn event(source: AxisSource, x: f32, y: f32, stop: bool) -> WheelEvent {
        WheelEvent {
            delta: WheelDelta::Pixels(Vector::new(x, y)),
            position: Point::ZERO,
            modifiers: Modifiers::default(),
            source,
            stop,
            timestamp: Duration::ZERO,
        }
    }

    fn finger(x: f32, y: f32) -> WheelEvent {
        event(AxisSource::Finger, x, y, false)
    }

    fn lift() -> WheelEvent {
        event(AxisSource::Finger, 0.0, 0.0, true)
    }

    fn progress(step: OverscrollStep) -> OverscrollProgress {
        match step.change {
            Some(OverscrollChange::Progress(progress)) => progress,
            other => panic!("expected progress, got {other:?}"),
        }
    }

    fn swipe(nav: &mut OverscrollNavigation, x: f32, steps: u32) -> OverscrollStep {
        let mut last = OverscrollStep::IGNORED;
        for _ in 0..steps {
            last = nav.wheel(&finger(x, 0.5), true, true);
        }
        last
    }

    #[test]
    fn a_horizontal_swipe_is_taken_over_once_it_has_moved_ten_pixels() {
        let mut nav = OverscrollNavigation::default();
        let early = nav.wheel(&finger(-4.0, 0.0), true, true);
        assert_eq!(early, OverscrollStep::IGNORED);
        let step = nav.wheel(&finger(-8.0, 0.0), true, true);
        assert!(step.consumed);
        let shown = progress(step);
        assert_eq!(shown.direction, OverscrollDirection::Back);
        assert!(shown.offset > 0.0 && shown.progress > 0.0 && !shown.armed);
        assert!(nav.is_tracking());
    }

    #[test]
    fn the_direction_follows_the_sign_of_the_scroll() {
        let mut nav = OverscrollNavigation::default();
        let back = progress(swipe(&mut nav, -12.0, 1));
        assert_eq!(back.direction, OverscrollDirection::Back);
        nav.release();
        let forward = progress(swipe(&mut nav, 12.0, 1));
        assert_eq!(forward.direction, OverscrollDirection::Forward);
    }

    #[test]
    fn lifting_past_the_threshold_navigates() {
        let mut nav = OverscrollNavigation::default();
        let shown = progress(swipe(&mut nav, -12.0, 9));
        assert!(shown.armed);
        assert_eq!(shown.progress, 1.0);
        let end = nav.wheel(&lift(), true, true);
        assert!(end.consumed);
        assert_eq!(
            end.change,
            Some(OverscrollChange::Navigate(OverscrollDirection::Back))
        );
        assert!(!nav.is_active());
    }

    #[test]
    fn lifting_before_the_threshold_cancels() {
        let mut nav = OverscrollNavigation::default();
        swipe(&mut nav, 12.0, 5);
        let end = nav.wheel(&lift(), true, true);
        assert_eq!(end.change, Some(OverscrollChange::Cancel));
    }

    #[test]
    fn moving_back_toward_the_start_reduces_the_distance() {
        let mut nav = OverscrollNavigation::default();
        swipe(&mut nav, -12.0, 9);
        let shown = progress(nav.wheel(&finger(60.0, 0.0), true, true));
        assert!(!shown.armed, "{shown:?}");
        assert_eq!(nav.release().change, Some(OverscrollChange::Cancel));
    }

    #[test]
    fn the_offset_resists_and_never_passes_its_maximum() {
        let mut nav = OverscrollNavigation::default();
        let near = progress(swipe(&mut nav, -12.0, 2));
        let far = progress(swipe(&mut nav, -12.0, 30));
        assert!(far.offset > near.offset);
        assert!(far.offset <= OVERSCROLL_MAX_OFFSET);
        assert!(near.offset < near.progress * OVERSCROLL_MAX_OFFSET * 1.2 + 1.0);
    }

    #[test]
    fn vertical_and_diagonal_swipes_stay_with_scrolling() {
        let mut nav = OverscrollNavigation::default();
        for (x, y) in [(1.0, 14.0), (8.0, 8.0)] {
            let step = nav.wheel(&finger(x, y), true, true);
            assert_eq!(step, OverscrollStep::IGNORED);
            // Even a long horizontal run afterwards does not take the swipe over.
            for _ in 0..20 {
                assert_eq!(
                    nav.wheel(&finger(-20.0, 0.0), true, true),
                    OverscrollStep::IGNORED
                );
            }
            assert_eq!(nav.wheel(&lift(), true, true), OverscrollStep::IGNORED);
            assert!(!nav.is_active());
        }
    }

    #[test]
    fn a_swipe_toward_a_missing_entry_resists_more_and_never_commits() {
        let mut dead = OverscrollNavigation::default();
        let mut live = OverscrollNavigation::default();
        let mut last_dead = OverscrollStep::IGNORED;
        let mut last_live = OverscrollStep::IGNORED;
        for _ in 0..12 {
            last_dead = dead.wheel(&finger(-12.0, 0.0), false, true);
            last_live = live.wheel(&finger(-12.0, 0.0), true, true);
        }
        let dead_shown = progress(last_dead);
        assert!(!dead_shown.available && !dead_shown.armed);
        assert!(dead_shown.offset < progress(last_live).offset);
        assert_eq!(dead.release().change, Some(OverscrollChange::Cancel));
    }

    #[test]
    fn only_finger_scrolling_takes_part() {
        let mut nav = OverscrollNavigation::default();
        for source in [AxisSource::Wheel, AxisSource::Continuous] {
            for _ in 0..20 {
                assert_eq!(
                    nav.wheel(&event(source, -30.0, 0.0, false), true, true),
                    OverscrollStep::IGNORED
                );
            }
            assert!(!nav.is_active());
        }
        let lines = WheelEvent {
            delta: WheelDelta::Lines(Vector::new(-3.0, 0.0)),
            ..finger(0.0, 0.0)
        };
        assert_eq!(nav.wheel(&lines, true, true), OverscrollStep::IGNORED);
    }

    #[test]
    fn a_lost_stop_is_covered_by_release_and_a_second_release_is_idle() {
        let mut nav = OverscrollNavigation::default();
        swipe(&mut nav, -12.0, 9);
        assert_eq!(
            nav.release().change,
            Some(OverscrollChange::Navigate(OverscrollDirection::Back))
        );
        assert_eq!(nav.release(), OverscrollStep::IGNORED);
    }

    #[test]
    fn a_stop_before_the_swipe_was_decided_is_ignored() {
        let mut nav = OverscrollNavigation::default();
        nav.wheel(&finger(-3.0, 0.0), true, true);
        assert_eq!(nav.wheel(&lift(), true, true), OverscrollStep::IGNORED);
        assert!(!nav.is_active());
    }

    #[test]
    fn a_new_swipe_starts_fresh_after_a_cancelled_one() {
        let mut nav = OverscrollNavigation::default();
        swipe(&mut nav, -12.0, 2);
        nav.wheel(&lift(), true, true);
        let shown = progress(swipe(&mut nav, 12.0, 1));
        assert_eq!(shown.direction, OverscrollDirection::Forward);
        assert!(shown.progress < 0.2);
    }
}
