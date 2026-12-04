use std::time::Duration;

use crowntest::{Role, TestApp, role, text as text_query};
use geometry::{Point, Vector};
use input::{AxisSource, Modifiers, WheelDelta, WheelEvent};
use view::{Styled, View, bind, component};
use widgets::{
    button,
    kit::{SwipeDirection, Theme, provide_theme, swipe_navigation},
    scroll_view, text, vstack,
};
use windowing::WindowEvent;

const HERE: usize = 1;

fn browser(history: usize) -> impl View {
    component(move |cx| {
        provide_theme(cx, Theme::dark());
        let page = cx.signal(HERE);
        vstack((
            text(bind(move |runtime| format!("page {}", page.get(runtime)))),
            swipe_navigation(
                scroll_view(vstack(
                    (0..200)
                        .map(|index| button(format!("Row {index}")).h(20.0))
                        .collect::<Vec<_>>(),
                ))
                .h(100.0),
                bind(move |runtime| page.get(runtime) > 0),
                bind(move |runtime| page.get(runtime) + 1 < history),
                move |cx, direction| match direction {
                    SwipeDirection::Back => page.update(cx, |page| *page -= 1),
                    SwipeDirection::Forward => page.update(cx, |page| *page += 1),
                },
            )
            .h(100.0),
        ))
    })
}

fn app() -> TestApp {
    TestApp::with_size(browser(3), 400.0, 240.0)
}

fn wheel(app: &mut TestApp, x: f32, y: f32, source: AxisSource, stop: bool, millis: u64) {
    app.deliver(WindowEvent::Wheel(WheelEvent {
        delta: WheelDelta::Pixels(Vector::new(x, y)),
        position: Point::new(100.0, 60.0),
        modifiers: Modifiers::NONE,
        source,
        stop,
        timestamp: Duration::from_millis(millis),
    }));
}

fn swipe(app: &mut TestApp, x: f32, y: f32, steps: u64) {
    for tick in 0..steps {
        wheel(app, x, y, AxisSource::Finger, false, tick * 10);
    }
}

fn lift(app: &mut TestApp) {
    wheel(app, 0.0, 0.0, AxisSource::Finger, true, 1000);
    app.settle();
}

fn first_row_top(app: &mut TestApp) -> f32 {
    app.find(role(Role::Button).name("Row 0")).bounds.min_y()
}

/// The bubble's opacity, read off the layout: 0 when it is not drawn.
fn bubble_opacity(app: &mut TestApp) -> f32 {
    let layout = app.layout_snapshot();
    let line = layout
        .lines()
        .find(|line| line.contains("rounded-22"))
        .unwrap_or_else(|| panic!("no bubble in {layout}"));
    line.split("opacity-")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|value| value.parse().ok())
        .unwrap_or(1.0)
}

#[test]
fn swiping_right_past_the_threshold_goes_back() {
    let mut app = app();
    swipe(&mut app, -12.0, 0.5, 9);
    app.advance_ms(60);
    assert!(bubble_opacity(&mut app) > 0.5);
    lift(&mut app);
    assert!(app.exists(text_query("page 0")));
    assert_eq!(bubble_opacity(&mut app), 0.0);
}

#[test]
fn swiping_left_past_the_threshold_goes_forward() {
    let mut app = app();
    swipe(&mut app, 12.0, 0.5, 9);
    lift(&mut app);
    assert!(app.exists(text_query("page 2")));
}

#[test]
fn letting_go_early_springs_back_and_changes_nothing() {
    let mut app = app();
    swipe(&mut app, -12.0, 0.0, 4);
    app.advance_ms(60);
    let during = bubble_opacity(&mut app);
    assert!(during > 0.0, "{during}");
    lift(&mut app);
    assert!(app.exists(text_query("page 1")));
    assert_eq!(bubble_opacity(&mut app), 0.0);
}

#[test]
fn a_swipe_that_stops_without_a_stop_event_still_ends() {
    let mut app = app();
    swipe(&mut app, -12.0, 0.0, 9);
    app.advance_ms(200).settle();
    assert!(app.exists(text_query("page 0")));
}

#[test]
fn there_is_no_navigating_without_history() {
    let mut app = TestApp::with_size(browser(1), 400.0, 240.0);
    swipe(&mut app, 12.0, 0.0, 20);
    app.advance_ms(60);
    let dimmed = bubble_opacity(&mut app);
    assert!(dimmed > 0.0 && dimmed < 0.6, "{dimmed}");
    lift(&mut app);
    assert!(app.exists(text_query("page 1")));
}

#[test]
fn vertical_swipes_scroll_the_list_and_show_no_bubble() {
    let mut app = app();
    let before = first_row_top(&mut app);
    swipe(&mut app, 0.5, 14.0, 4);
    app.settle();
    assert!(first_row_top(&mut app) < before);
    assert_eq!(bubble_opacity(&mut app), 0.0);
    lift(&mut app);
    assert!(app.exists(text_query("page 1")));
}

#[test]
fn notched_wheels_never_start_the_gesture() {
    let mut app = app();
    for tick in 0..20 {
        wheel(&mut app, -30.0, 0.0, AxisSource::Wheel, false, tick * 10);
    }
    app.settle();
    assert_eq!(bubble_opacity(&mut app), 0.0);
    assert!(app.exists(text_query("page 1")));
}

#[test]
fn a_swipe_that_takes_over_does_not_also_scroll() {
    let mut app = app();
    let before = first_row_top(&mut app);
    swipe(&mut app, -12.0, 3.0, 9);
    app.settle();
    lift(&mut app);
    assert_eq!(first_row_top(&mut app), before);
}
