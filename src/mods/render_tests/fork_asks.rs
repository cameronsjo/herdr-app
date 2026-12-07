//! FORK(astrolabe-asks): the Asks panel and the sidebar's Asks row
//! (`defaults/mods/astrolabe-asks`, Linear CAM-2359), drawn by the shipped mod in
//! the real runtime. rows.js's rules are pinned in scripts/fork/astrolabe-asks.test.ts;
//! these check that the native runtime draws them.

use super::fork_needs_you::{astrolabe_layout, draw_with};
use super::*;

const ROWS: &str = "setShared('astrolabe.asks', { at: 1, failure: null, \
    sources: { desk: 'error', asks: 'ok', sweep: 'ok', sweepGeneratedAt: '' }, rows: [\
    { key: '00000000000000d4', kind: 'pr', group: 'pr', label: 'PR 212', title: 'Ready to merge · auth-fix', detail: 'review marked clean', at: null, open: { kind: 'url', url: 'https://github.com/o/r/pull/212' } },\
    { key: '00000000000003f1', kind: 'desk', group: 'script', label: 'Script', title: 'rotate-token.sh', detail: 'from docs-pass', at: null, open: { kind: 'script', name: '17-rotate-token.sh' } },\
    { key: '00000000000003f2', kind: 'drain', group: 'other', label: 'Workers', title: 'held', detail: '', at: null, open: null }] });";

/// The panel: the count, the four chips with their counts, a row per ask with Open where
/// there is somewhere to go, and one quiet line per source that could not be read.
#[gpui::test]
fn the_panel_lists_the_asks_with_chips_and_notes(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let (tree, effects, _) = draw_with(cx, "mods/astrolabe-asks", json!({ "overlay": "o1" }), 268, ROWS, astrolabe_layout);
    for want in ["Asks · 3", "All 3", "PRs 1", "Factory 0", "Scripts 1", "PR 212", "rotate-token.sh", "asks-open-00000000000000d4", "Scripts are not listed: the desk could not be read.", "Factory orders are not connected yet."] {
        assert!(tree.contains(want), "missing {want}: {tree}");
    }
    assert!(!tree.contains("asks-open-00000000000003f2"), "a held drain has nowhere to open: {tree}");
    assert!(!tree.contains("all clear."), "{tree}");
    assert!(!effects.iter().any(|(name, _)| name == "exec"), "the panel only draws: {effects:?}");
}

/// Nothing waiting: Sploot and the all-clear words, and still the Factory's note.
#[gpui::test]
fn the_panel_shows_all_clear_with_nothing_waiting(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let empty = "setShared('astrolabe.asks', { at: 1, failure: null, sources: { desk: 'ok', asks: 'ok', sweep: 'ok', sweepGeneratedAt: '' }, rows: [] });";
    let (tree, _, _) = draw_with(cx, "mods/astrolabe-asks", json!({ "overlay": "o1" }), 268, empty, astrolabe_layout);
    for want in ["ASKS · 0", "all clear.", "Nothing is waiting on you.", "Factory orders are not connected yet."] {
        assert!(tree.contains(want), "missing {want}: {tree}");
    }
}

/// After an absence the panel opens with Since you left above the rows.
#[gpui::test]
fn the_panel_shows_since_you_left_after_an_absence(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let recap = format!(
        "{ROWS} setShared('astrolabe.recap', {{ leftAt: 0, backAt: 2820000, spend: null, lines: [{{ address: 't1', pane: 'p1', name: 'auth-fix', status: 'blocked', text: 'Asked for you.', wait: 'Waiting 31 min.', go: 'Review' }}] }});"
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
    let empty = "setShared('astrolabe.asks', { at: 1, rows: [], sources: null, failure: 'x' });";
    let (row, _, _) = draw_with(cx, "mods/astrolabe-asks", json!({ "part": "row" }), 268, empty, astrolabe_layout);
    assert!(row.contains("· all clear"), "{row}");
    let away = format!("{ROWS} setShared('astrolabe.recap', {{ leftAt: 0, backAt: 1, lines: [{{ address: 't1' }}, {{ address: 't2' }}, {{ address: 't3' }}] }});");
    let (row, _, _) = draw_with(cx, "mods/astrolabe-asks", json!({ "part": "row" }), 268, &away, astrolabe_layout);
    assert!(row.contains("· 3 changes while away"), "{row}");
    let (rail, _, _) = draw_with(cx, "mods/astrolabe-asks", json!({ "part": "row" }), 44, ROWS, astrolabe_layout);
    assert!(rail.contains("asks-rail") && !rail.contains("asks-row"), "{rail}");
}
