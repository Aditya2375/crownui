use view::{Listeners, Styled, bind, component};

use crate::{
    kit::{
        SidebarItemOptions, SidebarOptions, button, icons,
        preview::{Preview, stage},
        sidebar, sidebar_brand, sidebar_column, sidebar_group, sidebar_item, sidebar_search,
        sidebar_section, sidebar_separator, sidebar_subitem, sidebar_with_header,
    },
    spacer, text,
};

const WIDTH: f32 = 432.0;
const HEIGHT: f32 = 272.0;

fn preview(group_open: bool) -> view::AnyView {
    stage(component(move |cx| {
        let page = cx.signal(1);
        let open = cx.signal(group_open);
        sidebar(
            (
                sidebar_brand("Acme", icons::HOUSE),
                sidebar_section(
                    "Personal",
                    (
                        sidebar_item(
                            "Inbox",
                            icons::INBOX,
                            bind(move |runtime| page.get(runtime) == 0),
                        )
                        .on_click(move |cx, _| page.set(cx, 0)),
                        sidebar_item(
                            "Tasks",
                            icons::CIRCLE_DOT,
                            bind(move |runtime| page.get(runtime) == 1),
                        )
                        .on_click(move |cx, _| page.set(cx, 1)),
                    ),
                ),
                (!group_open).then(sidebar_separator),
                sidebar_group(
                    "Finance",
                    icons::HOUSE,
                    open,
                    sidebar_column(sidebar_subitem("Local currency", false)),
                ),
            ),
            text("Tasks"),
        )
        .w(WIDTH)
        .h(HEIGHT)
    }))
}

fn search_preview() -> view::AnyView {
    stage(component(|cx| {
        let query = cx.signal(String::new());
        sidebar_with_header(
            sidebar_section(
                "Personal",
                (
                    sidebar_item("Inbox", icons::INBOX, true),
                    sidebar_item("Tasks", icons::CIRCLE_DOT, false),
                ),
            ),
            (spacer(), sidebar_search(query), spacer()),
            text("Inbox"),
        )
        .w(WIDTH)
        .h(HEIGHT)
    }))
}

/// The compact sidebar with a button that toggles it, shown collapsed.
fn compact_preview() -> view::AnyView {
    stage(component(|cx| {
        let compact = cx.signal(true);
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
                sidebar_separator(),
                sidebar_item("Settings", icons::SETTINGS, false),
            ),
            button("Toggle sidebar").on_click(move |cx, _| compact.update(cx, |on| *on = !*on)),
        )
        .compact(bind(move |runtime| compact.get(runtime)))
        .w(WIDTH)
        .h(HEIGHT)
    }))
}

pub(super) fn previews() -> Vec<Preview> {
    vec![
        Preview {
            name: "sidebar",
            build: || preview(true),
        },
        Preview {
            name: "sidebar_group_collapsed",
            build: || preview(false),
        },
        Preview {
            name: "sidebar_search",
            build: search_preview,
        },
        Preview {
            name: "sidebar_compact",
            build: compact_preview,
        },
    ]
}
