use crowntest::{Role, TestApp, role, text as text_query};
use view::{Listeners, View, bind, component};
use widgets::{
    kit::{
        SidebarItemOptions, SidebarOptions, Theme, button, icons, provide_theme, sidebar,
        sidebar_brand, sidebar_item, sidebar_section, use_sidebar_compact,
    },
    text,
};

fn demo() -> impl View {
    component(move |cx| {
        provide_theme(cx, Theme::dark());
        let compact = cx.signal(false);
        sidebar(
            (
                sidebar_brand("Acme", icons::HOUSE),
                sidebar_section(
                    "Personal",
                    (
                        sidebar_item("Inbox", icons::INBOX, true).trailing_text("3"),
                        sidebar_item("Tasks", icons::CIRCLE_DOT, false),
                    ),
                ),
            ),
            (
                button("Toggle").on_click(move |cx, _| compact.update(cx, |on| *on = !*on)),
                component(move |cx| {
                    let compact = use_sidebar_compact(cx);
                    text(bind(move |runtime| {
                        format!("compact {}", compact.get(runtime))
                    }))
                }),
            ),
        )
        .compact(bind(move |runtime| compact.get(runtime)))
    })
}

fn app() -> TestApp {
    TestApp::new(demo())
}

fn toggle(app: &mut TestApp) {
    app.click(role(Role::Button).name("Toggle"));
    app.settle();
}

fn item_bounds(app: &mut TestApp, name: &str) -> geometry::Rect {
    app.find(role(Role::MenuItem).name(name)).bounds
}

#[test]
fn compact_narrows_the_rows_to_an_icon_pill_without_changing_their_height() {
    let mut app = app();
    let wide = item_bounds(&mut app, "Inbox 3");
    assert_eq!((wide.size.width, wide.size.height), (236.0, 36.0));
    toggle(&mut app);
    let narrow = item_bounds(&mut app, "Inbox 3");
    assert_eq!((narrow.size.width, narrow.size.height), (32.0, 36.0));
}

#[test]
fn leaving_compact_restores_the_full_width() {
    let mut app = app();
    toggle(&mut app);
    toggle(&mut app);
    assert_eq!(item_bounds(&mut app, "Inbox 3").size.width, 236.0);
}

#[test]
fn a_compact_row_shows_its_label_as_a_tooltip_and_keeps_its_semantics_name() {
    let mut app = app();
    toggle(&mut app);
    app.hover(role(Role::MenuItem).name("Tasks"))
        .advance_ms(600)
        .settle();
    let anchor = item_bounds(&mut app, "Tasks");
    let layout = app.layout_snapshot();
    let bubble = layout
        .lines()
        .find(|line| line.contains("kit_tooltip_bubble"))
        .unwrap_or_else(|| panic!("no tooltip in {layout}"));
    let left: f32 = bubble
        .split('@')
        .nth(1)
        .and_then(|rest| rest.split(',').next())
        .and_then(|x| x.parse().ok())
        .unwrap_or_else(|| panic!("bad line {bubble}"));
    assert_eq!(left, anchor.max_x() + 6.0, "{bubble}");
    assert!(app.exists(text_query("Tasks")));
    assert!(app.exists(role(Role::MenuItem).name("Tasks")));
}

#[test]
fn an_expanded_row_has_no_tooltip() {
    let mut app = app();
    app.hover(role(Role::MenuItem).name("Tasks"))
        .advance_ms(600)
        .settle();
    assert!(!app.layout_snapshot().contains("kit_tooltip_bubble"));
}

#[test]
fn keyboard_focus_shows_the_tooltip_of_a_compact_row() {
    let mut app = app();
    toggle(&mut app);
    app.focus(role(Role::MenuItem).name("Tasks")).settle();
    assert!(app.layout_snapshot().contains("kit_tooltip_bubble"));
}

#[test]
fn content_outside_the_rows_can_follow_the_compact_state() {
    let mut app = app();
    assert!(app.exists(text_query("compact false")));
    toggle(&mut app);
    assert!(app.exists(text_query("compact true")));
}

#[test]
fn the_brand_keeps_only_its_icon_column() {
    let mut app = app();
    assert!(
        app.layout_snapshot()
            .contains("kit_sidebar_item @18,18 236x44")
    );
    toggle(&mut app);
    let layout = app.layout_snapshot();
    assert!(layout.contains("kit_sidebar_item @18,18 32x44"), "{layout}");
    assert!(layout.contains("svg @"), "{layout}");
}
