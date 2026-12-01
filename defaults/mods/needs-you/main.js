// FORK(astrolabe): Exception-first unified Needs-You sidebar mod.
// Watches ~/.local/state/astrolabe/state.json via watchFolder, deduplicates relay
// approvals/egress/forms against herdr-app agents() (FORK(attention)) and Factory gates,
// owns the macOS Dock setBadge count exclusively, and resolves approvals via astrolabe-ctl
// over peer-credential-verified operator.sock.

import { View, div } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { agents, checking, exec, home, notify, readTextFile, run, setBadge, setShared, theme, watchFolder } from "herdr";

const KIND_LABELS = {
  tool: "TOOL",
  pi_confirm: "CONFIRM",
  pi_select: "SELECT",
  terminal_approval: "TERM",
  egress: "EGRESS",
  url_open: "URL",
  factory: "FACTORY",
  form: "FORM",
};

function parseStateSnapshot(raw) {
  if (!raw || typeof raw !== "string") return null;
  try {
    const parsed = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return null;
    return {
      schemaVersion: typeof parsed.schemaVersion === "number" ? parsed.schemaVersion : 1,
      relayPid: typeof parsed.relayPid === "number" ? parsed.relayPid : 0,
      port: typeof parsed.port === "number" ? parsed.port : 48110,
      pendingCount: typeof parsed.pendingCount === "number" ? parsed.pendingCount : 0,
      needsYou: Array.isArray(parsed.needsYou) ? parsed.needsYou : [],
      pendingForms: Array.isArray(parsed.pendingForms) ? parsed.pendingForms : [],
      spaces: parsed.spaces && typeof parsed.spaces === "object" ? parsed.spaces : {},
    };
  } catch {
    return null;
  }
}

function dedupeNeedsYou(relayItems, pendingForms, herdrAgents) {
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

  for (const form of pendingForms ?? []) {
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
      detail: form.prompt ?? "",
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
      title: agent.title || agent.program?.name || "Blocked agent",
      detail: agent.reason || "Waiting for input in terminal",
      options: [],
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

function buildCtlArgs(action, id, option) {
  if (action === "deny") return ["deny", id];
  if (action === "approve") {
    const args = ["approve", id, option?.id ?? "allow"];
    if (option?.scope) args.push("--scope", option.scope);
    return args;
  }
  if (action === "pane-url") return ["pane-url", "session", id];
  return ["status"];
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
    const items = dedupeNeedsYou(this.snapshot?.needsYou, this.snapshot?.pendingForms, agents());
    const merged = {
      ...(this.snapshot ?? { schemaVersion: 1, relayPid: 0, port: 48110, spaces: {} }),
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
      const res = await exec("astrolabe-ctl", buildCtlArgs(action, item.id, option));
      if (res.code !== 0) {
        notify({
          title: "Astrolabe approval error",
          body: (res.stderr || res.stdout || "astrolabe-ctl failed").trim(),
        });
      }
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
    const badge = KIND_LABELS[item.kind] ?? "ACTION";
    const ttl = formatRemainingAwake(item.remainingAwakeMs);
    const isBusy = this.busyId === item.id;

    return v_flex()
      .id(`ny-${item.id}`)
      .p(8)
      .gap(6)
      .rounded(7)
      .bg(t.surface)
      .border(1)
      .border_color(t.border)
      .child(
        h_flex()
          .gap(6)
          .items_center()
          .child(
            div()
              .px(5)
              .py(1)
              .rounded(4)
              .bg(t.chrome)
              .text_size(10)
              .text_color(t.blocked)
              .child(badge),
          )
          .child(div().flex_1().text_size(12).text_color(t.foreground).child(item.title))
          .when(Boolean(ttl), (el) => el.child(div().text_size(10).text_color(t.dim).child(ttl))),
      )
      .when(Boolean(item.detail), (el) =>
        el.child(div().text_size(11).text_color(t.muted).child(item.detail)),
      )
      .when(item.source === "relay", (el) =>
        el.child(
          h_flex()
            .gap(6)
            .flex_wrap()
            .children(
              item.options.map((opt) =>
                div()
                  .id(`ny-opt-${item.id}-${opt.id}`)
                  .px(7)
                  .py(3)
                  .rounded(4)
                  .bg(opt.id === "deny" ? t.chrome : t.accent)
                  .text_size(11)
                  .text_color(opt.id === "deny" ? t.muted : t.background)
                  .on_click(() => {
                    if (isBusy) return;
                    void this.resolveItem(item, opt.id === "deny" ? "deny" : "approve", opt, cx);
                  })
                  .child(opt.label),
              ),
            ),
        ),
      )
      .when(item.source === "form", (el) =>
        el.child(
          div()
            .id(`ny-form-${item.id}`)
            .px(7)
            .py(3)
            .rounded(4)
            .bg(t.accent)
            .text_size(11)
            .text_color(t.background)
            .on_click(() => void this.openSessionPane(item.sessionId))
            .child("Open form"),
        ),
      )
      .when(item.source === "herdr-agent" && Boolean(item.tab), (el) =>
        el.child(
          div()
            .id(`ny-jump-${item.id}`)
            .px(7)
            .py(3)
            .rounded(4)
            .bg(t.chrome)
            .text_size(11)
            .text_color(t.foreground)
            .on_click(() => run("tab.focus", { id: item.tab }))
            .child("Jump to terminal"),
        ),
      );
  }

  render(_props, cx) {
    const t = theme();
    const items = dedupeNeedsYou(this.snapshot?.needsYou, this.snapshot?.pendingForms, agents());

    return v_flex()
      .size_full()
      .px(10)
      .py(8)
      .gap(8)
      .child(
        h_flex()
          .items_center()
          .gap(6)
          .child(div().text_size(11.5).text_color(t.muted).child("NEEDS YOU"))
          .when(items.length > 0, (el) =>
            el.child(
              div()
                .px(5)
                .py(1)
                .rounded(8)
                .bg(t.blocked)
                .text_size(10.5)
                .text_color(t.background)
                .child(String(items.length)),
            ),
          )
          .child(div().flex_1()),
      )
      .when(items.length === 0, (el) =>
        el.child(div().text_size(11.5).text_color(t.dim).child("All clear — no pending decisions.")),
      )
      .when(items.length > 0, (el) =>
        el.child(
          v_flex()
            .gap(6)
            .children(items.map((item) => this.renderCard(item, t, cx))),
        ),
      );
  }
}
