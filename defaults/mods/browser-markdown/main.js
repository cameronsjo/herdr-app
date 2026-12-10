// FORK(browser): the browser bar's markdown menu (CAM-2836). Opened as a popup by the bar's
// markdown button with props { browser }: pick what part of the page (the article, the whole
// page, or the selection), then copy it, open it in the Doc pane, or save it to the clips
// folder (settings.json browser.clips_folder, default ~/Documents/Clips), or send it to a new
// agent: "Send to agent…" lists the startable projects on this computer (shared
// astrolabe.projects); Enter saves the page and astrolabe-projects starts the project's agent
// with the file as its first message. It never types into a running agent.
// ↑/↓ move, ←/→ change the part, Enter runs, Esc closes (in the project list, ← or Esc goes back).

import { View, div, svg } from "gpui-kit";
import { v_flex, h_flex, ScrollHandle } from "gpui-base";
import { run, props, closeOverlay, shared, theme } from "herdr";

export const SCOPES = [["main", "Main content"], ["page", "Whole page"], ["selection", "Selection"]];
export const ACTIONS = [
  ["copy", "Copy as markdown", "mods/browser-markdown/copy.svg", "⌘⇧M"],
  ["doc", "Open in Doc pane", "mods/astrolabe-doc/doc.svg", ""],
  ["file", "Save to clips folder", "mods/browser-markdown/save.svg", ""],
  ["agent", "Send to agent…", "mods/browser-markdown/send.svg", "pick a project"],
];

/** The command a choice runs: never anything but browser.markdown on the menu's own browser. */
export function choice(browser, scope, to) {
  return ["browser.markdown", { browser, scope, to }];
}

/** The command a project row runs: browser.markdown to "agent", with what the row showed. */
export function sendTo(browser, scope, row) {
  return ["browser.markdown", { browser, scope, to: "agent", project: row.name, grant: row.grant, shown: row.shown }];
}

// `astrolabe-projects/projects.js` shownField(): the harness, mode, model and folder behind a
// row (the row shows the first three), which the start compares exactly (a test pins the two equal; a mod can't import
// another mod's file).
export const shownField = (p) => `=${encodeURIComponent(JSON.stringify([p?.harness ?? null, p?.mode ?? null, p?.model ?? null, p?.folder ?? null]))}`;

const line = (v, n) => (typeof v === "string" ? Array.from(v.replace(/[\p{Cc}\p{Cf}\u2028\u2029]+/gu, " ").trim()).slice(0, n).join("") : "");

/** The rows of the project list: startable projects on this computer, from shared
 *  astrolabe.projects (display only; the start re-checks each against projects.json). */
export function projectRows(data) {
  const out = [];
  for (const p of (Array.isArray(data?.projects) ? data.projects : []).slice(0, 50)) {
    if (p?.startable !== true || p.machine != null || typeof p.grant !== "string" || !/^[0-9a-f]{8}$/.test(p.grant)) continue;
    if (typeof p.name !== "string" || !/^[A-Za-z0-9._ -]{1,40}$/.test(p.name) || typeof p.harness !== "string") continue;
    // The hint comes from the fields the start compares, never the record's display words.
    const mode = p.harness === "pi" && p.mode == null ? "no permission control" : line(p.mode, 24);
    const hint = [line(p.harness, 12), mode, line(p.model, 24)].filter(Boolean).join(" · ");
    out.push({ name: p.name, grant: p.grant, shown: shownField(p), hint });
  }
  return out;
}

export default class MarkdownMenu extends View {
  init(_props, cx) {
    this.at = 0;
    this.scope = 0;
    // The project list ("Send to agent…") is open, and its highlighted row.
    this.listing = false;
    this.pick = 0;
    this.scroll = ScrollHandle.new();
    this.handle = cx.focus_handle();
    this.handle.focus();
  }

  choose(i) {
    const p = props() ?? {};
    const a = ACTIONS[i];
    if (!a || typeof p.browser !== "string") return;
    if (a[0] === "agent") {
      this.listing = true;
      this.top();
      return;
    }
    closeOverlay(p.overlay);
    const [name, args] = choice(p.browser, SCOPES[this.scope][0], a[0]);
    run(name, args);
  }

  // The project list opens at its first row, scrolled to the top.
  top() {
    this.pick = 0;
    this.scroll.scroll_to_item(0);
  }

  send(row) {
    const p = props() ?? {};
    if (!row || typeof p.browser !== "string") return;
    closeOverlay(p.overlay);
    const [name, args] = sendTo(p.browser, SCOPES[this.scope][0], row);
    run(name, args);
  }

  row(t, id, selected, icon, label, hint, click) {
    return h_flex()
      .id(id)
      .flex_none()
      .h(31)
      .px(8)
      .gap(9)
      .rounded(7)
      .items_center()
      .text_color(t.foreground)
      .when(selected, (el) => el.bg(t.selected))
      .hover((s) => s.bg(t.hover))
      .on_click(click)
      .child(icon)
      .child(div().flex_1().min_w(0).truncate().child(label))
      .child(div().flex_none().max_w(150).truncate().text_size(11).text_color(t.dim).child(hint));
  }

  // "Send to agent…": the project list, in the same popup.
  renderList(t, cx) {
    const rows = projectRows(shared("astrolabe.projects"));
    if (this.pick >= rows.length) this.pick = Math.max(0, rows.length - 1);
    const back = () => { this.listing = false; this.top(); cx.notify(); };
    return v_flex()
      .id("bm")
      .track_focus(this.handle)
      .size_full()
      .min_h(0)
      .p(5)
      .gap(2)
      .bg(t.popover)
      .text_size(12.8)
      .on_key_down((e, cx) => {
        if (e.key === "down" && rows.length) this.pick = (this.pick + 1) % rows.length;
        else if (e.key === "up" && rows.length) this.pick = (this.pick + rows.length - 1) % rows.length;
        else if (e.key === "enter") return this.send(rows[this.pick]);
        else if (e.key === "left" || e.key === "escape") { this.listing = false; this.top(); return cx.notify(); }
        else return;
        // The highlighted row stays in view: Enter never sends one the person can't see.
        this.scroll.scroll_to_item(this.pick);
        cx.notify();
      })
      .child(this.row(t, "bm-back", false, svg("mods/pane/back.svg").size(14).flex_none().text_color(t.muted), div().text_color(t.dim).child("Send to a new agent"), "", back))
      .child(div().flex_none().mx(7).my(4).h(1).bg(t.border))
      .child(v_flex().id("bm-projects").flex_1().min_h(0).gap(2).overflow_y_scrollbar().track_scroll(this.scroll)
        .children(rows.map((r, i) => this.row(t, `bm-p-${i}`, i === this.pick, div().flex_none().mx(4).size(6).rounded(3).bg(t.muted), r.name, r.hint, () => this.send(r)))))
      .child(div()
        .flex_none()
        .px(8).pb(4)
        .text_size(11)
        .text_color(t.dim)
        .child(rows.length
          ? "Saves the page to the clips folder, then starts an agent in the project with the file as its first message. It never types into a running agent."
          : "No project on this computer can start an agent. Add one to projects.json."));
  }

  render(cx) {
    const t = theme();
    if (this.listing) return this.renderList(t, cx);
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
      .children(ACTIONS.map(([, label, icon, key], i) => this.row(t, `bm-${i}`, i === this.at, svg(icon).size(14).flex_none().text_color(t.muted), label, key, (_e, cx) => { this.choose(i); cx.notify(); })))
      .child(div().mx(7).my(4).h(1).bg(t.border))
      .child(div()
        .px(8).pb(4)
        .text_size(11)
        .text_color(t.dim)
        .child("Main content drops nav, ads and footers. Front matter keeps the title, address and date."));
  }
}
