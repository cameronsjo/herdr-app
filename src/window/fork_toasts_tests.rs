// FORK(toasts): window tests for the hung toast stack (`fork_toasts.rs`),
// included in `window::tests`.

#[test]
fn a_toast_at_the_top_center_takes_its_click() {
    in_own_process("top_toast_click");
}

#[gpui::test]
fn top_toast_click(cx: &mut gpui::TestAppContext) {
    use serde_json::json;
    if !running_alone("top_toast_click") {
        return;
    }
    let fixture = r#"import { View, div } from "gpui-kit";
import { closeOverlay, props } from "herdr";
export default class Fixture extends View {
  render() {
    return div().id("fixture").size_full().on_click(() => closeOverlay(props().overlay));
  }
}
"#;
    // No toast_position option: the default, top center. No panes: the strip is the window.
    let layout = json!({ "id": "root", "type": "row", "toast": "layer-fixture", "children": [] });
    let (view, cx) = open_window(cx, "layer-fixture", fixture, layout);
    let (top, corner) = cx.update(|window, _| {
        let viewport = window.viewport_size();
        (
            gpui::point(viewport.width / 2.0, crate::settings::z(16.0 + 30.0)),
            gpui::point(viewport.width - gpui::px(100.0), viewport.height - gpui::px(64.0)),
        )
    });
    view.update_in(cx, |this, window, cx| {
        this.open_overlay("toast".into(), json!({ "kind": "toast", "notification": { "title": "Saved" } }), window, cx);
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.simulate_next_frame(cx);
        window.draw(cx).clear(cx);
    });
    let open = |view: &gpui::Entity<super::AppWindow>, cx: &mut gpui::VisualTestContext| view.read_with(cx, |this, _| this.overlays.iter().any(|o| o.id == "toast"));
    cx.simulate_click(corner, gpui::Modifiers::default());
    cx.run_until_parked();
    assert!(open(&view, cx), "nothing in the corner now");
    cx.simulate_mouse_move(top, None, gpui::Modifiers::default());
    cx.simulate_click(top, gpui::Modifiers::default());
    cx.run_until_parked();
    assert!(!open(&view, cx), "the click at the top center reached the toast");
}
