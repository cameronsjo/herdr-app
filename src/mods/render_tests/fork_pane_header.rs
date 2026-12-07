//! FORK(browser, move): stock `sheet-pane` carries the fork's browser bar and move
//! button (`defaults/mods/sheet-pane/fork.js`, CAM-2393), drawn against upstream's
//! populated fixture: a terminal pane keeps `sheet-pane`'s look and gets the move
//! button on hover; a browser pane gets the bar in place of icon, name and folder.

use super::*;

const HOVERED: &str = "this.hovered = true;";

/// The populated fixture with `edit` applied to pane p1.
fn with_p1(edit: impl FnOnce(&mut Value)) -> BTreeMap<String, Value> {
    let mut values = fixture(true, props(), updates("current", "current"));
    edit(&mut values.get_mut("panes").unwrap()[0]);
    values
}

/// p1 as a browser pane (no terminal), with one page open in it. The address the bar
/// shows is whatever browsers() gives; cutting it to scheme and host is
/// the host's job (`browser::public_url`), not the mod's.
fn browser_values() -> BTreeMap<String, Value> {
    let mut p = props();
    p["terminal"] = Value::Null; // keeps pane "p1"
    let mut values = fixture(true, p, updates("current", "current"));
    let pane = &mut values.get_mut("panes").unwrap()[0];
    pane["terminal"] = Value::Null;
    pane["browser"] = json!("b1");
    pane["url"] = json!("https://example.test");
    pane["status"] = Value::Null;
    values.insert(
        "browsers".into(),
        json!([{"browser":"b1","url":"https://example.test","title":"Docs","profile":"person","chrome":"full",
                "last_agent":null,"loading":false,"can_go_back":true,"can_go_forward":false,"space":"s1","pane":"p1",
                "agent_access":false,"focused":true,"zoom":100,"viewport":null}]),
    );
    values
}

fn head(cx: &mut TestAppContext, values: BTreeMap<String, Value>, setup: Option<&str>) -> String {
    let staged = Staged::new();
    describe_with_values(cx, &staged, "mods/sheet-pane", values, setup).unwrap()
}

#[gpui::test]
fn sheet_pane_keeps_its_look_on_a_terminal_pane(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    // p1 has no name and runs an agent program, so the header names the program.
    let tree = head(cx, with_p1(|_| {}), None);
    assert!(tree.contains("Pi"), "{tree}");
    assert!(tree.contains("~/project · main"), "{tree}");
    assert!(!tree.contains("mods/pane/back.svg"), "no browser bar on a terminal pane: {tree}");
    assert!(!tree.contains("ph-m-p1"), "the move button shows only on hover: {tree}");

    let tree = head(cx, with_p1(|p| p["status"] = json!("blocked")), None);
    assert!(tree.contains("Needs you"), "{tree}");
}

#[gpui::test]
fn sheet_pane_never_names_a_pane_by_its_terminal_address(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let tree = head(
        cx,
        with_p1(|p| {
            p["title"] = json!("t1");
            p["program"]["agent"] = json!(false);
            p["program"]["shell"] = json!(false);
        }),
        None,
    );
    assert!(tree.contains("Pi"), "{tree}");
    assert!(!tree.contains("\"t1\""), "{tree}");
}

#[gpui::test]
fn a_hovered_terminal_pane_gets_the_move_button_first(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let tree = head(cx, with_p1(|_| {}), Some(HOVERED));
    for id in ["ph-m-p1", "ph-r-p1", "ph-d-p1", "ph-z-p1", "ph-x-p1"] {
        assert!(tree.contains(id), "missing {id}: {tree}");
    }
    assert!(tree.contains("mods/pane/move.svg"), "{tree}");
    let at = |id: &str| tree.find(id).unwrap();
    assert!(at("ph-m-p1") < at("ph-r-p1"), "the move button leads the hover buttons: {tree}");
}

#[gpui::test]
fn a_browser_pane_gets_the_browser_bar(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let tree = head(cx, browser_values(), None);
    assert!(tree.contains("pb-p1"), "{tree}");
    assert!(tree.contains("mods/pane/back.svg"), "{tree}");
    assert!(!tree.contains("~/project"), "the bar takes the folder's place: {tree}");
    assert!(!tree.contains("mods/pane/viewport.svg"), "the viewport button shows only on hover: {tree}");
    assert!(!tree.contains("ph-r-p1"), "{tree}");
}

/// [`head`], with the host calls the mod made (`run` and the rest), as
/// `describe_with_values` records them.
fn head_and_effects(cx: &mut TestAppContext, values: BTreeMap<String, Value>, setup: &str) -> (String, Vec<(String, Vec<Value>)>) {
    static NEXT_STORE: AtomicU64 = AtomicU64::new(0);
    let staged = Staged::new();
    let calls = Rc::new(RefCell::new(Calls::default()));
    let policy = Policy::new()
        .with_storage_path(staged.0.join(format!("store-header-{}.json", NEXT_STORE.fetch_add(1, Ordering::Relaxed))))
        .with_capabilities(Capabilities::new().storage(true).read_roots([staged.0.clone()]))
        .with_host_module(module(values, calls.clone()))
        .unwrap();
    let runtime = ShellRuntime::new_isolated_with_components(crate::browser::element::components()).unwrap();
    let root = staged.wrapper("mods/sheet-pane", setup);
    let window = cx.add_window(|_, _| Empty);
    let tree = window
        .update(cx, |_, window, cx| {
            let mut session = DescriptionSession::load(runtime, root, policy, window, cx)?;
            session.describe(window, cx)?;
            session.describe(window, cx)
        })
        .unwrap()
        .unwrap();
    window.update(cx, |_, window, _| window.remove_window()).unwrap();
    cx.run_until_parked();
    assert!(calls.borrow().unexpected.is_empty(), "{:?}", calls.borrow().unexpected);
    let effects = calls.borrow().effects.clone();
    (tree, effects)
}

/// Enter on `text` in the bar, before the first draw. `go()` is the input's
/// submit handler's body (a mod can't post GPUI's submit event;
/// `scripts/fork-mods.test.ts` pins the handler calling it).
fn enter(text: &str) -> String {
    format!(r#"this.bar.browser = "b1"; this.bar.pane = "p1"; this.bar.url = "https://example.test"; this.bar.input.set_value({text:?}); this.bar.go();"#)
}

fn navigates(effects: &[(String, Vec<Value>)]) -> usize {
    effects.iter().filter(|(name, args)| name == "run" && args.first() == Some(&json!("browser.navigate"))).count()
}

/// Enter on a token holds it: no navigate, and the note with the Search button,
/// the only way it goes to the search engine (CAM-2398).
#[gpui::test]
fn a_held_back_query_shows_its_note(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let tree = head(cx, browser_values(), None);
    assert!(!tree.contains("pb-held-p1"), "no note without a held query: {tree}");
    // The control: Enter on a clear url navigates, and the recorder sees it.
    let (tree, effects) = head_and_effects(cx, browser_values(), &enter("docs.rs/serde"));
    assert_eq!(navigates(&effects), 1, "{effects:?}");
    assert!(!tree.contains("pb-held-p1"), "{tree}");
    let token = enter("madeupKey0000000000000000Q");
    let (tree, effects) = head_and_effects(cx, browser_values(), &token);
    assert_eq!(navigates(&effects), 0, "a held query is sent nowhere: {effects:?}");
    assert!(tree.contains("pb-held-p1"), "{tree}");
    assert!(tree.contains("pb-held-search-p1"), "{tree}");
    // An unmeasured bar counts as narrow: the short label.
    assert!(tree.contains("\"Held\""), "{tree}");
    assert!(tree.contains("\"Search\""), "{tree}");
    let wide = format!("this.bar.narrow = false; {token}");
    let (tree, _) = head_and_effects(cx, browser_values(), &wide);
    assert!(tree.contains("\"Not searched\""), "{tree}");
}

/// A mod pane has no terminal and no browser: it takes `sheet-pane`'s own header,
/// and the move guard (`p.terminal`) is what keeps the move button off it.
#[gpui::test]
fn a_hovered_mod_pane_has_no_move_button_and_no_bar(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let mut p = props();
    p["terminal"] = Value::Null;
    let mut values = fixture(true, p, updates("current", "current"));
    let pane = &mut values.get_mut("panes").unwrap()[0];
    pane["terminal"] = Value::Null;
    pane["mod"] = json!("files");
    pane["status"] = Value::Null;
    let tree = head(cx, values, Some(HOVERED));
    assert!(tree.contains("ph-r-p1"), "the hover group draws: {tree}");
    assert!(!tree.contains("ph-m-p1"), "a mod pane has no terminal to move: {tree}");
    assert!(!tree.contains("mods/pane/back.svg"), "no browser bar on a mod pane: {tree}");
}

#[gpui::test]
fn a_hovered_browser_pane_passes_the_hover_to_its_bar_and_has_no_move_button(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let tree = head(cx, browser_values(), Some(HOVERED));
    assert!(tree.contains("mods/pane/viewport.svg"), "the bar sees the header's hover: {tree}");
    for id in ["ph-r-p1", "ph-d-p1", "ph-z-p1", "ph-x-p1"] {
        assert!(tree.contains(id), "missing {id}: {tree}");
    }
    assert!(!tree.contains("ph-m-p1"), "a browser pane has no terminal to move: {tree}");
}

/// FORK(astrolabe-net): on the astrolabe layout an agent pane's header carries its network
/// pill after the folder; it reads "Net: unknown" while the relay gives no posture
/// (CAM-2607, CAM-2397). Other layouts and non-agent panes get none.
#[gpui::test]
fn an_agent_pane_on_the_astrolabe_layout_gets_the_network_pill(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let astrolabe = |mut values: BTreeMap<String, Value>| {
        values.insert("layout".into(), serde_json::from_str(include_str!("../../../defaults/layouts/astrolabe.json")).unwrap());
        values
    };
    let tree = head(cx, astrolabe(with_p1(|_| {})), None);
    assert!(tree.contains("ph-net-p1"), "{tree}");
    assert!(tree.contains("Net: unknown"), "{tree}");
    assert!(tree.contains("mods/pane/globe.svg"), "{tree}");
    assert!(tree.find("~/project · main").unwrap() < tree.find("ph-net-p1").unwrap(), "the pill follows the folder: {tree}");

    // The default layout: no pill.
    let tree = head(cx, with_p1(|_| {}), None);
    assert!(!tree.contains("ph-net-p1"), "{tree}");
    // A shell pane on the astrolabe layout: no pill.
    let tree = head(cx, astrolabe(with_p1(|p| {
        p["program"]["agent"] = json!(false);
        p["program"]["shell"] = json!(true);
    })), None);
    assert!(!tree.contains("ph-net-p1"), "{tree}");
}

/// FORK(astrolabe-cost): a terminal pane shows its context only past 80% (CAM-2386), from the
/// `context_pct` label its harness's status line sets; at 80% or with no report, nothing.
#[gpui::test]
fn sheet_pane_shows_context_only_past_80_percent(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let with_context = |pct: Option<&str>| {
        let mut values = with_p1(|_| {});
        if let Some(pct) = pct {
            values.get_mut("terminals").unwrap()[0]["labels"] = json!({ "context_pct": pct });
        }
        values
    };
    let tree = head(cx, with_context(Some("86")), None);
    assert!(tree.contains("ph-context-p1") && tree.contains("\"Context 86%\""), "{tree}");
    for quiet in [Some("80"), Some("lots"), None] {
        let tree = head(cx, with_context(quiet), None);
        assert!(!tree.contains("ph-context-p1") && !tree.contains("Context "), "{quiet:?}: {tree}");
    }
}

/// FORK(astrolabe-still): on the astrolabe layout a working agent's header mark is a
/// still dot; the default layout keeps upstream's spinner (CAM-2542).
#[gpui::test]
fn a_working_agent_on_the_astrolabe_layout_gets_a_still_mark(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let working = |p: &mut Value| p["status"] = json!("working");
    let mut values = with_p1(working);
    values.insert("layout".into(), serde_json::from_str(include_str!("../../../defaults/layouts/astrolabe.json")).unwrap());
    let tree = head(cx, values, None);
    assert!(tree.contains("ph-working"), "{tree}");
    assert!(!tree.contains("spinner.svg"), "no spinner on the astrolabe layout: {tree}");

    let tree = head(cx, with_p1(working), None);
    assert!(tree.contains("spinner.svg"), "the default layout keeps the spinner: {tree}");
    assert!(!tree.contains("ph-working"), "{tree}");
}

/// FORK(astrolabe-trouble): a stalled agent's header says so and offers Stop in place of the
/// spinner (CAM-2391). A crash is drawn from shared state, tested in
/// scripts/fork-mods.test.ts.
#[gpui::test]
fn sheet_pane_says_a_stalled_agent_is_stalled(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let mut values = with_p1(|_| {});
    values.get_mut("agents").unwrap()[0]["stalled"] = json!(true);
    let tree = head(cx, values, None);
    assert!(tree.contains("stalled · no new output for a while"), "{tree}");
    assert!(tree.contains("tr-stop-p1"), "{tree}");
    assert!(!tree.contains("spinner.svg"), "a stalled agent draws no spinner: {tree}");
    // On hover it keeps the stock controls, the move button first.
    let mut values = with_p1(|_| {});
    values.get_mut("agents").unwrap()[0]["stalled"] = json!(true);
    let tree = head(cx, values, Some(HOVERED));
    assert!(tree.contains("ph-m-p1") && tree.contains("ph-x-p1"), "{tree}");

    // Stalled with a reason to need you (a prompt may be up): no Escape that could answer it.
    let mut values = with_p1(|_| {});
    values.get_mut("agents").unwrap()[0]["stalled"] = json!(true);
    values.get_mut("agents").unwrap()[0]["reason"] = json!("permission");
    let tree = head(cx, values, None);
    assert!(!tree.contains("tr-stop-p1"), "{tree}");

    // Not stalled: the stock header, no trouble actions.
    let tree = head(cx, with_p1(|_| {}), None);
    assert!(!tree.contains("tr-stop-p1"), "{tree}");
}

/// FORK(astrolabe-head): on the astrolabe layout an agent pane reads its session's name (here the
/// name its terminal was started with), shows no hover buttons, and a browser pane an agent may
/// drive gets Take over (CAM-2609). The default layout keeps upstream's header.
#[gpui::test]
fn the_astrolabe_pane_header_reads_the_session_name_with_no_hover_buttons(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let astrolabe = |mut values: BTreeMap<String, Value>| {
        values.insert("layout".into(), serde_json::from_str(include_str!("../../../defaults/layouts/astrolabe.json")).unwrap());
        values
    };
    let tree = head(cx, astrolabe(with_p1(|_| {})), Some(HOVERED));
    assert!(tree.contains("\"Build\""), "the terminal's name: {tree}");
    assert!(!tree.contains("\"Pi\""), "not the program's: {tree}");
    for id in ["ph-m-p1", "ph-r-p1", "ph-d-p1", "ph-z-p1", "ph-x-p1"] {
        assert!(!tree.contains(id), "no {id} on the astrolabe layout: {tree}");
    }
    // The default layout: the program's name and the five buttons, as before.
    let tree = head(cx, with_p1(|_| {}), Some(HOVERED));
    assert!(tree.contains("Pi") && tree.contains("ph-x-p1"), "{tree}");

    // A browser pane an agent may drive: Take over, astrolabe layout only, and no hover buttons there.
    let driven = || {
        let mut values = browser_values();
        values.get_mut("browsers").unwrap()[0]["agent_access"] = json!(true);
        values
    };
    let tree = head(cx, astrolabe(driven()), Some(HOVERED));
    assert!(tree.contains("ph-take-p1") && tree.contains("Take over"), "{tree}");
    assert!(!tree.contains("ph-x-p1"), "{tree}");
    let tree = head(cx, astrolabe(browser_values()), None);
    assert!(!tree.contains("ph-take-p1"), "no agent access, no Take over: {tree}");
    let tree = head(cx, driven(), None);
    assert!(!tree.contains("ph-take-p1"), "the default layout has none: {tree}");
}
