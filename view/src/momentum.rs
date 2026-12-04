use std::time::Duration;

use geometry::{Point, Vector};
use gesture::VelocityTracker;

use crate::NodeId;

/// A finger scroll that stops moving for this long has come to rest, whatever the fingers did
/// before: lifting them then does not fling.
const REST: Duration = Duration::from_millis(80);
/// Slower than this (logical pixels per second), a lift does not fling.
const MIN_FLING_SPEED: f32 = 120.0;
/// Faster than this the fling is clamped, so one noisy sample cannot launch the page.
const MAX_FLING_SPEED: f32 = 12_000.0;
/// Time constant of the exponential slow-down.
const FRICTION: f32 = 0.35;
/// A fling slower than this has finished.
const STOP_SPEED: f32 = 24.0;
/// The longest step one frame advances, so a stalled frame does not jump.
const MAX_STEP: Duration = Duration::from_millis(50);

/// A decaying scroll that carries on after the fingers lifted.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Fling {
    node: NodeId,
    velocity: Vector,
    last_frame: Option<Duration>,
}

/// Follows finger scrolling on a touchpad: measures its speed while it lasts and turns the lift
/// into a fling that later frames play out.
#[derive(Debug, Default)]
pub(crate) struct Momentum {
    tracker: VelocityTracker,
    travelled: Vector,
    last_sample: Option<Duration>,
    fling: Option<Fling>,
}

impl Momentum {
    /// Whether a fling is still moving, so the next frame must be run.
    pub(crate) fn is_flinging(&self) -> bool {
        self.fling.is_some()
    }

    /// Stops the fling and forgets the gesture: anything else the user does takes over.
    pub(crate) fn cancel(&mut self) {
        self.fling = None;
        self.forget_gesture();
    }

    fn forget_gesture(&mut self) {
        self.tracker.reset();
        self.travelled = Vector::ZERO;
        self.last_sample = None;
    }

    /// Records that the fingers moved the content by `delta` at `timestamp`.
    pub(crate) fn track(&mut self, timestamp: Duration, delta: Vector) {
        if self
            .last_sample
            .is_some_and(|last| timestamp.saturating_sub(last) > REST)
        {
            self.forget_gesture();
        }
        self.travelled = self.travelled + delta;
        self.last_sample = Some(timestamp);
        self.tracker
            .add_sample(timestamp, Point::new(self.travelled.x, self.travelled.y));
    }

    /// The fingers lifted at `timestamp` over the scroll container `node`: starts a fling if
    /// they were still moving fast enough, and reports whether it did.
    pub(crate) fn release(&mut self, node: NodeId, timestamp: Duration) -> bool {
        let resting = self
            .last_sample
            .is_none_or(|last| timestamp.saturating_sub(last) > REST);
        let velocity = if resting {
            Vector::ZERO
        } else {
            self.tracker.velocity()
        };
        self.forget_gesture();
        let speed = velocity.length();
        if speed < MIN_FLING_SPEED {
            self.fling = None;
            return false;
        }
        let velocity = velocity * (speed.min(MAX_FLING_SPEED) / speed);
        self.fling = Some(Fling {
            node,
            velocity,
            last_frame: None,
        });
        true
    }

    /// Advances the fling to the frame at `now`: the container to scroll and by how much, or
    /// `None` when there is nothing to move this frame.
    pub(crate) fn step(&mut self, now: Duration) -> Option<(NodeId, Vector)> {
        let fling = self.fling.as_mut()?;
        let last = fling.last_frame.replace(now)?;
        let elapsed = now.saturating_sub(last).min(MAX_STEP).as_secs_f32();
        let delta = fling.velocity * elapsed;
        fling.velocity = fling.velocity * (-elapsed / FRICTION).exp();
        let node = fling.node;
        if fling.velocity.length() < STOP_SPEED {
            self.fling = None;
        }
        Some((node, delta))
    }

    /// Ends the fling, e.g. when the content hit its edge.
    pub(crate) fn stop_fling(&mut self) {
        self.fling = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    fn node() -> NodeId {
        NodeId::default()
    }

    fn swipe(momentum: &mut Momentum, speed: f32) {
        for tick in 0..8u64 {
            momentum.track(ms(tick * 10), Vector::new(0.0, speed * 0.01));
        }
    }

    #[test]
    fn a_fast_lift_starts_a_fling_at_the_measured_speed() {
        let mut momentum = Momentum::default();
        swipe(&mut momentum, 1000.0);
        assert!(momentum.release(node(), ms(75)));
        assert!(momentum.is_flinging());
        assert_eq!(
            momentum.step(ms(100)),
            None,
            "the first frame only starts the clock"
        );
        let (target, delta) = momentum.step(ms(116)).unwrap();
        assert_eq!(target, node());
        assert!((delta.y - 16.0).abs() < 1.0, "{delta:?}");
        assert_eq!(delta.x, 0.0);
    }

    #[test]
    fn a_slow_lift_does_not_fling() {
        let mut momentum = Momentum::default();
        swipe(&mut momentum, 50.0);
        assert!(!momentum.release(node(), ms(75)));
        assert!(!momentum.is_flinging());
    }

    #[test]
    fn fingers_that_rested_before_lifting_do_not_fling() {
        let mut momentum = Momentum::default();
        swipe(&mut momentum, 1000.0);
        assert!(!momentum.release(node(), ms(300)));
    }

    #[test]
    fn a_lift_with_no_scrolling_does_not_fling() {
        let mut momentum = Momentum::default();
        assert!(!momentum.release(node(), ms(10)));
    }

    #[test]
    fn the_fling_slows_down_and_ends() {
        let mut momentum = Momentum::default();
        swipe(&mut momentum, 1000.0);
        momentum.release(node(), ms(75));
        momentum.step(ms(0));
        let mut previous = f32::MAX;
        let mut total = 0.0;
        let mut now = 0;
        while momentum.is_flinging() {
            now += 16;
            let (_, delta) = momentum.step(ms(now)).unwrap();
            assert!(delta.y <= previous, "{delta:?} after {previous}");
            previous = delta.y;
            total += delta.y;
            assert!(now < 10_000, "the fling never ended");
        }
        assert!(total > 200.0 && total < 600.0, "travelled {total}");
    }

    #[test]
    fn cancelling_stops_the_fling_and_forgets_the_gesture() {
        let mut momentum = Momentum::default();
        swipe(&mut momentum, 1000.0);
        momentum.release(node(), ms(75));
        momentum.cancel();
        assert!(!momentum.is_flinging());
        assert_eq!(momentum.step(ms(200)), None);
        assert!(!momentum.release(node(), ms(210)));
    }

    #[test]
    fn a_pause_between_scrolls_starts_a_fresh_measurement() {
        let mut momentum = Momentum::default();
        swipe(&mut momentum, 1000.0);
        momentum.track(ms(500), Vector::new(0.0, 0.1));
        assert!(!momentum.release(node(), ms(510)));
    }

    #[test]
    fn a_huge_speed_is_clamped() {
        let mut momentum = Momentum::default();
        swipe(&mut momentum, 100_000.0);
        assert!(momentum.release(node(), ms(75)));
        momentum.step(ms(0));
        let (_, delta) = momentum.step(ms(10)).unwrap();
        assert!(delta.y <= MAX_FLING_SPEED * 0.01 + 0.5, "{delta:?}");
    }

    #[test]
    fn stopping_the_fling_ends_it() {
        let mut momentum = Momentum::default();
        swipe(&mut momentum, 1000.0);
        momentum.release(node(), ms(75));
        momentum.stop_fling();
        assert!(!momentum.is_flinging());
    }
}
