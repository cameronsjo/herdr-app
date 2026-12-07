//! FORK(astrolabe-session): runs `session.flip`, flipping a pane in place
//! between `Content::Terminal` and `Content::Mod { name: "astrolabe-session", props }`.
//! `src/window.rs` carries only a one-line `FORK(astrolabe-session)` call site.

use super::*;

impl AppWindow {
    pub(super) fn fork_session_flip(&mut self, a: &Value, _cx: &mut Context<Self>) {
        let pane_id = Self::owned(a, "pane").or_else(|| self.model.focused_pane());
        let Some(pane_id) = pane_id else {
            return self.fail("session.flip: no pane to flip");
        };
        let explicit_session = Self::owned(a, "session");

        // Locate the tab containing `pane_id`.
        let mut found_tab: Option<String> = None;
        for sp in &self.model.spaces {
            for tab in &sp.tabs {
                if tab.root.find(&pane_id).is_some() {
                    found_tab = Some(tab.id.clone());
                    break;
                }
            }
            if found_tab.is_some() {
                break;
            }
        }
        let Some(tab_id) = found_tab else {
            return self.fail(format!("session.flip: no pane {pane_id:?}"));
        };

        let Some(tab) = self.model.tab_mut(&tab_id) else {
            return self.fail(format!("session.flip: no tab {tab_id:?}"));
        };
        let Some(node) = tab.root.find_mut(&pane_id) else {
            return self.fail(format!("session.flip: no pane {pane_id:?}"));
        };

        match &mut node.kind {
            crate::layout::Kind::Block { content } => match content.clone() {
                Content::Terminal { terminal } => {
                    let session = explicit_session
                        .or_else(|| {
                            self.live
                                .get(&terminal)
                                .and_then(|r| r.pointer("/labels/astrolabe.session"))
                                .and_then(Value::as_str)
                                .filter(|s| !s.trim().is_empty())
                                .map(str::to_owned)
                        });
                    let Some(session) = session else {
                        return self.fail("session.flip: terminal has no astrolabe.session label and no session argument was given");
                    };
                    if !crate::fork::astrolabe_session::is_valid_session_id(&session) {
                        return self.fail("session.flip: session id must be 1-64 letters, digits, '-' or '_'");
                    }
                    *content = Content::Mod {
                        name: "astrolabe-session".into(),
                        props: json!({ "session": session, "terminal": terminal }),
                    };
                    self.answer(Ok(json!({
                        "ok": true,
                        "pane": pane_id,
                        "mode": "session",
                        "session": session,
                        "terminal": terminal,
                    })));
                }
                Content::Mod { name, props } if name == "astrolabe-session" => {
                    let Some(terminal) = props.get("terminal").and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_owned) else {
                        return self.fail("session.flip: astrolabe-session pane has no underlying terminal to flip back to");
                    };
                    *content = Content::Terminal { terminal: terminal.clone() };
                    self.answer(Ok(json!({
                        "ok": true,
                        "pane": pane_id,
                        "mode": "terminal",
                        "terminal": terminal,
                    })));
                }
                _ => {
                    self.fail("session.flip: pane is neither a terminal nor an astrolabe-session pane");
                }
            },
            _ => self.fail("session.flip: target is not a pane"),
        }
    }
}
