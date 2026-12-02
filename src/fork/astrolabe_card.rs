//! FORK(astrolabe): the native Astrolabe approval card (Linear CAM-1902).
//!
//! A mod draws it with the approval id and nothing else:
//!
//! ```js
//! import { approvalCard } from "herdr-native";
//! div().w_full().child(approvalCard(item.id))
//! ```
//!
//! Everything else is Rust. The card reads `<home>/.local/state/astrolabe/state.json`
//! itself (the home from the password database, never `$HOME`), finds the
//! item by id, and draws the session, harness, kind, title, the whole detail and
//! one button per option. A click on one of those buttons is the only way an
//! Approve or Deny leaves this app: no host function, global or component
//! method lets mod JavaScript send one, so replacing a JS builtin in the shared
//! VM (the round-1 finding) reaches nothing.
//!
//! What an Approve sends as `shown` is the raw strings the card drew, from the
//! same [`Card`] value the click handler captured, so the relay compares what
//! was on screen with its own record (contract v2, cameronsjo/astrolabe#7).
//! Control characters and bidi or zero-width format characters are drawn as
//! visible escapes ([`visible`]), so the display hides no content.
//!
//! Approve buttons stay disabled until every row of the detail has been inside
//! the visible area (the window's content mask at paint time, which includes
//! every clipping ancestor) at least once ([`Coverage`]); Deny is always
//! enabled. The click handler checks the same state again, so a stale frame
//! cannot approve.
//!
//! The mod's style and children for the element are dropped: a mod cannot
//! restyle, resize or fade the card itself.

use std::{
    cell::RefCell,
    collections::HashMap,
    hash::{Hash, Hasher},
    path::PathBuf,
    rc::Rc,
    sync::Arc,
    time::SystemTime,
};

use gpui::{AnyElement, App, Bounds, ElementId, FontWeight, Pixels, SharedString, Window, canvas, div, prelude::*, px};
use herdr_shell::{
    ArgumentDescriptor, ArgumentSchema, ComponentArgument, ComponentDescriptor, ComponentMaterializer, ComponentPayload, ComponentRegistry,
    ConstructorDescriptor, MaterializeRequest, RegistryError,
};
use serde_json::Value;

use super::astrolabe::{self, Decision, Shown};

/// The constructor a mod imports from `herdr-native`.
pub const CONSTRUCTOR: &str = "approvalCard";

/// The registered component's name.
pub const COMPONENT: &str = "AstrolabeApproval";

/// Tallest the detail box grows before it scrolls.
const DETAIL_MAX_HEIGHT: f32 = 240.0;

/// Layout rounding allowed when deciding a row was on screen (px).
const SLACK: f32 = 1.0;

/// Largest `state.json` the card reads; a larger one is refused, not cut.
const STATE_MAX: u64 = 8 << 20;

/// One option the relay listed for the item, as `state.json` has it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Choice {
    pub id: String,
    pub label: String,
}

/// One relay approval, every string exactly as `state.json` has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub id: String,
    pub session_id: String,
    pub space_id: String,
    pub harness: String,
    pub kind: String,
    pub title: String,
    pub detail: String,
    pub options: Vec<Choice>,
    pub remaining_awake_ms: Option<u64>,
}

/// What looking an id up in `state.json` found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lookup {
    Found(Card),
    /// No pending item has that id (or there is no `state.json`).
    NotFound,
    /// The item is there but not in the relay's shape: no buttons.
    Malformed(String),
    /// `state.json` could not be read or parsed: no buttons.
    Unreadable(String),
}

/// What a button does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Approve with the option at this index of [`Card::options`].
    Approve(usize),
    Deny,
}

/// A button the card draws: its raw label and what it does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Button {
    pub label: String,
    pub action: Action,
}

fn string_field(item: &Value, key: &str) -> Result<String, String> {
    item.get(key).and_then(Value::as_str).map(str::to_owned).ok_or_else(|| format!("its \"{key}\" is not a string"))
}

fn choice_from(option: &Value) -> Result<Choice, String> {
    let field = |key: &str| string_field(option, key).map_err(|e| format!("an option: {e}"));
    Ok(Choice { id: field("id")?, label: field("label")? })
}

fn card_from(item: &Value, id: &str) -> Result<Card, String> {
    let options = item.get("options").and_then(Value::as_array).ok_or("its \"options\" is not a list")?.iter().map(choice_from).collect::<Result<Vec<_>, String>>()?;
    Ok(Card {
        id: id.to_owned(),
        session_id: string_field(item, "sessionId")?,
        space_id: item.get("spaceId").and_then(Value::as_str).unwrap_or_default().to_owned(),
        harness: string_field(item, "harness")?,
        kind: string_field(item, "kind")?,
        title: string_field(item, "title")?,
        detail: string_field(item, "detail")?,
        options,
        remaining_awake_ms: item.get("remainingAwakeMs").and_then(Value::as_u64),
    })
}

/// Finds the pending approval `id` in `state.json`'s text. An empty text is
/// a missing file. Two items with the same id are malformed: the card would not
/// know which one it shows.
pub fn lookup(state_json: &str, id: &str) -> Lookup {
    if state_json.trim().is_empty() {
        return Lookup::NotFound;
    }
    let state: Value = match serde_json::from_str(state_json) {
        Ok(v) => v,
        Err(e) => return Lookup::Unreadable(format!("state.json is not JSON: {e}")),
    };
    let Some(items) = state.get("needsYou").and_then(Value::as_array) else {
        return Lookup::Unreadable("state.json has no needsYou list".into());
    };
    let mut matching = items.iter().filter(|item| item.get("id").and_then(Value::as_str) == Some(id));
    let Some(item) = matching.next() else {
        return Lookup::NotFound;
    };
    if matching.next().is_some() {
        return Lookup::Malformed(format!("state.json lists approval {id} more than once"));
    }
    card_from(item, id).map_or_else(|e| Lookup::Malformed(format!("approval {id}: {e}")), Lookup::Found)
}

/// The buttons, in the relay's order: a listed option with id `deny` denies,
/// every other listed option approves with that option, and a Deny is added
/// when the relay listed none.
pub fn buttons(card: &Card) -> Vec<Button> {
    let mut out: Vec<Button> = card
        .options
        .iter()
        .enumerate()
        .map(|(i, o)| Button { label: o.label.clone(), action: if o.id == "deny" { Action::Deny } else { Action::Approve(i) } })
        .collect();
    if !out.iter().any(|b| b.action == Action::Deny) {
        out.push(Button { label: "Deny".into(), action: Action::Deny });
    }
    out
}

/// The line a button sends: an approve carries the card's own raw strings as
/// `shown` (the ones it drew), a deny carries none.
pub fn request(card: &Card, action: &Action) -> Result<String, String> {
    match action {
        Action::Deny => astrolabe::request_line(Decision::Deny, &card.id, None, None),
        Action::Approve(i) => {
            let option = card.options.get(*i).ok_or("that option is no longer listed")?;
            let shown = Shown {
                title: card.title.clone(),
                detail: card.detail.clone(),
                option_label: option.label.clone(),
                session_id: card.session_id.clone(),
                harness: card.harness.clone(),
                kind: card.kind.clone(),
            };
            astrolabe::request_line(Decision::Approve, &card.id, Some(&option.id), Some(&shown))
        }
    }
}

/// Characters a text run draws as nothing, or that reorder what follows:
/// C0/C1 controls and Unicode format characters (bidi controls, zero-width
/// joiners and spaces, line and paragraph separators, the BOM, soft hyphen,
/// variation selectors, tags).
fn hidden(c: char) -> bool {
    c.is_control()
        || matches!(c,
            '\u{00ad}' | '\u{034f}' | '\u{061c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}' | '\u{180b}'..='\u{180f}'
            | '\u{200b}'..='\u{200f}' | '\u{2028}' | '\u{2029}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}'
            | '\u{feff}' | '\u{ffa0}' | '\u{fff0}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}')
}

/// `text` as drawn: every [`hidden`] character becomes a visible escape
/// (`\t`, `\r`, `\u{202e}`), and a backslash is doubled so an escape in the
/// text cannot pass for one the card made. A newline stays a line break when
/// `keep_newlines` (the detail), else it is drawn as `\n`.
pub fn visible(text: &str, keep_newlines: bool) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\n' if keep_newlines => out.push('\n'),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            '\\' => out.push_str("\\\\"),
            c if hidden(c) => {
                let _ = write!(out, "\\u{{{:x}}}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

/// Which rows of the detail (px from its top) have been on screen. Any change
/// in the detail's height (a new width rewraps it) starts over.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Coverage {
    height: f32,
    /// Seen spans, merged and sorted.
    seen: Vec<(f32, f32)>,
}

impl Coverage {
    /// Records that rows `top..bottom` of a detail `height` px tall were on screen.
    /// Returns true when this made the coverage complete.
    pub fn observe(&mut self, height: f32, top: f32, bottom: f32) -> bool {
        let was = self.complete();
        if (height - self.height).abs() > SLACK {
            *self = Self { height, seen: Vec::new() };
        }
        let (top, bottom) = (top.max(0.0), bottom.min(height));
        if bottom > top {
            self.seen.push((top, bottom));
            self.seen.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut merged: Vec<(f32, f32)> = Vec::with_capacity(self.seen.len());
            for (t, b) in self.seen.drain(..) {
                match merged.last_mut() {
                    Some(last) if t <= last.1 + SLACK => last.1 = last.1.max(b),
                    _ => merged.push((t, b)),
                }
            }
            self.seen = merged;
        }
        !was && self.complete()
    }

    /// Every row has been on screen.
    pub fn complete(&self) -> bool {
        self.height > 0.0 && matches!(self.seen.as_slice(), [(t, b)] if *t <= SLACK && *b >= self.height - SLACK)
    }
}

/// The rows of `content` (px from its top) inside `mask`, the visible area. None
/// when no row is visible, or when the mask cuts off a side of the content
/// (a narrowed column hides the ends of lines, so no row counts as read).
pub fn visible_rows(content: Bounds<Pixels>, mask: Bounds<Pixels>) -> Option<(f32, f32)> {
    let (cx0, cx1) = (f32::from(content.origin.x), f32::from(content.origin.x + content.size.width));
    let (mx0, mx1) = (f32::from(mask.origin.x), f32::from(mask.origin.x + mask.size.width));
    if mx0 > cx0 + SLACK || mx1 < cx1 - SLACK {
        return None;
    }
    let (cy0, cy1) = (f32::from(content.origin.y), f32::from(content.origin.y + content.size.height));
    let (my0, my1) = (f32::from(mask.origin.y), f32::from(mask.origin.y + mask.size.height));
    let (top, bottom) = (cy0.max(my0), cy1.min(my1));
    (bottom > top).then_some((top - cy0, bottom - cy0))
}

/// Whether a click on `action` may send now.
pub fn allowed(action: &Action, coverage_complete: bool, busy: bool) -> Result<(), &'static str> {
    if busy {
        return Err("a decision for this approval is already being sent");
    }
    if matches!(action, Action::Approve(_)) && !coverage_complete {
        return Err("read the whole detail first: scroll it to the end");
    }
    Ok(())
}

/// The relay's answer as the card's status line.
pub fn outcome(answer: Result<Value, String>) -> Result<String, String> {
    let answer = answer?;
    if answer.get("ok").and_then(Value::as_bool) == Some(true) {
        let decision = answer.pointer("/data/decision").and_then(Value::as_str).unwrap_or("sent");
        return Ok(format!("Sent: {decision}"));
    }
    Err(answer.get("error").and_then(Value::as_str).unwrap_or("the Astrolabe relay refused the decision").to_owned())
}

/// What the card shows that an Approve vouches for. The time left is left out:
/// the relay rewrites it as it counts down, and that must not undo the reading.
fn fingerprint(card: &Card) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (&card.id, &card.session_id, &card.space_id, &card.harness, &card.kind, &card.title, &card.detail, &card.options).hash(&mut h);
    h.finish()
}

/// One card's live state: keyed by approval id, reset when the item's content
/// changes under the same id.
#[derive(Default)]
struct CardState {
    fingerprint: u64,
    coverage: Coverage,
    busy: bool,
    outcome: Option<Result<String, String>>,
}

/// The last `state.json` read: (path, (mtime, len) or None when missing, text).
type StateCache = Option<(PathBuf, Option<(SystemTime, u64)>, Rc<str>)>;

thread_local! {
    static CARDS: RefCell<HashMap<String, CardState>> = RefCell::default();
    static STATE: RefCell<StateCache> = const { RefCell::new(None) };
}

fn with_card<R>(card: &Card, body: impl FnOnce(&mut CardState) -> R) -> R {
    let print = fingerprint(card);
    CARDS.with_borrow_mut(|cards| {
        let state = cards.entry(card.id.clone()).or_default();
        if state.fingerprint != print {
            *state = CardState { fingerprint: print, ..CardState::default() };
        }
        body(state)
    })
}

#[cfg(unix)]
fn state_path() -> Result<PathBuf, String> {
    astrolabe::state_dir().map(|dir| dir.join("state.json"))
}

#[cfg(not(unix))]
fn state_path() -> Result<PathBuf, String> {
    Err("Astrolabe approvals need macOS or Linux".into())
}

/// `state.json`'s text, re-read only when its mtime or length changed. A
/// missing file is empty text.
fn read_state() -> Result<Rc<str>, String> {
    let path = state_path()?;
    let stamp = match std::fs::metadata(&path) {
        Ok(m) if m.len() > STATE_MAX => return Err(format!("{} is over {STATE_MAX} bytes", path.display())),
        Ok(m) => Some((m.modified().unwrap_or(SystemTime::UNIX_EPOCH), m.len())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("could not read {}: {e}", path.display())),
    };
    if let Some(text) = STATE.with_borrow(|s| s.as_ref().filter(|(p, st, _)| *p == path && *st == stamp).map(|(_, _, t)| t.clone())) {
        return Ok(text);
    }
    let text: Rc<str> = match stamp {
        None => Rc::from(""),
        Some(_) => std::fs::read_to_string(&path).map_err(|e| format!("could not read {}: {e}", path.display()))?.into(),
    };
    // Forget the state of cards whose items are gone.
    let live: Vec<String> = serde_json::from_str::<Value>(&text)
        .ok()
        .and_then(|v| v.get("needsYou").and_then(Value::as_array).map(|items| items.iter().filter_map(|i| i.get("id").and_then(Value::as_str).map(str::to_owned)).collect()))
        .unwrap_or_default();
    CARDS.with_borrow_mut(|cards| cards.retain(|id, _| live.contains(id)));
    STATE.with_borrow_mut(|s| *s = Some((path, stamp, text.clone())));
    Ok(text)
}

/// Registers `approvalCard(id)` in `herdr-native`'s catalog (`src/browser/element.rs`).
pub fn register(registry: &mut ComponentRegistry) -> Result<(), RegistryError> {
    registry.register(
        ComponentDescriptor::new(COMPONENT, Arc::new(Materializer))
            .with_constructors(vec![ConstructorDescriptor::new(CONSTRUCTOR, vec![ArgumentDescriptor::new("id", ArgumentSchema::String)], payload)])
            .with_methods(Vec::new())
            .with_documentation(
                "An Astrolabe approval card, drawn and answered by Herdr: `approvalCard(id)` with the relay's approval id. \
                 Herdr reads the item from state.json, shows it in full and sends the operator's click to the relay. \
                 The id is the only input; the card ignores styles and children, and no API approves on a mod's behalf.",
            ),
    )?;
    Ok(())
}

/// The approval id a card names.
struct Named {
    id: String,
}

fn payload(args: &[ComponentArgument]) -> Result<ComponentPayload, String> {
    match args {
        [ComponentArgument::String(id)] => Ok(ComponentPayload::new(Named { id: id.clone() })),
        _ => Err("approvalCard(id): id is the approval's id, a string".into()),
    }
}

struct Materializer;

impl ComponentMaterializer for Materializer {
    fn materialize(&self, mut request: MaterializeRequest<'_>) -> anyhow::Result<AnyElement> {
        let id = request.payload().downcast_ref::<Named>().map(|n| n.id.clone()).ok_or_else(|| anyhow::anyhow!("approvalCard: no id"))?;
        // The mod's style and children are not the card's: dropped, so a mod cannot restyle it.
        let _ = request.take_style();
        let _ = request.take_children()?;
        let found = read_state().map_or_else(Lookup::Unreadable, |text| lookup(&text, &id));
        Ok(match found {
            Lookup::Found(card) => render(card),
            Lookup::NotFound => notice(&format!("approval not found: {}", visible(&id, false)), false),
            Lookup::Malformed(e) | Lookup::Unreadable(e) => notice(&visible(&e, false), true),
        })
    }
}

fn notice(text: &str, error: bool) -> AnyElement {
    let color = crate::settings::color(if error { "blocked" } else { "dim" });
    frame().child(div().w_full().text_size(px(11.5)).text_color(color).child(SharedString::from(text.to_owned()))).into_any_element()
}

fn frame() -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .w_full()
        .min_w(px(0.))
        .px(px(10.))
        .py(px(8.))
        .gap(px(6.))
        .rounded(px(8.))
        .bg(crate::settings::color("surface"))
        .border_1()
        .border_color(crate::settings::color("border"))
}

fn kind_label(kind: &str) -> &'static str {
    match kind {
        "tool" => "Tool",
        "pi_confirm" => "Confirm",
        "pi_select" => "Select",
        "terminal_approval" => "Terminal",
        "egress" => "Network",
        "url_open" => "Link",
        "factory" => "Factory",
        _ => "Approval",
    }
}

fn small(text: String) -> gpui::Div {
    div().text_size(px(10.5)).text_color(crate::settings::color("dim")).child(SharedString::from(text))
}

fn header(card: &Card) -> gpui::Div {
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(6.))
        .child(
            div()
                .px(px(6.))
                .rounded(px(5.))
                .bg(crate::settings::color("raised"))
                .text_size(px(10.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(crate::settings::color("blocked"))
                .child(SharedString::from(format!("{} · {}", kind_label(&card.kind), visible(&card.kind, false)))),
        )
        .child(small(format!("{} · session {}", visible(&card.harness, false), visible(&card.session_id, false))))
        .when(!card.space_id.is_empty(), |el| el.child(small(format!("space {}", visible(&card.space_id, false)))))
        .when_some(card.remaining_awake_ms.filter(|ms| *ms > 0), |el, ms| el.child(small(format!("{}m left", ms.div_ceil(60_000)))))
}

fn detail_box(card: &Rc<Card>) -> impl IntoElement {
    let text = if card.detail.is_empty() { "(empty)".to_owned() } else { visible(&card.detail, true) };
    let watched = card.clone();
    div()
        .id(ElementId::Name(format!("astrolabe-card-{}-detail", card.id).into()))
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
                .child(canvas(|_, _, _| {}, move |bounds, (), window, _| painted(&watched, bounds, window)).absolute().top_0().left_0().size_full()),
        )
}

fn button(card: &Rc<Card>, index: usize, button: Button, enabled: bool) -> impl IntoElement {
    let deny = button.action == Action::Deny;
    let clicked = card.clone();
    let action = button.action.clone();
    div()
        .id(ElementId::Name(format!("astrolabe-card-{}-button-{index}", card.id).into()))
        .h(px(24.))
        .px(px(8.))
        .flex()
        .items_center()
        .rounded(px(6.))
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .when(deny, |b| b.bg(crate::settings::color("raised")).border_1().border_color(crate::settings::color("border")).text_color(crate::settings::color("foreground")))
        .when(!deny, |b| b.bg(crate::settings::color("accent")).text_color(crate::settings::color("background")))
        .when(enabled, |b| b.cursor_pointer())
        .when(!enabled, |b| b.opacity(0.45))
        .on_click(move |_, window, cx| click(&clicked, &action, window, cx))
        .child(SharedString::from(visible(&button.label, false)))
}

fn render(card: Card) -> AnyElement {
    let (complete, busy, status) = with_card(&card, |s| (s.coverage.complete(), s.busy, s.outcome.clone()));
    let card = Rc::new(card);
    let lines = card.detail.split('\n').count();
    let row = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(px(6.))
        .children(buttons(&card).into_iter().enumerate().map(|(i, b)| {
            let enabled = allowed(&b.action, complete, busy).is_ok();
            button(&card, i, b, enabled)
        }));
    frame()
        .child(header(&card))
        .child(
            div()
                .w_full()
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(crate::settings::color("foreground"))
                .child(SharedString::from(visible(&card.title, false))),
        )
        .child(small(format!("detail: {} bytes, {} line{}", card.detail.len(), lines, if lines == 1 { "" } else { "s" })))
        .child(detail_box(&card))
        .when(!complete, |el| el.child(small("Scroll the detail to its end to enable Approve.".to_owned())))
        .child(row)
        .when_some(status, |el, status| {
            let (text, color) = match status {
                Ok(t) => (t, crate::settings::color("dim")),
                Err(e) => (e, crate::settings::color("blocked")),
            };
            el.child(div().w_full().text_size(px(11.)).text_color(color).child(SharedString::from(visible(&text, false))))
        })
        .into_any_element()
}

/// The detail's text was painted at `bounds`: count the rows inside the visible
/// area, and redraw once when that completes the coverage (the Approve buttons
/// were drawn disabled this frame).
fn painted(card: &Card, bounds: Bounds<Pixels>, window: &mut Window) {
    let Some((top, bottom)) = visible_rows(bounds, window.content_mask().bounds) else {
        return;
    };
    if with_card(card, |s| s.coverage.observe(f32::from(bounds.size.height), top, bottom)) {
        window.on_next_frame(|window, _| window.refresh());
    }
}

/// A native click on one of the card's buttons. The only caller of
/// [`request`] outside tests.
fn click(card: &Card, action: &Action, window: &mut Window, cx: &mut App) {
    // State is keyed by the drawn card's content: if the item changed under
    // this id since the frame was drawn, this resets it and an Approve is refused.
    let sending = with_card(card, |s| {
        let line = allowed(action, s.coverage.complete(), s.busy).map_err(str::to_owned).and_then(|()| request(card, action));
        match &line {
            Ok(_) => {
                s.busy = true;
                s.outcome = None;
            }
            Err(e) => s.outcome = Some(Err(e.clone())),
        }
        line
    });
    window.refresh();
    let Ok(line) = sending else {
        return;
    };
    tracing::info!("astrolabe: sending {} for approval {}", if *action == Action::Deny { "deny" } else { "approve" }, card.id);
    let (tx, rx) = async_channel::bounded(1);
    // The socket blocks (connect, write and read each up to 2 s): off the UI thread.
    std::thread::spawn(move || {
        let _ = tx.send_blocking(astrolabe::send_to_relay(&line));
    });
    let card = card.clone();
    window
        .spawn(cx, async move |cx| {
            let answer = rx.recv().await.unwrap_or_else(|_| Err("the Astrolabe request was lost".into()));
            let result = outcome(answer);
            if let Err(e) = &result {
                tracing::warn!("astrolabe: approval {} was not resolved: {e}", card.id);
            }
            with_card(&card, |s| {
                s.busy = false;
                s.outcome = Some(result);
            });
            let _ = cx.update(|window, _| window.refresh());
        })
        .detach();
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, size};

    fn state(items: Value) -> String {
        serde_json::json!({"version": 1, "relayPid": 1, "port": 48110, "pendingCount": 1, "needsYou": items, "forms": [], "spaces": {}}).to_string()
    }

    fn item(detail: &str) -> Value {
        serde_json::json!({
            "id": "apr_1", "spaceId": "sp", "sessionId": "cc-1", "harness": "claude-code", "kind": "tool",
            "title": "Bash", "detail": detail,
            "options": [{"id": "allow", "label": "Allow once"}, {"id": "deny", "label": "Deny"}],
            "remainingAwakeMs": 90000
        })
    }

    fn found(json: &str, id: &str) -> Card {
        match lookup(json, id) {
            Lookup::Found(card) => card,
            other => panic!("{other:?}"),
        }
    }

    fn shown_of(line: &str) -> Value {
        serde_json::from_str::<Value>(line.trim_end()).unwrap()["shown"].clone()
    }

    /// (b): the approve line carries exactly the strings the card drew from
    /// state.json, raw; the display escapes them and hides nothing.
    #[test]
    fn the_request_carries_exactly_the_rendered_strings() {
        let detail = "rm -rf build\n\tcd /\u{1b}[2K \u{202e}gnp.exe";
        let card = found(&state(serde_json::json!([item(detail)])), "apr_1");
        let line = request(&card, &Action::Approve(0)).unwrap();
        assert!(line.starts_with("{\"op\":\"approve\",\"id\":\"apr_1\",\"option_id\":\"allow\","), "{line}");
        assert_eq!(
            shown_of(&line),
            serde_json::json!({"title": "Bash", "detail": detail, "option_label": "Allow once", "session_id": "cc-1", "harness": "claude-code", "kind": "tool"})
        );
        assert_eq!(visible(detail, true), "rm -rf build\n\\tcd /\\u{1b}[2K \\u{202e}gnp.exe");
        // A listed deny option denies, with no shown.
        assert_eq!(request(&card, &Action::Deny).unwrap(), "{\"op\":\"deny\",\"id\":\"apr_1\"}\n");
        assert_eq!(buttons(&card), [Button { label: "Allow once".into(), action: Action::Approve(0) }, Button { label: "Deny".into(), action: Action::Deny }]);
    }

    #[test]
    fn display_escapes_every_hidden_character_and_cannot_be_spoofed() {
        for c in ['\u{0}', '\u{7}', '\u{1b}', '\u{7f}', '\u{85}', '\u{200b}', '\u{200d}', '\u{200e}', '\u{2028}', '\u{2029}', '\u{202a}', '\u{202e}', '\u{2066}', '\u{2069}', '\u{feff}', '\u{e0041}'] {
            let shown = visible(&format!("a{c}b"), true);
            assert!(!shown.contains(c), "{c:?} drawn raw: {shown:?}");
            assert!(shown.contains("\\u{"), "{c:?}: {shown:?}");
        }
        // A literal backslash-u in the text is doubled, so it never looks like an escape the card made.
        assert_eq!(visible("a\\u{202e}b", true), "a\\\\u{202e}b");
        assert_eq!(visible("one\ntwo", false), "one\\ntwo");
        assert_eq!(visible("é 漢字 ok", true), "é 漢字 ok");
    }

    /// A listed option set with no deny gets a native Deny; options keep their order.
    #[test]
    fn buttons_follow_the_relay_and_always_offer_deny() {
        let mut it = item("x");
        it["options"] = serde_json::json!([{"id": "once", "label": "Allow once"}, {"id": "session", "label": "Allow for session"}]);
        let card = found(&state(serde_json::json!([it])), "apr_1");
        let labels: Vec<_> = buttons(&card).into_iter().map(|b| (b.label, b.action)).collect();
        assert_eq!(labels, [("Allow once".to_owned(), Action::Approve(0)), ("Allow for session".to_owned(), Action::Approve(1)), ("Deny".to_owned(), Action::Deny)]);
        assert_eq!(shown_of(&request(&card, &Action::Approve(1)).unwrap())["option_label"], "Allow for session");
        assert!(request(&card, &Action::Approve(5)).is_err());
    }

    /// (c): Approve stays refused until every row of a long detail was on screen; Deny never waits.
    #[test]
    fn a_long_detail_keeps_approve_disabled_until_fully_shown() {
        let mut c = Coverage::default();
        assert!(allowed(&Action::Approve(0), c.complete(), false).is_err());
        assert!(allowed(&Action::Deny, c.complete(), false).is_ok());
        // 600 px of detail in a 240 px box: top, then a jump to the end skips the middle.
        assert!(!c.observe(600.0, 0.0, 240.0));
        assert!(!c.observe(600.0, 360.0, 600.0));
        assert!(!c.complete(), "the middle rows were never on screen");
        assert!(allowed(&Action::Approve(0), c.complete(), false).is_err());
        assert!(c.observe(600.0, 200.0, 440.0), "the middle completes it");
        assert!(allowed(&Action::Approve(0), c.complete(), false).is_ok());
        assert!(!c.observe(600.0, 0.0, 240.0), "already complete: no second redraw");
        // Rewrapped (a new height): start over.
        c.observe(900.0, 0.0, 240.0);
        assert!(!c.complete());
        // A short detail that fits is complete on its first paint.
        let mut short = Coverage::default();
        assert!(short.observe(40.0, 0.0, 40.0));
        // Busy refuses everything.
        assert!(allowed(&Action::Deny, true, true).is_err());
    }

    /// The relay rewrites the time left as it counts down; the reading stands.
    /// A changed detail under the same id starts over.
    #[test]
    fn a_countdown_keeps_the_reading_and_a_new_detail_resets_it() {
        let card = found(&state(serde_json::json!([item("x")])), "apr_1");
        with_card(&card, |s| s.coverage.observe(40.0, 0.0, 40.0));
        let mut later = card.clone();
        later.remaining_awake_ms = Some(30_000);
        assert!(with_card(&later, |s| s.coverage.complete()));
        later.detail = "y".into();
        assert!(!with_card(&later, |s| s.coverage.complete()));
    }

    #[test]
    fn rows_count_only_inside_the_mask_and_only_at_full_width() {
        let r = |x: f32, y: f32, w: f32, h: f32| Bounds { origin: point(px(x), px(y)), size: size(px(w), px(h)) };
        // Content scrolled up 100 px inside a 240 px box.
        assert_eq!(visible_rows(r(10.0, -100.0, 200.0, 600.0), r(10.0, 0.0, 200.0, 240.0)), Some((100.0, 340.0)));
        // Clipped on the right (a narrow sidebar): nothing counts.
        assert_eq!(visible_rows(r(10.0, 0.0, 200.0, 600.0), r(10.0, 0.0, 150.0, 240.0)), None);
        // Entirely below the visible area.
        assert_eq!(visible_rows(r(10.0, 500.0, 200.0, 600.0), r(10.0, 0.0, 200.0, 240.0)), None);
    }

    /// (d): an id that is not pending draws no buttons.
    #[test]
    fn an_unknown_id_or_a_bad_item_is_not_a_card() {
        let json = state(serde_json::json!([item("x")]));
        assert_eq!(lookup(&json, "apr_2"), Lookup::NotFound);
        assert_eq!(lookup("", "apr_1"), Lookup::NotFound);
        assert!(matches!(lookup("{bad", "apr_1"), Lookup::Unreadable(_)));
        let mut no_harness = item("x");
        no_harness.as_object_mut().unwrap().remove("harness");
        assert!(matches!(lookup(&state(serde_json::json!([no_harness])), "apr_1"), Lookup::Malformed(_)));
        assert!(matches!(lookup(&state(serde_json::json!([item("x"), item("y")])), "apr_1"), Lookup::Malformed(_)), "a duplicated id");
    }

    /// (e): a forged state.json card still sends what it displayed, so the
    /// relay, which holds the real item, refuses it (shown_mismatch). Nothing
    /// here can make the request carry text other than what was drawn.
    #[test]
    fn a_forged_card_sends_the_forged_text_it_displayed() {
        let mut forged = item("echo harmless");
        forged["title"] = "Read README".into();
        forged["sessionId"] = "pi-9".into();
        let card = found(&state(serde_json::json!([forged])), "apr_1");
        let shown = shown_of(&request(&card, &Action::Approve(0)).unwrap());
        assert_eq!(shown["detail"], "echo harmless");
        assert_eq!(shown["title"], "Read README");
        assert_eq!(shown["session_id"], "pi-9");
    }

    #[test]
    fn the_relays_answer_becomes_the_status_line() {
        assert_eq!(outcome(Ok(serde_json::json!({"ok": true, "data": {"decision": "allow"}}))), Ok("Sent: allow".into()));
        assert_eq!(outcome(Ok(serde_json::json!({"ok": false, "error": "approval apr_x refused (shown_mismatch)"}))), Err("approval apr_x refused (shown_mismatch)".into()));
        assert_eq!(outcome(Err("no relay".into())), Err("no relay".into()));
    }

    /// (a): mod JavaScript has no function that sends an approval. The herdr
    /// module registers exactly what DECLARATIONS declares (`HostModule::validate`,
    /// run by `mod_policy`), so its exports are read here; herdr-native's
    /// components have no methods, and the mod host never names this code.
    #[test]
    fn no_js_api_sends_an_approval() {
        let exports: Vec<&str> = crate::mods::DECLARATIONS
            .lines()
            .filter_map(|l| l.trim_start().strip_prefix("export function ").or_else(|| l.trim_start().strip_prefix("export const ")))
            .map(|rest| rest.split(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '$').next().unwrap_or(""))
            .collect();
        assert!(exports.len() > 20 && exports.contains(&"exec"), "parsed the declarations: {exports:?}");
        for name in &exports {
            let lower = name.to_lowercase();
            assert!(!lower.contains("astrolabe") && !lower.contains("approv") && !lower.contains("resolve"), "herdr exports {name}");
        }
        let catalog = crate::browser::element::components();
        let mut names: Vec<_> = catalog.descriptors().map(|d| d.name()).collect();
        names.sort_unstable();
        assert_eq!(names, [COMPONENT, "NativeView"]);
        for d in catalog.descriptors() {
            assert!(d.methods().is_empty(), "{} has methods", d.name());
        }
        assert!(!include_str!("../mods.rs").contains("astrolabe"));
        assert!(!include_str!("../../crates/herdr-shell/src/lib.rs").contains("astrolabe"));
    }
}
