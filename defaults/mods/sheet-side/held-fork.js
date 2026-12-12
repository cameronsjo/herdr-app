// FORK(held-close): the footer's "Held n" chip while closed spaces or tabs are held
// (shared "fork.held", published by src/window/fork_held.rs). A click reopens the
// newest, or lists them when several are held (held.reopen). main.js reaches this
// from one line marked FORK(held-close).

import { div } from "gpui-kit";
import { h_flex } from "gpui-base";
import { run, shared } from "herdr";

// The chip's words, or null when nothing is held.
export function heldLabel(held) {
  const count = Number(held?.count) || 0;
  if (!count) return null;
  const agents = Number(held?.agents) || 0;
  return agents ? `Held ${count} · ${agents} agent${agents === 1 ? "" : "s"}` : `Held ${count}`;
}

export function heldChip(t, narrow) {
  const label = heldLabel(shared("fork.held"));
  if (!label) return null;
  return h_flex().id("sheet-held").h(22).flex_none().px(narrow ? 4 : 7).items_center().rounded(6)
    .bg(t.raised).text_size(11.5).text_color(t.muted).cursor_pointer().tooltip("Reopen closed (held.reopen)")
    .hover((s) => s.bg(t.hover).text_color(t.foreground))
    .on_click(() => run("held.reopen"))
    .child(div().child(narrow ? String(shared("fork.held").count) : label));
}
