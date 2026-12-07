//! FORK(astrolabe-tabs): the astrolabe layout's tab row (`defaults/mods/astrolabe-tabs`, Linear
//! CAM-2381): tabs show the group's agent squares and its name, the right end holds the pane
//! toggles that exist, a still dot on a tab holding a blocked agent, then the cost chip (CAM-2386),
//! and nothing else (no +, close, done dot, spinner or panel buttons).

use super::fork_needs_you::{astrolabe_layout, draw_with};
use super::*;

/// The fixture on the astrolabe layout, as a macOS window (`platform`), wide enough for labels,
/// with tab1 blocked and holding a second agent (claude) and whatever `extra` panes.
fn tab_row(cx: &mut TestAppContext, platform: &str, extra: Value, change: impl FnOnce(&mut BTreeMap<String, Value>)) -> String {
    tab_row_with(cx, platform, extra, "", change)
}

/// The same, with `setup` run after the row's init (shared state, say).
fn tab_row_with(cx: &mut TestAppContext, platform: &str, extra: Value, setup: &str, change: impl FnOnce(&mut BTreeMap<String, Value>)) -> String {
    cx.update(herdr_shell::init);
    let (tree, _, _) = draw_with(cx, "mods/astrolabe-tabs", json!({}), 268, &format!("this.rowWidth = 1400; {setup}"), |values| {
        astrolabe_layout(values);
        values.get_mut("window").unwrap()["platform"] = json!(platform);
        values.get_mut("spaces").unwrap()[0]["tabs"][0]["status"] = json!("blocked");
        let panes = values.get_mut("panes").unwrap().as_array_mut().unwrap();
        let claude = json!({"key":"claude", "name":"Claude Code", "icon":null, "tint":true, "tile":null, "color":null, "shell":false, "agent":true});
        panes.push(json!({"pane":"p3","terminal":"t3","tab":"tab1","title":"Review","cwd":"/fixture/project","branch":"main","status":"blocked","app":"claude","program":claude,"focused":false,"zoomed":false}));
        panes.extend(extra.as_array().unwrap().iter().cloned());
        change(values);
    });
    tree
}

/// The lines of the subtree that opens with element id `id`, up to the next sibling at its depth.
fn subtree<'a>(tree: &'a str, id: &str) -> Vec<&'a str> {
    let lines: Vec<&str> = tree.lines().collect();
    let at = lines.iter().position(|l| l.contains(&format!("\"{id}\""))).unwrap_or_else(|| panic!("no element {id}: {tree}"));
    let indent = |l: &str| l.len() - l.trim_start().len();
    let depth = indent(lines[at]);
    let mut out = vec![lines[at]];
    out.extend(lines[at + 1..].iter().take_while(|l| indent(l) > depth));
    out
}

#[gpui::test]
fn astrolabe_tabs_show_agent_squares_and_the_name_and_nothing_else(cx: &mut TestAppContext) {
    let tree = tab_row(cx, "macos", json!([]), |_| {});
    let tab = subtree(&tree, "tab-tab1").join("\n");
    for want in ["tab-sq-tab1-0", "tab-sq-tab1-1", "\"Build\""] {
        assert!(tab.contains(want), "missing {want}: {tab}");
    }
    assert!(!tab.contains("tab-sq-tab1-2"), "one square per agent pane: {tab}");
    // tab1 holds a blocked agent: its dot is there. No program icon, spinner, unzoom mark or close on
    // the tab; no + after the tabs.
    assert!(tab.contains("tab-blocked-tab1"), "a blocked tab keeps its dot: {tab}");
    for gone in ["spinner.svg", "unzoom.svg", "close.svg", "close-tab1", "Close tab"] {
        assert!(!tab.contains(gone), "{gone} is on the tab: {tab}");
    }
    for gone in ["tab-new", "New tab", "plus.svg", "panel-files", "panel-changes", "panel-needs-you"] {
        assert!(!tree.contains(gone), "{gone} is on the row: {tree}");
    }
}

#[gpui::test]
fn astrolabe_tabs_show_the_built_toggles_and_light_the_open_ones_with_a_fill(cx: &mut TestAppContext) {
    let files = json!([{"pane":"p4","terminal":null,"mod":"files","tab":"tab1","title":"files","cwd":null,"branch":null,"status":null,"app":null,"program":{"key":"program","name":"files","icon":null,"tint":false,"tile":null,"color":null,"shell":false,"agent":false},"focused":false,"zoomed":false}]);
    let tree = tab_row(cx, "macos", files, |_| {});
    for want in ["toggle-web", "toggle-doc", "toggle-diff", "toggle-files"] {
        assert!(tree.contains(want), "missing {want}: {tree}");
    }
    // Hidden, not dead: unbuilt panes have no toggle, and there is no Music toggle.
    for gone in ["toggle-queue", "toggle-factory", "toggle-music", "Music"] {
        assert!(!tree.contains(gone), "{gone}: {tree}");
    }
    let selected = crate::settings::theme().get("selected").cloned().expect("the theme names a selected color");
    let lit = subtree(&tree, "toggle-files");
    let unlit = subtree(&tree, "toggle-diff");
    let fill = |chip: &[&str]| chip.iter().any(|l| l.contains(".bg[") && l.to_lowercase().contains(&selected.to_lowercase()));
    assert!(fill(&lit), "a lit toggle is filled with the selected color ({selected}): {lit:#?}");
    assert!(!fill(&unlit), "an unlit toggle has no fill: {unlit:#?}");
    for chip in [&lit, &unlit] {
        assert!(!chip.iter().any(|l| l.contains("border")), "never an underline or border: {chip:#?}");
    }
}

/// A toggle whose pane is the tab's only pane can't close it (that would close the tab): it stays
/// lit but dimmed, and says so.
#[gpui::test]
fn astrolabe_tabs_show_a_lone_panes_toggle_as_not_closable(cx: &mut TestAppContext) {
    let tree = tab_row(cx, "macos", json!([]), |values| {
        let panes = values.get_mut("panes").unwrap().as_array_mut().unwrap();
        panes.retain(|p| p["tab"] != "tab1");
        panes.push(json!({"pane":"p4","terminal":null,"mod":"files","tab":"tab1","title":"files","cwd":null,"branch":null,"status":null,"app":null,"program":{"key":"program","name":"files","icon":null,"tint":false,"tile":null,"color":null,"shell":false,"agent":false},"focused":true,"zoomed":false}));
    });
    let lone = subtree(&tree, "toggle-files").join("\n");
    assert!(lone.contains("the last pane in this tab"), "says why it won't close: {lone}");
    assert!(lone.contains(".opacity[Number(0.55)]"), "drawn dimmed: {lone}");
    let diff = subtree(&tree, "toggle-diff").join("\n");
    assert!(!diff.contains("opacity") && !diff.contains("last pane"), "an unlit toggle still opens: {diff}");
}

#[gpui::test]
fn astrolabe_tabs_hide_web_where_there_is_no_browser_and_every_toggle_with_no_tab(cx: &mut TestAppContext) {
    let linux = tab_row(cx, "linux", json!([]), |_| {});
    assert!(linux.contains("toggle-files") && !linux.contains("toggle-web"), "{linux}");
    let empty = tab_row(cx, "macos", json!([]), |values| {
        values.get_mut("spaces").unwrap()[0]["tabs"] = json!([]);
    });
    assert!(!empty.contains("toggle-"), "no shown tab, no toggles: {empty}");
}

/// FORK(astrolabe-cost): the cost chip is always on the row (CAM-2386). With no harness reporting
/// pace or spend it reads as dashes, never a zero, and its pace bar is empty.
#[gpui::test]
fn astrolabe_tabs_show_the_cost_chip_with_dashes_when_nothing_reports(cx: &mut TestAppContext) {
    let tree = tab_row(cx, "macos", json!([]), |_| {});
    let chip = subtree(&tree, "cost-chip").join("\n");
    assert!(chip.contains("\"– · –\""), "dashes for what nobody reports: {chip}");
    for gone in ["0%", "$0"] {
        assert!(!chip.contains(gone), "{gone} is a claim nobody made: {chip}");
    }
    assert_eq!(subtree(&tree, "cost-pace").len(), 1, "an empty pace bar: {chip}");
}

/// Unix seconds an hour from now: a rate-limit window that has not reset.
fn in_an_hour() -> String {
    (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() + 3600).to_string()
}

/// The chip reads the fullest rate-limit window a status line reports and today's spend from the
/// ledger the background copy keeps; past 80% its bar takes the blocked color. It only warns.
#[gpui::test]
fn astrolabe_tabs_cost_chip_shows_pace_and_spend_today(cx: &mut TestAppContext) {
    let ledger = r#"setShared("astrolabe.cost.ledger", {v:1, day:"2026-12-07", closed:0, yesterday:null, seen:{t1:{base:0, last:12.4}}});"#;
    let pace = |pct: &'static str| {
        let reset = in_an_hour();
        move |values: &mut BTreeMap<String, Value>| values.get_mut("terminals").unwrap()[0]["labels"] = json!({"limit_pct": pct, "limit_reset": reset})
    };
    let blocked = crate::settings::theme().get("blocked").cloned().expect("the theme names a blocked color").to_lowercase();
    let tree = tab_row_with(cx, "macos", json!([]), ledger, pace("72"));
    let chip = subtree(&tree, "cost-chip").join("\n");
    assert!(chip.contains("\"72% · $12\""), "{chip}");
    assert!(!subtree(&tree, "cost-pace").join("\n").to_lowercase().contains(&blocked), "under 80% the bar is not a warning: {chip}");
    let tree = tab_row_with(cx, "macos", json!([]), ledger, pace("85"));
    let bar = subtree(&tree, "cost-pace").join("\n").to_lowercase();
    assert!(bar.contains(&blocked), "past 80% the bar warns ({blocked}): {bar}");
}

/// With the sidebar hidden, the row is what says which tab holds a blocked agent: a tab in the
/// background keeps a still dot in the blocked color. Done and working tabs have none.
#[gpui::test]
fn astrolabe_tabs_mark_a_background_tab_that_holds_a_blocked_agent(cx: &mut TestAppContext) {
    let tree = tab_row(cx, "macos", json!([]), |values| {
        values.get_mut("spaces").unwrap()[0]["tabs"] = json!([
            {"id":"tab1","index":1,"name":"Build","active":true,"status":"working","panes":1,"zoomed":false,"settled":false,"settled_at":null,"changed_at":null,"working_since":null},
            {"id":"tabB","index":2,"name":"Waiting","active":false,"status":"blocked","panes":1,"zoomed":false,"settled":false,"settled_at":null,"changed_at":null,"working_since":null},
            {"id":"tabD","index":3,"name":"Finished","active":false,"status":"done","panes":1,"zoomed":false,"settled":false,"settled_at":null,"changed_at":null,"working_since":null}
        ]);
        let panes = values.get_mut("panes").unwrap().as_array_mut().unwrap();
        for p in panes.iter_mut().filter(|p| p["pane"] == "p3") {
            p["tab"] = json!("tabB");
        }
    });
    let blocked = crate::settings::theme().get("blocked").cloned().expect("the theme names a blocked color");
    let waiting = subtree(&tree, "tab-tabB");
    let dot = subtree(&tree, "tab-blocked-tabB");
    assert!(waiting.join("\n").contains("tab-blocked-tabB"), "the background tab is marked: {waiting:#?}");
    assert!(dot.iter().any(|l| l.contains(".bg[") && l.to_lowercase().contains(&blocked.to_lowercase())), "in the blocked color ({blocked}): {dot:#?}");
    assert!(!dot.iter().any(|l| l.contains("spin") || l.contains("anim")), "a still mark, no motion: {dot:#?}");
    // The dump spells the dot's size this way, so the quiet tabs' check below can't pass vacuously.
    assert!(dot.join("\n").contains(".size[Number(6.0)]"), "{dot:#?}");
    for quiet in ["tab-tab1", "tab-tabD"] {
        let tab = subtree(&tree, quiet).join("\n");
        assert!(!tab.contains("tab-blocked-"), "{quiet} holds no blocked agent: {tab}");
        // CAM-2591: no 6 px dot under any other id either (a done dot would be one).
        assert!(!tab.contains(".size[Number(6.0)]"), "{quiet} has a dot: {tab}");
    }
}
