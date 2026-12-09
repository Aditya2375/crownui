/// What produced a scroll, like Wayland's `wl_pointer.axis_source`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum AxisSource {
    /// A notched mouse wheel (or a tilt wheel).
    #[default]
    Wheel,
    /// Fingers on a touchpad. The compositor ends the gesture with a [`WheelEvent`] whose
    /// `stop` is set, and a fling may follow it.
    ///
    /// [`WheelEvent`]: crate::WheelEvent
    Finger,
    /// Continuous motion with no end marker, e.g. a trackpoint with a scroll button.
    Continuous,
}
