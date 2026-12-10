// FORK(browser): the browser bar's markdown menu (CAM-2836). Opened as a popup by the bar's
// markdown button with props { browser }: pick what part of the page (the article, the whole
// page, or the selection), then copy it, open it in the Doc pane, or save it to the clips
// folder (settings.json browser.clips_folder, default ~/Documents/Clips).
// ↑/↓ move, ←/→ change the part, Enter runs, Esc closes.

import { View, div, svg } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { run, props, closeOverlay, theme } from "herdr";

export const SCOPES = [["main", "Main content"], ["page", "Whole page"], ["selection", "Selection"]];
export const ACTIONS = [
  ["copy", "Copy as markdown", "mods/browser-markdown/copy.svg", "⌘⇧M"],
  ["doc", "Open in Doc pane", "mods/astrolabe-doc/doc.svg", ""],
  ["file", "Save to clips folder", "mods/browser-markdown/save.svg", ""],
];

/** The command a choice runs: never anything but browser.markdown on the menu's own browser. */
export function choice(browser, scope, to) {
  return ["browser.markdown", { browser, scope, to }];
}

export default class MarkdownMenu extends View {
  init(_props, cx) {
    this.at = 0;
    this.scope = 0;
    this.handle = cx.focus_handle();
    this.handle.focus();
  }

  choose(i) {
    const p = props() ?? {};
    const a = ACTIONS[i];
    if (!a || typeof p.browser !== "string") return;
    closeOverlay(p.overlay);
    const [name, args] = choice(p.browser, SCOPES[this.scope][0], a[0]);
    run(name, args);
  }

  render(cx) {
    const t = theme();
    return v_flex()
      .id("bm")
      .track_focus(this.handle)
      .w_full()
      .min_h(0)
      .p(5)
      .gap(2)
      .bg(t.popover)
      .text_size(12.8)
      .on_key_down((e, cx) => {
        if (e.key === "down") this.at = (this.at + 1) % ACTIONS.length;
        else if (e.key === "up") this.at = (this.at + ACTIONS.length - 1) % ACTIONS.length;
        else if (e.key === "right") this.scope = (this.scope + 1) % SCOPES.length;
        else if (e.key === "left") this.scope = (this.scope + SCOPES.length - 1) % SCOPES.length;
        else if (e.key === "enter") this.choose(this.at);
        else if (e.key === "escape") closeOverlay(props()?.overlay);
        else return;
        cx.notify();
      })
      .child(h_flex()
        .id("bm-scope")
        .mx(3).mb(3).p(2).gap(2)
        .rounded(6)
        .bg(t.raised ?? t.hover)
        .children(SCOPES.map(([, label], i) => div()
          .id(`bm-scope-${i}`)
          .flex_1()
          .py(3)
          .rounded(5)
          .text_size(11.5)
          .text_center()
          .text_color(i === this.scope ? t.foreground : t.dim)
          .when(i === this.scope, (el) => el.bg(t.popover).border_1().border_color(t.border))
          .hover((s) => s.text_color(t.foreground))
          .on_click((_e, cx) => { this.scope = i; cx.notify(); })
          .child(label))))
      .children(ACTIONS.map(([, label, icon, key], i) => h_flex()
        .id(`bm-${i}`)
        .h(31)
        .px(8)
        .gap(9)
        .rounded(7)
        .items_center()
        .text_color(t.foreground)
        .when(i === this.at, (el) => el.bg(t.selected))
        .hover((s) => s.bg(t.hover))
        .on_click(() => this.choose(i))
        .child(svg(icon).size(14).flex_none().text_color(t.muted))
        .child(div().flex_1().child(label))
        .child(div().text_size(11).text_color(t.dim).child(key))))
      .child(div().mx(7).my(4).h(1).bg(t.border))
      .child(div()
        .px(8).pb(4)
        .text_size(11)
        .text_color(t.dim)
        .child("Main content drops nav, ads and footers. Front matter keeps the title, address and date."));
  }
}
