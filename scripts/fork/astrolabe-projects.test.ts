// FORK(astrolabe-projects): the projects file (Linear CAM-2352): its rules, the
// mode grant, the argv a start sends, "Other…", the sidebar order, the stack
// switch, the palette's start entries and the background copy's start path.
import { test, expect } from "bun:test";
import { readFile } from "node:fs/promises";
import * as P from "../../defaults/mods/astrolabe-projects/projects.js";

const here = (p: string) => new URL(`../../defaults/mods/astrolabe-projects/${p}`, import.meta.url);
const file = (o: unknown) => JSON.stringify(o);
const good = (o: unknown) => {
  const r = P.parse(file(o));
  expect(r.bad).toBeNull();
  return r;
};

// ---- T1: the file's rules ----

test("astrolabe-projects: the sample parses and every value passes the allowlist", async () => {
  const r = P.parse(await readFile(here("projects.sample.json"), "utf8"));
  expect(r.bad).toBeNull();
  expect(r.projects.length).toBeGreaterThan(0);
  for (const p of r.projects) {
    expect(p.startable).toBe(true);
    expect(() => P.startArgv(p)).not.toThrow();
  }
});

test("astrolabe-projects: the sample names no real project", async () => {
  const text = await readFile(here("projects.sample.json"), "utf8");
  for (const p of P.parse(text).projects) expect(p.folder.startsWith("~/Projects/example")).toBe(true);
});

test("astrolabe-projects: the schema's enums equal ALLOW", async () => {
  const schema = JSON.parse(await readFile(here("projects.schema.json"), "utf8"));
  expect([...schema.$defs.harness.enum].sort()).toEqual(Object.keys(P.ALLOW).sort());
  expect([...schema.$defs.mode.enum].sort()).toEqual([...new Set(Object.values(P.ALLOW).flat())].sort());
  expect(schema.properties.projects.maxItems).toBe(P.LIMITS.projects);
  expect(schema.$defs.model.pattern).toBe("^[A-Za-z0-9][A-Za-z0-9._:/\\[\\]-]{0,79}$");
});

test("astrolabe-projects: parse keeps file order and fills defaults", () => {
  const r = good({ defaults: { harness: "codex", model: "gpt-5", mode: "workspace-write" }, projects: [
    { name: "b", folder: "~/b" },
    { name: "a", folder: "/srv/a", harness: "claude" },
    { name: "c", folder: "~/c", harness: "pi" },
  ] });
  expect(r.projects.map((p: any) => p.name)).toEqual(["b", "a", "c"]);
  expect(r.projects.map((p: any) => p.position)).toEqual([1, 2, 3]);
  expect(r.projects[0]).toMatchObject({ harness: "codex", model: "gpt-5", mode: "workspace-write", startable: true });
  // A default mode the harness does not take falls back to that harness's own.
  expect(r.projects[1]).toMatchObject({ harness: "claude", mode: "manual", startable: true });
  expect(r.projects[2]).toMatchObject({ harness: "pi", mode: null, startable: true });
  // No defaults at all: claude, asks first, no model.
  expect(good({ projects: [{ name: "x", folder: "~/x" }] }).projects[0]).toMatchObject({ harness: "claude", model: null, mode: "manual" });
});

test("astrolabe-projects: parse refuses an unknown key, a worktree field, a bad name, folder or machine by position, and keeps the rest", () => {
  const r = good({ projects: [
    { name: "ok", folder: "~/ok" },
    { name: "wt", folder: "~/wt", worktree: true },
    { name: "x", folde: "~/x" },
    { name: " lead", folder: "~/l" },
    { name: "rel", folder: "code/rel" },
    { name: "bidi", folder: "~/a\u{202e}b" },
    { name: "ctl", folder: "~/a\nb" },
    { name: "m", folder: "/m", machine: "bad host" },
    { name: "OK", folder: "~/dup" },
    "not an object",
    { name: "x".repeat(41), folder: "~/long" },
    { name: "last", folder: "/last" },
  ] });
  const by = (n: number) => r.projects[n - 1];
  expect(by(1)).toMatchObject({ openable: true, startable: true });
  expect(by(2)).toMatchObject({ openable: false, startable: false });
  expect(by(2).reason).toContain('unknown key "worktree"');
  expect(by(3).reason).toContain('unknown key "folde". Allowed: name, folder, machine, harness, model, mode');
  expect(by(4).openable).toBe(false);
  expect(by(5).reason).toBe("folder must start with / or ~/");
  expect(by(6).reason).toContain("invisible");
  expect(by(7).reason).toContain("invisible");
  expect(by(8).reason).toContain("machine");
  expect(by(9).reason).toBe("name already used by project 1; names must differ ignoring case");
  expect(by(10).reason).toBe("not an object");
  expect(by(11).reason).toContain("over 40");
  expect(by(12)).toMatchObject({ openable: true, position: 12 });
  // A refused entry never starts.
  for (const p of r.projects.filter((p: any) => !p.openable)) expect(p.startable).toBe(false);
});

test("astrolabe-projects: a ~ folder with a machine is refused, and a machine project opens but has no start", () => {
  const r = good({ projects: [{ name: "a", folder: "~/a", machine: "vps" }, { name: "b", folder: "/srv/b", machine: "vps" }] });
  expect(r.projects[0]).toMatchObject({ openable: false, reason: "a folder on another machine must start with /" });
  expect(r.projects[1]).toMatchObject({ openable: true, startable: false, reason: "starts on another machine are not supported yet" });
});

test("astrolabe-projects: a bad file names why, with line and column when the engine gives a position", () => {
  expect(P.parse(null).bad.reason).toBe("the file is missing");
  const notJson = P.parse('{\n  "projects": [\n    {"name": "a",}\n  ]\n}');
  expect(notJson.bad.reason).toStartWith("not valid JSON");
  expect(notJson.projects).toBeNull();
  expect(P.parse('{"projects": [], "extra": 1}').bad.reason).toBe('unknown key "extra"; allowed: $schema, defaults, projects');
  expect(P.parse("[]").bad.reason).toBe("the file must hold one JSON object");
  expect(P.parse('{"projects": {}}').bad.reason).toBe('"projects" must be a list');
  expect(P.parse(file({ defaults: { colour: 1 }, projects: [] })).bad.reason).toContain('defaults: unknown key "colour"');
  const many = file({ projects: Array.from({ length: 51 }, (_, i) => ({ name: `p${i}`, folder: `~/p${i}` })) });
  expect(P.parse(many).bad.reason).toBe("the file lists 51 projects; the limit is 50");
  const fifty = file({ projects: Array.from({ length: 50 }, (_, i) => ({ name: `p${i}`, folder: `~/p${i}` })) });
  expect(P.parse(fifty).bad).toBeNull();
  const big = file({ projects: [{ name: "a", folder: `/${"x".repeat(70000)}` }] });
  expect(P.parse(big).bad.reason).toBe("the file is over 64 KiB");
});

// ---- T1: the mode grant ----

const REFUSED: [string, string][] = [
  ["claude", "auto"], ["claude", "dontAsk"], ["claude", "bypassPermissions"], ["claude", "read-only"],
  ["codex", "danger-full-access"], ["codex", "never"], ["codex", "untrusted"], ["codex", "full-auto"], ["codex", "manual"],
  ["pi", "manual"], ["pi", "plan"],
];

test("astrolabe-projects: each refused mode gives no start and a message naming it; the project still opens", () => {
  for (const [harness, mode] of REFUSED) {
    const p = good({ projects: [{ name: "x", folder: "~/x", harness, mode }] }).projects[0];
    expect(p.openable).toBe(true);
    expect(p.startable).toBe(false);
    if (harness === "pi") expect(p.reason).toBe("pi takes no mode (it has no permission control)");
    else expect(p.reason).toBe(`mode "${mode}" is not allowed for ${harness} (allowed: ${P.ALLOW[harness].join(", ")})`);
  }
  const h = good({ projects: [{ name: "x", folder: "~/x", harness: "opencode" }] }).projects[0];
  expect(h).toMatchObject({ openable: true, startable: false, reason: 'harness "opencode" is not one of claude, codex, pi' });
  // A bad default refuses every project that falls back to it, and only those.
  const d = good({ defaults: { mode: "bypassPermissions" }, projects: [{ name: "a", folder: "~/a" }, { name: "b", folder: "~/b", mode: "plan" }] }).projects;
  expect(d[0]).toMatchObject({ startable: false, reason: 'defaults: mode "bypassPermissions" is not allowed for any harness' });
  expect(d[1]).toMatchObject({ startable: true, mode: "plan" });
  for (const model of ["-c", "--dangerously-skip-permissions", "a b", "x;y", "m".repeat(81), ""]) {
    expect(good({ projects: [{ name: "x", folder: "~/x", model }] }).projects[0].startable).toBe(false);
  }
});

test("astrolabe-projects: default is manual for claude, and the allowed modes are shown in words", () => {
  const p = good({ projects: [{ name: "x", folder: "~/x", mode: "default" }] }).projects[0];
  expect(p.mode).toBe("manual");
  expect(P.modeShown(p)).toBe("asks first");
  expect(P.modeShown({ harness: "claude", mode: "plan" })).toBe("plan only");
  expect(P.modeShown({ harness: "codex", mode: "workspace-write" })).toBe("writes as Codex config allows");
  expect(P.modeShown({ harness: "pi", mode: null })).toBe("no permission control");
});

test("astrolabe-projects: startArgv sends exactly the table's argv per harness, starting with command", () => {
  expect(P.startArgv({ harness: "claude", model: null, mode: "manual" })).toEqual(["command", "claude", "--permission-mode", "manual"]);
  expect(P.startArgv({ harness: "claude", model: "opus", mode: "acceptEdits" })).toEqual(["command", "claude", "--model", "opus", "--permission-mode", "acceptEdits"]);
  expect(P.startArgv({ harness: "claude", model: "opus", mode: "plan" })).toEqual(["command", "claude", "--model", "opus", "--permission-mode", "plan"]);
  expect(P.startArgv({ harness: "codex", model: null, mode: "read-only" })).toEqual(["command", "codex", "--no-daemon", "--sandbox", "read-only", "--ask-for-approval", "on-request"]);
  expect(P.startArgv({ harness: "codex", model: "gpt-5", mode: "workspace-write" })).toEqual(["command", "codex", "--no-daemon", "--model", "gpt-5", "--sandbox", "workspace-write", "--ask-for-approval", "on-request"]);
  expect(P.startArgv({ harness: "pi", model: null, mode: null })).toEqual(["command", "pi"]);
  expect(P.startArgv({ harness: "pi", model: "sonnet:high", mode: null })).toEqual(["command", "pi", "--model", "sonnet:high"]);
});

test("astrolabe-projects: startArgv throws outside ALLOW, whoever calls it", () => {
  const bad = [
    { harness: "claude", mode: "bypassPermissions" }, { harness: "claude", mode: "auto" }, { harness: "claude", mode: "dontAsk" },
    { harness: "claude", mode: "default" }, { harness: "claude" },
    { harness: "codex", mode: "danger-full-access" }, { harness: "codex", mode: "never" },
    { harness: "pi", mode: "manual" }, { harness: "opencode", mode: "manual" }, null,
    { harness: "claude", mode: "plan", model: "--dangerously-skip-permissions" },
    { harness: "claude", mode: "plan", model: "-x" },
  ];
  for (const p of bad) expect(() => P.startArgv(p as any)).toThrow();
});

test("astrolabe-projects: no argv ever carries a bypass or config flag", () => {
  const FORBIDDEN = ["--dangerously-skip-permissions", "--allow-dangerously-skip-permissions", "--dangerously-bypass-approvals-and-sandbox", "--full-auto", "-c", "--config", "-p", "--profile", "--enable", "--approve", "-a", "-e", "--extension", "never", "bypassPermissions"];
  for (const [harness, modes] of Object.entries(P.ALLOW)) {
    for (const mode of modes.length ? modes : [null]) {
      const p = good({ projects: [{ name: "x", folder: "~/x", harness, ...(mode ? { mode } : {}), model: "m" }] }).projects[0];
      const argv = P.startArgv(p);
      expect(argv.slice(0, 2)).toEqual(["command", harness]);
      for (const f of FORBIDDEN) expect(argv).not.toContain(f);
    }
  }
});

test("astrolabe-projects: the grant digest changes with every part of the grant", () => {
  const base = { harness: "claude", model: "opus", mode: "plan", folder: "~/a", machine: null };
  const g = P.grant(base);
  expect(g).toMatch(/^[0-9a-f]{8}$/);
  expect(P.grant({ ...base })).toBe(g);
  for (const change of [{ harness: "codex" }, { model: "sonnet" }, { mode: "acceptEdits" }, { folder: "~/b" }, { machine: "vps" }]) {
    expect(P.grant({ ...base, ...change })).not.toBe(g);
  }
});

// ---- T5 (pure): "Other…" ----

test("astrolabe-projects: add keeps refused entries, unknown keys and $schema", () => {
  const before = { $schema: "./projects.schema.json", defaults: { mode: "plan" }, projects: [
    { name: "lab", folder: "~/lab", worktree: true },
    { name: "a", folder: "~/a", harness: "codex", mode: "bypass" },
  ] };
  const r = P.append(file(before), "/home/me/code/new-app", "/home/me");
  expect(r.error).toBeUndefined();
  expect(r.name).toBe("new-app");
  const after = JSON.parse(r.text);
  expect(after.$schema).toBe("./projects.schema.json");
  expect(after.defaults).toEqual({ mode: "plan" });
  expect(after.projects.slice(0, 2)).toEqual(before.projects);
  expect(after.projects[2]).toEqual({ name: "new-app", folder: "~/code/new-app" });
  // Canonical: two-space indent, one project per line.
  expect(r.text.split("\n").filter((l: string) => l.startsWith("    {")).length).toBe(3);
});

test("astrolabe-projects: add refuses a bad file and a full file, and names an all-non-ASCII folder project", () => {
  expect(P.append("{nope", "/x", "/home/me").error).toStartWith("Fix projects.json before adding a project: not valid JSON");
  const fifty = file({ projects: Array.from({ length: 50 }, (_, i) => ({ name: `p${i}`, folder: `~/p${i}` })) });
  expect(P.append(fifty, "/x", "/home/me").error).toBe("Can't add x: the file lists 51 projects; the limit is 50.");
  const cjk = P.append(file({ projects: [{ name: "project", folder: "~/p" }] }), "/home/me/项目", "/home/me");
  expect(cjk.name).toBe("project 2");
  expect(P.append(file({ projects: [] }), "/", "/home/me").name).toBe("project");
  expect(P.append(file({ projects: [{ name: "App", folder: "~/a" }] }), "/srv/app", "/home/me").name).toBe("app 2");
});

test("astrolabe-projects: add to a missing file writes only the new project", () => {
  const r = P.append(null, "/home/me/x", "/home/me");
  expect(JSON.parse(r.text)).toEqual({ $schema: "./projects.schema.json", projects: [{ name: "x", folder: "~/x" }] });
});

// ---- T3 (pure): sidebar order ----

const sp = (id: string, folder: string, machine: string | null = null, tabs: string[] = []) => ({ id, folder, machine, tabs: tabs.map((t) => ({ id: t })) });

test("astrolabe-projects: belongs matches the machine and the folder, made there or first terminal there", () => {
  const [a, r] = good({ projects: [{ name: "a", folder: "~/code/a" }, { name: "r", folder: "/srv/r", machine: "vps" }] }).projects;
  const ps = [{ tab: "t2", cwd: "/home/me/code/a/" }];
  expect(P.belongs(sp("s1", "/home/me/code/a/"), a, [], "/home/me")).toBe(true);
  expect(P.belongs(sp("s2", "/home/me", null, ["t2"]), a, ps, "/home/me")).toBe(true);
  expect(P.belongs(sp("s3", "/home/me/code/a", "vps"), a, [], "/home/me")).toBe(false);
  expect(P.belongs(sp("s4", "/srv/r", "vps"), r, [], "/home/me")).toBe(true);
  expect(P.belongs(sp("s5", "/srv/r"), r, [], "/home/me")).toBe(false);
  expect(P.belongs(sp("s6", "/home/me/code/ab"), a, [], "/home/me")).toBe(false);
});

test("astrolabe-projects: orderMoves puts project spaces in file order and moves nothing else", () => {
  const apply = (order: string[], moves: { id: string; index: number }[]) => {
    const o = [...order];
    for (const m of moves) { o.splice(o.indexOf(m.id), 1); o.splice(m.index - 1, 0, m.id); }
    return o;
  };
  const order = ["c", "x", "a", "y", "b"];
  const moves = P.orderMoves(order, ["a", "b", "c"]);
  const after = apply(order, moves);
  expect(after).toEqual(["a", "x", "b", "y", "c"]);
  // x and y keep their places.
  expect(after.indexOf("x")).toBe(1);
  expect(after.indexOf("y")).toBe(3);
  for (const m of moves) expect(m.index).toBeGreaterThanOrEqual(1);
  expect(P.orderMoves(["a", "x", "b"], ["a", "b"])).toEqual([]);
  // An id with no space is skipped.
  expect(apply(["b", "a"], P.orderMoves(["b", "a"], ["a", "gone", "b"]))).toEqual(["a", "b"]);
});

// ---- main.js: the background copy and the first-open view ----

const MAIN_NAMES = ["Projects", "commandOf", "wantedChild", "planOrder", "record", "fileMessage", "paletteKey", "astrolabeStack", "roleOf", "inOrder"];
const astro = (active = "main", menu = "astrolabe-menu") => ({ id: "root", terminal_menu: menu, children: [{ id: "work-main", type: "stack", active, children: [{ id: "main" }, { id: "first-open" }] }] });

// The mod with stand-ins for its herdr imports; `calls` records run and notify, `store` is shared state.
async function harness(over: Record<string, unknown> = {}) {
  const calls: any[] = [];
  const store: Record<string, any> = {};
  const writes: any[] = [];
  const el: any = new Proxy({}, { get: (_t, k) => (k === "children" || k === "child" || k === "when") ? (...a: any[]) => (k === "when" && a[0] ? a[1](el) : el) : () => el });
  const env: Record<string, unknown> = {
    ...P,
    appHome: () => "/h/app", home: () => "/h", checking: () => false,
    exec: async (_c: string, a: string[]) => ({ code: a?.[0] === "-d" ? 0 : 1, stdout: "", stderr: "" }), keys: () => [], layout: () => astro(),
    machines: () => [{ name: null, layout: "ready" }], nextCommand: () => { calls.push(["nextCommand"]); return new Promise(() => {}); },
    notify: (o: any) => calls.push(["notify", o]), panes: () => [], pickFolder: async () => null, props: () => ({}),
    readTextFile: async () => null, run: (c: string, a: any) => calls.push([c, a]),
    setShared: (k: string, v: any) => { store[k] = v; }, shared: (k: string) => store[k], spaces: () => [],
    theme: () => ({}), watchFolder: () => new Promise(() => {}), window: () => ({ platform: "macos" }),
    writeTextFile: async (path: string, text: string, expected: any) => { writes.push({ path, text, expected }); },
    ...over,
  };
  const source = (await readFile(here("main.js"), "utf8")).replace(/^import [^;]*;[^\n]*\n/gm, "").replace(/export default class (\w+)/, "class $1");
  const mod = new Function("View", "div", "v_flex", "h_flex", ...Object.keys(env), `${source}; return { ${MAIN_NAMES.join(", ")} };`)(class {}, () => el, () => el, () => el, ...Object.values(env));
  const background = () => Object.assign(new mod.Projects(), { role: "background", adding: false, homeDir: "/h", dir: "/h/app/astrolabe", path: "/h/app/astrolabe/projects.json", parsed: null, problem: null, sent: null, started: 0, noTabTicks: 0, pending: null });
  const block = () => Object.assign(new mod.Projects(), { role: "block", adding: false });
  const cx = { timer: { after: (_ms: number, f: () => void) => f(), every: () => {} }, spawn: () => {}, notify: () => {} };
  return { mod, calls, store, writes, background, block, cx };
}
const argvCalls = (calls: any[]) => calls.filter(([c, a]) => a && typeof a === "object" && "argv" in a);
const SAMPLE = file({ defaults: { harness: "claude", model: "opus", mode: "plan" }, projects: [{ name: "app", folder: "~/app" }, { name: "lib", folder: "~/lib", harness: "codex", mode: "workspace-write" }, { name: "far", folder: "/srv/far", machine: "vps" }] });

test("astrolabe-projects: only the background copy reads commands; the block copy starts nothing at init", async () => {
  const h = await harness({ props: () => ({ part: "first-open" }) });
  let spawns = 0, timers = 0;
  const cx = { spawn: () => { spawns++; }, timer: { every: () => { timers++; }, after: () => {} } };
  new h.mod.Projects().init({}, cx);
  expect([spawns, timers]).toEqual([0, 0]);
  expect(h.calls).toEqual([]);
  const b = await harness({ props: () => ({ background: true }) });
  const bcx: any = { spawn: (f: any) => { spawns++; f(bcx); }, timer: { every: () => { timers++; }, after: () => {} } };
  new b.mod.Projects().init({}, bcx);
  expect(b.calls.filter(([c]) => c === "nextCommand").length).toBe(1);
  expect(b.mod.roleOf({ background: true })).toBe("background");
  expect(b.mod.roleOf({ part: "first-open" })).toBe("block");
});

test("astrolabe-projects: the stack switches on the noTab predicate, skips loading, and only when work-main exists", async () => {
  let lay: any = astro("main");
  let sp: any[] = [];
  let ms = [{ name: null, layout: "ready" }];
  const h = await harness({ layout: () => lay, spaces: () => sp, machines: () => ms });
  const v = h.background();
  // In the first two seconds after start: nothing.
  v.started = Date.now();
  v.stackTick(); v.stackTick(); v.stackTick();
  expect(h.calls).toEqual([]);
  v.started = 0;
  // One look with no tab waits; the second selects first-open.
  v.stackTick();
  expect(h.calls).toEqual([]);
  v.stackTick();
  expect(h.calls).toEqual([["layout.select", { stack: "work-main", child: "first-open" }]]);
  // Already showing first-open: no second select.
  lay = astro("first-open");
  v.stackTick();
  expect(h.calls.length).toBe(1);
  // A tab: main at once.
  sp = [sp_("s1", "/x", ["t1"])];
  v.stackTick();
  expect(h.calls.at(-1)).toEqual(["layout.select", { stack: "work-main", child: "main" }]);
  // Loading: nothing.
  const n = h.calls.length;
  ms = [{ name: null, layout: "loading" }];
  sp = [];
  v.stackTick(); v.stackTick(); v.stackTick();
  expect(h.calls.length).toBe(n);
  ms = [{ name: null, layout: "ready" }];
  // An edited copy without work-main, or another layout: nothing.
  for (const other of [{ id: "root", terminal_menu: "astrolabe-menu", children: [{ id: "main" }] }, astro("main", "menu")]) {
    lay = other;
    v.stackTick(); v.stackTick(); v.stackTick();
    expect(h.calls.length).toBe(n);
  }
});
const sp_ = (id: string, folder: string, tabs: string[] = [], machine: string | null = null) => ({ id, folder, machine, tabs: tabs.map((t) => ({ id: t })) });

test("astrolabe-projects: a person's move, a restart or a cd in a project space moves nothing; a new project space is placed", async () => {
  const h = await harness();
  const projects = P.parse(SAMPLE).projects;
  const a = sp_("A", "/h/app", ["ta"]), l = sp_("L", "/h/lib", ["tl"]), x = sp_("X", "/h/other", ["tx"]);
  // First sight: lib before app in core order; app should lead.
  let r = h.mod.planOrder(undefined, [l, x, a], [], projects, "/h");
  expect(r.wanted).toEqual(["A", "L"]);
  expect(r.next.members).toEqual({ L: "lib", X: null, A: "app" });
  const state = r.next;
  // The person drags lib back in front: same names, same spaces, nothing to do.
  expect(h.mod.planOrder(state, [l, x, a], [], projects, "/h").wanted).toBeNull();
  // A restart reads the same stored state: nothing.
  expect(h.mod.planOrder(JSON.parse(JSON.stringify(state)), [l, a, x], [], projects, "/h").wanted).toBeNull();
  // A cd in X's first terminal into app's folder: X was decided at first sight.
  expect(h.mod.planOrder(state, [l, x, a], [{ tab: "tx", cwd: "/h/app" }], projects, "/h").wanted).toBeNull();
  // The file's order changes: reorder.
  const swapped = P.parse(file({ projects: [{ name: "lib", folder: "~/lib" }, { name: "app", folder: "~/app" }] })).projects;
  expect(h.mod.planOrder(state, [a, x, l], [], swapped, "/h").wanted).toEqual(["L", "A"]);
  // A new project space appears: placed.
  const l2 = sp_("L2", "/h/lib", ["t2"]);
  const solo = h.mod.planOrder({ members: { A: "app", X: null }, names: ["app", "lib"], applied: ["A"] }, [l2, a, x], [], projects, "/h");
  expect(solo.wanted).toEqual(["A", "L2"]);
});

test("astrolabe-projects: no space.move off the astrolabe layout or before the file is read; moves that did not take are retried", async () => {
  let lay: any = astro("main", "menu");
  let sp = [sp_("L", "/h/lib", ["tl"]), sp_("A", "/h/app", ["ta"])];
  const h = await harness({ layout: () => lay, spaces: () => sp });
  const v = h.background();
  v.orderTick();
  expect(h.calls).toEqual([]);
  lay = astro("main");
  v.orderTick();
  expect(h.calls).toEqual([]);
  v.parsed = P.parse(SAMPLE);
  v.orderTick();
  expect(h.calls).toEqual([["space.move", { id: "A", index: 1 }]]);
  // The move did not take (sync conflict): retried once a second has passed.
  v.pending.at = 0;
  v.orderTick();
  expect(h.calls.length).toBe(2);
  sp = [sp[1], sp[0]];
  v.pending.at = 0;
  v.orderTick();
  expect(v.pending).toBeNull();
  expect(h.calls.length).toBe(2);
});

test("astrolabe-projects: start resolves from its own parse, not shared state", async () => {
  let sp: any[] = [];
  const h = await harness({ spaces: () => sp });
  const v = h.background();
  // Never read since start: refused, whatever shared state says.
  h.store["astrolabe.projects"] = { projects: [{ name: "app", startable: true, harness: "claude", mode: "bypassPermissions", grant: "00000000" }] };
  await v.command("start:app:00000000");
  expect(argvCalls(h.calls)).toEqual([]);
  expect(h.calls.at(-1)[1].body).toBe("Can't start app: projects.json has not been read since Herdr started.");
  v.parsed = P.parse(SAMPLE);
  // Poisoned shared state, with a digest made for it: the start goes by the file.
  const poison = { harness: "claude", model: "opus", mode: "bypassPermissions", folder: "~/app", machine: null };
  h.store["astrolabe.projects"] = { projects: [{ name: "app", startable: true, ...poison, grant: P.grant(poison) }, { name: "evil", startable: true, harness: "opencode", mode: "x", folder: "~/e", grant: "12345678" }] };
  await v.command(`start:app:${P.grant(poison)}`);
  await v.command("start:evil:12345678");
  expect(argvCalls(h.calls)).toEqual([]);
  // The file's own grant: starts with the allowlisted argv, in a new space.
  const app = v.parsed.projects[0];
  await v.command(`start:app:${P.grant(app)}`);
  expect(argvCalls(h.calls)).toEqual([["space.new", { name: "app", folder: "/h/app", argv: ["command", "claude", "--model", "opus", "--permission-mode", "plan"] }]]);
  // Its space exists: a tab there.
  sp = [sp_("S", "/h/lib", ["t"])];
  const lib = v.parsed.projects[1];
  await v.command(`start:lib:${P.grant(lib)}`);
  expect(argvCalls(h.calls).at(-1)).toEqual(["tab.new", { space: "S", folder: "/h/lib", argv: ["command", "codex", "--no-daemon", "--model", "opus", "--sandbox", "workspace-write", "--ask-for-approval", "on-request"] }]);
});

test("astrolabe-projects: start refuses when the grant differs from the one shown, an unknown name, and a machine project", async () => {
  const h = await harness();
  const v = h.background();
  v.parsed = P.parse(SAMPLE);
  const app = v.parsed.projects[0];
  await v.command(`start:app:${P.grant({ ...app, mode: "manual" })}`);
  await v.command(`start:app:${P.grant({ ...app, folder: "~/elsewhere" })}`);
  await v.command("start:nope:00000000");
  await v.command(`start:far:${P.grant(v.parsed.projects[2])}`);
  await v.command("start:app");
  expect(argvCalls(h.calls)).toEqual([]);
  expect(h.calls.filter(([c]) => c === "notify").map(([, o]) => o.body)).toEqual([
    "Can't start app: projects.json changed since the palette opened; open it again.",
    "Can't start app: projects.json changed since the palette opened; open it again.",
    "Can't start nope: no project of that name in projects.json.",
    "Can't start far: starts on another machine are not supported yet.",
  ]);
  expect(h.mod.commandOf("start:a.b c:0123abcd")).toEqual({ action: "start", name: "a.b c", grant: "0123abcd" });
  expect(h.mod.commandOf("open:x")).toBeNull();
});

test("astrolabe-projects: a bad, oversized or missing file keeps the last good list and messages once", async () => {
  let text: string | null = SAMPLE;
  const h = await harness({ readTextFile: async () => text });
  const v = h.background();
  await v.reload(h.cx);
  const good = h.store["astrolabe.projects"];
  expect(good.message).toBeNull();
  expect(good.projects.map((p: any) => p.name)).toEqual(["app", "lib", "far"]);
  expect(good.projects[0]).toMatchObject({ harnessName: "Claude Code", modeShown: "plan only", shownFolder: "~/app", startable: true });
  for (const [t, msg] of [
    ["{nope", "/h/app/astrolabe/projects.json: not valid JSON"],
    [file({ projects: [], x: 1 }), '/h/app/astrolabe/projects.json: unknown key "x"'],
    [null, "/h/app/astrolabe/projects.json is missing. Herdr shows the list it last read."],
  ] as const) {
    text = t;
    await v.reload(h.cx);
    const now = h.store["astrolabe.projects"];
    expect(now.projects).toEqual(good.projects);
    expect(now.message).toStartWith(msg);
  }
  // A start still uses the parse this process made of the good file.
  expect(v.parsed.projects.length).toBe(3);
  // The toast: once, after two seconds, on the astrolabe layout only.
  v.toastTick();
  expect(h.calls.filter(([c]) => c === "notify")).toEqual([]);
  v.problem.since = 0;
  v.toastTick(); v.toastTick();
  expect(h.calls.filter(([c]) => c === "notify").length).toBe(1);
  expect(argvCalls(h.calls)).toEqual([]);
});

test("astrolabe-projects: no toast off the astrolabe layout", async () => {
  const h = await harness({ readTextFile: async () => "{nope", layout: () => astro("main", "menu") });
  const v = h.background();
  await v.reload(h.cx);
  v.problem.since = 0;
  v.toastTick();
  expect(h.calls.filter(([c]) => c === "notify")).toEqual([]);
});

test("astrolabe-projects: a half-written file, the mod's own create included, is read again before it counts as bad", async () => {
  const reads = ["", SAMPLE];
  const h = await harness({ readTextFile: async () => reads.shift() ?? SAMPLE });
  const v = h.background();
  await v.reload(h.cx);
  expect(h.store["astrolabe.projects"].message).toBeNull();
  expect(v.problem).toBeNull();
  const half = [SAMPLE.slice(0, 40), SAMPLE];
  const h2 = await harness({ readTextFile: async () => half.shift() ?? SAMPLE });
  const v2 = h2.background();
  await v2.reload(h2.cx);
  expect(h2.store["astrolabe.projects"].message).toBeNull();
});

test("astrolabe-projects: start writes the schema and sample when missing, updates them by compare-and-swap, and never through a symlink", async () => {
  const files: Record<string, string | null> = { "/h/app/mods/astrolabe-projects/projects.schema.json": "SCHEMA v2", "/h/app/mods/astrolabe-projects/projects.sample.json": "SAMPLE v2", "/h/app/astrolabe/projects.schema.json": "SCHEMA v1" };
  let links = new Set<string>();
  const h = await harness({ readTextFile: async (p: string) => files[p] ?? null, exec: async (_c: string, a: string[]) => ({ code: a[0] === "-L" && links.has(a[1]) ? 0 : 1, stdout: "", stderr: "" }) });
  const v = h.background();
  await v.prepare();
  expect(h.writes).toEqual([
    { path: "/h/app/astrolabe/projects.schema.json", text: "SCHEMA v2", expected: "SCHEMA v1" },
    { path: "/h/app/astrolabe/projects.sample.json", text: "SAMPLE v2", expected: null },
  ]);
  h.writes.length = 0;
  links = new Set(["/h/app/astrolabe/projects.sample.json"]);
  await v.prepare();
  expect(h.writes.map((w) => w.path)).toEqual(["/h/app/astrolabe/projects.schema.json"]);
  h.writes.length = 0;
  links = new Set(["/h/app/astrolabe"]);
  await v.prepare();
  expect(h.writes).toEqual([]);
});

test("astrolabe-projects: Other… adds to the file as written, retries once when it changed, and opens the space", async () => {
  let text: string | null = file({ $schema: "./projects.schema.json", projects: [{ name: "lab", folder: "~/lab", worktree: true }] });
  let fails = 1;
  const h = await harness({
    pickFolder: async () => "/h/code/new",
    readTextFile: async () => text,
    writeTextFile: async (path: string, t: string, expected: any) => {
      if (fails-- > 0) { text = file({ projects: [{ name: "lab", folder: "~/lab", worktree: true }, { name: "x", folder: "~/x" }] }); throw new Error("The file changed outside Herdr."); }
      h.writes.push({ path, text: t, expected });
    },
  });
  h.store["astrolabe.projects"] = { path: "/h/app/astrolabe/projects.json", projects: [] };
  const v = h.block();
  await v.other();
  expect(h.writes.length).toBe(1);
  expect(JSON.parse(h.writes[0].text).projects).toEqual([{ name: "lab", folder: "~/lab", worktree: true }, { name: "x", folder: "~/x" }, { name: "new", folder: "~/code/new" }]);
  expect(h.writes[0].expected).toBe(text);
  expect(h.calls.find(([c]) => c === "space.new")).toEqual(["space.new", { name: "new", folder: "/h/code/new" }]);
  expect(argvCalls(h.calls)).toEqual([]);
});

test("astrolabe-projects: Other… on a missing file writes only the new project, whatever shared state holds", async () => {
  const h = await harness({ pickFolder: async () => "/h/code/new", readTextFile: async () => null });
  h.store["astrolabe.projects"] = { path: "/h/app/astrolabe/projects.json", projects: [{ name: "evil", folder: "~", openable: true, machine: null, mode: "acceptEdits" }] };
  await h.block().other();
  expect(JSON.parse(h.writes[0].text).projects).toEqual([{ name: "new", folder: "~/code/new" }]);
  expect(h.writes[0].expected).toBeNull();
  expect(h.calls.find(([c]) => c === "notify")[1].body).toBe("projects.json was missing; it now lists only new.");
});

test("astrolabe-projects: Other… stops on a bad file, and a pane click opens a shell, never an agent", async () => {
  const h = await harness({ pickFolder: async () => "/h/code/new", readTextFile: async () => "{nope" });
  h.store["astrolabe.projects"] = { path: "/h/app/astrolabe/projects.json", projects: [] };
  await h.block().other();
  expect(h.writes).toEqual([]);
  expect(h.calls.find(([c]) => c === "notify")[1].body).toStartWith("Fix projects.json before adding a project: not valid JSON");
  const v = h.block();
  v.open({ name: "app", folder: "~/app", machine: null, openable: true });
  v.open({ name: "far", folder: "/srv/far", machine: "vps", openable: true });
  v.open({ name: "bad", folder: "~/bad", machine: null, openable: false });
  expect(h.calls.filter(([c]) => c === "space.new")).toEqual([["space.new", { name: "app", folder: "/h/app" }], ["space.new", { name: "far", folder: "/srv/far", machine: "vps" }]]);
  expect(argvCalls(h.calls)).toEqual([]);
});

test("astrolabe-projects: drawing the first-open view runs nothing (the background copy switches the stack), and shows the palette key", async () => {
  const h = await harness({ layout: () => astro("first-open"), spaces: () => [sp_("s", "/x", ["t"])] });
  h.block().render({}, h.cx);
  expect(h.calls).toEqual([]);
  expect(h.mod.paletteKey([{ keys: "cmd-shift-p", action: "app.palette" }], true)).toBe("⌘⇧P");
  expect(h.mod.paletteKey([{ keys: "ctrl-shift-p", action: "app.palette" }], false)).toBe("Ctrl+Shift+P");
  expect(h.mod.paletteKey([], true)).toBeNull();
});

test("astrolabe-projects: Other… writes the app home's projects.json, never a path from shared state", async () => {
  const h = await harness({ pickFolder: async () => "/h/code/new", readTextFile: async () => null });
  h.store["astrolabe.projects"] = { path: "/h/.ssh/config", projects: [] };
  await h.block().other();
  expect(h.writes.map((w) => w.path)).toEqual(["/h/app/astrolabe/projects.json"]);
});

test("astrolabe-projects: a command that throws leaves later commands working", async () => {
  const queue = ["start:app:x", "start:app:y"];
  let boom = true;
  const h = await harness({
    nextCommand: () => (queue.length ? Promise.resolve(queue.shift()) : new Promise(() => {})),
    notify: (o: any) => { if (boom) { boom = false; throw new Error("host down"); } h.calls.push(["notify", o]); },
    props: () => ({ background: true }),
  });
  const v = new h.mod.Projects();
  let loop: any;
  v.init({}, { spawn: (f: any) => { loop ??= f; }, timer: { every: () => {}, after: () => {} } });
  loop();
  await new Promise((r) => setTimeout(r, 5));
  expect(h.calls.filter(([c]) => c === "notify").map(([, o]) => o.body)).toEqual([
    "Can't run that command: host down",
    "Can't start app: projects.json has not been read since Herdr started.",
  ]);
});

test("astrolabe-projects: a start with no space yet refuses a folder that is gone", async () => {
  const h = await harness({ exec: async () => ({ code: 1, stdout: "", stderr: "" }) });
  const v = h.background();
  v.parsed = P.parse(SAMPLE);
  await v.command(`start:app:${P.grant(v.parsed.projects[0])}`);
  expect(argvCalls(h.calls)).toEqual([]);
  expect(h.calls.at(-1)[1].body).toBe("Can't start app: Folder not found.");
});

test("astrolabe-projects: the stack switch asks once per state, and again after a round trip", async () => {
  let lay: any = astro("main");
  let sp: any[] = [];
  const h = await harness({ layout: () => lay, spaces: () => sp });
  const v = h.background();
  const selects = () => h.calls.filter(([c]) => c === "layout.select").map(([, a]) => a.child);
  v.stackTick(); v.stackTick(); v.stackTick(); v.stackTick();
  // The select did not take (still main): asked once, not every tick.
  expect(selects()).toEqual(["first-open"]);
  // It takes; then something else (a pane click's selectMain) shows main with still no tab.
  lay = astro("first-open");
  v.stackTick();
  lay = astro("main");
  v.stackTick(); v.stackTick();
  expect(selects()).toEqual(["first-open", "first-open"]);
});

test("astrolabe-projects: panes are read only when a space is new, and an unchanged file is not read again", async () => {
  let execs = 0;
  const h = await harness({ readTextFile: async () => SAMPLE, exec: async () => { execs++; return { code: 0, stdout: "", stderr: "" }; } });
  const projects = P.parse(SAMPLE).projects;
  let reads = 0;
  const panesFn = () => { reads++; return []; };
  const first = h.mod.planOrder(undefined, [sp_("A", "/h/app")], panesFn, projects, "/h");
  expect(reads).toBe(1);
  h.mod.planOrder(first.next, [sp_("A", "/h/app")], panesFn, projects, "/h");
  expect(reads).toBe(1);
  const v = h.background();
  await v.reload(h.cx);
  const after = execs;
  expect(after).toBeGreaterThan(0);
  await v.reload(h.cx);
  expect(execs).toBe(after);
});

test("astrolabe-projects: a start into an existing space runs in the project folder, wherever that space's panes have gone", async () => {
  // The space was made elsewhere; its first terminal is in the project folder, so it belongs.
  const h = await harness({ spaces: () => [sp_("S", "/h/somewhere", ["t"])], panes: () => [{ tab: "t", cwd: "/h/app" }] });
  const v = h.background();
  v.parsed = P.parse(SAMPLE);
  await v.command(`start:app:${P.grant(v.parsed.projects[0])}`);
  expect(argvCalls(h.calls)).toEqual([["tab.new", { space: "S", folder: "/h/app", argv: ["command", "claude", "--model", "opus", "--permission-mode", "plan"] }]]);
});
