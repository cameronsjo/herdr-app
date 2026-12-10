// FORK(astrolabe): the astrolabe layout's notifications (its root's "toast").
// A clone of the shipped toast mod (scripts/fork-mods.test.ts pins the source it
// came from) plus the design's toast move (Linear CAM-2392): it fades in over
// 200 ms and an info or success toast is gone after 3.6 s. Errors and warnings,
// and a toast whose poster set its own timeout, keep the app's timing.

import { View, div, image } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { props, closeOverlay, run, theme } from "herdr";
import { TEXT, RADIUS } from "./tokens.js";

const DOT = { error: "blocked", warning: "working", success: "done", info: "accent" };
const FADE_IN_MS = 200;
const GONE_MS = 3600;

// Whether this toast goes at GONE_MS: only a quiet one whose poster left the timing to us.
function closesEarly(p) {
  return (p.level ?? "info") !== "error" && p.level !== "warning" && p.timeout === undefined;
}

export default class Toast extends View {
  // The first render draws it clear; the timer's render sets full opacity, which `transition` eases in.
  init(_props, cx) {
    const p = props() ?? {};
    if (!cx.timer) return void (this.shown = true);
    cx.timer.after(16, (cx) => { this.shown = true; cx.notify(); });
    if (closesEarly(p)) cx.timer.after(GONE_MS, () => closeOverlay(p.overlay));
  }

  render(cx) {
    const t = theme();
    const p = props() ?? {};
    const login = /^([a-z0-9][a-z0-9_.-]{0,31}) needs login; run hc machine login \1$/.exec(p.body ?? "");
    const command = login ? `hc machine login ${login[1]}` : null;
    const text = (value) => p.fitHeight
      ? div().child(value)
      : div().truncate().child(typeof value === "string" ? value.split("\n", 1)[0] : value);
    return h_flex()
      .id("toast")
      .opacity(this.shown ? 1 : 0)
      .transition("opacity", FADE_IN_MS)
      .when(p.fitHeight, (el) => el.w_full().min_h(70).flex_none().py(12))
      .when(!p.fitHeight, (el) => el.size_full())
      .px(18)
      .gap(12)
      .items_center()
      .bg(t.popover)
      .cursor_pointer()
      .hover((s) => s.bg(t.hover)).active((s) => s.bg("#0000001f"))
      .on_click(() => {
        if (p.action?.name) run(p.action.name, p.action.args ?? {});
        closeOverlay(p.overlay);
      })
      .child(p.icon ? image(p.icon).w(18).h(18).flex_none() : div().size(8).rounded(RADIUS.pill).flex_none().bg(t[DOT[p.level] ?? "accent"]))
      .child(
        v_flex()
          .flex_1()
          .overflow_hidden()
          .child(text(login ? `${login[1]} needs a login: run` : p.title ?? "").font_semibold().text_size(TEXT.body).text_color(t.foreground))
          .when(!login && Boolean(p.body), (el) => el.child(text(p.body).text_size(TEXT.meta).text_color(t.muted)))
          .when(Boolean(login), (el) => el.child(h_flex().gap(8).items_center()
            .child(div().flex_1().min_w(0).truncate().tooltip(command).text_size(TEXT.meta).text_color(t.muted).child(command))
            .child(div().id("toast-login-copy").flex_none().px(6).py(3).rounded(RADIUS.control).bg(t.raised)
              .text_size(TEXT.meta).text_color(t.foreground).cursor_pointer().hover(s => s.bg(t.hover)).active((s) => s.bg("#0000001f"))
              .on_click((_e, cx) => { cx.stop_propagation(); cx.write_to_clipboard(command); this.copied = true; cx.notify(); })
              .child(this.copied ? "Copied" : "Copy")))),
      );
  }
}
