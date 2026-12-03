// FORK(move): put the focused pane away while its terminal keeps running (no default key; the guide suggests Cmd+W).
// Cmd+W: put the focused pane away without ending what runs in it. A terminal
// pane is parked (terminal.park: the pane goes, the process keeps running in
// herdr-core); the toast's Undo, or the parked mod (Cmd+Shift+T), keeps it again as a
// tab in the space shown then (terminal.keep places it in the active space).
// A mod or browser pane has no process to save, so it is closed (pane.close).
//
// Why: Cmd+W was tab.close, which ends every terminal in the tab. herdr-core keeps
// terminals alive when the window goes away, not when the window is told to end
// them. A key can only mod.open a mod by name, so this opens as a 1x1 popup, acts
// on the focused pane, and closes itself (the smart-move pattern).

import { View, div } from "gpui-kit";
import { run, props, closeOverlay, notify, panes, spaces, focused, checking } from "herdr";

function act() {
  const f = focused();
  const pane = f?.pane ? panes().find((p) => p.pane === f.pane) : null;
  if (!pane) {
    notify({ title: "Park pane", body: "No focused pane.", level: "warning" });
    return;
  }
  if (!pane.terminal) {
    run("pane.close", { pane: pane.pane });
    return;
  }
  // A parked remote terminal has no way back: parked lists this machine's only, and
  // terminal.keep refuses a space on another machine. Leave it be.
  if (spaces().find((s) => s.tabs.some((c) => c.id === pane.tab))?.machine) {
    notify({ title: "Park pane", body: "Only terminals on this computer park; exit it or close the pane instead.", level: "warning" });
    return;
  }
  const t = pane.terminal;
  const label = pane.name || pane.title || t;
  run("terminal.park", { terminal: t });
  notify({
    title: "Parked",
    body: `${label} (${t}) is still running. Undo brings it back as a tab in the space you're in; the parked mod lists parked terminals.`,
    level: "info",
    timeout: 8000,
    action: { name: "terminal.keep", args: { terminal: t, place: "tab" } },
  });
}

export default class ParkPane extends View {
  init(_props, cx) {
    const id = props()?.overlay;
    try {
      if (!checking()) act();
    } finally {
      if (id) cx.timer.after(0, () => closeOverlay(id));
    }
  }

  render() {
    return div();
  }
}
