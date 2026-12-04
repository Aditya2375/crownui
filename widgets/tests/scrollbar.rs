use crowntest::{TestApp, role};
use semantics::Role;
use view::{Semantic, Styled};
use widgets::{button, hstack, scroll_view, vstack};

const ROW_HEIGHT: f32 = 20.0;
const VIEWPORT_HEIGHT: f32 = 100.0;
const ROWS: usize = 50;

fn list(rows: usize) -> TestApp {
    TestApp::with_size(
        vstack(
            scroll_view(vstack(
                (0..rows)
                    .map(|index| button(format!("Row {index}")).h(ROW_HEIGHT).w(200.0))
                    .collect::<Vec<_>>(),
            ))
            .h(VIEWPORT_HEIGHT)
            .w(300.0)
            .role(Role::ScrollView),
        ),
        300.0,
        200.0,
    )
}

fn offset(app: &mut TestApp) -> f32 {
    -app.find(role(Role::Button).name("Row 0")).bounds.min_y()
}

fn wheel(app: &mut TestApp, dy: f32) {
    app.scroll(role(Role::ScrollView), dy);
}

fn bars(app: &mut TestApp) -> usize {
    app.layout_snapshot()
        .lines()
        .filter(|line| line.contains("absolute w-8") || line.contains("absolute h-8"))
        .count()
}

#[test]
fn no_scrollbar_is_drawn_until_the_content_is_scrolled_or_hovered() {
    let mut app = list(ROWS);
    app.advance_ms(50);
    assert_eq!(bars(&mut app), 0);
}

#[test]
fn hovering_a_long_list_shows_a_track_and_a_thumb_that_go_when_the_pointer_leaves() {
    let mut app = list(ROWS);
    app.pointer_move(100.0, 50.0).advance_ms(50);
    let layout = app.layout_snapshot();
    assert!(layout.contains("8x96 absolute w-8 h-96"), "{layout}");
    assert!(layout.contains("8x32 absolute w-8 h-32"), "{layout}");
    app.pointer_leave(100.0, 50.0).advance_ms(1000).settle();
    assert_eq!(bars(&mut app), 0);
}

#[test]
fn a_list_that_fits_never_shows_a_scrollbar() {
    let mut app = list(3);
    app.pointer_move(100.0, 50.0).advance_ms(300);
    assert_eq!(bars(&mut app), 0);
}

#[test]
fn pressing_the_track_below_the_thumb_scrolls_one_page() {
    let mut app = list(ROWS);
    app.pointer_move(100.0, 50.0).advance_ms(300);
    app.pointer_down(297.0, 95.0).pointer_up(297.0, 95.0);
    app.advance_ms(50);
    let moved = offset(&mut app);
    assert!((moved - VIEWPORT_HEIGHT).abs() < 0.5, "{moved}");
}

#[test]
fn pressing_the_track_above_the_thumb_scrolls_one_page_back() {
    let mut app = list(ROWS);
    wheel(&mut app, 300.0);
    app.pointer_move(100.0, 50.0).advance_ms(300);
    app.pointer_down(297.0, 8.0).pointer_up(297.0, 8.0);
    app.advance_ms(50);
    let moved = offset(&mut app);
    assert!((moved - 200.0).abs() < 0.5, "{moved}");
}

#[test]
fn pressing_the_thumb_itself_does_not_page() {
    let mut app = list(ROWS);
    app.pointer_move(100.0, 50.0).advance_ms(300);
    app.pointer_down(297.0, 10.0).pointer_up(297.0, 10.0);
    app.advance_ms(50);
    assert_eq!(offset(&mut app), 0.0);
}

#[test]
fn dragging_the_thumb_scrolls_in_proportion() {
    let mut app = list(ROWS);
    app.pointer_move(100.0, 50.0).advance_ms(300);
    app.pointer_down(297.0, 10.0);
    for y in [14.0, 20.0, 30.0, 42.0] {
        app.pointer_move(297.0, y);
    }
    app.pointer_up(297.0, 42.0).advance_ms(50);
    // The thumb moved 32 px of its 64 px of travel, so half of the 900 px there is to scroll.
    let moved = offset(&mut app);
    assert!((moved - 450.0).abs() < 60.0, "{moved}");
    let layout = app.layout_snapshot();
    assert!(layout.contains("8x32 absolute w-8 h-32"), "{layout}");
}

#[test]
fn dragging_past_the_end_stops_at_the_end() {
    let mut app = list(ROWS);
    app.pointer_move(100.0, 50.0).advance_ms(300);
    app.pointer_down(297.0, 10.0);
    for y in [30.0, 80.0, 190.0] {
        app.pointer_move(297.0, y);
    }
    app.pointer_up(297.0, 190.0).advance_ms(50);
    assert_eq!(offset(&mut app), ROWS as f32 * ROW_HEIGHT - VIEWPORT_HEIGHT);
}

#[test]
fn scrolling_shows_the_scrollbar_for_a_moment() {
    let mut app = list(ROWS);
    wheel(&mut app, 40.0);
    app.advance_ms(100);
    assert!(bars(&mut app) > 0);
    app.advance_ms(600);
    assert!(bars(&mut app) > 0, "gone before the linger passed");
    app.advance_ms(3000).settle();
    assert_eq!(bars(&mut app), 0);
}

#[test]
fn a_wide_content_gets_a_bar_along_the_bottom() {
    let mut app = TestApp::with_size(
        scroll_view(
            hstack(
                (0..40)
                    .map(|index| button(format!("Column {index}")).w(100.0).h(20.0))
                    .collect::<Vec<_>>(),
            )
            .w(4000.0),
        )
        .h(VIEWPORT_HEIGHT)
        .w(300.0)
        .role(Role::ScrollView),
        300.0,
        200.0,
    );
    app.pointer_move(100.0, 50.0).advance_ms(300);
    let layout = app.layout_snapshot();
    assert!(layout.contains("absolute w-"), "{layout}");
    assert!(layout.contains("h-8"), "{layout}");
    app.pointer_down(250.0, 97.0).pointer_up(250.0, 97.0);
    app.advance_ms(50);
    let first = app.find(role(Role::Button).name("Column 0")).bounds;
    assert!((-first.min_x() - 300.0).abs() < 0.5, "{first:?}");
}
