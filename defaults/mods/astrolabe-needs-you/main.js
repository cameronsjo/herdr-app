// FORK(astrolabe): Exception-first unified Needs-You queue.
// Watches ~/.local/state/astrolabe/state.json via watchFolder and deduplicates relay
// approvals/egress/forms against herdr-app agents() (FORK(attention)) and Factory gates.
// Three kinds of copy (copyRole): the background copy (src/window/fork_mods.rs, on every layout)
// owns the macOS Dock setBadge count and shared "astrolabe.state", and takes astrolabe-needs-you.open and
// astrolabe-needs-you.refresh; a layout block (the astrolabe sidebar) and a pane (astrolabe-needs-you.open) only draw
// the queue, so no two copies badge. A relay approval is drawn by the app's native
// approvalCard (src/fork/astrolabe_card.rs), given only the item's id: a read-only summary with Review
// and Deny. Approve exists only in the review window the app draws itself. No mod API approves or denies.

import { View, div, svg } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { approvalCard } from "herdr-native";
import { agents, checking, exec, focused, home, layout, nextCommand, notify, panes, props, readTextFile, run, setBadge, setShared, theme, watchFolder } from "herdr";

const KIND_LABELS = {
  tool: "Tool",
  pi_confirm: "Confirm",
  pi_select: "Select",
  terminal_approval: "Terminal",
  egress: "Network",
  url_open: "Link",
  factory: "Factory",
  form: "Form",
};

const REASON_LABELS = {
  permission: "Approval needed",
  question: "Waiting for answer",
  auth: "Sign in required",
  error: "Needs attention",
  waiting: "Waiting for input",
};

function find(node, id) {
  if (node?.id === id) return node;
  for (const child of node?.children ?? []) {
    const found = find(child, id);
    if (found) return found;
  }
  return null;
}

// The sidebar's rail goes by its width, matching agents and spaces.
const narrow = () => (find(layout(), "sidebar")?.size?.px ?? Infinity) < 160;

// Which copy this is, from its props: "background" (fork_mods.rs passes background: true),
// "pane" (opened by astrolabe-needs-you.open), else "block" (a layout names it).
function copyRole(props) {
  if (props?.background === true) return "background";
  if (props?.view === "pane") return "pane";
  return "block";
}

// astrolabe-needs-you.open: the agents list's own needs-you view (agents/fork.js needsPane) as a pane beside
// the focused one, named PANE_NAME; a second open focuses it.
const PANE_NAME = "Needs you";
function paneSplitArgs() {
  return { direction: "right", mod: "agents", props: { view: "needs-you" } };
}

// The needs-you pane in the visible tab, if one is open.
function openNeedsPane(all, tab) {
  return all.find((p) => p.mod === "agents" && p.name === PANE_NAME && p.tab === tab) ?? null;
}

// What a astrolabe-needs-you.<command> asks of the background copy ("open:<x>" is open), or null.
// "oldest-ask" (Linear CAM-2380) ignores any payload: it only ever picks by age.
function commandAction(command) {
  const name = String(command ?? "").split(":")[0];
  return name === "open" || name === "refresh" || name === "oldest-ask" ? name : null;
}

// astrolabe-needs-you.oldest-ask: the blocked agent waiting longest, or null. Oldest core `since`
// first; an agent with no time goes after every timed one; ties go to the lower `seq`. Agents
// outside Herdr's terminals have no pane and are not in agents(). Relay asks are not reached
// yet: nothing joins a relay session to a pane until CAM-2395 (the follow-up is CAM-2541).
function oldestAsk(list) {
  const blocked = (Array.isArray(list) ? list : []).filter((a) => a && a.status === "blocked" && (a.pane || a.address));
  const time = (a) => (Number.isFinite(a.since) ? a.since : Infinity);
  blocked.sort((x, y) => time(x) - time(y) || (x.seq ?? 0) - (y.seq ?? 0));
  return blocked[0] ?? null;
}

// The astrolabe sidebar's block (defaults/layouts/astrolabe.json): the one place a relay
// approval card is drawn in that layout.
const BLOCK_ID = "needs-you";

// While hidden, the background copy reads state.json again every this many badge ticks.
const REREAD_TICKS = 5;
// A layout command that did not take is sent again at most this often.
const FIT_RETRY_MS = 30000;

// The command that makes the block match `count` ("layout.hide" with nothing waiting,
// "layout.show" with something), or null when it already does or the layout on screen has no
// such block of this mod (the main layout's needs-you block is an agents copy). `read`: the
// state file was read and parsed (or exists and won't parse, counted as waiting); before that
// the block may show but never hide.
function blockVisibility(tree, count, read = true) {
  const node = find(tree, BLOCK_ID);
  if (!node || node.content?.mod !== "astrolabe-needs-you") return null;
  const hide = read && !(count > 0);
  if (Boolean(node.hidden) === hide) return null;
  return hide ? "layout.hide" : "layout.show";
}

// The background copy is never drawn, so live data doesn't wake it: it recounts on this tick
// for agents that turn blocked (it publishes only when the count or the file changed).
const BADGE_TICK_MS = 2000;
// A missing state folder (no relay yet) rejects the watch: try again, backing off to the second.
const WATCH_RETRY_MS = [5000, 60000];

function cleanLine(text) {
  return String(text ?? "").replace(/\s+/g, " ").trim();
}

function formatReason(reason, attention) {
  const att = cleanLine(attention);
  if (reason === "attention" && att) return att;
  const raw = cleanLine(reason);
  if (!raw) return "Waiting for input in terminal";
  return REASON_LABELS[raw.toLowerCase()] ?? raw;
}

function parseStateSnapshot(raw) {
  if (!raw || typeof raw !== "string") return null;
  try {
    const parsed = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return null;
    return {
      version: typeof parsed.version === "number" ? parsed.version : 1,
      relayPid: typeof parsed.relayPid === "number" ? parsed.relayPid : 0,
      port: typeof parsed.port === "number" ? parsed.port : 48110,
      pendingCount: typeof parsed.pendingCount === "number" ? parsed.pendingCount : 0,
      needsYou: Array.isArray(parsed.needsYou) ? parsed.needsYou : [],
      forms: Array.isArray(parsed.forms) ? parsed.forms : [],
      spaces: parsed.spaces && typeof parsed.spaces === "object" ? parsed.spaces : {},
    };
  } catch {
    return null;
  }
}

function dedupeNeedsYou(relayItems, forms, herdrAgents) {
  const out = [];
  const seenKeys = new Set();

  for (const item of relayItems ?? []) {
    if (!item || typeof item.id !== "string") continue;
    const key = `${item.sessionId ?? ""}::${item.kind ?? "tool"}::${item.id}`;
    if (seenKeys.has(key)) continue;
    seenKeys.add(key);
    out.push({
      source: "relay",
      id: item.id,
      sessionId: item.sessionId ?? "",
      spaceId: item.spaceId ?? "default",
      kind: item.kind ?? "tool",
      title: item.title ?? "Approval needed",
      detail: item.detail ?? "",
      options: Array.isArray(item.options) ? item.options : [],
      remainingAwakeMs: typeof item.remainingAwakeMs === "number" ? item.remainingAwakeMs : 0,
    });
  }

  for (const form of forms ?? []) {
    if (!form || typeof form.id !== "string") continue;
    const key = `${form.sessionId ?? ""}::form::${form.id}`;
    if (seenKeys.has(key)) continue;
    seenKeys.add(key);
    out.push({
      source: "form",
      id: form.id,
      sessionId: form.sessionId ?? "",
      spaceId: form.spaceId ?? "default",
      kind: "form",
      title: form.title ?? "Input needed",
      detail: form.inputKind ?? "",
      options: [],
      remainingAwakeMs: 0,
    });
  }

  // Deduplicate blocked herdr-app terminal agents that already have a relay approval open.
  const relaySessions = new Set(out.map((item) => item.sessionId).filter(Boolean));
  for (const agent of herdrAgents ?? []) {
    if (!agent || agent.status !== "blocked") continue;
    const sessionKey = agent.sessionId ?? agent.address ?? agent.tab ?? "";
    if (sessionKey && relaySessions.has(sessionKey)) continue;
    out.push({
      source: "herdr-agent",
      id: `agent:${sessionKey || agent.title || "unknown"}`,
      sessionId: sessionKey,
      spaceId: agent.space ?? "default",
      kind: "terminal_approval",
      title: cleanLine(agent.title || agent.program?.name) || "Blocked agent",
      detail: formatReason(agent.reason, agent.attention),
      options: [],
      pane: agent.pane ?? null,
      address: agent.address ?? null,
      tab: agent.tab ?? null,
      remainingAwakeMs: 0,
    });
  }

  return out;
}

function badgeTextForCount(count) {
  if (!Number.isFinite(count) || count <= 0) return null;
  return count > 99 ? "99+" : String(Math.floor(count));
}

function buildCtlArgs(action, id) {
  if (action === "pane-url") return ["pane-url", "session", id];
  return ["status"];
}

// A relay approval: the app's native summary card, named by id and nothing else. Its Review
// opens the app's own review window, where Approve is.
function renderRelayCard(item) {
  return div().id(`ny-${item.id}`).w_full().min_w(0).flex_none().child(approvalCard(item.id));
}

function buildFocusCommand(item) {
  if (item?.pane) return { command: "pane.focus", args: { pane: item.pane } };
  if (item?.address) return { command: "pane.focus", args: { terminal: item.address } };
  if (item?.tab) return { command: "tab.select", args: { id: item.tab } };
  return null;
}

function formatRemainingAwake(ms) {
  if (!Number.isFinite(ms) || ms <= 0) return "";
  const mins = Math.ceil(ms / 60000);
  if (mins < 60) return `${mins}m left`;
  return `${Math.floor(mins / 60)}h ${mins % 60}m left`;
}

export default class NeedsYou extends View {
  init(_props, cx) {
    this.role = copyRole(props());
    this.snapshot = null;
    const base = (typeof home === "function" ? home() : null) || "~";
    this.stateDir = `${base}/.local/state/astrolabe`;
    this.statePath = `${this.stateDir}/state.json`;
    this.watch = null;
    this.raw = undefined; // the state.json text last parsed; undefined before the first read
    this.reads = 0; // reload() calls started, so an older read never overwrites a newer one
    this.published = null; // what the background copy last published

    if (checking()) return;

    if (this.role === "background") {
      cx.spawn(async (cx) => {
        for (;;) {
          const action = commandAction(await nextCommand());
          if (action === "open") this.openPane(cx);
          else if (action === "refresh") await this.reload();
          else if (action === "oldest-ask") this.jumpToOldest();
        }
      });
      // fitBlock first and on its own: a throw in publish never leaves the block hidden.
      cx.timer.every(BADGE_TICK_MS, () => {
        try { this.fitBlock(); } catch { /* the next tick tries again */ }
        this.publish();
      });
    }

    cx.spawn(async (cx) => {
      if (await this.reload()) cx.notify();
      let retry = WATCH_RETRY_MS[0];
      for (;;) {
        let changed;
        try {
          this.watch = watchFolder(this.stateDir);
          changed = await this.watch;
        } catch {
          await new Promise((done) => cx.timer.after(retry, done));
          retry = Math.min(retry * 2, WATCH_RETRY_MS[1]);
          if (await this.reload()) cx.notify();
          continue;
        }
        if (!Array.isArray(changed)) break;
        retry = WATCH_RETRY_MS[0];
        // The folder also holds the relay's event log, written per streamed token: an unchanged
        // state.json skips the parse and the redraw.
        if (await this.reload()) cx.notify();
      }
    });
  }

  // Reads state.json; true when its text changed (and the snapshot with it).
  async reload() {
    const read = ++this.reads;
    let raw;
    try {
      raw = await readTextFile(this.statePath);
    } catch {
      raw = null;
    }
    if (read !== this.reads) return false;
    if (raw === this.raw) return false;
    this.raw = raw;
    this.snapshot = parseStateSnapshot(raw);
    this.publish();
    return true;
  }

  // Only the background copy publishes and badges; the copies on screen only draw.
  publish() {
    if (this.role !== "background") return;
    const items = dedupeNeedsYou(this.snapshot?.needsYou, this.snapshot?.forms, agents());
    if (this.published && this.published.count === items.length && this.published.raw === this.raw) return;
    this.published = { count: items.length, raw: this.raw };
    const merged = {
      ...(this.snapshot ?? { version: 1, relayPid: 0, port: 48110, spaces: {} }),
      pendingCount: items.length,
    };
    setShared("astrolabe.state", merged);
    // The sole macOS Dock badge owner, on every layout.
    setBadge(badgeTextForCount(items.length));
  }

  // Linear CAM-2550: the astrolabe sidebar's block takes no room while nothing waits, and
  // comes back at its floor, cards and buttons showing, when something does. Only the
  // background copy does this: it runs on every layout, so the block's own copy, hidden,
  // still has someone to show it again.
  //
  // It fails open: the block hides only after a read that parsed. A state file that exists and
  // won't parse (a half-written file, say) counts as something waiting. While hidden it reads
  // the file again every REREAD_TICKS ticks, so a missed folder event can't keep it hidden.
  // With no state file at all (no relay on this machine) it stays on screen, by the same rule.
  // A command that keeps failing (an option in Settings binds the block) is not resent more
  // than once per FIT_RETRY_MS.
  idleText() {
    if (this.raw === undefined) return "Reading the relay's state…";
    if (this.raw === null) return "No relay state found.";
    if (this.unreadable()) return "Could not read the relay's state.";
    return "All clear — no pending decisions.";
  }

  unreadable() {
    return typeof this.raw === "string" && this.snapshot === null;
  }

  fitBlock() {
    const parsed = this.snapshot !== null;
    const unreadable = this.unreadable();
    const count = unreadable ? 1 : dedupeNeedsYou(this.snapshot?.needsYou, this.snapshot?.forms, agents()).length;
    const want = blockVisibility(layout(), count, parsed || unreadable);
    if (want === "layout.hide" || find(layout(), BLOCK_ID)?.hidden) {
      this.fitTicks = ((this.fitTicks ?? 0) + 1) % REREAD_TICKS;
      if (this.fitTicks === 0) void this.reload();
    }
    if (!want) return;
    const now = Date.now();
    if (this.lastFit?.want === want && now - this.lastFit.at < FIT_RETRY_MS) return;
    this.lastFit = { want, at: now };
    run(want, { id: BLOCK_ID });
  }

  // Focuses the visible tab's needs-you pane, else splits one and names it once it lands.
  openPane(cx) {
    const all = panes();
    const open = openNeedsPane(all, focused()?.tab);
    if (open) return run("pane.focus", { pane: open.pane });
    const before = new Set(all.map((p) => p.pane));
    run("pane.split", paneSplitArgs());
    let tries = 0;
    // Each timer callback gets its own cx; retries use that one, never openPane's.
    const name = (cx) => {
      const made = panes().find((p) => p.mod === "agents" && !before.has(p.pane));
      if (made) return run("pane.rename", { pane: made.pane, name: PANE_NAME });
      if (++tries < 10) cx.timer.after(100, name);
    };
    cx.timer.after(0, name);
  }

  // astrolabe-needs-you.oldest-ask: focus the blocked agent waiting longest. It only moves focus:
  // on a terminal showing a permission prompt, the person's next Enter answers that prompt.
  jumpToOldest() {
    const target = oldestAsk(agents());
    const cmd = target ? buildFocusCommand({ pane: target.pane, address: target.address }) : null;
    if (!cmd) return notify({ title: "Needs you", body: "Nothing needs you.", level: "info" });
    run(cmd.command, cmd.args);
  }

  async openSessionPane(sessionId) {
    if (!sessionId) return;
    try {
      const res = await exec("astrolabe-ctl", buildCtlArgs("pane-url", sessionId));
      const url = (res.stdout || "").trim();
      if (res.code === 0 && url.startsWith("http://127.0.0.1:")) {
        run("browser.open", { url, profile: "agent" });
      }
    } catch {
      // Relay unreachable; keep silent in UI.
    }
  }

  renderCard(item, t) {
    if (item.source === "relay") return renderRelayCard(item);
    const badge = KIND_LABELS[item.kind] ?? "Action";
    const ttl = formatRemainingAwake(item.remainingAwakeMs);
    const title = cleanLine(item.title) || "Approval needed";
    const detail = cleanLine(item.detail);
    const focusCmd = item.source === "herdr-agent" ? buildFocusCommand(item) : null;

    return v_flex()
      .id(`ny-${item.id}`)
      .w_full()
      .min_w(0)
      .flex_none()
      .overflow_hidden()
      .px(10)
      .py(8)
      .gap(6)
      .rounded(8)
      .bg(t.surface)
      .border_1()
      .border_color(t.border)
      .child(
        h_flex()
          .w_full()
          .min_w(0)
          .gap(6)
          .items_center()
          .child(
            div()
              .flex_none()
              .px(6)
              .h(18)
              .rounded(5)
              .bg(t.blocked + "26")
              .text_size(10.5)
              .font_semibold()
              .text_color(t.blocked)
              .flex()
              .items_center()
              .child(badge),
          )
          .child(
            div()
              .flex_1()
              .min_w(0)
              .truncate()
              .text_size(12.5)
              .font_medium()
              .text_color(t.foreground)
              .tooltip(title)
              .child(title),
          )
          .when(Boolean(ttl), (el) =>
            el.child(div().flex_none().text_size(10.5).text_color(t.dim).child(ttl)),
          ),
      )
      .when(Boolean(detail), (el) =>
        el.child(
          div()
            .w_full()
            .min_w(0)
            .truncate()
            .text_size(11.5)
            .text_color(t.dim)
            .tooltip(detail)
            .child(detail),
        ),
      )
      .when(item.source === "form", (el) =>
        el.child(
          h_flex()
            .w_full()
            .min_w(0)
            .items_center()
            .child(
              h_flex()
                .id(`ny-form-${item.id}`)
                .flex_none()
                .h(24)
                .px(9)
                .rounded(6)
                .items_center()
                .bg(t.accent)
                .text_size(11.5)
                .font_medium()
                .text_color(t.accent_foreground ?? t.background)
                .cursor_pointer()
                .hover((s) => s.opacity(0.9)).active((s) => s.opacity(0.75))
                .on_click(() => void this.openSessionPane(item.sessionId))
                .child("Open form"),
            ),
        ),
      )
      .when(Boolean(focusCmd), (el) =>
        el.child(
          h_flex()
            .w_full()
            .min_w(0)
            .items_center()
            .child(
              h_flex()
                .id(`ny-jump-${item.id}`)
                .flex_none()
                .h(24)
                .px(8)
                .gap(5)
                .rounded(6)
                .items_center()
                .bg(t.raised)
                .border_1()
                .border_color(t.border)
                .text_size(11.5)
                .font_medium()
                .text_color(t.foreground)
                .cursor_pointer()
                .hover((s) => s.bg(t.hover)).active((s) => s.bg("#0000001f"))
                .on_click(() => run(focusCmd.command, focusCmd.args))
                .child(svg("mods/workspace-chrome/terminal.svg").size(12).flex_none().text_color(t.muted))
                .child("Jump to terminal"),
            ),
        ),
      );
  }

  render(_props, cx) {
    const t = theme();
    // A pane goes by its own width (its cards fill it); only the sidebar block becomes a rail.
    const collapsed = this.role === "block" && narrow();
    const items = dedupeNeedsYou(this.snapshot?.needsYou, this.snapshot?.forms, agents());

    if (collapsed) {
      return v_flex()
        .size_full()
        .min_h(0)
        .bg(t.chrome)
        .border_t(1)
        .border_color(t.border)
        .py(10)
        .items_center()
        .child(
          div()
            .id("ny-rail-count")
            .size(22)
            .rounded(6)
            .flex()
            .items_center()
            .justify_center()
            .bg(items.length > 0 ? t.blocked + "26" : t.raised)
            .text_size(11)
            .font_semibold()
            .text_color(items.length > 0 ? t.blocked : t.dim)
            .tooltip(items.length > 0 ? `${items.length} ${items.length === 1 ? "item needs" : "items need"} you` : "All clear")
            .child(items.length > 0 ? String(items.length) : "0"),
        );
    }

    return v_flex()
      .size_full()
      .min_h(0)
      .min_w(0)
      .bg(t.chrome)
      // A sidebar section's top rule; a pane has its own header above it.
      .when(this.role !== "pane", (el) => el.border_t(1).border_color(t.border))
      .text_size(13)
      .child(
        h_flex()
          .px(16)
          .h(36)
          .pt(10)
          .pb(4)
          .flex_none()
          .items_center()
          .gap(6)
          .child(div().text_size(11.5).font_medium().text_color(t.dim).child("Needs you"))
          .when(items.length > 0, (el) =>
            el.child(
              div()
                .flex_none()
                .px(6)
                .h(18)
                .rounded(5)
                .bg(t.blocked + "26")
                .text_size(10.5)
                .font_semibold()
                .text_color(t.blocked)
                .flex()
                .items_center()
                .justify_center()
                .child(String(items.length)),
            ),
          )
          .child(div().flex_1()),
      )
      .when(items.length === 0, (el) =>
        el.child(
          div()
            .px(16)
            .py(4)
            .text_size(12)
            .text_color(t.dim)
            // Only a state file that was read and parsed can say "all clear" (CAM-2550).
            .child(this.idleText()),
        ),
      )
      .when(items.length > 0, (el) =>
        el.child(
          v_flex()
            .id("ny-list")
            .flex_1()
            .min_h(0)
            .min_w(0)
            .px(8)
            .pb(10)
            .gap(6)
            .overflow_y_scrollbar()
            .mode("always")
            .children(items.map((item) => this.renderCard(item, t))),
        ),
      );
  }
}
