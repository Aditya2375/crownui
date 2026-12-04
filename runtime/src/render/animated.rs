use std::time::Duration;

use geometry::{Color, CornerRadii, TRANSPARENT, Vector};
use motion::{
    Animatable, Animation, PIXEL_SETTLE_DISPLACEMENT, PIXEL_SETTLE_VELOCITY, Transaction,
    UNITLESS_SETTLE_DISPLACEMENT, UNITLESS_SETTLE_VELOCITY,
};
use view::{Shadow, Visual};

/// A value that jumps or animates toward targets, retargeting smoothly. The animation is boxed:
/// most values rest, and a resting one stays the size of its value.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Animated<T: Animatable> {
    current: T,
    animation: Option<Box<Animation<T>>>,
}

impl<T: Animatable> Animated<T> {
    pub(crate) fn new(value: T) -> Self {
        Self {
            current: value,
            animation: None,
        }
    }

    pub(crate) fn current(&self) -> T {
        self.current
    }

    pub(crate) fn target(&self) -> T {
        self.animation
            .as_deref()
            .map_or(self.current, Animation::target)
    }

    pub(crate) fn set(&mut self, target: T, transaction: Option<Transaction>, now: Duration) {
        match transaction {
            None => {
                self.current = target;
                self.animation = None;
            }
            Some(transaction) if target != self.target() => match &mut self.animation {
                Some(running) => **running = running.retarget(now, target, transaction.curve),
                None => {
                    self.animation = Some(Box::new(Animation::new(
                        self.current,
                        target,
                        self.current.sub(self.current),
                        now,
                        transaction.curve,
                    )));
                }
            },
            Some(_) => {}
        }
    }

    /// Advances to `now`; returns whether the value is still moving.
    pub(crate) fn tick(&mut self, now: Duration) -> bool {
        let Some(animation) = &self.animation else {
            return false;
        };
        let sample = animation.sample(now);
        self.current = sample.value;
        if sample.finished {
            self.animation = None;
        }
        !sample.finished
    }

    pub(crate) fn is_animating(&self) -> bool {
        self.animation.is_some()
    }
}

/// Every animatable number of a [`Visual`], flattened so one spring moves them together.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct VisualValues {
    pub(crate) background: Color,
    pub(crate) border_width: f32,
    pub(crate) border_color: Color,
    pub(crate) ring_width: f32,
    pub(crate) ring_color: Color,
    pub(crate) radii: CornerRadii,
    pub(crate) shadow_color: Color,
    pub(crate) shadow_blur: f32,
    pub(crate) shadow_offset: Vector,
    pub(crate) opacity: f32,
    pub(crate) translate: Vector,
    pub(crate) scale: Vector,
    pub(crate) rotate: f32,
    pub(crate) rotate_x: f32,
    pub(crate) rotate_y: f32,
    pub(crate) backdrop_blur: f32,
    pub(crate) content_offset: Vector,
}

impl VisualValues {
    pub(crate) fn from_visual(visual: &Visual) -> Self {
        let shadow = visual
            .shadow
            .unwrap_or(Shadow::new(TRANSPARENT, 0.0, Vector::ZERO));
        let (ring_width, ring_color) = visual.ring.unwrap_or((0.0, TRANSPARENT));
        Self {
            background: visual.background.unwrap_or(TRANSPARENT),
            border_width: visual.border_width,
            border_color: visual.border_color,
            ring_width,
            ring_color,
            radii: visual.radii,
            shadow_color: shadow.color,
            shadow_blur: shadow.blur,
            shadow_offset: shadow.offset,
            opacity: visual.opacity,
            translate: visual.translate,
            scale: visual.scale,
            rotate: visual.rotate,
            rotate_x: visual.rotate_x,
            rotate_y: visual.rotate_y,
            backdrop_blur: visual.backdrop_blur,
            content_offset: visual.content_offset,
        }
    }

    /// Whether only composite values (transform, opacity, scroll) differ from `other`.
    pub(crate) fn paint_equals(&self, other: &Self) -> bool {
        self.background == other.background
            && self.border_width == other.border_width
            && self.border_color == other.border_color
            && self.ring_width == other.ring_width
            && self.ring_color == other.ring_color
            && self.radii == other.radii
            && self.shadow_color == other.shadow_color
            && self.shadow_blur == other.shadow_blur
            && self.shadow_offset == other.shadow_offset
    }
}

macro_rules! fieldwise {
    ($self:ident, $other:ident, $op:ident) => {
        Self {
            background: $self.background.$op($other.background),
            border_width: $self.border_width.$op($other.border_width),
            border_color: $self.border_color.$op($other.border_color),
            ring_width: $self.ring_width.$op($other.ring_width),
            ring_color: $self.ring_color.$op($other.ring_color),
            radii: $self.radii.$op($other.radii),
            shadow_color: $self.shadow_color.$op($other.shadow_color),
            shadow_blur: $self.shadow_blur.$op($other.shadow_blur),
            shadow_offset: $self.shadow_offset.$op($other.shadow_offset),
            opacity: $self.opacity.$op($other.opacity),
            translate: $self.translate.$op($other.translate),
            scale: $self.scale.$op($other.scale),
            rotate: $self.rotate.$op($other.rotate),
            rotate_x: $self.rotate_x.$op($other.rotate_x),
            rotate_y: $self.rotate_y.$op($other.rotate_y),
            backdrop_blur: $self.backdrop_blur.$op($other.backdrop_blur),
            content_offset: $self.content_offset.$op($other.content_offset),
        }
    };
}

impl VisualValues {
    /// The largest component measured in logical pixels.
    fn lengths(self) -> f32 {
        [
            self.border_width.abs(),
            self.ring_width.abs(),
            self.radii.magnitude(),
            self.shadow_blur.abs(),
            self.shadow_offset.magnitude(),
            self.translate.magnitude(),
            self.backdrop_blur.abs(),
            self.content_offset.magnitude(),
        ]
        .into_iter()
        .fold(0.0, f32::max)
    }

    /// The largest component without a length unit: colours, opacity, scale and angles.
    fn unitless(self) -> f32 {
        [
            self.background.magnitude(),
            self.border_color.magnitude(),
            self.ring_color.magnitude(),
            self.shadow_color.magnitude(),
            self.opacity.abs(),
            self.scale.magnitude(),
            self.rotate.abs(),
            self.rotate_x.abs(),
            self.rotate_y.abs(),
        ]
        .into_iter()
        .fold(0.0, f32::max)
    }
}

impl Animatable for VisualValues {
    fn add(self, other: Self) -> Self {
        fieldwise!(self, other, add)
    }

    fn sub(self, other: Self) -> Self {
        fieldwise!(self, other, sub)
    }

    fn scale(self, factor: f32) -> Self {
        Self {
            background: self.background.scale(factor),
            border_width: self.border_width * factor,
            border_color: self.border_color.scale(factor),
            ring_width: self.ring_width * factor,
            ring_color: self.ring_color.scale(factor),
            radii: self.radii.scale(factor),
            shadow_color: self.shadow_color.scale(factor),
            shadow_blur: self.shadow_blur * factor,
            shadow_offset: self.shadow_offset.scale(factor),
            opacity: self.opacity * factor,
            translate: self.translate.scale(factor),
            scale: self.scale.scale(factor),
            rotate: self.rotate * factor,
            rotate_x: self.rotate_x * factor,
            rotate_y: self.rotate_y * factor,
            backdrop_blur: self.backdrop_blur * factor,
            content_offset: self.content_offset.scale(factor),
        }
    }

    fn is_settled(displacement: Self, velocity: Self) -> bool {
        displacement.lengths() < PIXEL_SETTLE_DISPLACEMENT
            && velocity.lengths() < PIXEL_SETTLE_VELOCITY
            && displacement.unitless() < UNITLESS_SETTLE_DISPLACEMENT
            && velocity.unitless() < UNITLESS_SETTLE_VELOCITY
    }

    fn magnitude(self) -> f32 {
        [
            self.background.magnitude(),
            self.border_width.abs(),
            self.border_color.magnitude(),
            self.ring_width.abs(),
            self.ring_color.magnitude(),
            self.radii.magnitude(),
            self.shadow_color.magnitude(),
            self.shadow_blur.abs(),
            self.shadow_offset.magnitude(),
            self.opacity.abs(),
            self.translate.magnitude(),
            self.scale.magnitude(),
            self.rotate.abs(),
            self.rotate_x.abs(),
            self.rotate_y.abs(),
            self.backdrop_blur.abs(),
            self.content_offset.magnitude(),
        ]
        .into_iter()
        .fold(0.0, f32::max)
    }
}

#[cfg(test)]
mod tests {
    use geometry::{Point, Rect, Size};
    use motion::Spring;

    use super::*;

    #[test]
    fn retargeting_mid_flight_keeps_moving_from_the_current_value() {
        let mut value = Animated::new(0.0_f32);
        value.set(
            100.0,
            Some(Transaction::new(Spring::snappy())),
            Duration::ZERO,
        );
        value.tick(Duration::from_millis(50));
        let midway = value.current();
        value.set(
            0.0,
            Some(Transaction::new(Spring::snappy())),
            Duration::from_millis(50),
        );
        value.tick(Duration::from_millis(50));
        assert_eq!(value.current(), midway);
        assert!(value.tick(Duration::from_millis(60)));
        assert!(!value.tick(Duration::from_secs(5)));
        assert_eq!(value.current(), 0.0);
    }

    /// All-zero values: a displacement or velocity of nothing.
    fn rest_values() -> VisualValues {
        let values = VisualValues::from_visual(&Visual::default());
        values.sub(values)
    }

    #[test]
    fn a_frame_stops_once_it_is_within_half_a_pixel() {
        let from = Rect::new(Point::ZERO, Size::new(160.0, 32.0));
        let to = Rect::new(Point::ZERO, Size::new(260.0, 32.0));
        let mut frame = Animated::new(from);
        frame.set(to, Some(Transaction::new(Spring::snappy())), Duration::ZERO);
        let mut now = Duration::ZERO;
        while frame.tick(now) {
            now += Duration::from_millis(8);
            assert!(now < Duration::from_secs(2), "never settled");
        }
        assert_eq!(frame.current(), to);
        assert!(now < Duration::from_millis(900), "settled after {now:?}");
    }

    #[test]
    fn lengths_and_unitless_values_settle_by_their_own_scale() {
        let rest = rest_values();
        let mut moved = rest_values();
        moved.translate = Vector::new(PIXEL_SETTLE_DISPLACEMENT * 0.5, 0.0);
        assert!(VisualValues::is_settled(moved, rest));
        moved.translate = Vector::new(PIXEL_SETTLE_DISPLACEMENT * 2.0, 0.0);
        assert!(!VisualValues::is_settled(moved, rest));

        let mut faded = rest_values();
        faded.opacity = UNITLESS_SETTLE_DISPLACEMENT * 0.5;
        assert!(VisualValues::is_settled(faded, rest));
        faded.opacity = UNITLESS_SETTLE_DISPLACEMENT * 2.0;
        assert!(!VisualValues::is_settled(faded, rest));

        let mut scaled = rest_values();
        scaled.scale = Vector::new(PIXEL_SETTLE_DISPLACEMENT * 0.5, 0.0);
        assert!(
            !VisualValues::is_settled(scaled, rest),
            "a scale of 0.25 is far from rest"
        );
    }

    #[test]
    fn a_fast_value_is_not_at_rest_even_when_close() {
        let rest = rest_values();
        let mut speed = rest_values();
        speed.translate = Vector::new(PIXEL_SETTLE_VELOCITY * 2.0, 0.0);
        assert!(!VisualValues::is_settled(rest, speed));
        speed = rest_values();
        speed.opacity = UNITLESS_SETTLE_VELOCITY * 2.0;
        assert!(!VisualValues::is_settled(rest, speed));
        assert!(VisualValues::is_settled(rest, rest));
    }

    #[test]
    fn untransacted_changes_jump() {
        let mut value = Animated::new(1.0_f32);
        value.set(5.0, None, Duration::ZERO);
        assert_eq!(value.current(), 5.0);
        assert!(!value.is_animating());
    }
}
