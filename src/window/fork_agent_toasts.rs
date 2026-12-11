//! FORK(agent-toasts): one toast per agent. Upstream opens a new toast for
//! every alert, so an agent that blocks, finishes and blocks again stacks
//! three cards. Here an agent's toast has a fixed overlay id, and a new alert
//! for that agent (or one of its sub-agents) replaces the card that is up.
//! The timings follow the notification design: "needs you" stays 8 s,
//! "finished" 3 s. In the astrolabe layout the card is the quiet one-line card
//! (`FORK(toast-quiet)`): opened frameless in a 44 px slot, drawn by
//! `astrolabe-toast`, with "needs you" cards kept above "finished" ones. A program's own notice (OSC 9/777, `FORK(harness-alerts)`)
//! is folded into the same toast as its second line. `src/window.rs` carries
//! the call site in `alert` and the tick in `tend_terminals`.

use super::*;

/// FORK(toast-on-finish): the layout switch that keeps "finished" cards.
const FINISH_OPTION: &str = "toast_on_finish";

/// How long an agent's toast stays, by alert.
pub(super) fn agent_toast_ms(alert: model::Alert) -> u64 {
    match alert {
        model::Alert::Blocked => 8000,
        model::Alert::Done => 3000,
    }
}

/// FORK(toast-quiet): the quiet card's slot height before zoom: the card is
/// 36 tall, with 4 above and below for its shadow and its 4 px drop-in
/// (the slot clips what spills).
const QUIET_SLOT_H: f64 = 44.0;

/// FORK(toast-quiet): where a new "finished" card goes among the toasts up,
/// given each toast's `kind` oldest first (the new card last): before the
/// first "needs you" card, so the stack (drawn newest on top) keeps those on
/// top. `None`: it stays where it is.
pub(super) fn finished_slot(kinds: &[Option<&str>]) -> Option<usize> {
    let (new, older) = kinds.split_last()?;
    if *new != Some("finished") {
        return None;
    }
    older.iter().position(|k| *k == Some("needs"))
}

/// The overlay id of the toast for the agent at `home` (its top agent's
/// terminal). Fixed, so the next alert finds and replaces it.
pub(super) fn agent_toast_id(home: &str) -> String {
    format!("agent-toast:{home}")
}

/// The toast's second line: the program's own notice (if any), then where
/// the agent is.
pub(super) fn agent_toast_body(harness: Option<&str>, place: Option<&str>) -> Value {
    match (harness.filter(|h| !h.is_empty()), place.filter(|p| !p.is_empty())) {
        (Some(h), Some(p)) => json!(format!("{h} · {p}")),
        (Some(one), None) | (None, Some(one)) => json!(one),
        (None, None) => Value::Null,
    }
}

/// The card's words for an alert: its kind (the toast mod's dot), its
/// title and its button.
pub(super) fn agent_toast_card(who: &str, alert: model::Alert) -> (&'static str, String, &'static str) {
    match alert {
        model::Alert::Blocked => ("needs", format!("{who} needs you"), "Review"),
        model::Alert::Done => ("finished", format!("{who} finished"), "Go to"),
    }
}

/// The chip naming the agent's program ("claude", "codex"), or none when
/// Herdr doesn't ship it.
pub(super) fn agent_toast_source(app: Option<&str>) -> Option<String> {
    let name = crate::programs::agent_name(app);
    (name != "other" && name != "unknown").then_some(name)
}

impl AppWindow {
    /// The props of the toast up for the agent at `home`, if one is.
    fn agent_toast_up(&self, home: &str) -> Option<Value> {
        let id = agent_toast_id(home);
        self.overlays.iter().any(|o| o.id == id).then(|| self.copies.get(&format!("overlay:{id}")).map(|c| c.inst.props.clone())).flatten()
    }

    /// Shows `notification` as the toast of the agent at `home`, in place of
    /// any toast that agent already has up. Its `body` is where the agent is;
    /// a program notice (`harness`) that the replaced toast carried stays,
    /// shown before it.
    pub(super) fn open_agent_toast(&mut self, home: &str, alert: model::Alert, mut notification: Value, window: &mut Window, cx: &mut Context<Self>) {
        let id = agent_toast_id(home);
        let up = self.agent_toast_up(home);
        // FORK(toast-on-finish): with the layout's switch off, a finish opens
        // no card. It clears the agent's card only once nothing under that
        // agent still needs you (a sub-agent can finish while the top waits).
        if alert == model::Alert::Done && !self.toast_on_finish() {
            let waiting = self.model.agents.iter()
                .any(|(addr, a)| matches!(a.word.as_deref(), Some("blocked" | "error")) && self.root_agent(addr) == home);
            if up.is_some() && !waiting {
                self.remove_overlay(&id, window, cx);
            }
            return;
        }
        if up.is_some() {
            self.remove_overlay(&id, window, cx);
        }
        // A set timeout also turns off astrolabe-toast's own 3.6 s close, so no
        // timer from the replaced card can close this one (same overlay id).
        if notification.get("timeout").is_none() {
            notification["timeout"] = json!(agent_toast_ms(alert));
        }
        // FORK(harness-alerts): the place stays apart, so a later notice can be put before it.
        if notification.get("place").is_none() {
            notification["place"] = notification.get("body").cloned().unwrap_or(Value::Null);
        }
        // A finished agent's earlier notice ("Allow Bash?") is no longer news.
        if alert == model::Alert::Blocked
            && notification.get("harness").is_none()
            && let Some(h) = up.as_ref().and_then(|p| p.get("harness")).filter(|h| h.is_string())
        {
            notification["harness"] = h.clone();
        }
        notification["body"] = agent_toast_body(notification["harness"].as_str(), notification["place"].as_str());
        // FORK(toast-look): the card the design draws: "<task> needs you", the program as a chip, a button.
        let (kind, title, verb) = agent_toast_card(&self.agent_toast_who(home), alert);
        notification["kind"] = json!(kind);
        notification["title"] = json!(title);
        notification["verb"] = json!(verb);
        notification["source"] = json!(agent_toast_source(self.agent_toast_app(home).as_deref()));
        // FORK(desktop-notices): needing the person (or a program's notice) also goes to the system.
        if alert == model::Alert::Blocked {
            self.post_desktop_notice(home, &notification, window, cx);
        }
        let mut spec = json!({ "kind": "toast", "notification": notification });
        // FORK(toast-quiet): astrolabe-toast draws the whole card, one line high.
        let quiet = self.toast_mod() == "astrolabe-toast";
        if quiet {
            spec["frame"] = json!("none");
            spec["height"] = json!(QUIET_SLOT_H);
        }
        self.open_overlay(id, spec, window, cx);
        // Before the cap, so the cap (oldest first) closes a finished card before one that needs you.
        if quiet {
            self.finished_below_needs();
        }
        self.cap_toasts(window, cx); // FORK(toast-max)
    }

    /// FORK(toast-quiet): moves a "finished" card that just opened below the
    /// "needs you" cards (see [`finished_slot`]).
    fn finished_below_needs(&mut self) {
        let toasts: Vec<usize> = self.overlays.iter().enumerate().filter(|(_, o)| o.kind == OverlayKind::Toast).map(|(i, _)| i).collect();
        let kinds: Vec<Option<&str>> = toasts.iter()
            .map(|&i| self.copies.get(&format!("overlay:{}", self.overlays[i].id)).and_then(|c| c.inst.props["kind"].as_str()))
            .collect();
        let Some(at) = finished_slot(&kinds) else { return };
        let (Some(&from), Some(&to)) = (toasts.last(), toasts.get(at)) else { return };
        let card = self.overlays.remove(from);
        self.overlays.insert(to, card);
    }

    /// FORK(toast-on-finish): the layout's `toast_on_finish` switch; on when
    /// the layout has none.
    fn toast_on_finish(&self) -> bool {
        let options = self.chrome.resolve_options(self.person.layouts.get(&self.layout_name).unwrap_or(&Value::Null));
        options.get(FINISH_OPTION).and_then(Value::as_bool).unwrap_or(true)
    }

    /// FORK(harness-alerts): every tick, the programs' own notices (OSC 9,
    /// OSC 777), each folded into its agent's toast: the toast up gets the
    /// notice as its second line (and 8 s again), else one opens for the
    /// agent. Never a second card, none for an agent the person is looking
    /// at, and none for a terminal that isn't an agent.
    pub(super) fn fork_harness_tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let notes = crate::fork::harness_alerts::drain();
        // Notices from before the first listing are old news (as alerts are).
        if notes.is_empty() || !self.listed_once {
            return;
        }
        let visible: HashSet<String> = self.visible_addresses().into_iter().collect();
        // Only agents' notices (a plain shell's go nowhere), and only the
        // latest per agent: one toast rebuild each.
        let mut latest: Vec<(String, String, String)> = Vec::new();
        for (addr, note) in notes {
            // The live report, not the model's `app` (which outlasts the agent's exit).
            let agent = self.live.get(&addr).and_then(|r| r.pointer("/report/app")).and_then(Value::as_str).is_some_and(|a| !a.is_empty());
            if !agent || (self.window_active && visible.contains(&addr)) {
                continue;
            }
            let home = self.root_agent(&addr);
            latest.retain(|(h, _, _)| *h != home);
            latest.push((home, addr, crate::fork::harness_alerts::line(&note)));
        }
        for (home, addr, line) in latest {
            let notification = match self.agent_toast_up(&home) {
                Some(mut p) => {
                    if let Some(o) = p.as_object_mut() {
                        // `timeout` too: a notice gets the "needs you" time again.
                        for key in ["overlay", "fitHeight", "timeout"] {
                            o.remove(key);
                        }
                    }
                    // Its title follows: a notice makes it a "needs you" card.
                    p["harness"] = json!(line);
                    p
                }
                None => json!({
                    "title": self.agent_toast_name(&addr), "place": self.agent_toast_place(&home), "harness": line, "level": "info",
                    "action": { "name": "agent.focus", "args": { "terminal": addr } },
                }),
            };
            self.open_agent_toast(&home, model::Alert::Blocked, notification, window, cx);
        }
    }

    /// Who a card names: the agent's tab when the tab has a name (its task),
    /// else the agent's own name.
    fn agent_toast_who(&self, home: &str) -> String {
        self.model
            .pane_of(home)
            .and_then(|pane| self.model.tab_of(&pane))
            .map(|c| c.name.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| self.agent_toast_name(home))
    }

    /// The agent's program as it reports it (`claude-code`), live or last known.
    fn agent_toast_app(&self, home: &str) -> Option<String> {
        self.live
            .get(home)
            .and_then(|r| r.pointer("/report/app"))
            .and_then(Value::as_str)
            .filter(|a| !a.is_empty())
            .map(str::to_owned)
            .or_else(|| self.model.agents.get(home).and_then(|a| a.app.clone()))
    }

    /// The agent's name, as `alert` names it.
    fn agent_toast_name(&self, addr: &str) -> String {
        let app = self.model.agents.get(addr).and_then(|a| a.app.clone());
        self.live
            .get(addr)
            .and_then(|r| r.get("name").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_owned))
            .or_else(|| app.as_deref().map(crate::programs::name))
            .unwrap_or_else(|| "An agent".into())
    }

    /// Where the agent at `home` is ("space / tab"), as `alert` says it.
    fn agent_toast_place(&self, home: &str) -> Option<String> {
        let pane = self.model.pane_of(home)?;
        let (p, c) = (self.model.space_of(&pane)?, self.model.tab_of(&pane)?);
        Some(format!("{} / {}", self.model.space_name(p, &super::home()), Model::tab_name(p, c)))
    }
}

#[cfg(test)]
mod tests {
    use super::{agent_toast_body, agent_toast_card, agent_toast_id, agent_toast_ms, agent_toast_source, finished_slot};
    use serde_json::json;
    use crate::model;

    #[test]
    fn an_agent_keeps_one_toast_id() {
        assert_eq!(agent_toast_id("t1"), agent_toast_id("t1"));
        assert_ne!(agent_toast_id("t1"), agent_toast_id("t2"));
    }

    #[test]
    fn needing_you_stays_longer_than_finishing() {
        assert_eq!(agent_toast_ms(model::Alert::Blocked), 8000);
        assert_eq!(agent_toast_ms(model::Alert::Done), 3000);
    }

    #[test]
    fn a_finished_card_goes_below_the_cards_that_need_you() {
        let (n, f) = (Some("needs"), Some("finished"));
        assert_eq!(finished_slot(&[n, None, n, f]), Some(0), "below every needs-you card");
        assert_eq!(finished_slot(&[None, n, f]), Some(1), "other toasts keep their place");
        assert_eq!(finished_slot(&[f, None, f]), None, "nothing needs you: it stays newest");
        assert_eq!(finished_slot(&[f, n]), None, "a needs-you card stays on top");
        assert_eq!(finished_slot(&[]), None);
    }

    #[test]
    fn the_notice_comes_before_the_place() {
        assert_eq!(agent_toast_body(Some("Approve a command"), Some("alpha / build")), json!("Approve a command · alpha / build"));
        assert_eq!(agent_toast_body(None, Some("alpha / build")), json!("alpha / build"));
        assert_eq!(agent_toast_body(Some("Approve"), Some("")), json!("Approve"));
        assert_eq!(agent_toast_body(None, None), serde_json::Value::Null);
    }

    #[test]
    fn a_card_says_what_happened_and_what_to_press() {
        assert_eq!(agent_toast_card("Bump the lockfile", model::Alert::Blocked), ("needs", "Bump the lockfile needs you".to_owned(), "Review"));
        assert_eq!(agent_toast_card("Release notes", model::Alert::Done), ("finished", "Release notes finished".to_owned(), "Go to"));
    }

    #[test]
    fn the_chip_names_only_programs_herdr_ships() {
        assert_eq!(agent_toast_source(Some("claude-code")).as_deref(), Some("claude"));
        assert_eq!(agent_toast_source(None), None);
        assert_eq!(agent_toast_source(Some("my-own-thing")), None);
    }
}
