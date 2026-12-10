//! FORK(agent-toasts): one toast per agent. Upstream opens a new toast for
//! every alert, so an agent that blocks, finishes and blocks again stacks
//! three cards. Here an agent's toast has a fixed overlay id, and a new alert
//! for that agent (or one of its sub-agents) replaces the card that is up.
//! The timings follow the notification design: "needs you" stays 8 s,
//! "finished" 4 s. `src/window.rs` carries one call site in `alert`.

use super::*;

/// How long an agent's toast stays, by alert.
pub(super) fn agent_toast_ms(alert: model::Alert) -> u64 {
    match alert {
        model::Alert::Blocked => 8000,
        model::Alert::Done => 4000,
    }
}

/// The overlay id of the toast for the agent at `home` (its top agent's
/// terminal). Fixed, so the next alert finds and replaces it.
pub(super) fn agent_toast_id(home: &str) -> String {
    format!("agent-toast:{home}")
}

impl AppWindow {
    /// Shows `notification` as the toast of the agent at `home`, in place of
    /// any toast that agent already has up.
    pub(super) fn open_agent_toast(&mut self, home: &str, alert: model::Alert, mut notification: Value, window: &mut Window, cx: &mut Context<Self>) {
        let id = agent_toast_id(home);
        if self.overlays.iter().any(|o| o.id == id) {
            self.remove_overlay(&id, window, cx);
        }
        // A set timeout also turns off astrolabe-toast's own 3.6 s close, so no
        // timer from the replaced card can close this one (same overlay id).
        if notification.get("timeout").is_none() {
            notification["timeout"] = json!(agent_toast_ms(alert));
        }
        self.open_overlay(id, json!({ "kind": "toast", "notification": notification }), window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::{agent_toast_id, agent_toast_ms};
    use crate::model;

    #[test]
    fn an_agent_keeps_one_toast_id() {
        assert_eq!(agent_toast_id("t1"), agent_toast_id("t1"));
        assert_ne!(agent_toast_id("t1"), agent_toast_id("t2"));
    }

    #[test]
    fn needing_you_stays_longer_than_finishing() {
        assert_eq!(agent_toast_ms(model::Alert::Blocked), 8000);
        assert_eq!(agent_toast_ms(model::Alert::Done), 4000);
    }
}
