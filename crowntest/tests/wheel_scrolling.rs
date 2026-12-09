use std::time::Duration;

use crowntest::{TestApp, role};
use geometry::{Point, Vector};
use input::{AxisSource, Modifiers, WheelDelta, WheelEvent};
use semantics::Role;
use view::{Semantic, Styled};
use widgets::{button, scroll_view, vstack};
use windowing::WindowEvent;

const ROW_HEIGHT: f32 = 20.0;
const VIEWPORT_HEIGHT: f32 = 100.0;

fn list() -> TestApp {
    TestApp::with_size(
        scroll_view(vstack(
            (0..200)
                .map(|index| button(format!("Row {index}")).h(ROW_HEIGHT))
                .collect::<Vec<_>>(),
        ))
        .h(VIEWPORT_HEIGHT)
        .role(Role::ScrollView),
        300.0,
        200.0,
    )
}

fn wheel(app: &mut TestApp, delta: WheelDelta, source: AxisSource, stop: bool, millis: u64) {
    app.deliver(WindowEvent::Wheel(WheelEvent {
        delta,
        position: Point::new(50.0, 10.0),
        modifiers: Modifiers::NONE,
        source,
        stop,
        timestamp: Duration::from_millis(millis),
    }));
}

/// How far the list has scrolled, read off the first row.
fn offset(app: &mut TestApp) -> f32 {
    -app.find(role(Role::Button).name("Row 0")).bounds.min_y()
}

fn finger(app: &mut TestApp, speed: f32) {
    for tick in 0..8u64 {
        wheel(
            app,
            WheelDelta::Pixels(Vector::new(0.0, speed * 0.01)),
            AxisSource::Finger,
            false,
            tick * 10,
        );
    }
}

/// The list does not move on its own any more: no glide is running.
fn assert_holds_still(app: &mut TestApp) {
    let held = offset(app);
    app.advance_ms(300);
    assert_eq!(offset(app), held);
}

#[test]
fn a_notch_scrolls_two_thirds_power_of_the_viewport() {
    let mut app = list();
    wheel(
        &mut app,
        WheelDelta::Lines(Vector::new(0.0, 1.0)),
        AxisSource::Wheel,
        false,
        0,
    );
    let expected = VIEWPORT_HEIGHT.powf(2.0 / 3.0);
    assert!(
        (offset(&mut app) - expected).abs() < 0.5,
        "{}",
        offset(&mut app)
    );
    wheel(
        &mut app,
        WheelDelta::Lines(Vector::new(0.0, 2.0)),
        AxisSource::Wheel,
        false,
        0,
    );
    assert!((offset(&mut app) - 3.0 * expected).abs() < 0.5);
}

#[test]
fn pixel_deltas_scroll_exactly() {
    let mut app = list();
    wheel(
        &mut app,
        WheelDelta::Pixels(Vector::new(0.0, 7.0)),
        AxisSource::Continuous,
        false,
        0,
    );
    assert!((offset(&mut app) - 7.0).abs() < 0.5);
}

#[test]
fn a_notch_over_nothing_scrollable_does_nothing() {
    let mut app = list();
    app.deliver(WindowEvent::Wheel(WheelEvent {
        delta: WheelDelta::Lines(Vector::new(0.0, 1.0)),
        position: Point::new(50.0, 150.0),
        modifiers: Modifiers::NONE,
        source: AxisSource::Wheel,
        stop: false,
        timestamp: Duration::ZERO,
    }));
    assert_eq!(offset(&mut app), 0.0);
}

#[test]
fn lifting_the_fingers_while_moving_keeps_the_list_gliding_until_it_stops() {
    let mut app = list();
    finger(&mut app, 1000.0);
    let lifted = offset(&mut app);
    wheel(
        &mut app,
        WheelDelta::Pixels(Vector::ZERO),
        AxisSource::Finger,
        true,
        75,
    );
    assert!(app.ui().wants_animation_frame());
    app.advance_ms(200);
    let gliding = offset(&mut app);
    assert!(gliding > lifted + 20.0, "{lifted} -> {gliding}");
    app.advance_ms(5000);
    let rested = offset(&mut app);
    assert!(rested > gliding);
    assert!(!app.ui().wants_animation_frame());
    app.advance_ms(500);
    assert_eq!(offset(&mut app), rested);
}

#[test]
fn a_slow_lift_leaves_the_list_where_it_is() {
    let mut app = list();
    finger(&mut app, 20.0);
    wheel(
        &mut app,
        WheelDelta::Pixels(Vector::ZERO),
        AxisSource::Finger,
        true,
        75,
    );
    assert_holds_still(&mut app);
}

#[test]
fn touching_the_list_again_stops_the_glide() {
    let mut app = list();
    finger(&mut app, 1000.0);
    wheel(
        &mut app,
        WheelDelta::Pixels(Vector::ZERO),
        AxisSource::Finger,
        true,
        75,
    );
    app.advance_ms(100);
    app.pointer_down(50.0, 10.0);
    assert_holds_still(&mut app);
}

#[test]
fn another_scroll_takes_over_from_the_glide() {
    let mut app = list();
    finger(&mut app, 1000.0);
    wheel(
        &mut app,
        WheelDelta::Pixels(Vector::ZERO),
        AxisSource::Finger,
        true,
        75,
    );
    app.advance_ms(100);
    wheel(
        &mut app,
        WheelDelta::Lines(Vector::new(0.0, 1.0)),
        AxisSource::Wheel,
        false,
        0,
    );
    assert_holds_still(&mut app);
}

#[test]
fn a_glide_stops_at_the_end_of_the_content() {
    let mut app = list();
    wheel(
        &mut app,
        WheelDelta::Pixels(Vector::new(0.0, 100_000.0)),
        AxisSource::Continuous,
        false,
        0,
    );
    let end = offset(&mut app);
    finger(&mut app, 3000.0);
    wheel(
        &mut app,
        WheelDelta::Pixels(Vector::ZERO),
        AxisSource::Finger,
        true,
        75,
    );
    app.advance_ms(100);
    assert_eq!(offset(&mut app), end);
    assert_holds_still(&mut app);
}
