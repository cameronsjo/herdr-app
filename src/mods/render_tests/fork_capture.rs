//! FORK(astrolabe-capture): the Capture box (`defaults/mods/astrolabe-capture`, Linear CAM-2387,
//! design screen 5). Opening it draws the box over the work, names the agent the person was in and
//! offers the four places; drawing writes nothing, runs nothing and sends nothing.

use super::fork_needs_you::draw_with;
use super::*;

#[gpui::test]
fn the_capture_box_draws_over_the_work_and_names_where_you_were(cx: &mut TestAppContext) {
    cx.update(herdr_shell::init);
    let (tree, effects, _) = draw_with(cx, "mods/astrolabe-capture", json!({ "overlay": "mod-astrolabe-capture" }), 268, "", |_| {});
    for text in ["Capture", "You were in: Build", "Type or dictate. One thought is enough.", "Goes to", "Inbox", "Task", "Vault note", "Hand to an agent", "Cancel", "Esc", "File it", "Enter"] {
        assert!(tree.contains(text), "the box shows {text:?}: {tree}");
    }
    assert!(tree.contains("capture-veil") && tree.contains("capture-dest-inbox"), "{tree}");
    for (name, _) in &effects {
        assert!(!matches!(name.as_str(), "exec" | "hc" | "writeTextFile" | "run" | "closeOverlay"), "drawing did {name}: {effects:?}");
    }
}
