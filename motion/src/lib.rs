#![doc = include_str!("../README.md")]
#![deny(missing_docs)]

mod animatable;
mod animation;
mod curve;
mod spring;
mod timing;

pub use animatable::{
    Animatable, PIXEL_SETTLE_DISPLACEMENT, PIXEL_SETTLE_VELOCITY, UNITLESS_SETTLE_DISPLACEMENT,
    UNITLESS_SETTLE_VELOCITY,
};
pub use animation::{Animation, Sample};
pub use curve::{Curve, Transaction};
pub use spring::Spring;
pub use timing::{CubicBezier, TimingCurve};
