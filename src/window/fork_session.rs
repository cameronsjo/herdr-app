//! FORK(astrolabe-session): runs `session.flip`, flipping a pane in place
//! between `Content::Terminal` and `Content::Mod { name: "astrolabe-session", props }`.
//! `src/window.rs` carries only a one-line `FORK(astrolabe-session)` call site.

use super::*;

#[derive(Debug, PartialEq, Eq)]
enum FlipOutcome {
    ToSession {
        session: String,
        terminal: String,
    },
    ToTerminal {
        terminal: String,
        evicted_session: Option<String>,
    },
}

fn flip_pane_content(
    content: &mut Content,
    explicit_session: Option<&str>,
    terminal_session_label: impl FnOnce(&str) -> Option<String>,
) -> Result<FlipOutcome, &'static str> {
    let explicit_session = explicit_session
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);

    match content.clone() {
        Content::Terminal { terminal } => {
            let session = explicit_session.or_else(|| {
                terminal_session_label(&terminal)
                    .map(|s| s.trim().to_owned())
                    .filter(|s| !s.is_empty())
            });
            let Some(session) = session else {
                return Err(
                    "session.flip: terminal has no astrolabe.session label and no session argument was given",
                );
            };
            if !crate::fork::astrolabe_session::is_valid_session_id(&session) {
                return Err("session.flip: session id must be 1-64 letters, digits, '-' or '_'");
            }
            let props = if terminal.trim().is_empty() {
                json!({ "session": session })
            } else {
                json!({ "session": session, "terminal": terminal })
            };
            *content = Content::Mod { name: "astrolabe-session".into(), props };
            Ok(FlipOutcome::ToSession { session, terminal })
        }
        Content::Mod { name, props } if name == "astrolabe-session" => {
            let Some(terminal) = props
                .get("terminal")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .map(str::to_owned)
            else {
                return Err(
                    "session.flip: astrolabe-session pane has no underlying terminal to flip back to",
                );
            };
            let evicted_session = props
                .get("session")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            *content = Content::Terminal { terminal: terminal.clone() };
            Ok(FlipOutcome::ToTerminal { terminal, evicted_session })
        }
        _ => Err("session.flip: pane is neither a terminal nor an astrolabe-session pane"),
    }
}

impl AppWindow {
    pub(super) fn fork_session_flip(
        &mut self,
        a: &Value,
        window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        let pane_id = Self::owned(a, "pane").or_else(|| self.model.focused_pane());
        let Some(pane_id) = pane_id else {
            return self.fail("session.flip: no pane to flip");
        };
        let explicit_session = Self::owned(a, "session").filter(|s| !s.trim().is_empty());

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

        let live = &self.live;
        let Some(tab) = self.model.tab_mut(&tab_id) else {
            return self.fail(format!("session.flip: no tab {tab_id:?}"));
        };
        let Some(node) = tab.root.find_mut(&pane_id) else {
            return self.fail(format!("session.flip: no pane {pane_id:?}"));
        };

        let result = match &mut node.kind {
            crate::layout::Kind::Block { content } => {
                flip_pane_content(content, explicit_session.as_deref(), |terminal| {
                    live.get(terminal)
                        .and_then(|r| r.pointer("/labels/astrolabe.session"))
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                })
            }
            _ => Err("session.flip: target is not a pane"),
        };

        match result {
            Ok(FlipOutcome::ToSession { session, terminal }) => {
                self.answer(Ok(json!({
                    "ok": true,
                    "pane": pane_id,
                    "mode": "session",
                    "session": session,
                    "terminal": terminal,
                })));
            }
            Ok(FlipOutcome::ToTerminal { terminal, evicted_session }) => {
                // Another pane in this window may still show the session; it shares the
                // retained view, so keep it.
                let still_shown = evicted_session.as_deref().is_some_and(|id| {
                    self.model.spaces.iter().flat_map(|sp| &sp.tabs).any(|tab| {
                        tab.root
                            .walk()
                            .into_iter()
                            .any(|n| crate::fork::astrolabe_session::shown_session(n) == Some(id))
                    })
                });
                if let Some(session_id) = evicted_session.filter(|_| !still_shown) {
                    crate::fork::astrolabe_session::evict_session(
                        window.window_handle().window_id(),
                        &session_id,
                    );
                }
                self.answer(Ok(json!({
                    "ok": true,
                    "pane": pane_id,
                    "mode": "terminal",
                    "terminal": terminal,
                })));
            }
            Err(msg) => self.fail(msg),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{Content, FlipOutcome, flip_pane_content};

    #[test]
    fn blank_explicit_session_falls_back_to_terminal_label_or_fails() {
        let mut content = Content::Terminal { terminal: "term-1".into() };
        let outcome = flip_pane_content(&mut content, Some("   \t "), |t| {
            assert_eq!(t, "term-1");
            Some("sess-from-label".into())
        })
        .expect("should fall back to label");
        assert_eq!(
            outcome,
            FlipOutcome::ToSession {
                session: "sess-from-label".into(),
                terminal: "term-1".into(),
            }
        );

        let mut no_label = Content::Terminal { terminal: "term-2".into() };
        let err = flip_pane_content(&mut no_label, Some("   "), |_| None).unwrap_err();
        assert!(err.contains("no astrolabe.session label"), "{err}");
    }

    #[test]
    fn empty_terminal_id_is_not_stored_in_props_and_cannot_flip_back() {
        let mut content = Content::Terminal { terminal: "   ".into() };
        let outcome = flip_pane_content(&mut content, Some("sess-1"), |_| None).unwrap();
        assert_eq!(
            outcome,
            FlipOutcome::ToSession {
                session: "sess-1".into(),
                terminal: "   ".into(),
            }
        );
        match &content {
            Content::Mod { name, props } => {
                assert_eq!(name, "astrolabe-session");
                assert_eq!(props.get("session").and_then(Value::as_str), Some("sess-1"));
                assert!(
                    props.get("terminal").is_none(),
                    "empty terminal id must not be stored in props: {props}"
                );
            }
            other => panic!("expected Content::Mod, got {other:?}"),
        }

        let err = flip_pane_content(&mut content, None, |_| None).unwrap_err();
        assert!(err.contains("no underlying terminal"), "{err}");
    }

    #[test]
    fn round_trip_terminal_to_session_and_back_reports_evicted_session() {
        let mut content = Content::Terminal { terminal: "term-42".into() };
        let to_session = flip_pane_content(&mut content, Some("sess-42"), |_| None).unwrap();
        assert_eq!(
            to_session,
            FlipOutcome::ToSession {
                session: "sess-42".into(),
                terminal: "term-42".into(),
            }
        );

        let to_terminal = flip_pane_content(&mut content, None, |_| None).unwrap();
        assert_eq!(
            to_terminal,
            FlipOutcome::ToTerminal {
                terminal: "term-42".into(),
                evicted_session: Some("sess-42".into()),
            }
        );
        assert!(matches!(content, Content::Terminal { terminal } if terminal == "term-42"));
    }

    #[test]
    fn non_session_mod_pane_refuses_flip() {
        let mut content = Content::Mod { name: "other-mod".into(), props: json!({}) };
        let err = flip_pane_content(&mut content, Some("sess-1"), |_| None).unwrap_err();
        assert!(err.contains("neither a terminal nor an astrolabe-session pane"), "{err}");
    }

    #[test]
    fn invalid_session_id_is_rejected() {
        let mut content = Content::Terminal { terminal: "term-1".into() };
        let err = flip_pane_content(&mut content, Some("../bad"), |_| None).unwrap_err();
        assert!(err.contains("1-64 letters"), "{err}");
    }

    #[test]
    fn model_recognizes_flipped_session_backing_terminal() {
        let mut model = crate::model::Model::default();
        model.add_space(
            "p1",
            "app",
            "/tmp",
            crate::model::Tab::new("c1", "main", "x1", "term-live-1"),
        );
        let tab = model.tab_mut("c1").expect("tab c1");
        let node = tab.root.find_mut("x1").expect("pane x1");
        let crate::layout::Kind::Block { content } = &mut node.kind else {
            panic!("expected block node");
        };
        flip_pane_content(content, Some("sess-live-1"), |_| None).unwrap();

        assert_eq!(model.pane_of("term-live-1").as_deref(), Some("x1"));
        assert_eq!(model.address_of("x1").as_deref(), Some("term-live-1"));
    }
}
