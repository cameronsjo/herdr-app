//! FORK(arrange): runs `tab.arrange` (Linear CAM-2384), which puts a tab's
//! panes side by side. The tree work is `crate::fork::arrange`; `src/window.rs`
//! carries only a `FORK(arrange)` call site.

use super::*;
use crate::fork::arrange;

impl AppWindow {
    pub(super) fn fork_arrange(&mut self, a: &Value, active_ctx: Option<String>, _cx: &mut Context<Self>) {
        if Self::arg(a, "how") != Some("side-by-side") {
            return self.fail("tab.arrange: how must be \"side-by-side\"");
        }
        let Some(id) = Self::owned(a, "id").or(active_ctx) else {
            return self.fail("no tab to arrange");
        };
        let Some(space) = self.model.space_of(&id).filter(|s| s.tab(&id).is_some()) else {
            return self.fail(format!("no tab {id:?}"));
        };
        if let Err(error) = self.require_document(space.machine.as_deref()) {
            return self.fail(error);
        }
        // A `terminal.keep` still in flight lands in its tab by the pane tree
        // this replaces: wait for it.
        if self
            .pending_terminals
            .values()
            .any(|p| matches!(&p.change, TerminalChange::Keep { tab, .. } if *tab == id))
        {
            return self.fail("a terminal is still being given a pane here; try again in a moment");
        }
        let Some(tab) = self.model.tab_mut(&id) else {
            return self.fail(format!("no tab {id:?}"));
        };
        match arrange::side_by_side(&tab.root) {
            Err(e) => self.fail(format!("tab.arrange: {e}")),
            Ok(None) => self.answer(Ok(json!({ "ok": true, "changed": false }))),
            Ok(Some(root)) => {
                tab.root = root;
                tab.zoomed = None;
                self.answer(Ok(json!({ "ok": true, "changed": true })));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    /// Runs the window test `name` alone in a process of its own: the
    /// window's tests share one app home.
    fn alone(name: &str) {
        let home =
            crate::test_tmp().join(format!("herdr-fork-arrange-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                &format!("window::fork_arrange::tests::{name}"),
                "--nocapture",
                "--test-threads=1",
            ])
            .env("HERDR_APP_HOME", &home)
            .env("HERDR_TEST_WINDOW", format!("fork_{name}"))
            .output()
            .unwrap();
        let _ = std::fs::remove_dir_all(&home);
        let log = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.status.success() && log.contains("1 passed"), "{log}");
    }

    #[test]
    fn refuses_any_how_but_side_by_side() {
        alone("refuses_how");
    }

    #[test]
    fn clears_zoom_and_keeps_focus() {
        alone("zoom_focus");
    }

    #[test]
    fn refuses_while_a_keep_is_pending() {
        alone("keep_pending");
    }

    /// A window with space s1, tab t1 shown: Row(a, Column(b, c)), a focused.
    fn three_panes(
        cx: &mut gpui::TestAppContext,
    ) -> (gpui::Entity<super::AppWindow>, &mut gpui::VisualTestContext) {
        let (view, cx) = crate::window::tests::open_window(
            cx,
            "unused",
            "",
            json!({
                "id": "context", "type": "block", "content": { "tab": "active" }
            }),
        );
        view.update_in(cx, |this, window, cx| {
            this.model
                .add_space("s1", "one", "/", super::Tab::new("t1", "", "a", "term-a"));
            assert!(this.model.split("a", super::Axis::Row, "b", "term-b"));
            assert!(this.model.split("b", super::Axis::Column, "c", "term-c"));
            for t in ["term-a", "term-b", "term-c"] {
                this.live.insert(t.into(), json!({ "state": "live" }));
            }
            this.model.select_tab("t1");
            this.documents.entry(String::new()).or_default().available = true;
            this.sync(window, cx);
        });
        (view, cx)
    }

    fn pane_ids(this: &super::AppWindow) -> Vec<String> {
        this.model
            .tab("t1")
            .unwrap()
            .root
            .panes()
            .iter()
            .map(|p| p.id.clone())
            .collect()
    }

    #[gpui::test]
    fn refuses_how(cx: &mut gpui::TestAppContext) {
        if std::env::var("HERDR_TEST_WINDOW").as_deref() != Ok("fork_refuses_how") {
            return;
        }
        let (view, cx) = three_panes(cx);
        view.update_in(cx, |this, window, cx| {
            let before = this.model.tab("t1").unwrap().root.clone();
            // A missing `how` is refused by the command table before this runs.
            for args in [json!({}), json!({ "id": "t1", "how": null }), json!({ "how": "" })] {
                let out = this.run_as("tab.arrange", args.clone(), false, window, cx);
                assert!(out.get("error").is_some(), "{args}: {out}");
            }
            for args in [
                json!({ "how": "stacked" }),
                json!({ "how": "side-by-side-ish" }),
                json!({ "id": "t1", "how": "Side-By-Side" }),
            ] {
                let out = this.run_as("tab.arrange", args.clone(), false, window, cx);
                assert_eq!(
                    out,
                    json!({ "error": "tab.arrange: how must be \"side-by-side\"" }),
                    "{args}"
                );
            }
            assert_eq!(this.model.tab("t1").unwrap().root, before);
            // The positive control: the right word changes the tab.
            let out = this.run_as(
                "tab.arrange",
                json!({ "how": "side-by-side" }),
                false,
                window,
                cx,
            );
            assert_eq!(out, json!({ "ok": true, "changed": true }));
            assert_ne!(this.model.tab("t1").unwrap().root, before);
        });
    }

    #[gpui::test]
    fn zoom_focus(cx: &mut gpui::TestAppContext) {
        if std::env::var("HERDR_TEST_WINDOW").as_deref() != Ok("fork_zoom_focus") {
            return;
        }
        let (view, cx) = three_panes(cx);
        view.update_in(cx, |this, window, cx| {
            assert!(this.model.toggle_zoom("b"));
            assert_eq!(this.model.tab("t1").unwrap().focused.as_deref(), Some("b"));
            let out = this.run_as(
                "tab.arrange",
                json!({ "id": "t1", "how": "side-by-side" }),
                false,
                window,
                cx,
            );
            assert_eq!(out, json!({ "ok": true, "changed": true }), "{out}");
            let tab = this.model.tab("t1").unwrap();
            assert_eq!(tab.zoomed, None);
            assert_eq!(tab.focused.as_deref(), Some("b"));
            assert_eq!(pane_ids(this), ["a", "b", "c"]);
            assert_eq!(tab.root.children().len(), 3);
            // Arranged already: nothing changes.
            let out = this.run_as(
                "tab.arrange",
                json!({ "how": "side-by-side" }),
                false,
                window,
                cx,
            );
            assert_eq!(out, json!({ "ok": true, "changed": false }), "{out}");
        });
    }

    #[gpui::test]
    fn keep_pending(cx: &mut gpui::TestAppContext) {
        if std::env::var("HERDR_TEST_WINDOW").as_deref() != Ok("fork_keep_pending") {
            return;
        }
        let (view, cx) = three_panes(cx);
        view.update_in(cx, |this, window, cx| {
            let pending = |tab: &str| super::PendingTerminalChange {
                change: super::TerminalChange::Keep {
                    space: "s1".into(),
                    tab: tab.into(),
                    pane: "p9".into(),
                    name: "x".into(),
                    target: None,
                    axis: super::Axis::Row,
                },
                reply: std::sync::mpsc::channel().1,
            };
            let args = json!({ "id": "t1", "how": "side-by-side" });
            let before = this.model.tab("t1").unwrap().root.clone();
            // A keep for another tab does not stop it.
            this.pending_terminals.insert("term-k".into(), pending("t2"));
            // (checked last, so the tree is still unarranged here)
            this.pending_terminals.clear();
            this.pending_terminals.insert("term-k".into(), pending("t1"));
            let out = this.run_as("tab.arrange", args.clone(), false, window, cx);
            assert!(out.get("error").is_some(), "{out}");
            assert_eq!(this.model.tab("t1").unwrap().root, before);
            this.pending_terminals.clear();
            this.pending_terminals.insert("term-k".into(), pending("t2"));
            let out = this.run_as("tab.arrange", args, false, window, cx);
            assert_eq!(out, json!({ "ok": true, "changed": true }), "{out}");
        });
    }
}
