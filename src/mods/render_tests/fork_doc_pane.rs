//! FORK(astrolabe-doc): the Doc pane (`defaults/mods/astrolabe-doc`, Linear CAM-2389, screen 7):
//! the doc's path and vault, Read, Edit and Split, the outline and the notes linking in, and a
//! comment box with Send (and Approve plan on a plan) that stays shut while the agent can't take
//! a message.

use super::fork_needs_you::{astrolabe_layout, draw_with};
use super::*;

const PLAN: &str = "# Fix the refresh race\\n\\n## Problem\\n\\nTwo refreshes can run at once. See [[session-tokens]].\\n\\n## Approach\\n\\nKeep one in-flight refresh.\\n\\n## Steps\\n\\n1. Add the promise.\\n2. Cover the logout path.\\n";

/// A Doc pane showing a plan in the Work vault, tied to agent `agent` (`t1` is blocked in the
/// fixture, `t2` is done).
fn doc(cx: &mut TestAppContext, agent: &str, extra: &str) -> String {
    cx.update(herdr_shell::init);
    let setup = format!(
        "this.error = null; this.file = '/fixture/Work/plans/auth-fix.md'; this.adopt('{PLAN}'); this.root = '/fixture/Work'; this.vault = 'Work'; this.agent = '{agent}'; \
         this.linksIn = ['/fixture/Work/notes/session-tokens.md', '/fixture/Work/adr/ADR-014 token storage.md']; {extra}"
    );
    let (tree, _, _) = draw_with(cx, "mods/astrolabe-doc", json!({}), 268, &setup, |values| {
        astrolabe_layout(values);
    });
    tree
}

#[gpui::test]
fn the_doc_pane_shows_the_path_vault_agent_views_outline_and_links_in(cx: &mut TestAppContext) {
    let tree = doc(cx, "t2", "");
    for want in [
        "\"plans/auth-fix.md\"", "Vault: Work · linked from Remote task", "doc-mode-Read", "doc-mode-Edit", "doc-mode-Split",
        "doc-outline", "\"Outline\"", "\"Fix the refresh race\"", "\"Problem\"", "\"Approach\"", "\"Steps\"",
        "\"Links in\"", "\"session-tokens\"", "\"ADR-014 token storage\"", "doc-text", "doc-approve", "\"Approve plan\"", "doc-send", "Comment to Remote task",
    ] {
        assert!(tree.contains(want), "missing {want}: {tree}");
    }
    for gone in ["doc-close", "doc-status", "Unsaved"] {
        assert!(!tree.contains(gone), "{gone}: {tree}");
    }
}

/// A blocked agent shows a prompt: the Enter that ends a message would answer it. Send and
/// Approve plan stay drawn but take no click.
#[gpui::test]
fn the_doc_pane_will_not_send_to_an_agent_on_a_prompt(cx: &mut TestAppContext) {
    let tree = doc(cx, "t1", "");
    let lines: Vec<&str> = tree.lines().collect();
    for id in ["doc-send", "doc-approve"] {
        let at = lines.iter().position(|l| l.contains(&format!("\"{id}\""))).unwrap_or_else(|| panic!("no {id}: {tree}"));
        let block: Vec<&str> = lines[at..].iter().take(12).copied().collect();
        let joined = block.join("\n");
        assert!(joined.contains("opacity"), "{id} is not dimmed: {joined}");
        assert!(!joined.contains("on_click"), "{id} takes a click: {joined}");
    }
}

/// No plan, no Approve plan; with no file, the pane lists the folder's docs.
#[gpui::test]
fn the_doc_pane_offers_approve_only_on_a_plan_and_lists_docs_when_bare(cx: &mut TestAppContext) {
    let tree = doc(cx, "t2", "this.file = '/fixture/Work/notes/ideas.md';");
    assert!(!tree.contains("doc-approve"), "{tree}");
    let bare = doc(cx, "t2", "this.file = null; this.folder = '/fixture/Work'; this.recent = ['/fixture/Work/a.md', '/fixture/Work/plans/b.md'];");
    for want in ["doc-pick", "Markdown in ~/Work, newest first", "\"a.md\"", "\"plans/b.md\""] {
        assert!(bare.contains(want), "missing {want}: {bare}");
    }
}
