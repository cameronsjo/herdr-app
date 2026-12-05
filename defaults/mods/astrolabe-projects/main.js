// FORK(astrolabe-projects): a projects file feeds the astrolabe layout (Linear
// CAM-2352). <app home>/astrolabe/projects.json lists projects in display order
// (rules: projects.js and projects.schema.json beside this file).
//
// Two kinds of copy:
// - the background copy (src/window/fork_mods.rs, on every layout) reads and
//   watches the file, writes the schema and sample beside it, publishes shared
//   "astrolabe.projects" for display, keeps project spaces in file order, switches
//   the `work-main` stack between `main` and `first-open`, and owns
//   astrolabe-projects.start:<name>:<grant>, the only path that starts anything;
// - the layout block (`first-open` in the `work-main` stack) draws one pane per
//   project and "Other…" while no space has a tab. It reads no commands.
// Everything visible acts only on a layout with the `work-main` stack and the
// astrolabe terminal menu.

import { View, div } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { appHome, checking, exec, home, keys, layout, machines, nextCommand, notify, panes, pickFolder, props, readTextFile, run, setShared, shared, spaces, theme, watchFolder, window, writeTextFile } from "herdr";
import { HARNESSES, append, belongs, expandHome, grant, modeShown, orderMoves, parse, startArgv, tildeHome } from "./projects.js";

const KEY = "astrolabe.projects";
const ORDER = "astrolabe.projects.order";
const DIR = "astrolabe";
const FILE = "projects.json";
const SHIPPED = ["projects.schema.json", "projects.sample.json"];
const STACK = "work-main";
// The first look waits this long after start (as outside-agents), which also
// keeps a window still loading its spaces from flashing first-open.
const START_MS = 2000;
// A failed watch or folder: try again this long after.
const RETRY_MS = 5000;
// A file that does not parse is read once more this long after the event: an
// editor rewriting in place, or a create, can fire before the write ends.
const REREAD_MS = 300;
// How often the background copy looks at the tabs, and at the space order.
const STACK_TICK_MS = 500;
const ORDER_TICK_MS = 1000;
// A file problem shows on the first-open view at once, and as a toast only once
// it has lasted this long (an autosaving editor passes through broken states).
const TOAST_AFTER_MS = 2000;
// Moves that did not take are tried again, at most this many times.
const ORDER_TRIES = 3;

// Text from the file drawn on one line: control, format and bidi characters dropped, cut to `n`.
const clip = (v, n = 200) => {
  if (typeof v !== "string") return "";
  const s = v.replace(/[\p{Cc}\p{Cf}\u{2028}\u{2029}]+/gu, " ").trim();
  return Array.from(s).slice(0, n).join("");
};

function findNode(node, id) {
  if (node?.id === id) return node;
  for (const c of node?.children ?? []) {
    const f = findNode(c, id);
    if (f) return f;
  }
  return null;
}

// The `work-main` stack when the shown layout is the astrolabe one, else null.
function astrolabeStack(lay) {
  if (lay?.terminal_menu !== "astrolabe-menu") return null;
  const s = findNode(lay, STACK);
  return s?.type === "stack" ? s : null;
}

// Which copy this is: the background one (fork_mods.rs passes background: true), else a block.
const roleOf = (p) => (p?.background === true ? "background" : "block");

// What a command asks: {action: "start", name, grant}, or null.
function commandOf(text) {
  const s = String(text ?? "");
  if (!s.startsWith("start:")) return null;
  const rest = s.slice("start:".length);
  const at = rest.lastIndexOf(":");
  if (at <= 0) return null;
  return { action: "start", name: rest.slice(0, at), grant: rest.slice(at + 1) };
}

// The stack child the tabs call for: `main` once any space has a tab, `first-open`
// after `noTabTicks` looks in a row with none, else null (wait).
function wantedChild(anyTab, noTabTicks) {
  if (anyTab) return "main";
  return noTabTicks >= 2 ? "first-open" : null;
}

const anyTab = (sp) => sp.some((s) => (s.tabs ?? []).length > 0);

// The record shared state carries for one project (display only).
function record(p, homeDir, exists) {
  const local = p.machine === null;
  return {
    position: p.position,
    name: p.name,
    folder: p.folder,
    shownFolder: p.folder && local ? tildeHome(expandHome(p.folder, homeDir), homeDir) : p.folder,
    machine: p.machine,
    openable: p.openable && exists !== false,
    startable: p.startable && exists !== false,
    exists,
    harness: p.harness,
    harnessName: HARNESSES[p.harness]?.label ?? null,
    model: p.model,
    mode: p.mode,
    modeShown: modeShown(p),
    grant: p.startable ? grant(p) : null,
    reason: exists === false ? "Folder not found" : p.reason,
  };
}

// The message for a bad or missing file.
function fileMessage(path, bad, hasList) {
  const tail = hasList ? " Herdr keeps using the list it last read until the file is fixed." : "";
  if (bad.reason === "the file is missing") {
    return hasList
      ? `${path} is missing. Herdr shows the list it last read. Copy projects.sample.json in the same folder to projects.json, or save {"projects": []} there to show no projects.`
      : `${path} is missing. Copy projects.sample.json in the same folder to projects.json, or use Other… to start a new list.`;
  }
  const at = bad.line ? `, line ${bad.line}, column ${bad.column}` : "";
  return `${path}${at}: ${bad.reason}.${tail}`;
}

// Space order bookkeeping. `state`: {members: {spaceId: projectName | null},
// names: [file order], applied: [space ids last put in order]}. Returns the next
// state and the ids to order (null: nothing to do). A space's project is decided
// once, when it first appears; after that a cd, a drag or a restart moves nothing.
// `ps`: the panes, or a function returning them (read only when a space is new).
function planOrder(state, sp, ps, projects, homeDir) {
  let panesNow = typeof ps === "function" ? null : ps;
  const panesOf = () => (panesNow ??= ps());
  const members = {};
  const live = new Set(sp.map((s) => s.id));
  for (const [id, m] of Object.entries(state?.members ?? {})) if (live.has(id)) members[id] = m;
  const open = projects.filter((p) => p.openable);
  for (const s of sp) {
    if (Object.prototype.hasOwnProperty.call(members, s.id)) continue;
    members[s.id] = open.find((p) => belongs(s, p, panesOf(), homeDir))?.name ?? null;
  }
  const names = open.map((p) => p.name);
  const first = new Map();
  for (const s of sp) if (members[s.id] && !first.has(members[s.id])) first.set(members[s.id], s.id);
  const wanted = names.filter((n) => first.has(n)).map((n) => first.get(n));
  const applied = new Set(state?.applied ?? []);
  const changed = JSON.stringify(names) !== JSON.stringify(state?.names ?? null) || wanted.some((id) => !applied.has(id));
  return { next: { members, names, applied: wanted }, wanted: changed ? wanted : null };
}

// Whether `wanted` ids stand in that order within `order`.
const inOrder = (order, wanted) => {
  const at = wanted.map((id) => order.indexOf(id)).filter((i) => i >= 0);
  return at.every((v, i) => i === 0 || at[i - 1] < v);
};

// The palette key as shown ("⌘⇧P", "Ctrl+Shift+P"), or null.
function paletteKey(list, mac) {
  const k = (list ?? []).find((b) => b?.action === "app.palette")?.keys;
  if (typeof k !== "string") return null;
  const parts = k.split("-");
  if (mac) {
    const sym = { cmd: "⌘", shift: "⇧", alt: "⌥", ctrl: "⌃" };
    return parts.map((p) => sym[p] ?? p.toUpperCase()).join("");
  }
  return parts.map((p) => (p.length === 1 ? p.toUpperCase() : p[0].toUpperCase() + p.slice(1))).join("+");
}

export default class Projects extends View {
  init(_props, cx) {
    this.role = roleOf(props());
    this.adding = false;
    if (checking() || this.role !== "background") return;
    this.homeDir = home();
    this.dir = `${appHome().replace(/[\\/]+$/, "")}/${DIR}`;
    this.path = `${this.dir}/${FILE}`;
    // The list this process parsed from the file: the only one a start uses.
    this.parsed = null;
    this.problem = null; // {text, since, toasted}
    this.sent = null;
    this.started = Date.now();
    this.noTabTicks = 0;
    this.pending = null; // {wanted, at, tries}: moves that may not have taken yet
    cx.spawn(async () => {
      for (;;) {
        const text = await nextCommand();
        // One failed command must not end the loop: every later start would be lost.
        try {
          await this.command(text);
        } catch (e) {
          notify({ title: "Projects", body: `Can't run that command: ${clip(String(e?.message ?? e), 200)}`, level: "error" });
        }
      }
    });
    cx.spawn(async (cx) => {
      await new Promise((done) => cx.timer.after(START_MS, done));
      for (;;) {
        let watch = null;
        try {
          await this.prepare();
          // Watching before the first read, so a write in between isn't missed.
          watch = watchFolder(this.dir);
          watch.catch(() => {});
          await this.reload(cx);
          for (;;) {
            await watch;
            watch = watchFolder(this.dir);
            watch.catch(() => {});
            await this.reload(cx);
          }
        } catch {
          watch?.cancel();
          await new Promise((done) => cx.timer.after(RETRY_MS, done));
        }
      }
    });
    cx.timer.every(STACK_TICK_MS, () => this.stackTick());
    cx.timer.every(ORDER_TICK_MS, () => {
      this.orderTick();
      this.toastTick();
    });
  }

  // The folder, and the shipped schema and sample in it: written when missing,
  // replaced (compare-and-swap) when the shipped text changed. A link found by `test -L`
  // is skipped; one swapped in between that check and the write is followed (only a
  // process of this user can do that, and the bytes are the shipped ones).
  async prepare() {
    const unix = window()?.platform !== "windows";
    const link = async (p) => unix && (await exec("test", ["-L", p])).code === 0;
    if (await link(this.dir)) return;
    const src = `${appHome().replace(/[\\/]+$/, "")}/mods/astrolabe-projects`;
    for (const name of SHIPPED) {
      const target = `${this.dir}/${name}`;
      try {
        const shipped = await readTextFile(`${src}/${name}`);
        if (shipped == null || (await link(target))) continue;
        const now = await readTextFile(target);
        if (now === shipped) continue;
        await writeTextFile(target, shipped, now);
      } catch {}
    }
  }

  // Reads the file; a text that does not parse is read once more after REREAD_MS.
  async reload(cx) {
    let text = await readTextFile(this.path).catch(() => undefined);
    // An event that left the file as it was (an editor's temp file, the schema's own write).
    if (text !== undefined && text === this.lastText) return;
    let r = parse(text ?? null);
    if (r.bad && typeof text === "string") {
      await new Promise((done) => cx.timer.after(REREAD_MS, done));
      text = await readTextFile(this.path).catch(() => undefined);
      r = parse(text ?? null);
    }
    if (text === undefined) r = { bad: { reason: "the file can't be read" } };
    this.lastText = text;
    if (r.bad) return this.trouble(r.bad);
    this.parsed = r;
    this.problem = null;
    const exists = await this.folders(r.projects);
    this.publish({ path: this.path, message: null, projects: r.projects.map((p, i) => record(p, this.homeDir, exists[i])) });
  }

  // Whether each local project's folder exists (true/false), null when unknown or remote.
  async folders(projects) {
    if (window()?.platform === "windows") return projects.map(() => null);
    const out = [];
    for (const p of projects) {
      if (!p.openable || p.machine !== null) { out.push(null); continue; }
      try { out.push((await exec("test", ["-d", expandHome(p.folder, this.homeDir)])).code === 0); } catch { out.push(null); }
    }
    return out;
  }

  // A bad or missing file: the last good list stays, with one message.
  trouble(bad) {
    const last = shared(KEY);
    const projects = Array.isArray(last?.projects) ? last.projects : [];
    const text = fileMessage(this.path, bad, projects.length > 0);
    if (this.problem?.text !== text) this.problem = { text, since: Date.now(), toasted: false };
    this.publish({ path: this.path, message: text, projects });
  }

  publish(value) {
    const json = JSON.stringify(value);
    if (json === this.sent) return;
    this.sent = json;
    setShared(KEY, value);
  }

  // The toast for a file problem, once, after it has lasted TOAST_AFTER_MS, on the astrolabe layout.
  toastTick() {
    const p = this.problem;
    if (!p || p.toasted || Date.now() - p.since < TOAST_AFTER_MS || !astrolabeStack(layout())) return;
    p.toasted = true;
    notify({ title: "Projects", body: p.text, level: "error" });
  }

  // The stack follows the tabs: main once any space has one, first-open after two looks with none.
  stackTick() {
    const stack = astrolabeStack(layout());
    if (!stack || Date.now() - this.started < START_MS) {
      this.noTabTicks = 0;
      return;
    }
    const local = (machines() ?? []).find((m) => m.name == null);
    if (local && local.layout !== "ready") return;
    const tab = anyTab(spaces() ?? []);
    this.noTabTicks = tab ? 0 : this.noTabTicks + 1;
    const want = wantedChild(tab, this.noTabTicks);
    // Asked once per change of `active`: a layout whose stack lacks the child never takes it.
    const ask = `${stack.active}>${want}`;
    if (!want || stack.active === want) this.asked = null;
    if (want && stack.active !== want && this.asked !== ask) {
      this.asked = ask;
      run("layout.select", { stack: STACK, child: want });
    }
  }

  // Project spaces in file order, on the astrolabe layout, when that order or a project space is new.
  orderTick() {
    if (!this.parsed || !astrolabeStack(layout())) return;
    if ((machines() ?? []).some((m) => m.layout !== "ready")) return;
    const sp = spaces() ?? [];
    const order = sp.map((s) => s.id);
    const stored = shared(ORDER);
    const { next, wanted } = planOrder(stored, sp, () => panes() ?? [], this.parsed.projects, this.homeDir);
    if (JSON.stringify(next) !== JSON.stringify(stored)) setShared(ORDER, next);
    if (wanted?.length) {
      this.pending = { wanted, at: Date.now(), tries: 0 };
      this.move(order, wanted);
      return;
    }
    const p = this.pending;
    if (!p || Date.now() - p.at < 1000) return;
    if (inOrder(order, p.wanted) || p.tries >= ORDER_TRIES) { this.pending = null; return; }
    p.tries += 1;
    p.at = Date.now();
    this.move(order, p.wanted);
  }

  move(order, wanted) {
    for (const m of orderMoves(order, wanted)) run("space.move", m);
  }

  // astrolabe-projects.<command>: only start:<name>:<grant>.
  async command(text) {
    const c = commandOf(text);
    if (c?.action === "start") await this.start(c.name, c.grant);
  }

  // Starts a project's harness: only from this process's own parse of the file,
  // only when the palette's grant digest still matches it, only an allowlisted argv.
  async start(name, shown) {
    const fail = (why) => notify({ title: "Projects", body: `Can't start ${clip(name, 40)}: ${why}`, level: "error" });
    if (!this.parsed) return fail("projects.json has not been read since Herdr started.");
    const p = this.parsed.projects.find((x) => x.openable && x.name === name);
    if (!p) return fail("no project of that name in projects.json.");
    if (!p.startable) return fail(`${p.reason}.`);
    if (grant(p) !== shown) return fail("projects.json changed since the palette opened; open it again.");
    let argv;
    try { argv = startArgv(p); } catch (e) { return fail(`${String(e?.message ?? e)}.`); }
    const there = (spaces() ?? []).find((s) => belongs(s, p, panes() ?? [], this.homeDir));
    // The folder is part of the grant: a tab in an existing space gets it too, or it
    // would start wherever that space's focused pane has cd'd to.
    const folder = expandHome(p.folder, this.homeDir);
    if (window()?.platform !== "windows" && (await exec("test", ["-d", folder])).code !== 0) return fail("Folder not found.");
    if (there) run("tab.new", { space: there.id, folder, argv });
    else run("space.new", { name: p.name, folder, argv });
    selectMain();
  }

  // ---- the first-open view (a layout block) ----

  // A click on a project: its space, or a new one there (a shell; nothing starts).
  open(p) {
    if (!p.openable) return;
    const homeDir = home();
    const there = (spaces() ?? []).find((s) => belongs(s, p, panes() ?? [], homeDir));
    if (there) run("space.select", { id: there.id });
    else run("space.new", { name: p.name, folder: p.machine === null ? expandHome(p.folder, homeDir) : p.folder, ...(p.machine ? { machine: p.machine } : {}) });
    selectMain();
  }

  // "Other…": pick a folder, add it to the file (edited as written, compare-and-swap), open it.
  async other() {
    if (this.adding) return;
    this.adding = true;
    try {
      const folder = await pickFolder({ prompt: "Add a project folder" });
      if (!folder) return;
      const homeDir = home();
      const data = shared(KEY);
      // The file's path is the app home's, never shared state's: any mod can write that.
      const path = `${appHome().replace(/[\\/]+$/, "")}/${DIR}/${FILE}`;
      const listed = (data?.projects ?? []).find((p) => p.openable && p.machine === null && expandHome(p.folder, homeDir) === expandHome(folder, homeDir));
      if (listed) return this.open(listed);
      for (let attempt = 0; attempt < 2; attempt++) {
        const text = await readTextFile(path);
        const r = append(text, folder, homeDir);
        if (r.error) return notify({ title: "Projects", body: r.error, level: "error" });
        try {
          await writeTextFile(path, r.text, text);
        } catch (e) {
          if (attempt === 0 && /changed/i.test(String(e?.message ?? e))) continue;
          return notify({ title: "Projects", body: attempt ? `projects.json changed while adding ${r.name}. Try again.` : `Can't add ${r.name}: ${String(e?.message ?? e)}`, level: "error" });
        }
        notify({ title: "Projects", body: text == null ? `projects.json was missing; it now lists only ${r.name}.` : `Added ${r.name} to projects.json. Edit it to set harness, model or mode.` });
        run("space.new", { name: r.name, folder: expandHome(folder, homeDir) });
        selectMain();
        return;
      }
    } finally {
      this.adding = false;
    }
  }

  render(_props, cx) {
    const t = theme();
    if (this.role === "background") return div();
    const data = shared(KEY);
    const projects = Array.isArray(data?.projects) ? data.projects : [];
    const key = paletteKey(keys(), window()?.platform === "macos");
    const card = (id, onClick, enabled) =>
      v_flex()
        .id(id)
        .w(240)
        .min_h(96)
        .p(14)
        .gap(4)
        .rounded(10)
        .bg(t.raised)
        .border_1()
        .border_color(t.border)
        .when(enabled, (el) => el.cursor_pointer().hover((s) => s.bg(t.hover)).on_click(onClick))
        .when(!enabled, (el) => el.opacity(0.7));
    const line = (text, color, size = 12) => div().text_size(size).text_color(color).truncate().child(text);
    const pane = (p) => {
      const enabled = p.openable;
      const el = card(`project-${p.position}`, () => this.open(p), enabled)
        .child(line(p.name ? clip(p.name, 40) : `Project ${p.position}`, t.foreground, 14));
      if (!p.name || (!p.openable && p.exists !== false)) {
        return el.child(line(`Project ${p.position}: ${clip(p.reason, 160)}`, t.blocked));
      }
      el.child(line(clip(p.shownFolder ?? p.folder ?? "", 120), t.muted));
      if (p.machine) el.child(line(`on ${clip(p.machine, 64)}`, t.muted));
      if (p.exists === false) return el.child(line("Folder not found", t.blocked));
      el.child(line("Opens a shell here", t.dim));
      if (p.startable) {
        const model = p.model ? ` · ${clip(p.model, 40)}` : "";
        el.child(line(`Start: ${p.harnessName} · ${p.modeShown}${model}, from the palette${key ? ` (${key})` : ""}`, t.dim, 11.5));
      } else {
        el.child(line(`No start: ${clip(p.reason, 160)}`, t.dim, 11.5));
      }
      return el;
    };
    return v_flex()
      .id("first-open")
      .size_full()
      .min_h(0)
      .bg(t.background)
      .p(24)
      .gap(12)
      .overflow_y_scrollbar()
      .child(line(`Projects from ${clip(data?.path ?? `${DIR}/${FILE}`, 200)}`, t.dim, 11.5))
      .when(Boolean(data?.message), (el) => el.child(div().id("first-open-message").text_size(12).text_color(t.blocked).child(clip(data.message, 400))))
      .child(
        h_flex()
          .flex_wrap()
          .gap(12)
          .children([
            ...projects.map(pane),
            card("project-other", () => void this.other(), true)
              .child(line("Other…", t.foreground, 14))
              .child(line("Pick a folder and add it to projects.json", t.dim)),
          ]),
      );
  }
}

// Shows `main` in the work-main stack, when the astrolabe layout shows first-open.
function selectMain() {
  const stack = astrolabeStack(layout());
  if (stack && stack.active === "first-open") run("layout.select", { stack: STACK, child: "main" });
}
