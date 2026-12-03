//! FORK(astrolabe): the needs-you queue's copies (`defaults/mods/needs-you/main.js`,
//! Linear CAM-2019). The background copy badges the Dock and publishes
//! `astrolabe.state`; a layout block and a pane only draw. A pane goes by its own
//! width, so it draws the whole queue when the sidebar is a rail.

use super::*;

/// Loads the shipped needs-you mod with `props`, the sidebar `sidebar` px wide and
/// agent t1 blocked, lets its first read finish, and returns the tree and its calls.
fn needs_you(cx: &mut TestAppContext, props: Value, sidebar: u32, setup: &str) -> (String, Vec<(String, Vec<Value>)>, BTreeMap<String, Value>) {
    let staged = Staged::new();
    let calls = Rc::new(RefCell::new(Calls::default()));
    let mut values = fixture(true, props, updates("current", "current"));
    values.get_mut("layout").unwrap()["children"][0]["size"]["px"] = json!(sidebar);
    for item in values.get_mut("agents").unwrap().as_array_mut().unwrap().iter_mut().filter(|i| i["address"] == "t1") {
        item["status"] = json!("blocked");
    }
    let policy = Policy::new().with_host_module(module(values, calls.clone())).unwrap();
    let root = staged.wrapper("mods/needs-you", setup);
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
    let (_, effects, _) = needs_you(cx, json!({ "background": true }), 268, "this.openPane();");
    let split = json!({ "direction": "right", "mod": "needs-you", "props": { "view": "pane" } });
    assert!(effects.contains(&("run".into(), vec![json!("pane.split"), split])), "{effects:?}");
}
