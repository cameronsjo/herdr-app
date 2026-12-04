// FORK(browser, move): what the fork adds to upstream's sheet-pane header, reached from
// sheet-pane/main.js by marked seams (the sheet-tabs/fork-needs-you.js pattern), so an
// upstream change to main.js meets five short lines, not this code.
//   browserBar(p)              the browser bar for a pane with no terminal (a browser pane)
//   browserHead(view, t, p, cx) a browser pane's header: the bar, then split, zoom and close on hover
//   moveButton(t, pane, terminal) a terminal pane's move button: opens the move-pane dialog
// Icons stay in mods/pane/, where the bar and the old pane header have always loaded them.

import { div, svg } from "gpui-kit";
import { h_flex } from "gpui-base";
import { props, run, openOverlay } from "herdr";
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
