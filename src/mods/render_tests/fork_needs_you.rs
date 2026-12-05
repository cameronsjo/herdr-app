//! FORK(astrolabe): the needs-you queue's copies (`defaults/mods/astrolabe-needs-you/main.js`,
//! Linear CAM-2019). The background copy badges the Dock and publishes
//! `astrolabe.state`; a layout block and a pane only draw. A pane goes by its own
//! width, so it draws the whole queue when the sidebar is a rail.
//!
//! Also the + menu and the sidebar's space menu, which offer no worktree action on
//! the astrolabe layout (Linear CAM-2383).

use super::*;

/// Loads the shipped needs-you mod with `props`, the sidebar `sidebar` px wide and
/// agent t1 blocked, lets its first read finish, and returns the tree and its calls.
fn needs_you(cx: &mut TestAppContext, props: Value, sidebar: u32, setup: &str) -> (String, Vec<(String, Vec<Value>)>, BTreeMap<String, Value>) {
    draw(cx, "mods/astrolabe-needs-you", props, sidebar, setup)
}

/// The same for any shipped mod `entry`.
fn draw(cx: &mut TestAppContext, entry: &str, props: Value, sidebar: u32, setup: &str) -> (String, Vec<(String, Vec<Value>)>, BTreeMap<String, Value>) {
    draw_with(cx, entry, props, sidebar, setup, |_| {})
}

/// The same, with `change` applied to the host values (the layout, say) before loading.
pub(super) fn draw_with(
    cx: &mut TestAppContext,
    entry: &str,
    props: Value,
    sidebar: u32,
    setup: &str,
    change: impl FnOnce(&mut BTreeMap<String, Value>),
) -> (String, Vec<(String, Vec<Value>)>, BTreeMap<String, Value>) {
    let staged = Staged::new();
    let calls = Rc::new(RefCell::new(Calls::default()));
    let mut values = fixture(true, props, updates("current", "current"));
    change(&mut values);
    values.get_mut("layout").unwrap()["children"][0]["size"]["px"] = json!(sidebar);
    for item in values.get_mut("agents").unwrap().as_array_mut().unwrap().iter_mut().filter(|i| i["address"] == "t1") {
        item["status"] = json!("blocked");
    }
    // As describe_with_values: the agents mod keeps its state in localStorage.
    let policy = Policy::new()
        .with_storage_path(staged.0.join("store.json"))
        .with_capabilities(Capabilities::new().storage(true).read_roots([staged.0.clone()]))
        .with_host_module(module(values, calls.clone()))
        .unwrap();
    // As Staged::wrapper, with setShared in scope for the setup.
    std::fs::write(
        staged.0.join("main.js"),
        format!("import Real from './{entry}/main.js'; import {{ setShared }} from 'herdr'; export default class Scenario extends Real {{ init(props, cx) {{ super.init(props, cx); {setup} }} }}"),
    )
    .unwrap();
    let root = staged.0.clone();
    let runtime = ShellRuntime::new_isolated_with_components(crate::browser::element::components()).unwrap();
    let window = cx.add_window(|_, _| Empty);
    let mut session = window.update(cx, |_, window, cx| DescriptionSession::load(runtime, root, policy, window, cx).unwrap()).unwrap();
    cx.run_until_parked();
    let tree = window
        .update(cx, |_, window, cx| {
            let tree = session.describe(window, cx).unwrap();
            window.remove_window();
            tree
        })
        .unwrap();
    cx.run_until_parked();
    let calls = calls.borrow();
    assert!(calls.unexpected.is_empty(), "{:?}", calls.unexpected);
    (tree, calls.effects.clone(), calls.shared.clone())
}

#[gpui::test]
fn a_pane_draws_the_whole_queue_when_the_sidebar_is_a_rail(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let (pane, _, _) = needs_you(cx, json!({ "view": "pane" }), 44, "");
    assert!(!pane.contains("ny-rail-count"), "a pane is never a rail: {pane}");
    assert!(pane.contains("Needs you") && pane.contains("ny-agent:"), "the pane lists the blocked agent: {pane}");
    let (block, _, _) = needs_you(cx, json!({}), 44, "");
    assert!(block.contains("ny-rail-count"), "the sidebar block follows the sidebar's rail: {block}");
}

#[gpui::test]
fn only_the_background_copy_badges_and_publishes(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    for props in [json!({}), json!({ "view": "pane" })] {
        let (_, effects, shared) = needs_you(cx, props.clone(), 268, "");
        assert!(!effects.iter().any(|(name, _)| name == "setBadge"), "{props}: a copy on screen never badges: {effects:?}");
        assert!(!shared.contains_key("astrolabe.state"), "{props}: a copy on screen never publishes: {shared:?}");
    }
    let (_, effects, shared) = needs_you(cx, json!({ "background": true }), 268, "");
    assert!(effects.contains(&("setBadge".into(), vec![json!("1")])), "the background copy badges the one blocked agent: {effects:?}");
    assert_eq!(shared.get("astrolabe.state").and_then(|s| s.get("pendingCount")), Some(&json!(1)), "{shared:?}");
}

#[gpui::test]
fn needs_you_open_splits_a_pane_copy_beside_the_focused_pane(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    // The command mock checks pane.split's arguments against the command table.
    let (_, effects, _) = needs_you(cx, json!({ "background": true }), 268, "this.openPane(cx);");
    let split = json!({ "direction": "right", "mod": "agents", "props": { "view": "needs-you" } });
    assert!(effects.contains(&("run".into(), vec![json!("pane.split"), split])), "{effects:?}");
}

/// The agents list's needs-you view (CAM-2029): the same rows and section headers as the
/// sidebar's agents list, the relay's approvals above them as native cards, no rail, no
/// sidebar header or sort button, and no change to the app's agent order.
#[gpui::test]
fn the_agents_list_is_the_needs_you_pane(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let state = "setShared('astrolabe.state', { needsYou: [{ id: 'apr_1', kind: 'tool', title: 'Write' }], pendingCount: 2 });";
    let (pane, effects, _) = draw(cx, "mods/agents", json!({ "view": "needs-you" }), 44, state);
    for want in ["\"Approvals\"", "ny-apr_1", "AstrolabeApproval", "\"Needs you\"", "ag-t1"] {
        assert!(pane.contains(want), "missing {want}: {pane}");
    }
    assert!(!pane.contains("ag-t2"), "only agents that need you: {pane}");
    assert!(!pane.contains("ag-sort") && !pane.contains("\"Agents\""), "no sidebar header in a pane: {pane}");
    assert!(pane.find("ny-apr_1") < pane.find("ag-t1"), "approvals come first: {pane}");
    assert!(!effects.iter().any(|(name, _)| name == "setAgentOrder"), "the pane leaves the agent order alone: {effects:?}");
    // The sidebar's own copy is unchanged: its header, its rail, and no approvals.
    let (side, effects, _) = draw(cx, "mods/agents", json!({}), 268, state);
    assert!(side.contains("ag-sort") && !side.contains("ny-apr_1"), "{side}");
    assert!(effects.iter().any(|(name, _)| name == "setAgentOrder"), "{effects:?}");
}

/// The needs-you panel (the main layout's panel-body child): the same agents view as the pane,
/// with Files' bare header and the published count, never the rail, and no badge or agent order.
#[gpui::test]
fn the_needs_you_panel_draws_the_pane_with_a_files_header(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let state = "setShared('astrolabe.state', { needsYou: [{ id: 'apr_1', kind: 'tool', title: 'Write' }], pendingCount: 2 });";
    let (panel, effects, _) = draw(cx, "mods/agents", json!({ "view": "needs-you", "bare": true }), 44, state);
    for want in ["ny-panel-header", "ny-apr_1", "AstrolabeApproval", "ag-t1", ".h[Number(32.0)]"] {
        assert!(panel.contains(want), "missing {want}: {panel}");
    }
    assert!(!panel.contains("ag-sort") && !panel.contains("ag-t2"), "the pane's list, no sidebar header: {panel}");
    assert!(!effects.iter().any(|(name, _)| name == "setAgentOrder" || name == "setBadge"), "a panel only draws: {effects:?}");
    let (pane, _, _) = draw(cx, "mods/agents", json!({ "view": "needs-you" }), 44, state);
    assert!(!pane.contains("ny-panel-header"), "a pane has the pane header above it: {pane}");
}

const PANELS_ON: &str = "setShared('workspace.panels', ['files', 'changes', 'needs-you']); this.rowWidth = 1400;";

/// The tab bar offers the panel only when it is picked and the layout has the child, and counts
/// what the background copy published.
#[gpui::test]
fn the_tab_bar_offers_the_needs_you_panel_only_where_the_layout_has_it(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let counted = format!("{PANELS_ON} setShared('astrolabe.state', {{ pendingCount: 3 }});");
    let (tabs, _, _) = draw(cx, "mods/sheet-tabs", json!({}), 268, &counted);
    assert!(tabs.contains("panel-needs-you") && tabs.contains("circle-check.svg"), "{tabs}");
    let slot = &tabs[tabs.find("panel-needs-you-count").expect("the count slot beside the label")..];
    assert!(slot.lines().take(6).any(|l| l.contains("\"3\"")), "the slot holds the count: {slot}");
    // Too narrow for labels: the icon, with a dot for the count and no slot.
    let narrow = format!("{counted} this.rowWidth = 450;");
    let (icons, _, _) = draw(cx, "mods/sheet-tabs", json!({}), 268, &narrow);
    assert!(icons.contains("panel-needs-you-dot") && !icons.contains("panel-needs-you-count"), "{icons}");
    let (idle, _, _) = draw(cx, "mods/sheet-tabs", json!({}), 268, PANELS_ON);
    assert!(idle.contains("panel-needs-you") && !idle.contains("panel-needs-you-count"), "nothing waiting: no slot inside the button: {idle}");
    let (off, _, _) = draw(cx, "mods/sheet-tabs", json!({}), 268, "this.rowWidth = 1400;");
    assert!(!off.contains("panel-needs-you"), "off until picked: {off}");
    let (missing, _, _) = draw_with(cx, "mods/sheet-tabs", json!({}), 268, PANELS_ON, |values| {
        let layout = values.get_mut("layout").unwrap();
        let body = &mut layout["children"][1]["children"][1]["children"][1]["children"][1]["children"][0];
        assert_eq!(body["id"], "panel-body", "the fixture's panel stack moved: {body}");
        body["children"].as_array_mut().unwrap().retain(|c| c["id"] != "needs-you");
    });
    assert!(!missing.contains("panel-needs-you") && missing.contains("panel-files"), "no button without the child: {missing}");
}

/// The welcome screen offers the Needs you panel only where the layout's panel stack has it: the
/// astrolabe layout's sidebar block of that id doesn't count.
#[gpui::test]
fn the_welcome_offers_the_needs_you_panel_only_in_layouts_that_have_it(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let (main, _, _) = draw(cx, "frame/welcome", json!({}), 268, "this.page = 3;");
    assert!(main.contains("\"Needs you\"") && main.contains("\"Files\""), "{main}");
    assert!(main.contains("\"mods/agents\"") && !main.contains("\"mods/astrolabe-needs-you\""), "the card names the mod that draws it: {main}");
    let (astrolabe, _, _) = draw_with(cx, "frame/welcome", json!({}), 268, "this.page = 3;", |values| {
        values.insert("layout".into(), serde_json::from_str(include_str!("../../../defaults/layouts/astrolabe.json")).unwrap());
    });
    assert!(!astrolabe.contains("\"Needs you\"") && astrolabe.contains("\"Files\""), "{astrolabe}");
}

pub(super) fn astrolabe_layout(values: &mut BTreeMap<String, Value>) {
    values.insert("layout".into(), serde_json::from_str(include_str!("../../../defaults/layouts/astrolabe.json")).unwrap());
}

/// The app makes no worktree on the astrolabe layout: its + menu has neither worktree row and is
/// two rows shorter. The main layout keeps upstream's rows.
#[gpui::test]
fn the_astrolabe_plus_menu_offers_no_worktree(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let (main, _, _) = draw(cx, "mods/new-menu", json!({}), 268, "");
    for want in ["New worktree", "Open worktree", ".h[Number(229.0)]"] {
        assert!(main.contains(want), "missing {want}: {main}");
    }
    let (menu, _, _) = draw_with(cx, "mods/new-menu", json!({}), 268, "", astrolabe_layout);
    for want in ["New space", "Needs you", ".h[Number(167.0)]"] {
        assert!(menu.contains(want), "missing {want}: {menu}");
    }
    assert!(!menu.to_lowercase().contains("worktree"), "{menu}");
}

/// The sidebar's space menu on a linked checkout: New, Open and Remove worktree on the main
/// layout, none of them on the astrolabe layout.
#[gpui::test]
fn the_astrolabe_space_menu_offers_no_worktree(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let props = json!({ "menu": "space", "space": "s1" });
    let linked = "this.menu.git = 'linked';";
    let (main, _, _) = draw(cx, "mods/sheet-side", props.clone(), 268, linked);
    for want in ["New worktree", "Open worktree", "Remove worktree"] {
        assert!(main.contains(want), "missing {want}: {main}");
    }
    let (menu, _, _) = draw_with(cx, "mods/sheet-side", props, 268, linked, astrolabe_layout);
    for want in ["\"Rename\"", "\"Color\"", "\"Close\""] {
        assert!(menu.contains(want), "missing {want}: {menu}");
    }
    assert!(!menu.to_lowercase().contains("worktree"), "{menu}");
}
