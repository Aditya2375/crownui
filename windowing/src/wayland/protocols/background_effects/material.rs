/// A non-premultiplied ARGB8888 colour.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Argb(pub u32);

impl Argb {
    pub const TRANSPARENT: Self = Self(0);

    pub const fn new(alpha: u8, red: u8, green: u8, blue: u8) -> Self {
        Self(u32::from_be_bytes([alpha, red, green, blue]))
    }
}

/// Geometry in surface-local logical pixels, rendered by the compositor as a signed distance field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShapePrimitive {
    RoundedRect {
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        radius: u32,
    },
    Circle {
        center_x: i32,
        center_y: i32,
        radius: u32,
    },
}

/// The union of its primitives.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Shape(pub Vec<ShapePrimitive>);

impl FromIterator<ShapePrimitive> for Shape {
    fn from_iter<I: IntoIterator<Item = ShapePrimitive>>(primitives: I) -> Self {
        Self(primitives.into_iter().collect())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Blur {
    /// `None` covers the whole surface, clipped by the corner radius.
    pub shape: Option<Shape>,
    pub radius: u32,
    pub tint: Argb,
    /// Chroma multiplier: 1.0 leaves the backdrop alone, above 1.0 adds vibrancy.
    pub saturation: f64,
}

impl Default for Blur {
    fn default() -> Self {
        Self {
            shape: None,
            radius: 0,
            tint: Argb::TRANSPARENT,
            saturation: 1.0,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shadow {
    /// `None` casts the whole surface, clipped by the corner radius.
    pub shape: Option<Shape>,
    pub radius: u32,
    pub offset_x: i32,
    pub offset_y: i32,
    pub color: Argb,
}

/// The material the compositor renders behind and around a window.
/// The default value turns every effect off.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BackgroundEffect {
    pub corner_radius: u32,
    /// Width of the refractive rim along the blur shape's edge.
    pub border_width: u32,
    pub blur: Option<Blur>,
    pub shadow: Option<Shadow>,
}

impl Argb {
    pub fn from_color(color: geometry::Color) -> Self {
        let [red, green, blue, alpha] = color.to_rgba8();
        Self::new(alpha, red, green, blue)
    }
}

fn rounded_length(length: f32) -> u32 {
    length.max(0.0).round() as u32
}

/// Saturation as the wire carries it: a non-negative Wayland fixed (24.8), so values that
/// serialize identically compare equal.
fn wire_saturation(saturation: f32) -> f64 {
    let fixed = (f64::from(saturation).max(0.0) * 256.0) as i32;
    f64::from(fixed) / 256.0
}

/// Rounds both ends of a span, as the compositor rounds each edge onto its pixel grid.
fn rounded_span(start: f32, end: f32) -> (i32, u32) {
    let (start, end) = (start.round() as i32, end.round() as i32);
    (start, u32::try_from(end.saturating_sub(start)).unwrap_or(0))
}

impl Shape {
    pub fn from_material_shapes(shapes: &[crate::MaterialShape]) -> Self {
        shapes
            .iter()
            .map(|shape| {
                let (x, width) = rounded_span(shape.rect.min_x(), shape.rect.max_x());
                let (y, height) = rounded_span(shape.rect.min_y(), shape.rect.max_y());
                ShapePrimitive::RoundedRect {
                    x,
                    y,
                    width,
                    height,
                    radius: rounded_length(shape.radii.max()),
                }
            })
            .collect()
    }
}

impl BackgroundEffect {
    /// Maps a neutral material onto the CrownOS protocol; `shape` limits the blur and the
    /// shadow it casts to part of the surface.
    pub fn from_material(material: &crate::Material, shape: Option<Shape>) -> Self {
        Self {
            corner_radius: rounded_length(material.corner_radius),
            border_width: rounded_length(material.border_width),
            blur: material.blur.and_then(|blur| {
                let radius = rounded_length(blur.radius);
                (radius != 0).then(|| Blur {
                    shape: shape.clone(),
                    radius,
                    tint: Argb::from_color(blur.tint),
                    saturation: wire_saturation(blur.saturation),
                })
            }),
            shadow: material.shadow.map(|shadow| Shadow {
                shape,
                radius: rounded_length(shadow.radius),
                offset_x: shadow.offset.x.round() as i32,
                offset_y: shadow.offset.y.round() as i32,
                color: Argb::from_color(shadow.color),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use geometry::{CornerRadii, Rect};

    use super::*;

    fn shape_of(rect: Rect) -> Shape {
        Shape::from_material_shapes(&[crate::MaterialShape {
            rect,
            radii: CornerRadii::uniform(12.4),
        }])
    }

    #[test]
    fn shapes_round_their_edges_not_their_size() {
        let shape = shape_of(Rect::from_xywh(10.4, 20.6, 30.3, 40.2));
        assert_eq!(
            shape.0,
            [ShapePrimitive::RoundedRect {
                x: 10,
                y: 21,
                width: 31,
                height: 40,
                radius: 12,
            }]
        );
    }

    /// A body is painted for the compositor to cut only while it is sent a blur to cut it with.
    #[test]
    fn a_material_blurs_exactly_when_a_blur_is_sent() {
        for radius in [-3.0, 0.0, 0.4, 0.5, 1.0, 24.0] {
            let mut material = crate::Material::thin();
            if let Some(blur) = material.blur.as_mut() {
                blur.radius = radius;
            }
            let sent = BackgroundEffect::from_material(&material, None)
                .blur
                .is_some_and(|blur| blur.radius > 0);
            assert_eq!(material.blurs(), sent, "radius {radius}");
        }
        assert!(!crate::Material::default().blurs());
    }

    /// Animation noise below the wire's resolution must not produce a different effect.
    #[test]
    fn wire_equivalent_materials_compare_equal() {
        let with = |saturation: f32, radius: f32| {
            let mut material = crate::Material::thin();
            if let Some(blur) = material.blur.as_mut() {
                blur.saturation = saturation;
                blur.radius = radius;
            }
            BackgroundEffect::from_material(&material, None)
        };
        assert_eq!(with(1.5, 12.0), with(1.5 + 3.0 / 1024.0, 12.2));
        assert_ne!(with(1.5, 12.0), with(1.5 + 1.0 / 128.0, 12.0));
        assert_eq!(with(-1.0, 12.0), with(0.0, 12.0));
        assert_eq!(with(1.5, 0.25).blur, None);
    }

    #[test]
    fn inverted_shapes_are_empty() {
        let shape = shape_of(Rect::from_xywh(5.0, 5.0, -3.0, 2.0));
        assert!(matches!(
            shape.0[..],
            [ShapePrimitive::RoundedRect { width: 0, .. }]
        ));
    }
}
