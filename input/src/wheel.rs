use std::time::Duration;

use geometry::{Point, Vector};

use crate::{AxisSource, Modifiers};

/// Scroll amount; positive `y` scrolls content down, positive `x` right.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum WheelDelta {
    /// Precise scrolling in logical pixels (touchpads).
    Pixels(Vector),
    /// Notched wheels, in lines.
    Lines(Vector),
}

/// A wheel or touchpad scroll, like the DOM's `WheelEvent`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct WheelEvent {
    /// How far to scroll.
    pub delta: WheelDelta,
    /// Pointer position in logical pixels.
    pub position: Point,
    /// Modifiers held at the time.
    pub modifiers: Modifiers,
    /// What produced the scroll.
    pub source: AxisSource,
    /// The scroll ended, e.g. the fingers left the touchpad. Such an event has a zero `delta`.
    pub stop: bool,
    /// Monotonic time of the event; only differences between events mean anything.
    pub timestamp: Duration,
}

impl WheelDelta {
    /// The delta in logical pixels, given the height of one line.
    pub fn to_pixels(self, line_height: f32) -> Vector {
        match self {
            Self::Pixels(pixels) => pixels,
            Self::Lines(lines) => lines * line_height,
        }
    }
}
