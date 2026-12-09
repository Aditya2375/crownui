use sctk::{
    dispatch2::Dispatch2,
    reexports::{
        client::{Connection, QueueHandle, protocol::wl_pointer::WlPointer},
        protocols::wp::relative_pointer::zv1::client::{
            zwp_relative_pointer_manager_v1::ZwpRelativePointerManagerV1,
            zwp_relative_pointer_v1::{self, ZwpRelativePointerV1},
        },
    },
};

use crate::{WindowEvent, wayland::event_loop::WaylandPlatform};

/// The relative-pointer object of one seat's pointer.
pub(crate) struct SeatRelativePointer {
    pointer: ZwpRelativePointerV1,
}

impl SeatRelativePointer {
    pub(crate) fn new(
        manager: &ZwpRelativePointerManagerV1,
        pointer: &WlPointer,
        qh: &QueueHandle<WaylandPlatform>,
    ) -> Self {
        Self {
            pointer: manager.get_relative_pointer(pointer, qh, RelativeData),
        }
    }
}

impl Drop for SeatRelativePointer {
    fn drop(&mut self) {
        self.pointer.destroy();
    }
}

/// User data of the relative-pointer object; the owning seat is found by comparing proxies.
pub(crate) struct RelativeData;

impl Dispatch2<ZwpRelativePointerV1, WaylandPlatform> for RelativeData {
    fn event(
        &self,
        state: &mut WaylandPlatform,
        relative: &ZwpRelativePointerV1,
        event: zwp_relative_pointer_v1::Event,
        _: &Connection,
        _: &QueueHandle<WaylandPlatform>,
    ) {
        let zwp_relative_pointer_v1::Event::RelativeMotion {
            dx,
            dy,
            dx_unaccel,
            dy_unaccel,
            ..
        } = event
        else {
            return;
        };
        let window = state
            .seats
            .iter()
            .find(|devices| {
                devices
                    .relative
                    .as_ref()
                    .is_some_and(|seat_relative| seat_relative.pointer == *relative)
            })
            .and_then(|devices| devices.pointer_focus);
        if let Some(window_id) = window {
            state.push_window_event(
                window_id,
                WindowEvent::RelativeMotion(input::RelativeMotionEvent {
                    delta: geometry::Vector::new(dx as f32, dy as f32),
                    delta_unaccelerated: geometry::Vector::new(
                        dx_unaccel as f32,
                        dy_unaccel as f32,
                    ),
                }),
            );
        }
    }
}
