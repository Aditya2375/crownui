use geometry::{Color, TRANSPARENT};
use reactive::Runtime;
use view::{Cx, IntoProp, bind};
use windowing::{Material, MaterialBlur};

use crate::kit::use_theme;

/// The compositor glass that crownpositor puts behind the title bar of a window it decorates:
/// the full blur at the compositor's own vibrancy. The tint comes from the sidebar color that
/// the app paints on the glass.
pub const FRAME_GLASS: Material = Material {
    corner_radius: 0.0,
    border_width: 0.0,
    blur: Some(MaterialBlur {
        radius: 32.0,
        tint: TRANSPARENT,
        saturation: 1.3,
    }),
    shadow: None,
};

/// The sidebar color to paint on [`FRAME_GLASS`]. It is opaque when the platform draws no
/// glass, so the desktop does not show through without a blur.
pub fn frame_glass_color(cx: &mut Cx) -> impl IntoProp<Color> + use<> {
    bind(frame_glass_tint(cx))
}

pub(crate) fn frame_glass_tint(cx: &mut Cx) -> impl FnMut(&mut Runtime) -> Color + use<> {
    let theme = use_theme(cx);
    let capabilities = cx.platform_capabilities();
    move |runtime| {
        let color = theme.with(runtime, |theme| theme.sidebar.bg);
        if capabilities.with(runtime, |capabilities| capabilities.materials) {
            color
        } else {
            Color { a: 1.0, ..color }
        }
    }
}
