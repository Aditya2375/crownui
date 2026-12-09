use std::time::Duration;

use geometry::{Point, Vector};
use input::{AxisSource, Modifiers, WheelDelta, WheelEvent};
use sctk::{
    reexports::client::protocol::wl_pointer::AxisSource as WlAxisSource, seat::pointer::AxisScroll,
};

const STEPS_PER_LINE: f32 = 120.0;

/// The input-level source for what the compositor reported.
pub(super) fn axis_source(source: WlAxisSource) -> AxisSource {
    match source {
        WlAxisSource::Finger => AxisSource::Finger,
        WlAxisSource::Continuous => AxisSource::Continuous,
        _ => AxisSource::Wheel,
    }
}

fn wheel_delta(horizontal: &AxisScroll, vertical: &AxisScroll) -> WheelDelta {
    if horizontal.value120 != 0 || vertical.value120 != 0 {
        WheelDelta::Lines(Vector::new(
            horizontal.value120 as f32 / STEPS_PER_LINE,
            vertical.value120 as f32 / STEPS_PER_LINE,
        ))
    } else if horizontal.discrete != 0 || vertical.discrete != 0 {
        WheelDelta::Lines(Vector::new(
            horizontal.discrete as f32,
            vertical.discrete as f32,
        ))
    } else {
        WheelDelta::Pixels(Vector::new(
            horizontal.absolute as f32,
            vertical.absolute as f32,
        ))
    }
}

/// The wheel event for one compositor axis event, or `None` when it carries nothing (the
/// source announcement that comes ahead of the scroll itself).
pub(super) fn wheel_event(
    horizontal: &AxisScroll,
    vertical: &AxisScroll,
    source: AxisSource,
    position: Point,
    modifiers: Modifiers,
    timestamp: Duration,
) -> Option<WheelEvent> {
    let stop = horizontal.stop || vertical.stop;
    let delta = wheel_delta(horizontal, vertical);
    let empty = match delta {
        WheelDelta::Pixels(vector) | WheelDelta::Lines(vector) => vector == Vector::ZERO,
    };
    if empty && !stop {
        return None;
    }
    Some(WheelEvent {
        delta: if stop {
            WheelDelta::Pixels(Vector::ZERO)
        } else {
            delta
        },
        position,
        modifiers,
        source,
        stop,
        timestamp,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scroll(absolute: f64, value120: i32, stop: bool) -> AxisScroll {
        AxisScroll {
            absolute,
            value120,
            stop,
            ..AxisScroll::default()
        }
    }

    fn event(
        horizontal: AxisScroll,
        vertical: AxisScroll,
        source: AxisSource,
    ) -> Option<WheelEvent> {
        wheel_event(
            &horizontal,
            &vertical,
            source,
            Point::ZERO,
            Modifiers::NONE,
            Duration::from_millis(7),
        )
    }

    #[test]
    fn wayland_sources_map_to_input_sources() {
        assert_eq!(axis_source(WlAxisSource::Finger), AxisSource::Finger);
        assert_eq!(
            axis_source(WlAxisSource::Continuous),
            AxisSource::Continuous
        );
        assert_eq!(axis_source(WlAxisSource::Wheel), AxisSource::Wheel);
        assert_eq!(axis_source(WlAxisSource::WheelTilt), AxisSource::Wheel);
    }

    #[test]
    fn a_notch_is_one_line() {
        let wheel = event(
            AxisScroll::default(),
            scroll(0.0, 120, false),
            AxisSource::Wheel,
        )
        .unwrap();
        assert_eq!(wheel.delta, WheelDelta::Lines(Vector::new(0.0, 1.0)));
        assert_eq!(wheel.source, AxisSource::Wheel);
        assert!(!wheel.stop);
        assert_eq!(wheel.timestamp, Duration::from_millis(7));
    }

    #[test]
    fn deprecated_discrete_steps_are_lines_too() {
        let discrete = AxisScroll {
            discrete: -2,
            ..AxisScroll::default()
        };
        let wheel = event(AxisScroll::default(), discrete, AxisSource::Wheel).unwrap();
        assert_eq!(wheel.delta, WheelDelta::Lines(Vector::new(0.0, -2.0)));
    }

    #[test]
    fn finger_scrolling_is_pixels_with_its_source() {
        let wheel = event(
            scroll(12.5, 0, false),
            scroll(-3.0, 0, false),
            AxisSource::Finger,
        )
        .unwrap();
        assert_eq!(wheel.delta, WheelDelta::Pixels(Vector::new(12.5, -3.0)));
        assert_eq!(wheel.source, AxisSource::Finger);
    }

    #[test]
    fn a_stop_is_an_empty_event_that_says_so() {
        let wheel = event(
            AxisScroll::default(),
            scroll(0.0, 0, true),
            AxisSource::Finger,
        )
        .unwrap();
        assert!(wheel.stop);
        assert_eq!(wheel.delta, WheelDelta::Pixels(Vector::ZERO));
    }

    #[test]
    fn the_source_announcement_alone_is_not_a_scroll() {
        assert_eq!(
            event(
                AxisScroll::default(),
                AxisScroll::default(),
                AxisSource::Finger
            ),
            None
        );
    }
}
