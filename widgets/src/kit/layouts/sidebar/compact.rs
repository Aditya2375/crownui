use reactive::Memo;
use view::{Cx, Prop};

/// Whether the sidebar shows only icons, provided to everything inside the shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct CompactMode(pub(super) bool);

/// Provides the compact state `prop` describes to the scope being mounted and everything built
/// inside it.
pub(super) fn provide_compact(cx: &mut Cx, prop: Prop<bool>) {
    let mode = cx.provide(CompactMode(false));
    match prop {
        Prop::Static(compact) => mode.set(cx, CompactMode(compact)),
        Prop::Dynamic(mut compute) => {
            cx.effect(move |runtime| {
                let compact = compute(runtime);
                mode.set(runtime, CompactMode(compact));
            });
        }
    }
}

/// Whether the sidebar around the node being mounted is in its compact, icon-only mode. A node
/// outside any sidebar shell is never compact.
///
/// Use it from content that is not a sidebar row, e.g. a storage card that shows a small form
/// or hides itself while the sidebar is compact.
pub fn use_sidebar_compact(cx: &mut Cx) -> Memo<bool> {
    match cx.environment::<CompactMode>() {
        Some(mode) => cx.memo(move |runtime| mode.get(runtime).0),
        None => cx.memo(|_| false),
    }
}
