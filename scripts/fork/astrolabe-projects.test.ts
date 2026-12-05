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
