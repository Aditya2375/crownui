use crownos_protocols::app_icons::v1::client::{
    crownos_app_icon_manager_v1::{self, CrownosAppIconManagerV1},
    crownos_app_icon_v1::{self, CrownosAppIconV1},
};
use sctk::{
    dispatch2::Dispatch2,
    reexports::client::{Connection, QueueHandle, globals::GlobalList},
};

use super::CrownEvent;
use crate::{
    AppIconPlacement, AppWindows, WindowEvent, WindowId,
    wayland::event_loop::{QueuedEvent, WaylandPlatform},
};

/// The icons this client shows, each on one window for one application, and the applications
/// the compositor reported windows for.
pub(crate) struct AppIconsGlobal {
    manager: CrownosAppIconManagerV1,
    icons: Vec<AppIcon>,
    running: Vec<AppWindows>,
}

struct AppIcon {
    window: WindowId,
    app_id: String,
    proxy: CrownosAppIconV1,
}

impl AppIcon {
    fn is(&self, window: WindowId, app_id: &str) -> bool {
        self.window == window && self.app_id == app_id
    }
}

impl Drop for AppIcon {
    fn drop(&mut self) {
        self.proxy.destroy();
    }
}

impl AppIconsGlobal {
    pub(crate) fn bind(globals: &GlobalList, qh: &QueueHandle<WaylandPlatform>) -> Option<Self> {
        Some(Self {
            manager: globals.bind(qh, 1..=3, AppIconManagerData).ok()?,
            icons: Vec::new(),
            running: Vec::new(),
        })
    }

    fn icon(&self, window: WindowId, app_id: &str) -> Option<&AppIcon> {
        self.icons.iter().find(|icon| icon.is(window, app_id))
    }

    fn remove(&mut self, window: WindowId, app_id: &str) {
        self.icons.retain(|icon| !icon.is(window, app_id));
    }

    /// Destroys the icons on `window`, before its surface goes.
    pub(crate) fn forget_window(&mut self, window: WindowId) {
        self.icons.retain(|icon| icon.window != window);
    }
}

fn position(running: &[AppWindows], app_id: &str) -> Option<usize> {
    running
        .iter()
        .position(|app| app.app_id.eq_ignore_ascii_case(app_id))
}

/// Records an `app_windows` report in `running` and returns the update to deliver. The
/// application keeps the agent count of its last `agent_windows` report, but never more than the
/// windows it has. An application with no window left is dropped.
fn record_windows(
    running: &mut Vec<AppWindows>,
    app_id: String,
    count: u32,
    focused: bool,
) -> AppWindows {
    let known = position(running, &app_id);
    let update = AppWindows {
        agent_count: known.map_or(0, |index| running[index].agent_count.min(count)),
        app_id,
        count,
        focused,
    };
    match (known, count) {
        (Some(index), 0) => {
            running.remove(index);
        }
        (Some(index), _) => running[index].clone_from(&update),
        (None, 0) => {}
        (None, _) => running.push(update.clone()),
    }
    update
}

/// Records an `agent_windows` report in `running` and returns the update to deliver, or `None`
/// for an application with no windows.
fn record_agent_windows(
    running: &mut [AppWindows],
    app_id: &str,
    agent_count: u32,
) -> Option<AppWindows> {
    let app = &mut running[position(running, app_id)?];
    app.agent_count = agent_count;
    Some(app.clone())
}

/// The rectangle in whole logical pixels, or `None` when the compositor would reject it.
fn wire_rectangle(placement: AppIconPlacement) -> Option<(i32, i32, i32, i32, f64)> {
    let rect = placement.rect;
    let width = rect.size.width.round() as i32;
    let height = rect.size.height.round() as i32;
    (width > 0 && height > 0).then(|| {
        (
            rect.origin.x.round() as i32,
            rect.origin.y.round() as i32,
            width,
            height,
            f64::from(placement.corner_radius.max(0.0)),
        )
    })
}

impl WaylandPlatform {
    /// Shows the icon of `app_id` on `window` at `placement`, or moves it there. Does nothing on
    /// a compositor without `crownos_app_icon_manager_v1`, or for an empty rectangle.
    pub fn set_app_icon(&mut self, window: WindowId, app_id: &str, placement: AppIconPlacement) {
        let Some((x, y, width, height, corner_radius)) = wire_rectangle(placement) else {
            return;
        };
        let Some(surface) = self
            .windows
            .get(&window)
            .map(|window| window.wl_surface().clone())
        else {
            return;
        };
        let Some(icons) = self.crown.app_icons.as_mut() else {
            return;
        };
        if icons.icon(window, app_id).is_none() {
            let proxy = icons.manager.get_app_icon(
                &surface,
                app_id.to_owned(),
                &self.queue_handle,
                AppIconData {
                    window,
                    app_id: app_id.to_owned(),
                },
            );
            icons.icons.push(AppIcon {
                window,
                app_id: app_id.to_owned(),
                proxy,
            });
        }
        if let Some(icon) = icons.icon(window, app_id) {
            icon.proxy.set_rectangle(x, y, width, height, corner_radius);
        }
    }

    /// Destroys the icon of `app_id` on `window`.
    pub fn remove_app_icon(&mut self, window: WindowId, app_id: &str) {
        if let Some(icons) = self.crown.app_icons.as_mut() {
            icons.remove(window, app_id);
        }
    }

    /// Tells the compositor the user activated the icon of `app_id` on `window`; when the app has
    /// no windows, [`CrownEvent::AppIconLaunch`] follows.
    pub fn activate_app_icon(&mut self, window: WindowId, app_id: &str) {
        if let Some(icon) = self
            .crown
            .app_icons
            .as_ref()
            .and_then(|icons| icons.icon(window, app_id))
        {
            icon.proxy.activate();
        }
    }

    /// Tells `window` which applications have windows, when it opens after the compositor did.
    pub(crate) fn replay_app_windows(&mut self, window: WindowId) {
        let Some(icons) = self.crown.app_icons.as_ref() else {
            return;
        };
        self.pending_events.extend(
            icons
                .running
                .iter()
                .map(|app| QueuedEvent::Window(window, WindowEvent::AppWindows(app.clone()))),
        );
    }

    fn app_windows_changed(&mut self, app_id: String, count: u32, focused: bool) {
        let Some(icons) = self.crown.app_icons.as_mut() else {
            return;
        };
        let update = record_windows(&mut icons.running, app_id, count, focused);
        self.deliver_app_windows(update);
    }

    fn agent_windows_changed(&mut self, app_id: &str, agent_count: u32) {
        let Some(update) = self
            .crown
            .app_icons
            .as_mut()
            .and_then(|icons| record_agent_windows(&mut icons.running, app_id, agent_count))
        else {
            return;
        };
        self.deliver_app_windows(update);
    }

    fn deliver_app_windows(&mut self, update: AppWindows) {
        self.pending_events.extend(
            self.windows.keys().map(|&window| {
                QueuedEvent::Window(window, WindowEvent::AppWindows(update.clone()))
            }),
        );
    }
}

pub(crate) struct AppIconManagerData;

impl Dispatch2<CrownosAppIconManagerV1, WaylandPlatform> for AppIconManagerData {
    fn event(
        &self,
        state: &mut WaylandPlatform,
        _: &CrownosAppIconManagerV1,
        event: crownos_app_icon_manager_v1::Event,
        _: &Connection,
        _: &QueueHandle<WaylandPlatform>,
    ) {
        match event {
            crownos_app_icon_manager_v1::Event::AppWindows {
                app_id,
                count,
                focused,
            } => state.app_windows_changed(app_id, count, focused != 0),
            crownos_app_icon_manager_v1::Event::AgentWindows {
                app_id,
                agent_count,
            } => state.agent_windows_changed(&app_id, agent_count),
            _ => {}
        }
    }
}

pub(crate) struct AppIconData {
    window: WindowId,
    app_id: String,
}

impl Dispatch2<CrownosAppIconV1, WaylandPlatform> for AppIconData {
    fn event(
        &self,
        state: &mut WaylandPlatform,
        _: &CrownosAppIconV1,
        event: crownos_app_icon_v1::Event,
        _: &Connection,
        _: &QueueHandle<WaylandPlatform>,
    ) {
        let lifted = match event {
            crownos_app_icon_v1::Event::Launch => {
                state
                    .pending_events
                    .push(QueuedEvent::Crown(CrownEvent::AppIconLaunch {
                        window: self.window,
                        app_id: self.app_id.clone(),
                    }));
                return;
            }
            crownos_app_icon_v1::Event::Lifted => true,
            crownos_app_icon_v1::Event::Landed => false,
            _ => return,
        };
        state.push_window_event(
            self.window,
            WindowEvent::AppIconLifted {
                app_id: self.app_id.clone(),
                lifted,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use geometry::Rect;

    use super::*;

    fn app(app_id: &str, count: u32, focused: bool, agent_count: u32) -> AppWindows {
        AppWindows {
            app_id: app_id.to_owned(),
            count,
            focused,
            agent_count,
        }
    }

    fn report(running: &mut Vec<AppWindows>, app_id: &str, count: u32, focused: bool) {
        record_windows(running, app_id.to_owned(), count, focused);
    }

    #[test]
    fn the_latest_report_of_an_app_replaces_the_previous_one() {
        let mut running = Vec::new();
        report(&mut running, "org.example.Editor", 1, false);
        report(&mut running, "org.example.Files", 2, false);
        report(&mut running, "ORG.example.editor", 3, true);
        assert_eq!(
            running,
            [
                app("ORG.example.editor", 3, true, 0),
                app("org.example.Files", 2, false, 0)
            ]
        );
    }

    #[test]
    fn an_app_without_windows_is_forgotten() {
        let mut running = vec![app("org.example.Editor", 1, true, 1)];
        report(&mut running, "org.example.Files", 0, false);
        let update = record_windows(&mut running, "org.example.editor".to_owned(), 0, false);
        assert!(running.is_empty());
        assert_eq!(update.agent_count, 0);
    }

    #[test]
    fn an_agent_report_updates_the_app_and_stays_across_window_reports() {
        let mut running = Vec::new();
        report(&mut running, "org.example.Editor", 2, false);
        assert_eq!(
            record_agent_windows(&mut running, "ORG.example.editor", 1),
            Some(app("org.example.Editor", 2, false, 1))
        );
        report(&mut running, "org.example.Editor", 3, true);
        assert_eq!(running, [app("org.example.Editor", 3, true, 1)]);
    }

    #[test]
    fn an_agent_report_for_an_app_without_windows_is_not_delivered() {
        let mut running = Vec::new();
        assert_eq!(
            record_agent_windows(&mut running, "org.example.Editor", 1),
            None
        );
        assert!(running.is_empty());
    }

    #[test]
    fn a_rectangle_is_sent_in_whole_logical_pixels() {
        let placement = AppIconPlacement {
            rect: Rect::from_xywh(10.4, 20.6, 51.6, 52.0),
            corner_radius: 11.44,
        };
        assert_eq!(
            wire_rectangle(placement),
            Some((10, 21, 52, 52, f64::from(11.44_f32)))
        );
    }

    #[test]
    fn a_rectangle_the_compositor_would_reject_is_not_sent() {
        let empty = AppIconPlacement {
            rect: Rect::from_xywh(0.0, 0.0, 0.3, 52.0),
            corner_radius: 4.0,
        };
        assert_eq!(wire_rectangle(empty), None);
        let negative_radius = AppIconPlacement {
            rect: Rect::from_xywh(0.0, 0.0, 52.0, 52.0),
            corner_radius: -1.0,
        };
        assert_eq!(
            wire_rectangle(negative_radius).map(|wire| wire.4),
            Some(0.0)
        );
    }
}
