// FORK(astrolabe-trouble): a pane header that says what broke and offers the next step
// (Linear CAM-2391). Reached from sheet-pane/main.js by one marked seam, as fork.js is.
//   troubleOf(p)                         "crashed", "stalled" or null for a pane
//   troubleHead(view, t, p, name, pic)   that pane's header: name, what happened, the next steps
// A crash comes from shared "astrolabe.trouble" (the astrolabe-trouble background copy);
// a stall from agents()'s `stalled`. Restart and Nudge go to that copy's commands, which check
// again before anything is typed; Stop sends Escape, which ends the agent's turn, not the agent.

import { div } from "gpui-kit";
import { h_flex } from "gpui-base";
import { agents, run, shared } from "herdr";

export function troubleOf(p) {
  if (!p?.terminal) return null;
  if (shared("astrolabe.trouble")?.crashed?.[p.pane]?.terminal === p.terminal) return "crashed";
  const a = (agents() ?? []).find((x) => x.pane === p.pane);
  return a?.status === "working" && a.stalled ? "stalled" : null;
}

function action(t, id, label, tip, primary, onClick) {
  return div().id(id).flex_none().h(22).px(8).flex().items_center().rounded(4).text_size(11.5).font_medium()
    .border_1().border_color(primary ? t.accent : t.border).text_color(primary ? t.accent : t.foreground)
    .cursor_pointer().hover((s) => s.bg(t.hover)).active((s) => s.bg(t.selected)).tooltip(tip)
    .on_click((_e, cx) => { cx.stop_propagation(); onClick(); })
    .child(label);
}

export function troubleHead(view, t, p, name, pic, kind) {
  const pane = p.pane;
  const crash = kind === "crashed" ? shared("astrolabe.trouble").crashed[pane] : null;
  const program = crash?.program ?? p.program?.name ?? "agent";
  const ink = kind === "crashed" ? t.blocked : t.muted;
  const head = h_flex()
    .id(`pane-head-${pane}`)
    .size_full()
    .px(14)
    .gap(8)
    .items_center()
    .bg(kind === "crashed" ? t.blocked + "14" : t.background)
    .text_size(12.5)
    .on_hover((hovered, cx) => { view.hovered = hovered; cx.notify(); })
    .on_click(() => run("pane.focus", { pane }))
    .when(Boolean(pic), (el) => el.child(div().flex_none().child(pic)))
    .child(div().flex_none().truncate().max_w(200).font_medium().text_color(kind === "crashed" ? t.blocked : t.foreground).child(name))
    .child(div().flex_1().min_w(0).truncate().text_color(ink)
      .child(kind === "crashed" ? `${program} · stopped unexpectedly · its work is in this folder` : `${program} · stalled · no new output for a while`));
  if (kind === "crashed") {
    return head
      .child(action(t, `tr-restart-${pane}`, "Restart where it left off", "Run it again in this pane with the same settings, continuing its last session", true,
        () => run(`astrolabe-trouble.restart:${pane}`, {})))
      .child(action(t, `tr-log-${pane}`, "Read the log", "Scroll back to its last output", false,
        () => { run("pane.focus", { pane }); run("terminal.scroll", { pages: -1, terminal: p.terminal }); }));
  }
  return head
    .child(action(t, `tr-nudge-${pane}`, "Nudge it", "Ask it for a one-line status", false,
      () => run(`astrolabe-trouble.nudge:${p.terminal}`, {})))
    .child(action(t, `tr-stop-${pane}`, "Stop it", "Press Escape in it: ends its turn, keeps the session", false,
      () => run("terminal.send_key", { keys: "escape", terminal: p.terminal })));
}
