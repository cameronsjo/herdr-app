//! FORK(astrolabe-asks): the Asks panel and the sidebar's Asks row
//! (`defaults/mods/astrolabe-asks`, Linear CAM-2359), drawn by the shipped mod in
//! the real runtime. rows.js's rules are pinned in scripts/fork/astrolabe-asks.test.ts;
//! these check that the native runtime draws them.

use super::fork_needs_you::{astrolabe_layout, draw_with};
use super::*;

// forgectl's own rows, as the background copy publishes them; the panel derives its rows.
const ROWS: &str = "setShared('astrolabe.asks', { at: 1, failure: null, \
    sources: { desk: 'error', asks: 'ok', sweep: 'ok', sweepGeneratedAt: '' }, raw: [\
    { key: '00000000000000d4', kind: 'pr', tag: 'o/r#212', n: 212, worker: 'auth-fix', text: 'clean', at: '2026-12-06T10:00:00Z' },\
    { key: '00000000000003f1', kind: 'desk', tag: '17-rotate-token.sh', worker: 'docs-pass', text: 'Rotate', at: '2026-12-06T10:00:00Z' },\
    { key: '00000000000003f2', kind: 'drain', tag: 'slots-hold', text: 'held', at: '2026-12-06T10:00:00Z' }] });";

/// The panel: the count, the four chips with their counts, a row per ask with Open where
/// there is somewhere to go, and one quiet line per source that could not be read.
#[gpui::test]
fn the_panel_lists_the_asks_with_chips_and_notes(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let (tree, effects, _) = draw_with(cx, "mods/astrolabe-asks", json!({ "overlay": "o1" }), 268, ROWS, astrolabe_layout);
    for want in ["Asks · 3", "All 3", "PRs 1", "Factory 0", "Scripts 1", "PR 212", "Review marked clean · o/r", "from auth-fix", "rotate-token.sh", "asks-open-00000000000000d4", "Scripts are not listed: the desk could not be read.", "Factory orders are not connected yet."] {
        assert!(tree.contains(want), "missing {want}: {tree}");
    }
    assert!(!tree.contains("asks-open-00000000000003f2"), "a held drain has nowhere to open: {tree}");
    assert!(!tree.contains("all clear."), "{tree}");
    assert!(!effects.iter().any(|(name, _)| name == "exec"), "the panel only draws: {effects:?}");
}

/// Nothing waiting after a full read: Sploot and the all-clear words, and still the Factory's note.
#[gpui::test]
fn the_panel_shows_all_clear_with_nothing_waiting(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let empty = "setShared('astrolabe.asks', { at: 1, failure: null, sources: { desk: 'ok', asks: 'ok', sweep: 'ok', sweepGeneratedAt: '' }, raw: [] });";
    let (tree, _, _) = draw_with(cx, "mods/astrolabe-asks", json!({ "overlay": "o1" }), 268, empty, astrolabe_layout);
    for want in ["ASKS · 0", "all clear.", "Nothing is waiting on you.", "Factory orders are not connected yet."] {
        assert!(tree.contains(want), "missing {want}: {tree}");
    }
    // forgectl not answering is not all clear.
    let failed = "setShared('astrolabe.asks', { at: 1, failure: 'forgectl is not installed or did not answer', sources: null, raw: [] });";
    let (tree, _, _) = draw_with(cx, "mods/astrolabe-asks", json!({ "overlay": "o1" }), 268, failed, astrolabe_layout);
    assert!(!tree.contains("all clear.") && tree.contains("The asks could not be read.") && tree.contains("forgectl could not be read"), "{tree}");
}

/// After an absence the panel opens with Since you left above the rows.
#[gpui::test]
fn the_panel_shows_since_you_left_after_an_absence(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let recap = format!(
        "{ROWS} {{ const b = Date.now(); setShared('astrolabe.recap', {{ leftAt: b - 2820000, backAt: b, spend: null, lines: [{{ address: 't1', pane: 'p1', name: 'auth-fix', status: 'blocked', text: 'Asked for you.', wait: 'Waiting 31 min.', go: 'Review' }}] }}); }}"
    );
    let (tree, _, _) = draw_with(cx, "mods/astrolabe-asks", json!({ "overlay": "o1" }), 268, &recap, astrolabe_layout);
    for want in ["SINCE YOU LEFT · 47 MIN", "Mark as read", "auth-fix", "Waiting 31 min.", "Review", "WAITING ON YOU"] {
        assert!(tree.contains(want), "missing {want}: {tree}");
    }
    assert!(tree.find("SINCE YOU LEFT") < tree.find("PR 212"), "the recap comes first: {tree}");
}

/// The sidebar row: the count, the changes while away, all clear, and the rail's count.
#[gpui::test]
fn the_row_counts_the_asks(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let (row, _, _) = draw_with(cx, "mods/astrolabe-asks", json!({ "part": "row" }), 268, ROWS, astrolabe_layout);
    assert!(row.contains("asks-row") && row.contains("\"Asks\"") && row.contains("\"3\""), "{row}");
    // The desk could not be read: the count shows, and the row says the list is partial.
    assert!(row.contains("· partly read"), "{row}");
    let empty = "setShared('astrolabe.asks', { at: 1, raw: [], sources: { desk: 'ok', asks: 'ok', sweep: 'ok', sweepGeneratedAt: '' }, failure: null });";
    let (row, _, _) = draw_with(cx, "mods/astrolabe-asks", json!({ "part": "row" }), 268, empty, astrolabe_layout);
    assert!(row.contains("· all clear"), "{row}");
    // forgectl not answering is not all clear.
    let failed = "setShared('astrolabe.asks', { at: 1, raw: [], sources: null, failure: 'x' });";
    let (row, _, _) = draw_with(cx, "mods/astrolabe-asks", json!({ "part": "row" }), 268, failed, astrolabe_layout);
    assert!(row.contains("· could not read") && !row.contains("all clear"), "{row}");
    let away = format!("{ROWS} {{ const b = Date.now(); setShared('astrolabe.recap', {{ leftAt: b - 2820000, backAt: b, lines: [{{ address: 't1' }}, {{ address: 't2' }}, {{ address: 't3' }}] }}); }}");
    let (row, _, _) = draw_with(cx, "mods/astrolabe-asks", json!({ "part": "row" }), 268, &away, astrolabe_layout);
    assert!(row.contains("· 3 changes while away"), "{row}");
    let (rail, _, _) = draw_with(cx, "mods/astrolabe-asks", json!({ "part": "row" }), 44, ROWS, astrolabe_layout);
    assert!(rail.contains("asks-rail") && !rail.contains("asks-row"), "{rail}");
}

// `forgectl desk status NAME --json --script` for the script detail's two fixtures: one
// whose hash matches, and one changed after it was staged. None for anything else.
pub(super) fn desk_status(args: Option<Value>) -> Option<Value> {
    let args = args?;
    let args = args.as_array()?;
    if args.first() != Some(&json!("desk")) || args.get(1) != Some(&json!("status")) {
        return None;
    }
    let name = args.get(2)?.as_str()?.to_owned();
    let sha = "a".repeat(64);
    let (hash_matches, script_sha) = match name.as_str() {
        "17-rotate-token.sh" => (true, sha.clone()),
        "18-prune.sh" => (false, "b".repeat(64)),
        _ => return None,
    };
    let detail = json!({
        "item": { "name": name, "state": "pending", "sha256": sha, "what": "Rotate", "why": "The token expires today" },
        "staged": { "folder": "/Users/c/src/relay", "terminal": "t9", "pane": "p9" },
        "hash_matches": hash_matches, "script_sha256": script_sha, "script_utf8": true, "script_hidden_runes": 0,
        "script": "#!/bin/sh\nset -e\nrotate-token\n", "output": null,
    });
    Some(json!({ "code": 0, "stdout": detail.to_string(), "stderr": "" }))
}

/// The script detail: the list beside the script, the note, the numbered lines, the full
/// hash, Skip, and no Run.
#[gpui::test]
fn the_script_detail_shows_the_script_and_its_hash_with_no_run(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let props = json!({ "overlay": "o2", "part": "script", "name": "17-rotate-token.sh" });
    let (tree, effects, _) = draw_with(cx, "mods/astrolabe-asks", props, 268, ROWS, astrolabe_layout);
    for want in ["Scripts · 1", "rotate-token.sh", "from docs-pass", "The token expires today", "set -e", "rotate-token", "Hash matches the one recorded when it was queued", &format!("sha256 {}", "a".repeat(64)), "runs in your home folder", "script-skip", "Run it from the desk dashboard"] {
        assert!(tree.contains(want), "missing {want}: {tree}");
    }
    assert!(!tree.contains("\"Run\""), "no Run control: {tree}");
    assert!(effects.iter().all(|(name, args)| name != "exec" || !args.iter().any(|a| a.to_string().contains("\"run\""))), "{effects:?}");
}

/// A script whose bytes changed after it was staged says so.
#[gpui::test]
fn a_changed_script_says_it_cant_be_run(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let props = json!({ "overlay": "o2", "part": "script", "name": "18-prune.sh" });
    let (tree, _, _) = draw_with(cx, "mods/astrolabe-asks", props, 268, ROWS, astrolabe_layout);
    assert!(tree.contains("This script changed after it was staged."), "{tree}");
    assert!(!tree.contains("Hash matches"), "{tree}");
}
