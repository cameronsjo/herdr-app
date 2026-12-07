// FORK(browser, move): what the fork adds to upstream's sheet-pane header, reached from
// sheet-pane/main.js by marked seams (the sheet-tabs/fork-needs-you.js pattern), so an
// upstream change to main.js meets five short lines, not this code.
//   browserBar(p)              the browser bar for a pane with no terminal (a browser pane)
//   browserHead(view, t, p, cx) a browser pane's header: the bar, then split, zoom and close on hover
//   moveButton(t, pane, terminal) a terminal pane's move button: opens the move-pane dialog
//   netPill(t, p)              FORK(astrolabe-net): an agent pane's network pill (a list of zero or one), astrolabe layout only
//   workingMark(t)             FORK(astrolabe-still): a working agent's mark; still on the astrolabe layout
// Icons stay in mods/pane/, where the bar and the old pane header have always loaded them.

import { div, svg } from "gpui-kit";
import { h_flex } from "gpui-base";
import { props, run, openOverlay, layout } from "herdr";
import BrowserBar from "./browser.js";

// A browser pane has no terminal. A mod pane has none either; it never shows the bar.
export function browserBar(p) {
  return (props() ?? p)?.terminal == null ? new BrowserBar() : null;
}

// A browser pane's header: the bar takes the place of the icon, name and folder.
export function browserHead(view, t, p, cx) {
  const pane = p.pane;
  return h_flex()
    .id(`pane-head-${pane}`)
    .size_full()
    .px(14)
    .gap(8)
    .items_center()
    .bg(t.background)
    .text_size(12.5)
    .on_hover((hovered, cx) => { view.hovered = hovered; cx.notify(); })
    .on_click(() => run("pane.focus", { pane }))
    .child(view.bar.render(t, p, cx, view.hovered))
    .when(view.hovered, el => el
      .child(view.button(t, `ph-r-${pane}`, "split-right", "pane.split", { direction: "right", pane }))
      .child(view.button(t, `ph-d-${pane}`, "split-down", "pane.split", { direction: "down", pane }))
      .child(view.button(t, `ph-z-${pane}`, p.zoomed ? "unzoom" : "zoom", "pane.zoom", { pane }))
      .child(view.button(t, `ph-x-${pane}`, "close", "pane.close", { pane })));
}

// Opens the move-pane dialog on this pane's terminal.
export function moveButton(t, pane, terminal) {
  return div()
    .id(`ph-m-${pane}`)
    .p(3)
    .rounded(4)
    .text_color(t.dim)
    .hover((s) => s.bg(t.hover).text_color(t.foreground))
    .on_click((_e, cx) => {
      cx.stop_propagation();
      openOverlay({ mod: "move-pane", kind: "dialog", width: 520, height: 420, props: { target: { pane, terminal } } });
    })
    .child(svg("mods/pane/move.svg").size(14));
}

// FORK(astrolabe-net): the network pill (CAM-2607, CAM-2397). It replaces the status row's
// one window-wide pill. Words for each posture the relay can name; anything else, a missing
// value included, reads "Net: unknown" and is styled as neither safe nor open, never as Off.
// The same table is astrolabe-status's formatNetworkPosture (a mod can't import another's code): change both.
export function netLabel(posture, allowCount = 0) {
  switch (posture) {
    case "off": return { label: "Net: Off", tone: "muted" };
    case "pkg_mgrs": return { label: "Net: Pkg Mgrs", tone: "accent" };
    case "allowlist": return { label: `Net: Allowlist (${allowCount})`, tone: "accent" };
    case "all": return { label: "Net: All", tone: "blocked" };
    default: return { label: "Net: unknown", tone: "unknown" };
  }
}

// Only agent panes on the astrolabe layout (the layout whose terminal menu is astrolabe-menu,
// as new-menu checks it) get a pill; shells, browsers, mod panes and other layouts get none.
export function showsNet(p, shown) {
  return shown?.terminal_menu === "astrolabe-menu" && Boolean(p?.terminal) && p?.program?.agent === true;
}

// The relay gives no posture for any pane yet: its sessions all read unknown (astrolabe#19),
// and a pane can't be matched to a relay session from a mod, which sees a browser's host only.
// So the pill reads "Net: unknown" until the app records which pane shows which session.
// A list of zero or one element, for children(): a pane with no pill adds nothing.
export function netPill(t, p) {
  if (!showsNet(p, layout())) return [];
  const n = netLabel(null);
  const color = n.tone === "blocked" ? t.blocked : n.tone === "accent" ? t.accent : n.tone === "muted" ? t.muted : t.dim;
  return [h_flex()
    .id(`ph-net-${p.pane}`)
    .flex_none()
    .h(20)
    .px(7)
    .gap(5)
    .items_center()
    .rounded(4)
    .when(n.tone === "unknown", (el) => el.border_1().border_color(t.border))
    .when(n.tone !== "unknown", (el) => el.bg(t.surface))
    .text_size(11)
    .font_medium()
    .text_color(color)
    .child(svg("mods/pane/globe.svg").size(11))
    .child(n.label)];
}

// FORK(astrolabe-still): nothing turns on the astrolabe layout (CAM-2542): a working agent's mark is
// a still dot there, as the sidebar's is. Other layouts keep upstream's spinner.
export function stillMarks(shown = layout()) {
  return shown?.terminal_menu === "astrolabe-menu";
}

export function workingMark(t) {
  return stillMarks()
    // A short bar, not a dot: a program-colored header gives working and done one ink.
    ? div().id("ph-working").w(12).h(5).flex_none().rounded(3).bg(t.working)
    : svg("mods/workspace-chrome/spinner.svg").size(12).flex_none().text_color(t.working).spin(900);
}
