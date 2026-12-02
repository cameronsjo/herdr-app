// FORK(astrolabe): Exception-first unified Needs-You sidebar mod.
// Watches ~/.local/state/astrolabe/state.json via watchFolder, deduplicates relay
// approvals/egress/forms against herdr-app agents() (FORK(attention)) and Factory gates,
// owns the macOS Dock setBadge count exclusively, and resolves approvals through the app's
// astrolabeResolve host function, which serves only this mod as shipped (src/fork/astrolabe.rs).

import { View, div, svg } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { agents, astrolabeResolve, checking, exec, home, layout, notify, readTextFile, run, setBadge, setShared, theme, watchFolder } from "herdr";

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
      // The text exactly as the relay wrote it; an approve sends it back so the relay can check what was shown.
      raw: { title: item.title, detail: item.detail },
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

// The relay's answer, or a rejection, as the text an error toast shows; null when it succeeded.
function resolveError(res) {
  if (res && res.ok === true) return null;
  return String(res?.error ?? "the Astrolabe relay refused the decision").trim();
}

// What an approve tells the relay the person saw: the raw strings, before cleanLine.
function shownFor(item, action, option) {
  if (action !== "approve") return null;
  return { title: item?.raw?.title, detail: item?.raw?.detail, option_label: option?.label };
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
    this.snapshot = null;
    this.busyId = null;
    const base = (typeof home === "function" ? home() : null) || "~";
    this.stateDir = `${base}/.local/state/astrolabe`;
    this.statePath = `${this.stateDir}/state.json`;
    this.watch = null;

    if (checking()) return;

    cx.spawn(async (cx) => {
      await this.reload();
      cx.notify();
      for (;;) {
        this.watch = watchFolder(this.stateDir);
        const changed = await this.watch;
        if (!Array.isArray(changed)) break;
        await this.reload();
        cx.notify();
      }
    });
  }

  async reload() {
    try {
      const raw = await readTextFile(this.statePath);
      this.snapshot = parseStateSnapshot(raw);
    } catch {
      this.snapshot = null;
    }
    const items = dedupeNeedsYou(this.snapshot?.needsYou, this.snapshot?.forms, agents());
    const merged = {
      ...(this.snapshot ?? { version: 1, relayPid: 0, port: 48110, spaces: {} }),
      pendingCount: items.length,
    };
    setShared("astrolabe.state", merged);
    // Sole macOS Dock badge owner in Astrolabe layout.
    setBadge(badgeTextForCount(items.length));
  }

  async resolveItem(item, action, option, cx) {
    this.busyId = item.id;
    cx.notify();
    try {
      // The option id the person clicked goes as is; the relay checks it, and checks `shown`
      // (the raw title, detail and button label) against the item it holds.
      const error = resolveError(await astrolabeResolve(item.id, option?.id ?? null, action, shownFor(item, action, option)));
      if (error) notify({ title: "Astrolabe approval error", body: error });
    } catch (err) {
      notify({ title: "Astrolabe approval error", body: String(err) });
    } finally {
      this.busyId = null;
      await this.reload();
      cx.notify();
    }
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

  renderCard(item, t, cx) {
    const badge = KIND_LABELS[item.kind] ?? "Action";
    const ttl = formatRemainingAwake(item.remainingAwakeMs);
    const isBusy = this.busyId === item.id;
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
      .when(item.source === "relay" && item.options.length > 0, (el) =>
        el.child(
          h_flex()
            .w_full()
            .min_w(0)
            .gap(6)
            .flex_wrap()
            .items_center()
            .children(
              item.options.map((opt) => {
                const isDeny = opt.id === "deny";
                return h_flex()
                  .id(`ny-opt-${item.id}-${opt.id}`)
                  .flex_none()
                  .h(24)
                  .px(8)
                  .rounded(6)
                  .items_center()
                  .text_size(11.5)
                  .font_medium()
                  .when(isDeny, (btn) =>
                    btn
                      .bg(t.raised)
                      .border_1()
                      .border_color(t.border)
                      .text_color(t.muted)
                      .hover((s) => s.bg(t.hover).text_color(t.foreground)),
                  )
                  .when(!isDeny, (btn) =>
                    btn
                      .bg(t.accent)
                      .text_color(t.accent_foreground ?? t.background)
                      .hover((s) => s.opacity(0.9)),
                  )
                  .when(isBusy, (btn) => btn.opacity(0.6))
                  .when(!isBusy, (btn) => btn.cursor_pointer())
                  .on_click(() => {
                    if (isBusy) return;
                    void this.resolveItem(item, isDeny ? "deny" : "approve", opt, cx);
                  })
                  .child(opt.label);
              }),
            ),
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
                .hover((s) => s.opacity(0.9))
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
                .hover((s) => s.bg(t.hover))
                .on_click(() => run(focusCmd.command, focusCmd.args))
                .child(svg("mods/workspace-chrome/terminal.svg").size(12).flex_none().text_color(t.muted))
                .child("Jump to terminal"),
            ),
        ),
      );
  }

  render(_props, cx) {
    const t = theme();
    const collapsed = narrow();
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
      .border_t(1)
      .border_color(t.border)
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
            .child("All clear — no pending decisions."),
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
            .children(items.map((item) => this.renderCard(item, t, cx))),
        ),
      );
  }
}
