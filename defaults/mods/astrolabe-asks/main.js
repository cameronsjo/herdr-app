// FORK(astrolabe-asks): the Asks panel and the sidebar's Asks row (Linear CAM-2359).
//
// Three kinds of copy (copyRole):
// - the background copy (src/window/fork_mods.rs): polls `forgectl attention list --json`
//   while the astrolabe layout shows, publishes the rows as shared "astrolabe.asks", keeps the
//   Since you left recap as shared "astrolabe.recap", and takes astrolabe-asks.open and
//   astrolabe-asks.refresh;
// - the sidebar block (props {part: "row"}): one Asks row with the count, which opens the panel;
// - the panel (an overlay): the rows, the filter chips, the recap and the all-clear state.
//
// Every row opens where the yes happens; nothing here approves, runs or merges anything.
// forgectl reads its sources without writing, and so does this mod.

import { View, div } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { agents, checking, closeOverlay, exec, layout, nextCommand, openOverlay, props, run, settings, setShared, shared, theme, window } from "herdr";
import { CHIPS, FIRST_ROWS, AWAY_MS, RECAP_TTL_MS, parseAttention, asksFrom, complete, sourceNotes, filterRows, chipCounts, moreLine, snapshot, recapLines, recapLine, awayLabel } from "./rows.js";

const ASKS = "astrolabe.asks";
const RECAP = "astrolabe.recap";
const OPEN = "astrolabe.asks.open";
const ROW_NODE = "asks";

// forgectl is polled this often while the astrolabe layout shows and the window is up.
const POLL_MS = 30000;
const FORGECTL_TIMEOUT_MS = 15000;
// The away check runs this often; it reads two window flags and the agents list.
const AWAY_TICK_MS = 5000;

// The panel as drawn: 640 px wide, 8 px in from the sheet's top left corner.
const PANEL_W = 640;
const PANEL_H = 780;
const SHEET_TOP = 46;
const INSET = 8;

// Sploot the corgi, standing, from the all-clear screen: a body layer and a scarf layer.
const SPLOOT_BODY = ["         ▗▙▗▙", "▗▄▄▄▄▄▄▄▄▟▛██▄", "█████████████▀▀", "▝▜▛▜▛▀▀▀▀▜▛▜▖"];
const SPLOOT_SCARF = [" ", "      ▀▀▀▙▖", "         █▌", " "];

function find(node, id) {
  if (node?.id === id) return node;
  for (const child of node?.children ?? []) {
    const found = find(child, id);
    if (found) return found;
  }
  return null;
}

export function copyRole(p) {
  if (p?.background === true) return "background";
  if (typeof p?.overlay === "string" && p.overlay) return "panel";
  return "row";
}

// What an astrolabe-asks.<command> asks of the background copy, or null.
export function commandAction(command) {
  const name = String(command ?? "").split(":")[0];
  return name === "open" || name === "refresh" ? name : null;
}

// Where the panel opens: the sheet's top left corner, in window px. A folded or hidden
// sidebar leaves the sheet an 8 px margin on the left.
export function panelSpot(tree, zoom = 1) {
  const side = find(tree, "sidebar");
  const x = !side || side.hidden ? INSET : (side.size?.px ?? 268) + INSET;
  return { x: x * zoom, y: (SHEET_TOP + INSET) * zoom };
}

// A click on the Asks row while the panel is open first closes the panel (a click beside a
// popup closes it), then reaches the row: a close this recent counts as that click's own.
const REOPEN_MS = 400;

// shared OPEN: { id } while the panel is open, { closedAt } after it closed.
export function panelOpen(value) {
  return typeof value?.id === "string" && value.id ? value.id : null;
}

// Opens the panel, or closes it when it is open.
function togglePanel(now = Date.now()) {
  const state = shared(OPEN);
  const open = panelOpen(state);
  if (open) {
    closeOverlay(open);
    setShared(OPEN, { closedAt: now });
    return;
  }
  if (Number.isFinite(state?.closedAt) && now - state.closedAt < REOPEN_MS) return;
  const zoom = Number(settings()?.zoom) || 1;
  const id = openOverlay({ mod: "astrolabe-asks", kind: "popup", frame: "none", at: panelSpot(layout(), zoom), width: PANEL_W, height: PANEL_H });
  setShared(OPEN, { id });
  run("astrolabe-asks.refresh", {});
}

// Goes where a row's yes happens.
function openRow(row) {
  const o = row?.open;
  if (!o) return;
  if (o.kind === "url") run("browser.open", { url: o.url, place: "tab" });
  else if (o.kind === "pane") run("pane.focus", { pane: o.pane });
  // Until the script detail lands (CAM-2361), a script opens the desk dashboard, where `y` runs it.
  else if (o.kind === "script") run("tab.new", { name: "Desk", argv: ["forgectl", "desk"] });
}

export default class Asks extends View {
  init(_props, cx) {
    this.role = copyRole(props());
    this.chip = "all";
    this.all = false; // the panel shows every row, not the first few
    if (checking()) return;
    if (this.role !== "background") return;

    // A panel open when the app last quit is gone now.
    setShared(OPEN, null);
    this.polling = false;
    this.leftAt = null;
    this.before = null;
    cx.spawn(async (cx) => {
      for (;;) {
        const action = commandAction(await nextCommand());
        if (action === "open") togglePanel();
        else if (action === "refresh") await this.poll(true);
      }
    });
    cx.timer.every(POLL_MS, () => void this.poll(false));
    cx.timer.every(AWAY_TICK_MS, () => this.away());
    cx.spawn(async () => this.poll(false));
  }

  // Polls forgectl and publishes what it says. Skipped while the astrolabe layout is not
  // shown or the window is hidden, unless `force` (the panel just opened).
  async poll(force) {
    if (this.polling) return;
    if (!force && (!find(layout(), ROW_NODE) || window()?.visible === false)) return;
    this.polling = true;
    const was = shared(ASKS);
    // A failed poll keeps the rows it last read and says why; it never empties the list.
    const failed = (failure) => ({ at: Date.now(), raw: Array.isArray(was?.raw) ? was.raw : [], sources: null, failure });
    let next;
    try {
      const r = await exec("forgectl", ["attention", "list", "--json"], { timeout: FORGECTL_TIMEOUT_MS });
      const parsed = r.code === 0 ? parseAttention(r.stdout) : null;
      next = parsed ? { at: Date.now(), raw: parsed.raw, sources: parsed.sources, failure: null } : failed(r.code === 0 ? "its answer could not be read" : `it exited ${r.code}`);
    } catch {
      next = failed("forgectl is not installed or did not answer");
    } finally {
      this.polling = false;
    }
    if (JSON.stringify({ ...was, at: 0 }) !== JSON.stringify({ ...next, at: 0 })) setShared(ASKS, next);
  }

  // Keeps the recap: the window going inactive or hidden starts an absence; coming back
  // after AWAY_MS or more writes the agents that changed meanwhile. The panel never opens
  // by itself; the Asks row says how much changed.
  away() {
    const w = window();
    if (!w) return;
    const recap = shared(RECAP);
    if (recap && !(Date.now() - (recap.backAt ?? 0) < RECAP_TTL_MS)) setShared(RECAP, null);
    const gone = w.active === false || w.visible === false;
    if (gone && this.leftAt === null) {
      this.leftAt = Date.now();
      this.before = snapshot(agents());
    } else if (!gone && this.leftAt !== null) {
      const now = Date.now();
      if (now - this.leftAt >= AWAY_MS) {
        // Each absence replaces the last one's recap, even with nothing to say.
        const lines = recapLines(this.before, agents(), now);
        setShared(RECAP, lines.length > 0 ? { leftAt: this.leftAt, backAt: now, lines, spend: null } : null);
      }
      this.leftAt = null;
      this.before = null;
    }
  }

  render() {
    const t = theme();
    if (this.role === "panel") return this.panel(t);
    return this.row(t);
  }

  // The sidebar's Asks row: "Asks" and the count, "· N changes while away" after an
  // absence, "· all clear" with nothing waiting. On the rail, the count alone.
  row(t) {
    const data = shared(ASKS);
    const recap = shared(RECAP);
    const n = asksFrom(data?.raw).length;
    const known = complete(data);
    const fresh = recap && Date.now() - Number(recap.backAt) < RECAP_TTL_MS;
    const changes = fresh && Array.isArray(recap.lines) ? recap.lines.length : 0;
    const side = find(layout(), "sidebar");
    const narrow = (side?.size?.px ?? Infinity) < 160;
    const open = Boolean(panelOpen(shared(OPEN)));
    const count = (el) => el.child(div().flex_none().h(18).px(8).rounded(4).flex().items_center().bg(t.ansi4).text_color(t.accent_foreground ?? t.background).text_size(11).font_semibold().child(String(n)));

    if (narrow) {
      const tip = known ? (n > 0 ? `Asks: ${n}` : "Asks: all clear") : n > 0 ? `Asks: ${n} (partly read)` : data ? "Asks: could not read" : "Asks: reading…";
      return h_flex().size_full().bg(t.chrome).items_center().justify_center().child(
        div().id("asks-rail").size(22).rounded(6).flex().items_center().justify_center().cursor_pointer()
          .bg(n > 0 ? t.ansi4 : t.raised).text_color(n > 0 ? t.accent_foreground ?? t.background : t.dim).text_size(11).font_semibold()
          .tooltip(tip)
          .on_click(() => togglePanel())
          .child(known || n > 0 ? String(n) : "?"),
      );
    }

    const row = h_flex().id("asks-row").h(30).px(8).rounded(4).items_center().gap(8).cursor_pointer()
      .text_size(13)
      .hover((s) => s.bg(t.hover))
      .on_click(() => togglePanel());
    let styled;
    if (changes > 0) {
      styled = count(row.bg(t.selected ?? t.hover).border_1().border_color(t.accent)
        .child(div().font_medium().text_color(t.foreground).child("Asks"))
        .child(div().flex_1().min_w(0).truncate().text_color(t.ansi11 ?? t.accent).child(`· ${changes} ${changes === 1 ? "change" : "changes"} while away`)));
    } else if (n > 0 || !known) {
      // Rows read before a failed poll still count; with none and no full read, the row says
      // it could not read rather than "all clear".
      const base = row.bg(open ? t.selected ?? t.hover : t.hover).child(div().font_medium().text_color(t.foreground).child("Asks"));
      styled = n > 0
        ? count(base.when(!known, (el) => el.child(div().flex_1().min_w(0).truncate().text_color(t.dim).child("· partly read"))).when(known, (el) => el.child(div().flex_1())))
        : base.child(div().flex_1().text_color(t.dim).child(data ? "· could not read" : "· reading…"));
    } else {
      styled = row.when(open, (el) => el.bg(t.hover))
        .child(div().font_medium().text_color(t.muted).child("Asks"))
        .child(div().flex_1().text_color(t.dim).child("· all clear"));
    }
    return v_flex().size_full().bg(t.chrome).px(8).pb(8).justify_end().child(styled);
  }

  async close() {
    if (this.role === "panel" && panelOpen(shared(OPEN)) === props().overlay) setShared(OPEN, { closedAt: Date.now() });
  }

  closePanel() {
    closeOverlay(props().overlay);
    setShared(OPEN, { closedAt: Date.now() });
  }

  panel(t) {
    const data = shared(ASKS);
    const recap = shared(RECAP);
    const rows = asksFrom(data?.raw);
    // A recap past its age is not drawn, even before the background copy drops it.
    const fresh = recap && Date.now() - Number(recap.backAt) < RECAP_TTL_MS;
    const lines = fresh && Array.isArray(recap.lines) ? recap.lines.map(recapLine) : [];
    const known = complete(data);
    const notes = data ? sourceNotes(data.sources, data.failure) : [];
    const mono = settings()?.font ?? "JetBrains Mono";

    const frame = v_flex().id("asks-panel").w(PANEL_W).h(PANEL_H).p(24).gap(8)
      .bg(t.popover).border_1().border_color(t.border).rounded(12).shadow_md()
      .text_size(13).text_color(t.foreground)
      .on_mouse_down("left", (_e, cx) => cx.stop_propagation());

    const close = this.button(t, "asks-close", "Close", () => this.closePanel());
    const header = (title) => h_flex().items_center().gap(8).child(title).child(div().flex_1()).child(close);

    if (rows.length === 0 && lines.length === 0 && known) {
      return frame.gap(16)
        .child(header(this.eyebrow(t, "Asks · 0")))
        .child(v_flex().flex_1().items_center().justify_center().gap(24)
          .child(this.sploot(t, mono))
          .child(div().font_family(mono).text_size(48).font_bold().text_color(t.accent).child("all clear."))
          .child(div().text_size(14).text_color(t.muted).child("Nothing is waiting on you."))
          .children(notes.map((n, i) => div().id(`asks-note-${i}`).text_size(12).text_color(t.dim).child(n))));
    }

    const shown = filterRows(rows, this.chip);
    // With the recap above them, one row fewer fits before "N more".
    const firstRows = lines.length > 0 ? FIRST_ROWS - 1 : FIRST_ROWS;
    const first = this.all ? shown : shown.slice(0, firstRows);
    const hidden = this.all ? [] : shown.slice(firstRows);
    const counts = chipCounts(rows);

    return frame
      .child(header(div().font_family(mono).text_size(20).font_bold().child(`Asks · ${rows.length}`)))
      .when(lines.length > 0, (el) => el.child(this.recap(t, recap, lines)).when(rows.length > 0, (el) => el.child(this.eyebrow(t, "Waiting on you"))))
      .when(rows.length === 0, (el) => el.child(div().flex_none().text_color(t.muted).child(known ? "Nothing else is waiting on you." : data ? "The asks could not be read." : "Reading the asks…")))
      .when(rows.length > 0, (el) => el.child(h_flex().gap(8).flex_wrap().mb(8).children(CHIPS.map((c) => this.chipEl(t, c, counts[c.id])))))
      .child(v_flex().id("asks-rows").flex_1().min_h(0).gap(8).overflow_y_scrollbar()
        .children(first.map((r) => this.rowEl(t, r)))
        .when(hidden.length > 0, (el) => el.child(
          h_flex().id("asks-more").flex_none().p(16).gap(16).items_center().rounded(8).border_1().border_dashed().border_color(t.border)
            .child(div().flex_1().text_color(t.dim).child(moreLine(hidden)))
            .child(div().id("asks-show").text_color(t.accent).cursor_pointer().hover((s) => s.text_color(t.ansi11 ?? t.accent))
              .on_click((_e, cx) => { this.all = true; cx.notify(); }).child("Show")))))
      .children(notes.map((n, i) => div().id(`asks-note-${i}`).flex_none().text_size(12).text_color(t.dim).child(n)));
  }

  eyebrow(t, text) {
    return div().text_size(11).font_medium().text_color(t.muted).child(text.toUpperCase());
  }

  button(t, id, label, click) {
    return h_flex().id(id).flex_none().h(32).px(16).rounded(4).items_center().border_1().border_color(t.accent)
      .text_color(t.accent).text_size(13).font_medium().cursor_pointer()
      .hover((s) => s.bg(t.hover)).on_click(click).child(label);
  }

  chipEl(t, c, n) {
    const on = this.chip === c.id;
    return div().id(`asks-chip-${c.id}`).px(12).py(4).rounded(999).border_1().cursor_pointer()
      .border_color(on ? t.accent : t.input ?? t.border).bg(on ? t.selected ?? t.hover : t.popover)
      .text_size(12).text_color(on ? t.foreground : t.muted)
      .hover((s) => s.bg(t.hover))
      .on_click((_e, cx) => { this.chip = c.id; this.all = false; cx.notify(); })
      .child(`${c.label} ${n}`);
  }

  rowEl(t, r) {
    return h_flex().id(`asks-${r.key}`).flex_none().gap(16).items_center().pl(16).pr(8).py(8).rounded(8).border_1().border_color(t.border).bg(t.surface)
      .child(div().w(96).flex_none().font_semibold().truncate().child(r.label))
      .child(h_flex().flex_1().min_w(0).gap(4).child(div().min_w(0).truncate().child(r.title)).when(Boolean(r.detail), (el) => el.child(div().flex_none().text_color(t.dim).child(r.detail))))
      .when(Boolean(r.open), (el) => el.child(this.button(t, `asks-open-${r.key}`, "Open", () => { this.closePanel(); openRow(r); })));
  }

  recap(t, recap, lines) {
    const label = awayLabel(recap.leftAt, recap.backAt);
    return v_flex().flex_none().gap(4).p(16).my(8).rounded(8).bg(t.canvas).border_l(3).border_color(t.accent)
      .child(h_flex().items_center().gap(8).mb(4)
        .child(div().flex_1().text_size(11).font_medium().text_color(t.muted).child(label.toUpperCase()))
        .child(div().id("asks-read").text_size(12).text_color(t.accent).cursor_pointer().on_click(() => setShared(RECAP, null)).child("Mark as read")))
      .children(lines.map((l) => h_flex().id(`asks-recap-${l.address}`).gap(8).items_center()
        .child(div().w(80).flex_none().font_semibold().truncate().child(l.name))
        .child(h_flex().flex_1().min_w(0).gap(4).child(div().child(l.text)).when(Boolean(l.wait), (el) => el.child(div().text_color(t.dim).child(l.wait))))
        .when(Boolean(l.pane), (el) => el.child(div().id(`asks-go-${l.address}`).text_color(t.accent).cursor_pointer()
          .on_click(() => {
            this.closePanel();
            // Only a pane an agent is in now: a pane named in an old recap may be gone or reused.
            if (agents().some((a) => a.pane === l.pane)) run("pane.focus", { pane: l.pane });
          }).child(l.go)))))
      .when(Number.isFinite(recap.spend), (el) => el.child(div().mt(4).text_size(12).text_color(t.dim).child(`Spent while away: $${recap.spend.toFixed(2)}`)));
  }

  sploot(t, mono) {
    const layer = (lines, color) => v_flex().children(lines.map((s, i) => div().id(`sp-${color}-${i}`).h(26).whitespace_nowrap().text_color(color).child(s.replace(/ /g, " "))));
    return div().relative().font_family(mono).text_size(20).line_height(26)
      .child(layer(SPLOOT_BODY, t.accent))
      .child(div().absolute().top_0().left_0().child(layer(SPLOOT_SCARF, t.ansi5)));
  }
}
