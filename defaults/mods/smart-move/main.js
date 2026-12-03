// FORK(move): a key for move-pane's smart mode (moves at once when one tab is the same repo).
// Opens move-pane in smart mode and closes itself: a key can only mod.open a mod
// by name, with no props, and a mod's own commands reach it only while it is open.
// move-pane moves at once when exactly one tab is the same repo, else shows its
// suggestions.

import { View, div } from "gpui-kit";
import { props, closeOverlay, openOverlay, checking } from "herdr";

export default class SmartMove extends View {
  init(_props, cx) {
    // Its own id, read before move-pane exists; closed whatever openOverlay does.
    const id = props()?.overlay;
    try {
      // herdr-app check runs init for real: open no dialog then.
      if (!checking()) openOverlay({ mod: "move-pane", kind: "dialog", width: 520, height: 420, props: { go: { kind: "smart" } } });
    } finally {
      if (id) cx.timer.after(0, () => closeOverlay(id));
    }
  }

  render() {
    return div();
  }
}
