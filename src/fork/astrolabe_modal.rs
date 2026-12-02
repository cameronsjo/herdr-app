//! FORK(astrolabe): the approval review modal, the only place an Astrolabe
//! Approve exists (Linear CAM-1902).
//!
//! The summary card's Review button opens it with the card it drew; mod
//! JavaScript passes only the approval id to that card, and opening is
//! harmless. The window root draws the modal (one `FORK(astrolabe)` line in
//! `src/window.rs`), so no element a mod built is its ancestor: no mod
//! opacity, transform, style or child reaches it. It paints with
//! `deferred(..).with_priority(MODAL_PRIORITY)`, above every layer a mod can
//! open (popups, toasts, tooltips, dialogs), and its full-window backdrop
//! occludes the mouse, so nothing under it takes a click. It also reports the
//! whole window as covered, so browser pages (native views above GPUI) hide.
//!
//! Approve sends only when all of these hold at the click:
//! - Every row of the detail was inside the visible area while this modal
//!   instance was open ([`Coverage`], reset each time it opens; rows count from
//!   the third paint, after browser pages have hidden).
//! - The option's `shown` strings fit the relay's limit ([`approve_blocked`]).
//! - The click was a mouse click: no key reaches Approve (its buttons take no
//!   focus, and a keyboard click event is refused).
//! - The mouse-down came from the trackpad or mouse, not a posting process
//!   ([`hardware`]).
//! - The button had been enabled at the same window position for 500 ms
//!   before the mouse-down ([`Arm`]), so a layout shift can't turn a click
//!   meant for something else into an Approve.
//!
//! Escape, a click on the backdrop and Close shut it; closing never approves.
//! One modal is open at a time.

use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{AnyElement, App, Bounds, ClickEvent, FocusHandle, KeyDownEvent, MouseButton, Pixels, SharedString, Window, WindowId, canvas, deferred, div, prelude::*, px};

use super::astrolabe_card::{self as card, Action, Card, Coverage, Lookup};
use super::hardware::{self, Source};

/// The modal's paint priority: the largest there is. Mods reach popups at
/// `POPUP_PRIORITY` (100), toasts one above, tooltips at 200 and dialogs at
/// `10 + layer`; none of them is this.
pub const MODAL_PRIORITY: usize = usize::MAX;

/// How long Approve must sit enabled and still before a press counts.
pub const ARM_DELAY: Duration = Duration::from_millis(500);

/// Paints before the detail's rows count: a page cover takes effect a frame late.
const SETTLE_PAINTS: u32 = 2;

/// Tallest the detail box grows before it scrolls.
const DETAIL_MAX_HEIGHT: f32 = 360.0;

/// Whether one Approve button has sat enabled at one position, and since when.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Arm {
    at: Option<(Bounds<Pixels>, Instant)>,
}

impl Arm {
    /// The button was painted at `bounds`, `enabled` or not, at `now`. Disabled
    /// or moved starts the wait over.
    pub fn observe(&mut self, enabled: bool, bounds: Bounds<Pixels>, now: Instant) {
        if !enabled {
            self.at = None;
        } else if self.at.is_none_or(|(b, _)| b != bounds) {
            self.at = Some((bounds, now));
        }
    }

    /// Enabled and still for the whole delay.
    pub fn armed(&self, now: Instant) -> bool {
        self.at.is_some_and(|(_, since)| now.saturating_duration_since(since) >= ARM_DELAY)
    }

    /// Whether a press that began at `pressed` may approve: the button was
    /// already enabled and still, where it is now, for the delay by then.
    pub fn check(&self, pressed: Instant) -> Result<(), &'static str> {
        match self.at {
            None => Err("Approve is not enabled"),
            Some((_, since)) if pressed >= since + ARM_DELAY => Ok(()),
            Some(_) => Err("Approve was pressed before it had been still for half a second; press it again"),
        }
    }
}

/// A left mouse-down on an Approve button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Press {
    pub at: Instant,
    pub source: Source,
}

/// One open modal: everything Approve depends on belongs to this instance.
pub struct Modal {
    window: Option<WindowId>,
    card: Rc<Card>,
    print: u64,
    coverage: Coverage,
    paints: u32,
    /// Per option index.
    arms: Vec<Arm>,
    presses: Vec<Option<Press>>,
    focus: Option<FocusHandle>,
    busy: bool,
    status: Option<Result<String, String>>,
}

impl Modal {
    pub fn new(card: Card, window: Option<WindowId>, focus: Option<FocusHandle>) -> Self {
        let n = card.options.len();
        Self {
            window,
            print: card::fingerprint(&card),
            card: Rc::new(card),
            coverage: Coverage::default(),
            paints: 0,
            arms: vec![Arm::default(); n],
            presses: vec![None; n],
            focus,
            busy: false,
            status: None,
        }
    }

    /// Rows `top..bottom` of the detail were inside the visible area. Before
    /// the modal has settled they don't count. True when that completed it.
    pub fn observe_detail(&mut self, height: f32, top: f32, bottom: f32) -> bool {
        self.paints > SETTLE_PAINTS && self.coverage.observe(height, top, bottom)
    }

    pub fn read_all(&self) -> bool {
        self.coverage.complete()
    }

    /// Whether the Approve for option `index` is drawn enabled.
    pub fn approve_enabled(&self, index: usize) -> bool {
        !self.busy && self.coverage.complete() && card::approve_blocked(&self.card, index).is_none()
    }

    /// Whether `click` on the Approve for option `index` may send.
    pub fn may_approve(&self, index: usize, click: &ClickEvent) -> Result<(), String> {
        if !matches!(click, ClickEvent::Mouse(_)) {
            return Err("Approve takes a click with the trackpad or mouse, never a key".into());
        }
        if self.busy {
            return Err("a decision for this approval is already being sent".into());
        }
        if let Some(reason) = card::approve_blocked(&self.card, index) {
            return Err(reason);
        }
        if !self.coverage.complete() {
            return Err("read the whole detail first: scroll it to the end".into());
        }
        let press = self.presses.get(index).copied().flatten().ok_or("Approve was not pressed")?;
        hardware::allowed(press.source)?;
        self.arms.get(index).ok_or("that option is no longer listed")?.check(press.at).map_err(str::to_owned)
    }
}

thread_local! {
    static OPEN: RefCell<Option<Modal>> = const { RefCell::new(None) };
}

/// Opens `modal` unless one is already open in its window (one at a time; one
/// open in another window is replaced). False when it did not open.
pub fn begin(modal: Modal) -> bool {
    OPEN.with_borrow_mut(|open| {
        if open.as_ref().is_some_and(|m| m.window == modal.window) {
            return false;
        }
        *open = Some(modal);
        true
    })
}

/// Shuts the modal. Never approves.
pub fn close() {
    OPEN.with_borrow_mut(|open| *open = None);
}

/// Runs `f` on the open modal.
pub fn with_open<R>(f: impl FnOnce(&mut Modal) -> R) -> Option<R> {
    OPEN.with_borrow_mut(|open| open.as_mut().map(f))
}

/// The summary card's Review: opens the modal on `card` in this window.
pub fn open(card: Card, window: &mut Window, cx: &mut App) {
    hardware::install();
    let focus = cx.focus_handle();
    if begin(Modal::new(card, Some(window.window_handle().window_id()), Some(focus.clone()))) {
        window.focus(&focus, cx);
    }
    window.refresh();
}

/// What the window root draws: the open modal, if it belongs to this window
/// and its item is still the one it opened on. `cover` hides browser pages
/// under it (none in a build without them).
pub fn layer(cover: Option<AnyElement>, window: &mut Window) -> Option<AnyElement> {
    let here = window.window_handle().window_id();
    let (shown, print, busy) = with_open(|m| (m.window.is_none_or(|w| w == here)).then(|| (m.card.clone(), m.print, m.busy))).flatten()?;
    if !busy && !matches!(card::current(&shown.id), Lookup::Found(now) if card::fingerprint(&now) == print) {
        // The item changed or went: what was read is no longer what Approve would answer.
        close();
        return None;
    }
    Some(deferred(backdrop(cover, &shown)).with_priority(MODAL_PRIORITY).into_any_element())
}

fn backdrop(cover: Option<AnyElement>, shown: &Rc<Card>) -> impl IntoElement {
    div()
        .id("astrolabe-approval-backdrop")
        .absolute()
        .inset_0()
        .occlude()
        .bg(gpui::black().opacity(0.55))
        .flex()
        .items_center()
        .justify_center()
        .on_mouse_down(MouseButton::Left, |_, window, _| {
            close();
            window.refresh();
        })
        .children(cover)
        .child(panel(shown))
}

fn panel(shown: &Rc<Card>) -> impl IntoElement {
    let (focus, busy, read_all, status, enabled) = with_open(|m| {
        let enabled: Vec<bool> = (0..m.card.options.len()).map(|i| m.approve_enabled(i)).collect();
        (m.focus.clone(), m.busy, m.read_all(), m.status.clone(), enabled)
    })
    .unwrap_or_default();
    let now = Instant::now();
    let armed: Vec<bool> = with_open(|m| m.arms.iter().map(|a| a.armed(now)).collect()).unwrap_or_default();
    let blocked = (0..shown.options.len()).find_map(|i| card::approve_blocked(shown, i));
    let row = div().flex().flex_row().flex_wrap().items_center().gap(px(6.)).children(card::buttons(shown).into_iter().enumerate().map(|(n, b)| {
        let label = card::visible(&b.label, false);
        let id = format!("astrolabe-modal-{}-button-{n}", shown.id);
        match b.action {
            Action::Approve(i) => approve_button(id, label, i, enabled.get(i).copied().unwrap_or(false), armed.get(i).copied().unwrap_or(false)).into_any_element(),
            Action::Deny => {
                let denied = shown.clone();
                card::button(id, label, false, !busy)
                    .on_click(move |_, window, cx| {
                        close();
                        card::deny(&denied, window, cx);
                    })
                    .into_any_element()
            }
        }
    }));
    let close_button = card::button(format!("astrolabe-modal-{}-close", shown.id), "Close".into(), false, true).on_click(|_, window, _| {
        close();
        window.refresh();
    });
    card::frame()
        .id("astrolabe-approval-panel")
        .when_some(focus, |el, focus| el.track_focus(&focus))
        .key_context("AstrolabeApproval")
        .on_key_down(|ev: &KeyDownEvent, window, cx| {
            if ev.keystroke.key == "escape" {
                close();
                window.refresh();
            }
            cx.stop_propagation();
        })
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .w(px(640.))
        .max_w(gpui::relative(0.92))
        .child(canvas(|_, _, _| {}, |_, (), window, _| settle(window)).absolute().size_0())
        .child(card::header(shown))
        .child(card::title(shown))
        .child(card::small(card::size_line(shown)))
        .child(detail_box(shown))
        .when_some(blocked, |el, reason| el.child(div().w_full().text_size(px(11.)).text_color(crate::settings::color("blocked")).child(SharedString::from(reason))))
        .when(!read_all, |el| el.child(card::small("Scroll the detail to its end to enable Approve.".to_owned())))
        .child(div().flex().flex_row().items_center().gap(px(6.)).child(row).child(close_button))
        .children(card::status_line(status))
}

/// Counts the modal's paints, and asks for frames until it has settled.
fn settle(window: &mut Window) {
    let settling = with_open(|m| {
        m.paints = m.paints.saturating_add(1);
        m.paints <= SETTLE_PAINTS
    })
    .unwrap_or(false);
    if settling {
        window.on_next_frame(|window, _| window.refresh());
    }
}

fn detail_box(shown: &Rc<Card>) -> impl IntoElement {
    let text = if shown.detail.is_empty() { "(empty)".to_owned() } else { card::visible(&shown.detail, true) };
    div()
        .id("astrolabe-approval-detail")
        .w_full()
        .max_h(px(DETAIL_MAX_HEIGHT))
        .overflow_y_scroll()
        .rounded(px(5.))
        .bg(crate::settings::color("raised"))
        .child(
            div()
                .relative()
                .w_full()
                .px(px(6.))
                .py(px(4.))
                .font_family(SharedString::from(crate::settings::terminal_font()))
                .text_size(px(11.5))
                .text_color(crate::settings::color("foreground"))
                .child(SharedString::from(text))
                .child(canvas(|_, _, _| {}, |bounds, (), window, _| detail_painted(bounds, window)).absolute().top_0().left_0().size_full()),
        )
}

/// The detail's text was painted at `bounds`: count the rows inside the
/// visible area, and redraw once when that completes the reading.
fn detail_painted(bounds: Bounds<Pixels>, window: &mut Window) {
    let Some((top, bottom)) = card::visible_rows(bounds, window.content_mask().bounds) else {
        return;
    };
    if with_open(|m| m.observe_detail(f32::from(bounds.size.height), top, bottom)).unwrap_or(false) {
        window.on_next_frame(|window, _| window.refresh());
    }
}

fn approve_button(id: String, label: String, index: usize, enabled: bool, armed: bool) -> impl IntoElement {
    card::button(id, label, true, enabled && armed)
        .on_mouse_down(MouseButton::Left, move |_, _, _| {
            let press = Press { at: Instant::now(), source: hardware::take_press() };
            with_open(|m| {
                if let Some(slot) = m.presses.get_mut(index) {
                    *slot = Some(press);
                }
            });
        })
        .on_click(move |click, window, cx| approve_click(index, click, window, cx))
        .child(canvas(|_, _, _| {}, move |bounds, (), window, _| button_painted(index, bounds, window)).absolute().top_0().left_0().size_full())
}

/// An Approve button was painted at `bounds`: note where, and redraw until it arms.
fn button_painted(index: usize, bounds: Bounds<Pixels>, window: &mut Window) {
    let now = Instant::now();
    let waiting = with_open(|m| {
        let enabled = m.approve_enabled(index);
        m.arms.get_mut(index).is_some_and(|arm| {
            arm.observe(enabled, bounds, now);
            enabled && !arm.armed(now)
        })
    })
    .unwrap_or(false);
    if waiting {
        window.on_next_frame(|window, _| window.refresh());
    }
}

fn approve_click(index: usize, click: &ClickEvent, window: &mut Window, cx: &mut App) {
    let sending = with_open(|m| {
        let line = m.may_approve(index, click).and_then(|()| card::request(&m.card, &Action::Approve(index)));
        match &line {
            Ok(_) => {
                m.busy = true;
                m.status = None;
            }
            Err(e) => m.status = Some(Err(e.clone())),
        }
        line.map(|line| (line, m.card.id.clone()))
    });
    window.refresh();
    let Some(Ok((line, id))) = sending else {
        if let Some(Err(e)) = sending {
            tracing::warn!("astrolabe: an Approve click was refused: {e}");
        }
        return;
    };
    card::approve_sent(&id);
    let answered = id.clone();
    card::send(line, id, window, cx, move |result| {
        card::approve_answered(&answered, result.clone());
        OPEN.with_borrow_mut(|open| {
            if open.as_ref().is_some_and(|m| m.card.id == answered) {
                if result.is_ok() {
                    *open = None;
                } else if let Some(m) = open.as_mut() {
                    m.busy = false;
                    m.status = Some(result);
                }
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fork::astrolabe_card::tests::{found, item, shown_of, state};
    use gpui::{KeyboardButton, KeyboardClickEvent, MouseClickEvent, point, size};

    fn card() -> Card {
        found(&state(serde_json::json!([item("rm -rf build")])), "apr_1")
    }

    fn bounds(x: f32, y: f32) -> Bounds<Pixels> {
        Bounds { origin: point(px(x), px(y)), size: size(px(80.), px(24.)) }
    }

    /// A modal where everything but the click itself holds: read, armed, pressed on hardware.
    fn ready(t0: Instant) -> Modal {
        let mut m = Modal::new(card(), None, None);
        m.paints = SETTLE_PAINTS + 1;
        assert!(m.observe_detail(40.0, 0.0, 40.0));
        let enabled = m.approve_enabled(0);
        m.arms[0].observe(enabled, bounds(0.0, 0.0), t0);
        m.presses[0] = Some(Press { at: t0 + ARM_DELAY, source: Source::Hardware });
        m
    }

    fn mouse() -> ClickEvent {
        ClickEvent::Mouse(MouseClickEvent::default())
    }

    // Above popups, toasts (one above popups) and tooltips (200), at compile time.
    const _: () = assert!(MODAL_PRIORITY == usize::MAX && MODAL_PRIORITY > gpui_base::POPUP_PRIORITY + 1 && MODAL_PRIORITY > 200);

    #[test]
    fn the_modal_paints_above_every_layer_a_mod_reaches() {
        // The private priorities, read from their sources: toasts, tooltips, dialogs.
        let root = include_str!("../../crates/herdr-shell/src/root.rs");
        assert!(root.contains("const TOAST_PRIORITY: usize = POPUP_PRIORITY + 1;"), "toast priority changed: recheck MODAL_PRIORITY");
        let tooltip = include_str!("../../vendor/gpui-kit/crates/base/src/tooltip.rs");
        assert!(tooltip.contains("const TOOLTIP_PRIORITY: usize = 200;"), "tooltip priority changed: recheck MODAL_PRIORITY");
        let dialog = include_str!("../../vendor/gpui-kit/crates/base/src/dialog.rs");
        assert!(dialog.contains(".with_priority(10 + self.layer)"), "dialog priority changed: recheck MODAL_PRIORITY");
        let popup = include_str!("../../vendor/gpui-kit/crates/base/src/popup.rs");
        for (name, src) in [("root.rs", root), ("tooltip.rs", tooltip), ("dialog.rs", dialog), ("popup.rs", popup)] {
            for call in src.split(".with_priority(").skip(1) {
                assert!(!call.starts_with("usize::MAX"), "{name} paints at usize::MAX too");
            }
        }
    }

    /// Coverage belongs to one open modal: reopening starts over, and two instances share nothing.
    #[test]
    fn coverage_resets_each_open_and_is_not_shared() {
        close();
        assert!(begin(Modal::new(card(), None, None)));
        assert!(!begin(Modal::new(card(), None, None)), "one modal at a time");
        with_open(|m| {
            m.paints = SETTLE_PAINTS + 1;
            assert!(m.observe_detail(40.0, 0.0, 40.0));
        });
        assert_eq!(with_open(|m| m.read_all()), Some(true));
        close();
        assert!(begin(Modal::new(card(), None, None)));
        assert_eq!(with_open(|m| m.read_all()), Some(false), "a new open starts unread");
        close();
        let mut a = Modal::new(card(), None, None);
        let b = Modal::new(card(), None, None);
        a.paints = SETTLE_PAINTS + 1;
        a.observe_detail(40.0, 0.0, 40.0);
        assert!(a.read_all() && !b.read_all());
    }

    #[test]
    fn rows_painted_before_the_modal_settles_do_not_count() {
        let mut m = Modal::new(card(), None, None);
        assert!(!m.observe_detail(40.0, 0.0, 40.0));
        assert!(!m.read_all());
    }

    /// Approve needs the button enabled and still for 500 ms before the press; a move starts over.
    #[test]
    fn the_arm_delay_refuses_early_and_moved_presses() {
        let t0 = Instant::now();
        let mut arm = Arm::default();
        assert!(arm.check(t0 + ARM_DELAY * 4).is_err(), "never enabled");
        arm.observe(true, bounds(0.0, 0.0), t0);
        assert!(arm.check(t0 + Duration::from_millis(499)).is_err());
        assert!(arm.check(t0 + ARM_DELAY).is_ok());
        assert!(!arm.armed(t0 + Duration::from_millis(499)) && arm.armed(t0 + ARM_DELAY));
        // Repainted in place: still armed from t0.
        arm.observe(true, bounds(0.0, 0.0), t0 + Duration::from_millis(700));
        assert!(arm.check(t0 + ARM_DELAY).is_ok());
        // Moved (the list shifted): the wait starts again from the move.
        let moved = t0 + Duration::from_millis(800);
        arm.observe(true, bounds(0.0, 30.0), moved);
        assert!(arm.check(t0 + Duration::from_millis(900)).is_err(), "pressed 100 ms after the move");
        assert!(arm.check(moved + ARM_DELAY).is_ok());
        // Disabled: refused until enabled and still again.
        arm.observe(false, bounds(0.0, 30.0), moved + ARM_DELAY);
        assert!(arm.check(moved + ARM_DELAY * 2).is_err());
        // Through the modal: a press before the delay is refused.
        let mut m = ready(t0);
        m.presses[0] = Some(Press { at: t0 + Duration::from_millis(100), source: Source::Hardware });
        assert!(m.may_approve(0, &mouse()).is_err());
    }

    /// No key approves: a keyboard click is refused, Enter or Space.
    #[test]
    fn enter_and_space_never_approve() {
        let m = ready(Instant::now());
        assert_eq!(m.may_approve(0, &mouse()), Ok(()));
        for button in [KeyboardButton::Enter, KeyboardButton::Space] {
            let key = ClickEvent::Keyboard(KeyboardClickEvent { button, bounds: bounds(0.0, 0.0) });
            assert!(m.may_approve(0, &key).is_err(), "{button:?}");
        }
    }

    /// Only a hardware press approves: posted with a foreign pid or unknown is refused.
    #[test]
    fn a_posted_or_unknown_press_never_approves() {
        let t0 = Instant::now();
        for source in [Source::Posted(4242), Source::Unknown] {
            let mut m = ready(t0);
            m.presses[0] = Some(Press { at: t0 + ARM_DELAY, source });
            assert!(m.may_approve(0, &mouse()).is_err(), "{source:?}");
        }
        let mut m = ready(t0);
        m.presses[0] = None;
        assert!(m.may_approve(0, &mouse()).is_err(), "no press");
    }

    #[test]
    fn an_oversized_detail_shows_approve_disabled_with_the_reason() {
        let big = found(&state(serde_json::json!([item(&"x".repeat(5000))])), "apr_1");
        let mut m = Modal::new(big, None, None);
        m.paints = SETTLE_PAINTS + 1;
        m.observe_detail(40.0, 0.0, 40.0);
        assert!(!m.approve_enabled(0));
        assert!(m.may_approve(0, &mouse()).unwrap_err().contains("4096"));
    }

    /// The modal approves exactly the six strings it drew.
    #[test]
    fn the_modal_sends_the_rendered_shown_text() {
        let m = ready(Instant::now());
        let line = card::request(&m.card, &Action::Approve(0)).unwrap();
        assert_eq!(
            shown_of(&line),
            serde_json::json!({"title": "Bash", "detail": "rm -rf build", "option_label": "Allow once", "session_id": "cc-1", "harness": "claude-code", "kind": "tool"})
        );
    }

    struct Host;

    impl gpui::Render for Host {
        fn render(&mut self, window: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
            div().size_full().relative().children(layer(None, window))
        }
    }

    /// Drawn in a window: Enter and Space send nothing, Escape closes, nothing is approved.
    #[gpui::test]
    fn keys_in_the_open_modal_never_approve(cx: &mut gpui::TestAppContext) {
        card::TEST_STATE.with_borrow_mut(|s| *s = Some(state(serde_json::json!([item("rm -rf build")]))));
        card::SENT.with_borrow_mut(Vec::clear);
        close();
        let (_view, cx) = cx.add_window_view(|_, _| Host);
        cx.update(|window, cx| open(card(), window, cx));
        for _ in 0..4 {
            cx.update(|window, _| window.refresh());
            cx.run_until_parked();
        }
        assert_eq!(with_open(|m| m.paints > SETTLE_PAINTS), Some(true), "the modal painted");
        assert_eq!(with_open(|m| m.read_all()), Some(true), "a short detail is read once settled");
        cx.simulate_keystrokes("enter space");
        cx.run_until_parked();
        assert!(card::SENT.with_borrow(Vec::is_empty), "a key sent {:?}", card::SENT.with_borrow(Clone::clone));
        assert!(with_open(|_| ()).is_some(), "still open");
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(with_open(|_| ()).is_none(), "escape closes");
        assert!(card::SENT.with_borrow(Vec::is_empty));
        card::TEST_STATE.with_borrow_mut(|s| *s = None);
    }
}
