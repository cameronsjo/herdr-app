// FORK(astrolabe-asks): the Asks panel and the sidebar's Asks row (Linear CAM-2359).
//
// Three kinds of copy (copyRole):
// - the background copy (src/window/fork_mods.rs): polls `forgectl attention list --json`
//   while the astrolabe layout shows, publishes the rows as shared "astrolabe.asks", keeps the
//   Since you left recap as shared "astrolabe.recap", and takes astrolabe-asks.open and
//   astrolabe-asks.refresh;
// - the sidebar block (props {part: "row"}): one Asks row with the count, which opens the panel;
// - the dock (props {part: "dock"}): the panel's list kept open right of the sheet, a layout
//   block shown only while the layout's Asks panel option is on;
// - the panel (an overlay): the relay's waiting approvals and forms first (CAM-2541), then the
//   rows, the filter chips, the recap and the all-clear state;
// - the script detail (an overlay, props {part: "script", name}, CAM-2361): a staged desk
//   script, its hash and Skip. It has no Run: see rows.js.
//
// Every row opens where the yes happens (a PR in the Diff pane, which has its own Merge); nothing
// here approves, runs or merges anything. A relay approval is the app's native card (Review and
// Deny), named by id: Approve is only in the review window the app draws itself.
// The script detail's Skip, on a click, is the one action, and the desk dashboard undoes it.
// forgectl reads its sources without writing, and so does this mod.

import { View, div } from "gpui-kit";
import { approvalCard } from "herdr-native";
import { v_flex, h_flex } from "gpui-base";
import { agents, checking, closeOverlay, exec, layout, nextCommand, openOverlay, panes, props, run, settings, setShared, shared, spaces, theme, window } from "herdr";
import { FIRST_ROWS, chipsShown, rowVerb, deskTab, AWAY_MS, RECAP_TTL_MS, parseAttention, asksFrom, complete, sourceNotes, filterRows, chipCounts, moreLine, snapshot, recapLines, recapLine, awayLabel, scriptView, skipArgv, askTarget, deskName, prPane, awaySpend, spendShown, relayAsks, relayCount } from "./rows.js";
import { LEDGER_KEY, spentToday } from "./cost.js";

const ASKS = "astrolabe.asks";
const RECAP = "astrolabe.recap";
const OPEN = "astrolabe.asks.open";
// The relay's state, as the background needs-you copy publishes it (CAM-2541).
const RELAY = "astrolabe.state";
const ROW_NODE = "asks";

// forgectl is polled this often while the astrolabe layout shows and the window is up.
const POLL_MS = 30000;
const FORGECTL_TIMEOUT_MS = 15000;
// The away check runs this often; it reads two window flags and the agents list.
const AWAY_TICK_MS = 5000;

// The panel as drawn: 640 px wide, 8 px in from the sheet's top left corner.
const PANEL_W = 640;
const PANEL_H = 780;
// The script detail: the panel widened, a 380 px list beside the script.
const SCRIPT_W = 1040;
const LIST_W = 380;
const STATUS_TIMEOUT_MS = 10000;
const SHEET_TOP = 46;
const INSET = 8;

// The mascot, standing, from the all-clear screen: a body layer and a scarf layer.
const MASCOT_BODY = ["         ▗▙▗▙", "▗▄▄▄▄▄▄▄▄▟▛██▄", "█████████████▀▀", "▝▜▛▜▛▀▀▀▀▜▛▜▖"];
const MASCOT_SCARF = [" ", "      ▀▀▀▙▖", "         █▌", " "];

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
  if (typeof p?.overlay === "string" && p.overlay) return p.part === "script" ? "script" : "panel";
  return p?.part === "dock" ? "dock" : "row";
}

// What an astrolabe-asks.<command> asks of the background copy, or null. "show" opens the panel
// and never closes it (the oldest-ask jump, CAM-2541); "open" toggles it.
export function commandAction(command) {
  const name = String(command ?? "").split(":")[0];
  return name === "open" || name === "refresh" || name === "show" ? name : null;
}

// Where the panel opens: the sheet's top left corner, in window px. A folded or hidden
// sidebar leaves the sheet an 8 px margin on the left.
export function panelSpot(tree, zoom = 1) {
  const side = find(tree, "sidebar");
  // Layout sizes are any mod's to set (layout.resize): kept to sane bounds.
  const px = (v, max) => Math.min(max, Math.max(0, Number(v) || 0));
  const x = !side || side.hidden ? INSET : px(side.size?.px ?? 268, 1200) + INSET;
  // The offline banner (astrolabe-trouble, CAM-2391) sits over the sheet while it shows.
  const banner = find(tree, "trouble-banner");
  const drop = banner && !banner.hidden ? px(banner.size?.px, 200) : 0;
  return { x: x * zoom, y: (SHEET_TOP + drop + INSET) * zoom };
}

// A click on the Asks row while the panel is open first closes the panel (a click beside a
// popup closes it), then reaches the row: a close this recent counts as that click's own.
const REOPEN_MS = 400;

// shared OPEN: { id } while the panel is open, { closedAt } after it closed.
export function panelOpen(value) {
  return typeof value?.id === "string" && value.id ? value.id : null;
}

// Opens the panel, or closes it when it is open. `keep`: an open panel stays open.
function togglePanel(now = Date.now(), keep = false) {
  const state = shared(OPEN);
  const open = panelOpen(state);
  if (open && keep) return;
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
  // A PR opens in the Diff pane beside its repo's terminal, else in a browser tab.
  if (o.kind === "pr") { const split = prPane(o, panes(), spaces()); if (split) run("pane.split", split); else run("browser.open", { url: o.url, place: "tab" }); }
  else if (o.kind === "pane") run("pane.focus", { pane: o.pane });
  else if (o.kind === "script") openScript(o.name);
}

// The script detail, in the panel's place.
function openScript(name) {
  const zoom = Number(settings()?.zoom) || 1;
  const id = openOverlay({ mod: "astrolabe-asks", kind: "popup", frame: "none", at: panelSpot(layout(), zoom), width: SCRIPT_W, height: PANEL_H, props: { part: "script", name } });
  setShared(OPEN, { id });
}

// The enter move (Linear CAM-2392): a dialog rises 6 px and fades in over 200 ms. `risen` turns
// true on a timer just after the first render, and `transition` eases the change natively.
const RISE_MS = 200;
const rise = (el, risen) => el.relative().top(risen ? 0 : 6).opacity(risen ? 1 : 0).transition("top", RISE_MS).transition("opacity", RISE_MS);
const RISE_TIMER = (view, cx) => (cx.timer ? cx.timer.after(16, (cx) => { view.risen = true; cx.notify(); }) : (view.risen = true));

export default class Asks extends View {
  init(_props, cx) {
    this.role = copyRole(props());
    if (this.role === "panel" || this.role === "script") RISE_TIMER(this, cx);
    this.chip = "all";
    this.all = false; // the panel shows every row, not the first few
    if (checking()) return;
    if (this.role === "script") {
      this.sel = String(props().name ?? "");
      this.view = null;
      this.why = null; // why the detail could not be read
      this.busy = false;
      this.said = null; // what Skip answered
      this.handle = cx.focus_handle();
      this.handle.focus();
      cx.spawn(async (cx) => { await this.load(); cx.notify(); });
      return;
    }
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
        else if (action === "show") togglePanel(Date.now(), true);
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
      this.spentAtLeave = spentToday(shared(LEDGER_KEY), this.leftAt);
    } else if (!gone && this.leftAt !== null) {
      const now = Date.now();
      if (now - this.leftAt >= AWAY_MS) {
        // Each absence replaces the last one's recap, even with nothing to say.
        const lines = recapLines(this.before, agents(), now, shared("astrolabe.trouble")?.crashed);
        // Spend while away: today's total now less what it was at the leave, the same day only
        // (the ledger starts over at midnight). The ledger is the cost mod's (CAM-2386).
        const spend = awaySpend(this.spentAtLeave, spentToday(shared(LEDGER_KEY), now), this.leftAt, now);
        setShared(RECAP, lines.length > 0 ? { leftAt: this.leftAt, backAt: now, lines, spend } : null);
      }
      this.leftAt = null;
      this.before = null;
      this.spentAtLeave = null;
    }
  }

  render() {
    const t = theme();
    if (this.role === "panel") return rise(this.panel(t), this.risen);
    if (this.role === "script") return rise(this.script(t), this.risen);
    if (this.role === "dock") return this.panel(t, true);
    return this.row(t);
  }

  // The sidebar's Asks row: "Asks" and the count, "· N changes while away" after an
  // absence, "· all clear" with nothing waiting. On the rail, the count alone.
  row(t) {
    const data = shared(ASKS);
    const recap = shared(RECAP);
    // The relay's approvals and forms count too, and a relay file that won't parse is never
    // "all clear" (CAM-2541).
    const relay = relayAsks(shared(RELAY));
    const urgent = relay.approvals.length > 0 || relay.unreadable;
    const n = asksFrom(data?.raw).length + relayCount(relay);
    // Before the relay's file is first read, nothing may say "all clear" either.
    const known = complete(data) && relay.read && !relay.unreadable;
    const fresh = recap && Date.now() - Number(recap.backAt) < RECAP_TTL_MS;
    const changes = fresh && Array.isArray(recap.lines) ? recap.lines.length : 0;
    const side = find(layout(), "sidebar");
    const narrow = (side?.size?.px ?? Infinity) < 160;
    const open = Boolean(panelOpen(shared(OPEN)));
    // An approval times out as a deny: while one waits, the count takes the blocked color.
    const fill = urgent ? t.blocked : t.ansi4;
    const count = (el) => el.child(div().id("asks-count").flex_none().h(18).px(8).rounded(4).flex().items_center().bg(fill).text_color(t.accent_foreground ?? t.background).text_size(11).font_semibold().child(String(n)));

    if (narrow) {
      const tip = relay.unreadable ? `Asks: ${n}, relay state unreadable` : relay.approvals.length > 0 ? `Asks: ${n}, ${relay.approvals.length} ${relay.approvals.length === 1 ? "approval" : "approvals"} waiting` : known ? (n > 0 ? `Asks: ${n}` : "Asks: all clear") : n > 0 ? `Asks: ${n} (partly read)` : data ? "Asks: could not read" : "Asks: reading…";
      return h_flex().size_full().bg(t.chrome).items_center().justify_center().child(
        div().id("asks-rail").size(22).rounded(6).flex().items_center().justify_center().cursor_pointer()
          .bg(n > 0 ? fill : t.raised).text_color(n > 0 ? t.accent_foreground ?? t.background : t.dim).text_size(11).font_semibold()
          .tooltip(tip)
          .on_click(() => togglePanel())
          .child(known || n > 0 ? String(n) : "?"),
      );
    }

    const row = h_flex().id("asks-row").h(30).px(8).rounded(4).items_center().gap(8).cursor_pointer()
      .text_size(13)
      .hover((s) => s.bg(t.hover)).active((s) => s.bg("#0000001f"))
      .on_click(() => togglePanel());
    let styled;
    // While approvals wait, or the relay's file won't read, the row says so in words.
    const apr = relay.approvals.length;
    const relayWords = relay.unreadable ? "· relay state unreadable" : apr > 0 ? `· ${apr} ${apr === 1 ? "approval" : "approvals"} waiting` : "";
    if (changes > 0 && !urgent) {
      styled = count(row.bg(t.selected ?? t.hover).border_1().border_color(t.accent)
        .child(div().font_medium().text_color(t.foreground).child("Asks"))
        .child(div().flex_1().min_w(0).truncate().text_color(t.ansi11 ?? t.accent).child(`· ${changes} ${changes === 1 ? "change" : "changes"} while away`)));
    } else if (n > 0 || !known) {
      // Rows read before a failed poll still count; with none and no full read, the row says
      // it could not read rather than "all clear".
      const base = row.bg(open ? t.selected ?? t.hover : t.hover).child(div().font_medium().text_color(t.foreground).child("Asks"));
      const why = relayWords || (!relay.read ? "· reading…" : !known ? "· partly read" : "");
      styled = n > 0
        ? count(base.child(div().flex_1().min_w(0).truncate().text_color(urgent ? t.blocked : t.dim).child(why)))
        : base.child(div().flex_1().text_color(t.dim).child(data && relay.read ? "· could not read" : "· reading…"));
    } else {
      styled = row.when(open, (el) => el.bg(t.hover))
        .child(div().font_medium().text_color(t.muted).child("Asks"))
        .child(div().flex_1().text_color(t.dim).child("· all clear"));
    }
    return v_flex().size_full().bg(t.chrome).px(8).pb(8).justify_end().child(styled);
  }

  async close() {
    if ((this.role === "panel" || this.role === "script") && panelOpen(shared(OPEN)) === props().overlay) setShared(OPEN, { closedAt: Date.now() });
  }

  // The script rows the Scripts chip shows, from the background copy's last read.
  scripts() {
    return asksFrom(shared(ASKS)?.raw).filter((r) => r.open?.kind === "script");
  }

  // Reads the selected item. The view drawn is the one this read returned; nothing reads the
  // item again between drawing and a click.
  async load() {
    const name = this.sel;
    // Any mod can open this overlay with any props: only a desk item name reaches forgectl.
    if (!deskName(name)) {
      this.view = null;
      this.why = "That is not a desk item.";
      return;
    }
    const row = this.scripts().find((r) => r.open.name === name);
    try {
      const r = await exec("forgectl", ["desk", "status", name, "--json", "--script"], { timeout: STATUS_TIMEOUT_MS });
      if (name !== this.sel) return;
      let parsed = null;
      try { parsed = r.code === 0 ? JSON.parse(r.stdout) : null; } catch { parsed = null; }
      this.view = parsed ? scriptView(parsed, row?.worker, name) : null;
      this.why = this.view ? null : r.code === 0 ? "forgectl's answer could not be read." : `forgectl exited ${r.code}.`;
    } catch {
      if (name !== this.sel) return;
      this.view = null;
      this.why = "forgectl is not installed or did not answer.";
    }
  }

  select(name, cx) {
    if (!name || name === this.sel) return;
    this.sel = name;
    this.view = null;
    this.why = null;
    this.said = null;
    cx.notify();
    cx.spawn(async (cx) => { await this.load(); cx.notify(); });
  }

  // Skip by click: moves a waiting item to skipped/. The dashboard's u brings it back.
  skip(cx) {
    const argv = skipArgv(this.view);
    if (!argv || this.busy) return;
    const name = this.sel;
    this.busy = true;
    cx.notify();
    cx.spawn(async (cx) => {
      let said;
      try {
        const r = await exec("forgectl", argv, { timeout: STATUS_TIMEOUT_MS });
        said = r.code === 0 ? "Skipped. The desk dashboard's u brings it back." : `Skip failed: forgectl exited ${r.code}.`;
      } catch {
        said = "Skip failed: forgectl did not answer.";
      }
      // The answer belongs to the item it was for, not to one selected since.
      if (name === this.sel) this.said = said;
      this.busy = false;
      await this.load();
      run("astrolabe-asks.refresh", {});
      cx.notify();
    });
  }

  script(t) {
    const mono = settings()?.font ?? "JetBrains Mono";
    const list = this.scripts();
    const v = this.view;
    const move = (d, cx) => {
      if (list.length === 0) return;
      const i = list.findIndex((r) => r.open.name === this.sel);
      const next = list[Math.max(0, Math.min(list.length - 1, (i < 0 ? 0 : i + d)))];
      this.select(next.open.name, cx);
    };
    const side = v_flex().id("script-list").w(LIST_W).flex_none().min_h(0).gap(4).pr(16).border_r_1().border_color(t.border)
      .child(div().font_family(mono).text_size(20).font_bold().mb(8).child(`Scripts · ${list.length}`))
      .child(v_flex().id("script-rows").flex_1().min_h(0).gap(4).overflow_y_scrollbar()
        .children(list.map((r) => {
          const on = r.open.name === this.sel;
          return v_flex().id(`script-${r.key}`).flex_none().p(12).gap(2).rounded(8).cursor_pointer()
            .bg(on ? t.selected ?? t.hover : t.popover).when(on, (el) => el.border_l(3).border_color(t.accent))
            .hover((s) => s.bg(t.hover)).active((s) => s.bg("#0000001f"))
            .on_click((_e, cx) => this.select(r.open.name, cx))
            .child(div().font_family(mono).truncate().child(r.title))
            .when(Boolean(r.detail), (el) => el.child(div().text_size(12).text_color(t.dim).truncate().child(r.detail)));
        })))
      .child(h_flex().flex_none().gap(12).pt(8).text_size(11).text_color(t.dim).child("J K  move").child("Esc  close"));

    const body = v_flex().id("script-detail").flex_1().min_w(0).min_h(0).gap(12).pl(24);
    if (!v) {
      body.child(div().text_color(t.muted).child(this.why ?? "Reading the script…"));
    } else {
      const ask = askTarget(v, agents());
      const canSkip = Boolean(skipArgv(v)) && !this.busy;
      body
        .child(h_flex().items_center().gap(8)
          .child(div().flex_1().min_w(0).font_family(mono).text_size(20).font_bold().truncate().child(v.title))
          .child(this.button(t, "script-close", "Close", () => this.closePanel())))
        .child(div().text_size(12).text_color(t.muted).child(`${v.who ? `Staged by ${v.who} · ` : ""}from ${v.folder || "an unknown folder"} (as the stager reported) · runs in your home folder`))
        // What finishing looks like, in one line: the ask is done once the script is run or skipped.
        .when(v.pending, (el) => el.child(div().id("script-next").text_color(t.foreground).child("To finish: read it, then run it in the desk, or skip it.")))
        .child(v_flex().id("script-hash").flex_none().gap(2).p(12).rounded(8).border_1()
          .border_color(v.hash === "matches" ? t.border : t.ansi1 ?? t.border)
          .child(div().text_color(v.hash === "matches" ? t.foreground : t.ansi1 ?? t.foreground).child(
            v.hash === "matches" ? "Hash matches the one recorded when it was queued"
              : v.hash === "changed" ? "This script changed after it was staged. It can't be run. Ask for it to be staged again."
              : "The hash could not be checked."))
          .when(Boolean(v.sha), (el) => el.child(div().font_family(mono).text_size(11).text_color(t.dim).child(`sha256 ${v.sha}`)))
          .when(v.hidden, (el) => el.child(div().text_color(t.ansi1 ?? t.foreground).child("It holds characters that don't show. Read it on the desk dashboard before you run it."))))
        .when(Boolean(v.note), (el) => el.child(div().id("script-note").flex_none().max_h(96).p(12).rounded(8).bg(t.canvas).text_size(13).overflow_y_scrollbar().child(v.note)))
        .child(v_flex().id("script-lines").flex_1().min_h(0).p(12).rounded(8).border_1().border_color(t.border).bg(t.canvas)
          .font_family(mono).text_size(12).overflow_y_scrollbar()
          .children(v.lines.map((l) => h_flex().gap(12).items_start()
            .child(div().w(32).flex_none().text_color(t.dim).child(String(l.n)))
            .child(div().flex_1().min_w(0).child(l.t || " "))))
          .when(v.more > 0, (el) => el.child(div().pt(8).text_color(t.dim).child(`${v.more} more lines: read them on the desk dashboard.`))))
        .when(!v.pending, (el) => el.child(div().text_color(t.muted).child(`It is ${v.state || "not waiting"} now.`)))
        .child(h_flex().flex_none().gap(8).items_center()
          // Run happens in the desk dashboard, in a terminal tab the person drives; this only opens it.
          .child(v.pending && deskTab(spaces()) ? this.button(t, "script-desk", "Open the desk", () => {
              // Again at the click: the active space may have changed since the draw.
              const args = deskTab(spaces());
              if (!args) return;
              this.closePanel();
              run("tab.new", args);
            })
            : this.quiet(t, "script-desk", "Open the desk", v.pending ? "Open a space on this computer first: the desk runs here." : "Only a waiting script is run from the desk."))
          .child(canSkip ? this.button(t, "script-skip", "Skip", (_e, cx) => this.skip(cx)) : this.quiet(t, "script-skip", "Skip", "Only a waiting script can be skipped."))
          .child(ask ? this.button(t, "script-ask", `Ask ${ask.name || "its agent"} about it`, () => {
              // Again at the click: an agent that turned blocked since the draw takes no focus.
              const now = askTarget(this.view, agents());
              if (!now) return;
              this.closePanel();
              run("pane.focus", { pane: now.pane });
            })
            : this.quiet(t, "script-ask", "Ask its agent about it", "The agent that staged it isn't open here, or it is waiting on a prompt."))
          .child(div().flex_1()))
        .when(v.pending, (el) => el.child(div().text_size(12).text_color(t.dim).child("Open the desk starts forgectl desk in a new tab: pick this script there to run it. Skip drops it; the desk's u brings it back.")))
        .when(Boolean(this.said), (el) => el.child(div().text_size(12).text_color(t.muted).child(this.said)))
        .when(v.output !== null, (el) => el.child(v_flex().id("script-output").flex_none().max_h(160).p(12).rounded(8).border_1().border_color(t.border)
          .font_family(mono).text_size(12).overflow_y_scrollbar()
          .child(div().text_size(11).text_color(t.dim).mb(4).child("OUTPUT"))
          .child(div().child(v.output))));
    }

    return h_flex().id("asks-script").track_focus(this.handle).w(SCRIPT_W).h(PANEL_H).p(24)
      .bg(t.popover).border_1().border_color(t.border).rounded(12).shadow_md()
      .text_size(13).text_color(t.foreground)
      .on_mouse_down("left", (_e, cx) => cx.stop_propagation())
      // Keys move and close only. No key skips, focuses or runs anything.
      .on_key_down((e, cx) => {
        if (e.key === "j" || e.key === "down") move(1, cx);
        else if (e.key === "k" || e.key === "up") move(-1, cx);
        else if (e.key === "escape") this.closePanel();
      })
      .child(side)
      .child(body);
  }

  // A disabled button: drawn, not clickable, with why in its tooltip.
  quiet(t, id, label, why) {
    return h_flex().id(id).flex_none().h(32).px(16).rounded(4).items_center().border_1().border_color(t.border)
      .text_color(t.dim).text_size(13).tooltip(why).child(label);
  }

  // The dock is a layout block, not an overlay: a row's Open leaves it where it is.
  closePanel() {
    if (this.role === "dock") return;
    closeOverlay(props().overlay);
    setShared(OPEN, { closedAt: Date.now() });
  }

  // `docked`: drawn as the dock, filling its block with no Close (the layout option hides it).
  panel(t, docked = false) {
    const data = shared(ASKS);
    const recap = shared(RECAP);
    const rows = asksFrom(data?.raw);
    // A recap past its age is not drawn, even before the background copy drops it.
    const fresh = recap && Date.now() - Number(recap.backAt) < RECAP_TTL_MS;
    const lines = fresh && Array.isArray(recap.lines) ? recap.lines.map(recapLine) : [];
    const known = complete(data);
    const notes = data ? sourceNotes(data.sources, data.failure) : [];
    // The relay's approvals and forms (CAM-2541): above every other row, never filtered by a
    // chip and never folded into "N more", since an unseen approval times out as a deny.
    const relay = relayAsks(shared(RELAY));
    const waiting = relayCount(relay);
    const mono = settings()?.font ?? "JetBrains Mono";

    const frame = docked
      ? v_flex().id("asks-dock-body").size_full().min_w(0).p(16).gap(8)
        .bg(t.background).border_1().border_color(t.border).rounded(11).text_size(13).text_color(t.foreground)
      // The popup fits its body, so the panel is as tall as its rows, up to PANEL_H.
      : v_flex().id("asks-panel").w(PANEL_W).max_h(PANEL_H).p(24).gap(8)
        .bg(t.popover).border_1().border_color(t.border).rounded(12).shadow_md()
        .text_size(13).text_color(t.foreground)
        .on_mouse_down("left", (_e, cx) => cx.stop_propagation());

    const close = this.button(t, "asks-close", "Close", () => this.closePanel());
    // The dock sits right of the sheet's 8 px margin, on the chrome; its own 8 px keeps it off the window's edge.
    const placed = (el) => (docked ? v_flex().id("asks-dock").size_full().min_w(0).pr(8).pb(8).child(el) : el);
    const header = (title) => h_flex().items_center().gap(8).child(title).child(div().flex_1()).when(!docked, (el) => el.child(close));

    if (rows.length === 0 && lines.length === 0 && known && relay.read && waiting === 0) {
      return placed(frame.gap(16)
        .child(header(this.eyebrow(t, "Asks · 0")))
        .child(v_flex().flex_1().items_center().justify_center().gap(24)
          .child(this.mascot(t, mono))
          .child(div().font_family(mono).text_size(docked ? 32 : 48).font_bold().text_color(t.accent).child("all clear."))
          .child(div().text_size(14).text_color(t.muted).child("Nothing is waiting on you."))
          .children(notes.map((n, i) => div().id(`asks-note-${i}`).text_size(12).text_color(t.dim).child(n)))));
    }

    // Only chips that narrow the list: none with nothing in it, and no row of chips at all
    // when every chip would show the same rows as All.
    const chips = chipsShown(chipCounts(rows, waiting));
    if (!chips.some((c) => c.id === this.chip)) this.chip = "all";
    const shown = filterRows(rows, this.chip);
    // With the recap above them, one row fewer fits before "N more".
    const firstRows = lines.length > 0 ? FIRST_ROWS - 1 : FIRST_ROWS;
    const first = this.all ? shown : shown.slice(0, firstRows);
    const hidden = this.all ? [] : shown.slice(firstRows);

    return placed(frame
      .child(header(div().font_family(mono).text_size(20).font_bold().child(`Asks · ${rows.length + waiting}`)))
      // The dock can be short: there the recap scrolls with the list, after the relay's approvals,
      // so a long recap can't squeeze an approval out of sight (an unseen approval times out as a deny).
      .when(!docked && lines.length > 0, (el) => el.child(this.recap(t, recap, lines)).when(rows.length > 0, (el) => el.child(this.eyebrow(t, "Waiting on you"))))
      .when(rows.length === 0 && !(known && (!relay.read || relay.unreadable)), (el) => el.child(div().flex_none().text_color(t.muted).child(known ? "Nothing else is waiting on you." : data ? "The asks could not be read." : "Reading the asks…")))
      .when(!relay.read, (el) => el.child(div().id("asks-relay-reading").flex_none().text_size(12).text_color(t.dim).child("Reading the relay's approvals…")))
      .when(chips.length > 0, (el) => el.child(h_flex().gap(8).flex_wrap().mb(8).children(chips.map((c) => this.chipEl(t, c, c.n)))))
      // In the dock the list fills its block; in the panel it takes its rows' height and
      // scrolls once the panel reaches PANEL_H.
      .child(v_flex().id("asks-rows").when(docked, (el) => el.flex_1()).when(!docked, (el) => el.flex_shrink(1)).min_h(0).gap(8).overflow_y_scrollbar()
        .children(this.relayEls(t, relay))
        .when(docked && lines.length > 0, (el) => el.child(this.recap(t, recap, lines)).when(rows.length > 0, (el) => el.child(this.eyebrow(t, "Waiting on you"))))
        .children(first.map((r) => this.rowEl(t, r, docked)))
        .when(hidden.length > 0, (el) => el.child(
          h_flex().id("asks-more").flex_none().p(16).gap(16).items_center().rounded(8).border_1().border_dashed().border_color(t.border)
            .child(div().flex_1().text_color(t.dim).child(moreLine(hidden)))
            .child(div().id("asks-show").text_color(t.accent).cursor_pointer().hover((s) => s.text_color(t.ansi11 ?? t.accent)).active((s) => s.bg("#0000001f"))
              .on_click((_e, cx) => { this.all = true; cx.notify(); }).child("Show")))))
      .children(notes.map((n, i) => div().id(`asks-note-${i}`).flex_none().text_size(12).text_color(t.dim).child(n))));
  }

  // The relay's part of the list: each approval as the app's own card, named by id and nothing
  // else; each form as a row whose Open asks the background needs-you copy to open the relay's
  // page for that session (it checks the session against the file it read); a line when the
  // relay's file won't parse.
  relayEls(t, relay) {
    const out = [];
    if (relay.approvals.length > 0) {
      out.push(div().id("asks-approvals").flex_none().child(this.eyebrow(t, `Approvals · ${relay.approvals.length}`)));
      for (const a of relay.approvals) out.push(div().id(`asks-apr-${a.id}`).w_full().min_w(0).flex_none().child(approvalCard(a.id)));
    }
    for (const f of relay.forms) {
      out.push(h_flex().id(`asks-form-${f.id}`).flex_none().gap(16).items_center().pl(16).pr(8).py(8).rounded(8).border_1().border_color(t.border).bg(t.surface)
        .child(div().w(96).flex_none().font_semibold().child("Form"))
        .child(div().flex_1().min_w(0).truncate().child(f.title))
        .when(Boolean(f.session), (el) => el.child(this.button(t, `asks-form-open-${f.id}`, "Fill in", () => { this.closePanel(); run(`astrolabe-needs-you.form:${f.session}`); }))));
    }
    if (relay.unreadable) out.push(div().id("asks-relay-unreadable").flex_none().text_color(t.blocked).child("The relay's state file could not be read, so an approval may be waiting that is not listed here."));
    return out;
  }

  eyebrow(t, text) {
    return div().text_size(11).font_medium().text_color(t.muted).child(text.toUpperCase());
  }

  button(t, id, label, click) {
    return h_flex().id(id).flex_none().h(32).px(16).rounded(4).items_center().border_1().border_color(t.accent)
      .text_color(t.accent).text_size(13).font_medium().cursor_pointer()
      .hover((s) => s.bg(t.hover)).active((s) => s.bg("#0000001f")).on_click(click).child(label);
  }

  chipEl(t, c, n) {
    const on = this.chip === c.id;
    return div().id(`asks-chip-${c.id}`).px(12).py(4).rounded(999).border_1().cursor_pointer()
      .border_color(on ? t.accent : t.input ?? t.border).bg(on ? t.selected ?? t.hover : t.popover)
      .text_size(12).text_color(on ? t.foreground : t.muted)
      .hover((s) => s.bg(t.hover)).active((s) => s.bg("#0000001f"))
      .on_click((_e, cx) => { this.chip = c.id; this.all = false; cx.notify(); })
      .child(`${c.label} ${n}`);
  }

  // `docked`: the narrow dock stacks the label, the title and the detail, so the title (a PR's
  // repo, say) keeps its width instead of truncating beside a fixed label.
  rowEl(t, r, docked = false) {
    const words = docked
      ? v_flex().flex_1().min_w(0).gap(2)
        .child(div().font_semibold().truncate().child(r.label))
        .child(div().min_w(0).whitespace_normal().child(r.title))
        .when(Boolean(r.detail), (el) => el.child(div().truncate().text_color(t.dim).child(r.detail)))
      : null;
    return h_flex().id(`asks-${r.key}`).flex_none().gap(docked ? 8 : 16).items_center().pl(docked ? 12 : 16).pr(8).py(8).rounded(8).border_1().border_color(t.border).bg(t.surface)
      .when(docked, (el) => el.child(words))
      // The title over the detail, each cut short with an ellipsis: a long detail (a script's
      // note, say) never runs under the Open button.
      .when(!docked, (el) => el.child(div().w(80).flex_none().font_semibold().truncate().child(r.label))
        .child(v_flex().flex_1().min_w(0).gap(2).child(div().min_w(0).truncate().child(r.title))
          .when(Boolean(r.detail), (el) => el.child(div().min_w(0).truncate().text_size(12).text_color(t.dim).child(r.detail)))))
      .when(Boolean(r.open), (el) => el.child(this.button(t, `asks-open-${r.key}`, rowVerb(r), () => { this.closePanel(); openRow(r); })));
  }

  recap(t, recap, lines) {
    const label = awayLabel(recap.leftAt, recap.backAt);
    return v_flex().flex_none().gap(4).p(16).my(8).rounded(8).bg(t.canvas).border_l(3).border_color(t.accent)
      .child(h_flex().items_center().gap(8).mb(4)
        .child(div().flex_1().text_size(11).font_medium().text_color(t.muted).child(label.toUpperCase()))
        .child(div().id("asks-read").text_size(12).text_color(t.accent).cursor_pointer().on_click(() => setShared(RECAP, null)).child("Mark as read")))
      .children(lines.map((l) => h_flex().id(`asks-recap-${l.address}`).gap(8).items_center()
        .child(div().size(18).rounded(4).flex_none().flex().items_center().justify_center()
          .bg(l.mark.color ? t[l.mark.color] ?? t.raised : t.raised).text_color(l.mark.color ? t.accent_foreground ?? t.background : t.foreground)
          .text_size(10).font_bold().child(l.mark.letter))
        .child(div().w(80).flex_none().font_semibold().truncate().child(l.name))
        .child(h_flex().flex_1().min_w(0).gap(4).child(div().min_w(0).truncate().child(l.text)).when(Boolean(l.wait), (el) => el.child(div().flex_none().text_color(t.dim).child(l.wait))))
        .when(Boolean(l.pane), (el) => el.child(div().id(`asks-go-${l.address}`).text_color(t.accent).cursor_pointer()
          .on_click(() => {
            this.closePanel();
            // Only a pane an agent is in now: a pane named in an old recap may be gone or reused.
            if (agents().some((a) => a.pane === l.pane)) run("pane.focus", { pane: l.pane });
          }).child(l.go)))))
      .when(spendShown(recap.spend) !== null, (el) => el.child(div().mt(4).text_size(12).text_color(t.dim).child(`Spent while away: $${spendShown(recap.spend).toFixed(2)}`)));
  }

  mascot(t, mono) {
    const layer = (lines, color) => v_flex().children(lines.map((s, i) => div().id(`sp-${color}-${i}`).h(26).whitespace_nowrap().text_color(color).child(s.replace(/ /g, " "))));
    return div().relative().font_family(mono).text_size(20).line_height(26)
      .child(layer(MASCOT_BODY, t.accent))
      .child(div().absolute().top_0().left_0().child(layer(MASCOT_SCARF, t.ansi5)));
  }
}
