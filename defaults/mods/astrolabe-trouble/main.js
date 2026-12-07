// FORK(astrolabe-trouble): crashed, stalled and offline states (Linear CAM-2391).
//
// Two kinds of copy:
// - the background copy (src/window/fork_mods.rs, on every layout) watches agents(), panes() and
//   machines(), publishes shared "astrolabe.trouble" (trouble.js), shows or hides the astrolabe
//   layout's `trouble-banner` block, and owns three commands:
//     astrolabe-trouble.restart:<pane>   a crashed Claude Code picks up where it left off, in its
//                                        own pane's shell, with the flags the app started it with
//     astrolabe-trouble.nudge:<terminal> a stalled agent gets a fixed one-line question
//     astrolabe-trouble.retry:<machine>  asks the core to look at an offline machine again
// - the banner block (`part: "banner"`) draws the offline banner. It reads no commands.
// Nothing here approves, denies or starts a new agent.

import { View, div } from "gpui-kit";
import { h_flex } from "gpui-base";
import { agents, checking, hc, layout, machines, nextCommand, notify, panes, props, run, setShared, shared, terminals, theme } from "herdr";
import { NUDGE, bannerText, commandOf, offline, resumeLine, track } from "./trouble.js";

const KEY = "astrolabe.trouble";
const BANNER = "trouble-banner";
// How often the background copy looks. A crash shows within this; agents() is in memory, so a look is cheap.
const LOOK_MS = 2000;

function find(node, id) {
  if (node?.id === id) return node;
  for (const child of node?.children ?? []) {
    const found = find(child, id);
    if (found) return found;
  }
  return null;
}

export default class AstrolabeTrouble extends View {
  init(_props, cx) {
    const p = props() ?? {};
    this.role = p.background === true ? "background" : "banner";
    if (this.role !== "background" || checking()) return;
    this.memory = {};
    this.crashed = {};
    this.offline = null; // null: not looked yet, so the first look sets the banner either way
    setShared(KEY, { crashed: {}, offline: [], at: Date.now() });
    // A background copy is never rendered (src/window/fork_mods.rs), so it looks on a timer.
    this.watch();
    cx.timer.every(LOOK_MS, () => this.watch());
    cx.spawn(async () => {
      for (;;) {
        const text = await nextCommand();
        // One failed command must not end the loop.
        try {
          await this.command(text);
        } catch (e) {
          notify({ title: "Astrolabe", body: `Can't do that: ${String(e?.message ?? e).slice(0, 200)}`, level: "error" });
        }
      }
    });
  }

  async command(text) {
    const c = commandOf(text);
    if (!c) return;
    if (c.action === "restart") return this.restart(c.id);
    if (c.action === "nudge") return this.nudge(c.id);
    if (c.action === "retry") return this.retry(c.id);
  }

  // Only a pane this copy saw crash, still showing the same terminal, on this computer.
  async restart(pane) {
    const c = this.crashed[pane];
    const fail = (why) => notify({ title: "Restart", body: why, level: "error" });
    if (!c) return fail("That agent is not stopped, so there is nothing to restart.");
    const p = (panes() ?? []).find((x) => x.pane === pane);
    if (!p || p.terminal !== c.terminal || c.terminal.includes("/")) return fail("Its pane has closed. Nothing ran.");
    if ((agents() ?? []).some((a) => a.pane === pane)) return fail("An agent is already running in that pane. Nothing ran.");
    const t = (terminals() ?? []).find((x) => x.address === c.terminal);
    const r = resumeLine(t?.argv, c.program);
    if (r.why) return fail(r.why);
    const out = await hc(["send", c.terminal, r.line]);
    if (out.code !== 0) return fail(`Couldn't type the restart into its terminal: ${(out.stderr || out.stdout || "").trim().slice(0, 160)}`);
    notify({ title: "Restart", body: "Picking up where it left off, in the same pane.", level: "success" });
  }

  // Only a working agent the app marks stalled, on this computer.
  async nudge(terminal) {
    const a = (agents() ?? []).find((x) => x.address === terminal);
    if (!a || a.status !== "working" || !a.stalled || terminal.includes("/")) {
      return notify({ title: "Nudge", body: "That agent is no longer stalled. Nothing was sent.", level: "info" });
    }
    const out = await hc(["send", terminal, NUDGE]);
    if (out.code !== 0) notify({ title: "Nudge", body: "Couldn't send the nudge.", level: "error" });
  }

  // `hc machine ls` asks each core again; the layout follows when one answers.
  async retry(machine) {
    if (!(this.offline ?? []).includes(machine)) return;
    const out = await hc(["machine", "ls", "--json"]).catch(() => null);
    if (!out || out.code !== 0) notify({ title: machine, body: "Still unreachable.", level: "warning" });
  }

  // One look: crashes, offline machines, and the banner block to match.
  watch() {
    const now = Date.now();
    const r = track(this.memory, this.crashed, agents(), panes(), now);
    this.memory = r.memory;
    const off = offline(machines());
    const offChanged = this.offline === null || off.join("\n") !== this.offline.join("\n");
    if (r.changed) this.crashed = r.crashed;
    if (offChanged) {
      this.offline = off;
      const node = find(layout(), BANNER);
      if (node && Boolean(node.hidden) === off.length > 0) run(off.length ? "layout.show" : "layout.hide", { id: BANNER });
    }
    if (r.changed || offChanged) setShared(KEY, { crashed: this.crashed, offline: this.offline, at: now });
  }

  renderBanner() {
    const t = theme();
    const text = bannerText(shared(KEY)?.offline ?? []);
    if (!text) return div().size_full();
    const names = shared(KEY).offline;
    const button = (id, label, onClick) => div().id(id).h(28).px(12).flex().items_center().rounded(4)
      .border_1().border_color(t.accent).text_color(t.accent).font_medium().cursor_pointer()
      .hover((s) => s.bg(t.hover)).active((s) => s.bg(t.selected)).on_click(onClick).child(label);
    return h_flex().size_full().px(16).pt(10).bg(t.background).child(
      h_flex().w_full().h(44).px(14).gap(12).items_center().rounded(8).border_1().border_dashed().border_color(t.blocked)
        .bg(t.hover).text_size(13).text_color(t.blocked)
        .child(div().flex_none().font_semibold().child(text.title))
        .child(div().flex_1().min_w(0).truncate().child(text.body))
        .child(button("trouble-retry", "Retry", () => names.forEach((m) => run(`astrolabe-trouble.retry:${m}`, {}))))
        .child(button("trouble-details", "Details", () => run("app.settings", { section: "machines" }))));
  }

  render() {
    return this.role === "banner" ? this.renderBanner() : div();
  }
}
