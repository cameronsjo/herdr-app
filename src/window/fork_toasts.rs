//! FORK(toasts): where the toast stack hangs. On a wide window the upstream
//! bottom-right corner is far from where people look, so the stack hangs from
//! the top center of the panes by default. The layout option `toast_position`
//! picks `top` (the default), `pane` (the top center of the focused pane) or
//! `corner` (upstream's place). `src/window.rs` carries one call site.

use super::*;

/// The option's key, and its values.
const OPTION: &str = "toast_position";
const PANE: &str = "pane";
const CORNER: &str = "corner";

/// A strip the stack is centered in: its left edge, width and top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Hang {
    pub left: Pixels,
    pub width: Pixels,
    pub top: Pixels,
}

/// Room between the strip's top and the first card.
fn drop_by() -> Pixels {
    settings::z(12.0)
}

/// Where the stack hangs, or `None` for the corner. `position` is the
/// option's value (a missing or unknown value means `top`), `focused` the
/// focused pane's bounds and `panes` every shown pane's bounds, all as last
/// painted. With no pane on screen the strip is the whole window.
pub(super) fn hang(position: Option<&str>, focused: Option<Bounds<Pixels>>, panes: &[Bounds<Pixels>], viewport: Size<Pixels>, inset: Pixels) -> Option<Hang> {
    let strip = |left: Pixels, right: Pixels, top: Pixels| Hang { left, width: (right - left).max(px(1.0)), top: top + drop_by() };
    let whole = strip(px(0.0), viewport.width, inset - drop_by());
    match position {
        Some(CORNER) => None,
        Some(PANE) => Some(focused.map_or_else(|| over(panes).map_or(whole, |b| strip(b.left(), b.right(), b.top())), |b| strip(b.left(), b.right(), b.top()))),
        _ => Some(over(panes).map_or(whole, |b| strip(b.left(), b.right(), b.top()))),
    }
}

/// The smallest box holding every pane.
fn over(panes: &[Bounds<Pixels>]) -> Option<Bounds<Pixels>> {
    let first = *panes.first()?;
    Some(panes.iter().skip(1).fold(first, |acc, b| {
        let origin = point(acc.left().min(b.left()), acc.top().min(b.top()));
        let corner = point(acc.right().max(b.right()), acc.bottom().max(b.bottom()));
        Bounds::from_corners(origin, corner)
    }))
}

impl AppWindow {
    /// The toast stack, and where it goes: `(Some(stack), None)` keeps it in
    /// the corner column, `(None, Some(element))` hangs it (see [`hang`]).
    /// Nothing is read unless a toast is up.
    pub(super) fn toast_stack(&self, toasts: Vec<OverlaySlot>, viewport: Size<Pixels>, inset: Pixels, shadow: Pixels, gap: Pixels) -> (Option<Stateful<Div>>, Option<AnyElement>) {
        if toasts.is_empty() {
            return (None, None);
        }
        let at = self.toast_hang(viewport, inset);
        let stack = div().id(TOAST_STACK_ID).p(shadow).m(-shadow)
            .min_h_0().overflow_y_scroll().track_scroll(&self.toast_scroll)
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .flex().flex_col().map(|d| if at.is_some() { d.items_center() } else { d.items_end() }).gap(gap)
            .children(toasts.into_iter().rev());
        match at {
            None => (Some(stack), None),
            Some(at) => (None, Some(hung(stack, at, viewport, inset))),
        }
    }

    fn toast_hang(&self, viewport: Size<Pixels>, inset: Pixels) -> Option<Hang> {
        let options = self.chrome.resolve_options(self.person.layouts.get(&self.layout_name).unwrap_or(&Value::Null));
        let position = options.get(OPTION).and_then(Value::as_str);
        let bounds = self.bounds.borrow();
        // Only panes drawn now: the bounds of a pane hidden by a zoom stay in the map.
        let shown: Vec<(String, Bounds<Pixels>)> = self.model.active_tab().into_iter()
            .flat_map(|tab| tab.shown().visible_blocks().into_iter().filter(|n| n.is_pane()).map(|n| n.id.clone()))
            .filter_map(|id| bounds.get(&id).copied().map(|b| (id, b)))
            .collect();
        let focused = self.model.focused_pane().and_then(|id| shown.iter().find(|(p, _)| *p == id).map(|(_, b)| *b));
        let panes: Vec<_> = shown.into_iter().map(|(_, b)| b).collect();
        hang(position, focused, &panes, viewport, inset)
    }
}

/// The stack, centered in its strip and kept on screen. The strip has no
/// handlers, so clicks and scrolls beside the cards reach what is under it.
fn hung(stack: Stateful<Div>, at: Hang, viewport: Size<Pixels>, inset: Pixels) -> AnyElement {
    div().absolute().left(at.left).top(at.top).w(at.width)
        .max_h((viewport.height - at.top - inset).max(px(0.0)))
        .flex().flex_col().items_center()
        .child(stack.max_w(at.width)) // a narrow pane narrows the cards, never spills them
        .into_any_element()
}

/// Root `options` holding only `toast_position`, defaulting to `corner`: for
/// window tests that click where upstream puts the stack.
#[cfg(test)]
pub(super) fn corner_option() -> Value {
    json!({ (OPTION): { "kind": "choice", "label": "Toasts", "default": CORNER, "choices": [
        { "value": "top", "label": "Top center" }, { "value": CORNER, "label": "Bottom right" }
    ] } })
}

#[cfg(test)]
mod tests {
    use super::hang;
    use gpui::{Bounds, Pixels, Size, point, px, size};

    fn b(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(w), px(h)))
    }

    fn view() -> Size<Pixels> {
        size(px(2560.0), px(1080.0))
    }

    #[test]
    fn the_stack_hangs_from_the_top_center_of_the_panes_by_default() {
        let panes = [b(300.0, 60.0, 1000.0, 1000.0), b(1300.0, 60.0, 1260.0, 500.0), b(1300.0, 560.0, 1260.0, 500.0)];
        for position in [None, Some("top"), Some("something new")] {
            let at = hang(position, Some(panes[2]), &panes, view(), px(16.0)).expect("hangs");
            assert_eq!((at.left, at.width), (px(300.0), px(2260.0)), "{position:?}: across every pane, not the sidebar");
            assert!(at.top > px(60.0), "{position:?}: below the panes' top edge");
        }
    }

    #[test]
    fn pane_follows_the_focused_pane_and_corner_keeps_upstream_s_place() {
        let panes = [b(300.0, 60.0, 1000.0, 1000.0), b(1300.0, 560.0, 1260.0, 500.0)];
        let at = hang(Some("pane"), Some(panes[1]), &panes, view(), px(16.0)).expect("hangs");
        assert_eq!((at.left, at.width), (px(1300.0), px(1260.0)));
        assert!(at.top > px(560.0));
        assert_eq!(hang(Some("corner"), Some(panes[1]), &panes, view(), px(16.0)), None);
    }

    #[test]
    fn with_nothing_painted_yet_the_strip_is_the_window() {
        let at = hang(Some("pane"), None, &[], view(), px(16.0)).expect("hangs");
        assert_eq!((at.left, at.width, at.top), (px(0.0), view().width, px(16.0)));
    }
}
