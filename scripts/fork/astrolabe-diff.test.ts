// FORK(astrolabe-diff): the Diff and PR pane (defaults/mods/astrolabe-diff, Linear CAM-2390).
// review.js is pure and imported as is; main.js is loaded with stand-ins for its imports, so the
// send and merge paths run here without a host.
import { test, expect } from "bun:test";
import { readFile } from "node:fs/promises";

const dir = new URL("../../defaults/mods/astrolabe-diff/", import.meta.url);
const review = await import(new URL("review.js", dir).href);
const SHA_A = "a".repeat(40), SHA_B = "b".repeat(40), SHA_C = "c".repeat(40);

test("astrolabe-diff: diff rows carry the side and number a note binds to", () => {
  const rows = review.diffRows(["@@ -88,3 +88,4 @@ f()", " keep", "-old", "+new", "+more", " end"]);
  expect(rows.map((r: any) => [r.kind, r.side ?? null, r.number ?? null])).toEqual([
    ["@", null, null], [" ", "new", 88], ["-", "old", 89], ["+", "new", 89], ["+", "new", 90], [" ", "new", 91],
  ]);
});

test("astrolabe-diff: numstat and log parse, binary and odd paths included", () => {
  expect(review.parseNumstat("18\t6\tsrc/a.ts\0-\t-\tlogo.png\0" + "1\t0\tweird\tname\0")).toEqual([
    { path: "src/a.ts", add: 18, del: 6, binary: false },
    { path: "logo.png", add: 0, del: 0, binary: true },
    { path: "weird\tname", add: 1, del: 0, binary: false },
  ]);
  expect(review.parseLog(`${SHA_B}\0${SHA_A}\0Fix the race\n${SHA_C}\0\0first\nnot-a-sha\0\0x\n`)).toEqual([
    { sha: SHA_B, parent: SHA_A, subject: "Fix the race" },
    { sha: SHA_C, parent: null, subject: "first" },
  ]);
});

test("astrolabe-diff: checks read green only when every run passed; a cancelled run is red", () => {
  const run = (conclusion: string, status = "COMPLETED") => ({ __typename: "CheckRun", status, conclusion });
  expect(review.checksState([])).toBe("none");
  expect(review.checksState([run("SUCCESS"), run("SKIPPED"), { __typename: "StatusContext", state: "SUCCESS" }])).toBe("green");
  expect(review.checksState([run("SUCCESS"), run("CANCELLED")])).toBe("failing");
  expect(review.checksState([run("SUCCESS"), run("", "IN_PROGRESS")])).toBe("pending");
  expect(review.checksState([{ __typename: "StatusContext", state: "PENDING" }])).toBe("pending");
});

const pr = (more: Record<string, unknown> = {}) => review.parsePr({
  number: 212, title: "Fix the refresh race", url: "https://github.com/me/app/pull/212", headRefName: "auth-fix", baseRefName: "main",
  headRefOid: SHA_B, baseRefOid: SHA_A, state: "OPEN", isDraft: false, mergeable: "MERGEABLE",
  statusCheckRollup: [{ status: "COMPLETED", conclusion: "SUCCESS" }], ...more,
});

test("astrolabe-diff: the header reads as the screen does", () => {
  expect(review.title(pr(), "auth-fix")).toBe("PR 212 · Fix the refresh race");
  expect(review.subtitle(pr(), "auth-fix", "main")).toBe("auth-fix → main · checks green");
  expect(review.subtitle(null, "auth-fix", "main")).toBe("auth-fix → main · no PR yet");
  // A title is GitHub's text: control and direction characters never reach the screen.
  expect(review.title(pr({ title: "a\u202eb\u001b[2Jc\nd" }), null)).toBe("PR 212 · a b [2Jc d");
});

test("astrolabe-diff: Merge is allowed only for an open, green, mergeable PR with a known head", () => {
  expect(review.mergeBlock(pr())).toBeNull();
  expect(review.mergeBlock(null)).toBe("No PR for this branch");
  expect(review.mergeBlock(pr({ state: "MERGED" }))).toBe("Already merged");
  expect(review.mergeBlock(pr({ state: "CLOSED" }))).toBe("The PR is closed");
  expect(review.mergeBlock(pr({ isDraft: true }))).toBe("The PR is a draft");
  expect(review.mergeBlock(pr({ statusCheckRollup: [{ status: "COMPLETED", conclusion: "CANCELLED" }] }))).toBe("Checks are failing");
  expect(review.mergeBlock(pr({ statusCheckRollup: [{ status: "QUEUED", conclusion: "" }] }))).toBe("Checks are still running");
  expect(review.mergeBlock(pr({ mergeable: "CONFLICTING" }))).toBe("The PR has conflicts");
  expect(review.mergeBlock(pr({ mergeable: "UNKNOWN" }))).toMatch(/hasn't said/);
  expect(review.mergeBlock({ ...pr(), headOid: "" })).toMatch(/head commit/);
});

test("astrolabe-diff: only a github.com PR page opens, and the repo comes from the remote", () => {
  expect(review.githubUrl("https://github.com/me/app/pull/212")).toBe("https://github.com/me/app/pull/212");
  for (const bad of ["http://github.com/me/app/pull/1", "https://github.com.evil/me/app/pull/1", "https://github.com/me/app/pull/1?x", "javascript:alert(1)", "", undefined]) expect(review.githubUrl(bad)).toBeNull();
  expect(review.remoteRepo("git@github.com:cameronsjo/herdr-app.git\n")).toBe("cameronsjo/herdr-app");
  expect(review.remoteRepo("https://github.com/cameronsjo/herdr-app")).toBe("cameronsjo/herdr-app");
  expect(review.remoteRepo("https://gitlab.com/x/y.git")).toBeNull();
});

const agent = (address: string, pane: string, tab: string, status: string, more: Record<string, unknown> = {}) => ({ address, pane, tab, status, tab_name: "auth-fix", ...more });

test("astrolabe-diff: the owner is an agent on the branch, this tab's first", () => {
  const panes = [{ pane: "p1", branch: "auth-fix" }, { pane: "p2", branch: "auth-fix" }, { pane: "p3", branch: "main" }];
  const agents = [agent("t1", "p1", "tabA", "idle"), agent("t2", "p2", "tabB", "idle"), agent("t3", "p3", "tabB", "idle")];
  expect(review.ownerAgent(agents, panes, "auth-fix", "tabB")?.address).toBe("t2");
  expect(review.ownerAgent(agents, panes, "auth-fix", "tabZ")?.address).toBe("t1");
  expect(review.ownerAgent(agents, panes, "other", "tabB")).toBeNull();
  expect(review.ownerAgent(agents, panes, null, "tabB")).toBeNull();
});

test("astrolabe-diff: a note goes only to an agent at its prompt, never one asking a question", () => {
  expect(review.sendBlock(null)).toMatch(/No agent/);
  expect(review.sendBlock(agent("t1", "p1", "a", "blocked"))).toMatch(/waiting on you/);
  expect(review.sendBlock(agent("t1", "p1", "a", "working"))).toMatch(/is working/);
  expect(review.sendBlock(agent("t1", "p1", "a", "unknown"))).toMatch(/isn't at its prompt/);
  expect(review.sendBlock(agent("t1", "p1", "a", "idle"))).toBeNull();
  expect(review.sendBlock(agent("t1", "p1", "a", "done"))).toBeNull();
});

test("astrolabe-diff: a message starts with fixed words and carries no control characters", () => {
  const p = pr();
  for (const text of ["/permissions", "!rm -rf ~", "\u001b[201~\r1\r", "ok\u2028\u202eevil"]) {
    const m = review.noteMessage({ path: "src/a.ts", line: 92, side: "new", text }, p);
    expect(m.startsWith("Review note on PR 212, src/a.ts line 92: ")).toBe(true);
    expect(m).not.toMatch(/[\u0000-\u0009\u000b-\u001f\u007f-\u009f\u2028\u2029\u202a-\u202e\u2066-\u2069]/);
  }
  // A path is the repo's text too.
  expect(review.noteMessage({ path: "a\u001b]0;x\u0007.ts", line: 3, side: "old", text: "why?" }, null)).toBe("Review note, a ]0;x .ts removed line 3: why?");
  const fix = review.fixMessage([{ path: "a.ts", line: 1, side: "new", text: "one" }, { path: "b.ts", line: 2, side: "old", text: "two\r\nlines" }], p);
  expect(fix).toBe("Please fix these review notes on PR 212, then commit:\n- a.ts line 1: one\n- b.ts removed line 2: two\nlines");
  expect(review.clean("x".repeat(3000)).length).toBe(2001);
});

test("astrolabe-diff: review by whole, since the last look, or one commit", () => {
  const base = { pr: pr(), headOid: SHA_B, localHead: SHA_B, mergeBase: SHA_A, commits: [{ sha: SHA_C, parent: SHA_A }, { sha: SHA_B, parent: SHA_C }], commitIndex: 1 };
  expect(review.rangeFor("whole", base)).toEqual({ from: SHA_A, to: SHA_B });
  expect(review.rangeFor("whole", { ...base, pr: null })).toEqual({ from: SHA_A, to: null });
  expect(review.rangeFor("since", { ...base, lastLook: null })).toMatchObject({ from: SHA_A, to: SHA_B, note: expect.stringMatching(/First look/) });
  expect(review.rangeFor("since", { ...base, lastLook: SHA_B })).toEqual({ empty: "Nothing new since your last look" });
  expect(review.rangeFor("since", { ...base, lastLook: SHA_C, lastLookKnown: true })).toEqual({ from: SHA_C, to: SHA_B });
  expect(review.rangeFor("since", { ...base, lastLook: SHA_C, lastLookKnown: false })).toMatchObject({ from: SHA_A, note: expect.stringMatching(/force-push/) });
  expect(review.rangeFor("commits", base)).toEqual({ from: SHA_C, to: SHA_B });
  expect(review.rangeFor("commits", { ...base, commitIndex: 0, commits: [{ sha: SHA_C, parent: null }] })).toEqual({ from: review.EMPTY_TREE, to: SHA_C });
  expect(review.rangeFor("commits", { ...base, commits: [] })).toEqual({ empty: "No commits yet" });
});

// The pane's powers, as an allowlist: a new import, command, program or gh flag turns this red.
test("astrolabe-diff: the pane uses only its allowed imports, commands and programs", async () => {
  const code = (s: string) => s.replace(/\/\*[\s\S]*?\*\//g, "").replace(/^\s*\/\/.*$/gm, "");
  const main = code(await readFile(new URL("main.js", dir), "utf8"));
  const pure = code(await readFile(new URL("review.js", dir), "utf8"));
  expect(pure).not.toMatch(/\bimport\b/);
  const imports = main.match(/^\s*import\b[^;]*;/gm) ?? [];
  expect(imports.map((i) => i.match(/"([^"]+)";$/)?.[1])).toEqual(["gpui-kit", "gpui-base", "herdr", "./review.js"]);
  const herdr = imports[2].match(/\{([^}]*)\}/)![1].split(",").map((s) => s.trim());
  expect(herdr).toEqual(["agents", "panes", "focused", "exec", "hc", "readTextFile", "run", "shared", "setShared", "theme", "settings", "window", "props"]);
  expect(main).not.toMatch(/\bimport\s*\(|\bopenOverlay\b|\bwriteTextFile\b|\bfetch\(/);
  // The one command: a PR page in a browser pane.
  for (const [, , c] of main.matchAll(/(["'`])([a-z]+\.[a-z_]+)\1/g)) expect(c).toBe("browser.open");
  expect([...main.matchAll(/\brun\(/g)].length).toBe(1);
  // Programs: git and gh, by literal name; hc once, and only `send`.
  for (const [, p] of main.matchAll(/\bexec\(\s*([^,]+),/g)) expect(["\"git\"", "\"gh\""]).toContain(p.trim());
  const hcCalls = [...main.matchAll(/\bhc\(([^)]*)\)/g)].map((m) => m[1]);
  expect(hcCalls).toEqual(["[\"send\", agent.address, text]"]);
  // gh merges as a merge commit, bound to the head shown; never admin, auto, squash, rebase or a branch delete.
  expect(main).toContain("\"--merge\", \"--match-head-commit\", shown.headOid");
  for (const flag of ["--admin", "--auto", "--squash", "--rebase", "--delete-branch", "-d\"", "--body"]) expect(`${flag}: ${main.includes(flag)}`).toBe(`${flag}: false`);
  // Approval words never appear: this pane approves nothing.
  for (const word of ["approve", "astrolabe-needs-you", "herdr-native", "send_key", "\"approval\""]) expect(`${word}: ${main.toLowerCase().includes(word.toLowerCase())}`).toBe(`${word}: false`);
});

// main.js with stand-ins: every element is a no-op chain; exec, hc and run record their calls.
async function pane(scene: { agents?: any[]; panes?: any[]; tab?: string; gh?: (args: string[]) => any }) {
  const source = (await readFile(new URL("main.js", dir), "utf8"))
    .replace(/^import [^;]*;[^\n]*\n/gm, "").replace(/^export default class (\w+)/m, "class $1");
  const el = (): any => new Proxy(() => {}, { get: (_t, k) => k === "when" ? (c: unknown, f: (e: any) => any) => (c ? f(el()) : el()) : () => el() });
  const calls: { exec: any[]; hc: any[]; run: any[] } = { exec: [], hc: [], run: [] };
  const env: Record<string, unknown> = {
    View: class {}, div: el, v_flex: el, h_flex: el, Input: { new: el }, Scrollbar: { vertical: el }, v_virtual_list: el,
    InputState: { new: () => ({ on() {}, set_value() {}, value: () => "", focus() {} }) },
    agents: () => scene.agents ?? [], panes: () => scene.panes ?? [], focused: () => ({ tab: scene.tab ?? "tabA", pane: null }),
    exec: async (cmd: string, args: string[]) => { calls.exec.push([cmd, ...args]); return cmd === "gh" && scene.gh ? scene.gh(args) : { code: 0, stdout: "", stderr: "" }; },
    hc: async (args: string[]) => { calls.hc.push(args); return { code: 0, stdout: "", stderr: "" }; },
    readTextFile: async () => "", run: (c: string, a: any) => { calls.run.push([c, a]); return null; },
    shared: () => null, setShared: () => null, theme: () => new Proxy({}, { get: () => "#202020" }), settings: () => ({ font_size: 12 }),
    window: () => ({ active: true }), props: () => ({ bare: true, folder: "/repo" }),
    ...review,
  };
  const Diff = new Function(...Object.keys(env), `${source}; return Diff;`)(...Object.values(env));
  const view = new Diff();
  Object.assign(view, { notes: [], files: [], rows: [], mode: "whole", root: "/repo", repo: "me/app", branch: "auth-fix", handle: { focus() {} } });
  const tasks: Promise<unknown>[] = [];
  const cx = { notify() {}, spawn: (f: (cx: any) => Promise<unknown>) => { tasks.push(f(cx)); }, stop_propagation() {} };
  const settle = async () => { while (tasks.length) await tasks.shift(); };
  return { view, cx, calls, settle };
}

test("astrolabe-diff: Send goes to the idle owner, as fixed words, and never to a blocked one", async () => {
  const panes = [{ pane: "p1", branch: "auth-fix" }];
  const note = { id: 1, path: "src/a.ts", line: 92, side: "new", text: "What if the refresh throws?", sent: false };

  const blocked = await pane({ agents: [agent("t1", "p1", "tabA", "blocked")], panes });
  blocked.view.send(review.noteMessage(note, null), [note], blocked.cx);
  await blocked.settle();
  expect(blocked.calls.hc).toEqual([]);
  expect(note.sent).toBe(false);
  expect(blocked.view.message).toMatch(/waiting on you/);

  const idle = await pane({ agents: [agent("t1", "p1", "tabA", "idle")], panes });
  idle.view.send(review.noteMessage(note, null), [note], idle.cx);
  await idle.settle();
  expect(idle.calls.hc).toEqual([["send", "t1", "Review note, src/a.ts line 92: What if the refresh throws?"]]);
  expect(note.sent).toBe(true);
});

test("astrolabe-diff: Merge takes two clicks, checks the PR again, and merges only the head shown", async () => {
  const view0 = pr();
  const ghView = (state: Record<string, unknown>) => (args: string[]) => args[1] === "view"
    ? { code: 0, stdout: JSON.stringify({ number: 212, title: "t", url: view0.url, headRefName: "auth-fix", baseRefName: "main", headRefOid: SHA_B, baseRefOid: SHA_A, state: "OPEN", isDraft: false, mergeable: "MERGEABLE", statusCheckRollup: [{ status: "COMPLETED", conclusion: "SUCCESS" }], ...state }), stderr: "" }
    : { code: 0, stdout: "", stderr: "" };

  const ok = await pane({ gh: ghView({}) });
  ok.view.pr = view0;
  ok.view.load = () => {};
  ok.view.merge(ok.cx);
  await ok.settle();
  expect(ok.calls.exec.filter((c) => c[0] === "gh")).toEqual([]);
  ok.view.merge(ok.cx);
  await ok.settle();
  const gh = ok.calls.exec.filter((c) => c[0] === "gh");
  expect(gh[0].slice(0, 5)).toEqual(["gh", "pr", "view", "212", "-R"]);
  expect(gh[1]).toEqual(["gh", "pr", "merge", "212", "-R", "me/app", "--merge", "--match-head-commit", SHA_B]);

  // A push after the pane loaded: no merge.
  const moved = await pane({ gh: ghView({ headRefOid: SHA_C }) });
  moved.view.pr = view0;
  moved.view.load = () => {};
  moved.view.merge(moved.cx); moved.view.merge(moved.cx);
  await moved.settle();
  expect(moved.calls.exec.some((c) => c[0] === "gh" && c[2] === "merge")).toBe(false);
  expect(moved.view.message).toMatch(/New commits/);

  // Red checks by the second click: no merge.
  const red = await pane({ gh: ghView({ statusCheckRollup: [{ status: "COMPLETED", conclusion: "FAILURE" }] }) });
  red.view.pr = view0;
  red.view.load = () => {};
  red.view.merge(red.cx); red.view.merge(red.cx);
  await red.settle();
  expect(red.calls.exec.some((c) => c[0] === "gh" && c[2] === "merge")).toBe(false);
});

test("astrolabe-diff: Open on GitHub opens only the PR's own page", async () => {
  const p = await pane({});
  p.view.pr = pr();
  p.view.openOnGithub();
  p.view.pr = { ...pr(), url: "https://evil.test/pull/1" };
  p.view.openOnGithub();
  expect(p.calls.run).toEqual([["browser.open", { url: "https://github.com/me/app/pull/212", place: "right" }]]);
});

// Every builder method render() calls is one gpui-kit declares, on every path: rows, notes, the
// editor, the commit stepper and the disabled buttons. (A real render runs in the app's own tests.)
test("astrolabe-diff: render calls only gpui-kit's declared builders, on every path", async () => {
  const dts = await readFile(new URL("../../api/gpui-kit.d.ts", import.meta.url), "utf8");
  const declared = new Set([...dts.matchAll(/^\s+(\w+)\s*(?:<[^>(]*>)?\s*\(/gm)].map((m) => m[1]));
  const unknown = new Set<string>();
  let rowsDrawn = 0;
  const el = (): any => new Proxy(() => {}, {
    get: (_t, k) => {
      if (typeof k !== "string") return undefined;
      if (!declared.has(k)) unknown.add(k);
      if (k === "when") return (c: unknown, f: (e: any) => any) => (c ? f(el()) : el());
      if (k === "hover") return (f: (s: any) => any) => (f(el()), el());
      return () => el();
    },
  });
  const p = await pane({ agents: [agent("t1", "p1", "tabA", "idle")], panes: [{ pane: "p1", branch: "auth-fix" }] });
  const v = p.view;
  Object.assign(v, {
    pr: pr(), base: "main", mode: "commits", commits: [{ sha: SHA_C, parent: SHA_A, subject: "one" }, { sha: SHA_B, parent: SHA_C, subject: "two" }], commitIndex: 1,
    files: [{ path: "src/a.ts", add: 2, del: 1, binary: false }, { path: "logo.png", add: 0, del: 0, binary: true }], open: "src/a.ts",
    notes: [{ id: 1, path: "src/a.ts", line: 89, side: "new", text: "why?", sent: false }, { id: 2, path: "src/a.ts", line: 89, side: "old", text: "gone", sent: true }],
    editing: { path: "src/a.ts", line: 90, side: "new" }, armed: Date.now() + 5000, message: "hello", gutterChars: 4, longest: 20,
  });
  v.setLines(["@@ -88,3 +88,4 @@ f()", " keep", "-old", "+new", "+more"]);
  // The view's state, drawn by a copy of the class whose builders are the strict ones.
  const strict = await strictPane(el, (count: number, render: any) => { rowsDrawn += render({ start: 0, end: count }).length; });
  Object.setPrototypeOf(v, strict);
  v.render({ notify() {} });
  expect([...unknown]).toEqual([]);
  // 5 diff rows, 2 notes, the editor.
  expect(rowsDrawn).toBe(8);
});

async function strictPane(el: () => any, list: (count: number, render: any) => void) {
  const source = (await readFile(new URL("main.js", dir), "utf8"))
    .replace(/^import [^;]*;[^\n]*\n/gm, "").replace(/^export default class (\w+)/m, "class $1");
  const env: Record<string, unknown> = {
    View: class {}, div: el, v_flex: el, h_flex: el, Input: { new: el }, Scrollbar: { vertical: el },
    v_virtual_list: (_id: string, count: number, _sizes: unknown, key: (i: number) => string, render: (r: any) => any[]) => {
      for (let i = 0; i < count; i++) key(i);
      list(count, render);
      return el();
    },
    InputState: { new: () => ({}) },
    agents: () => [agent("t1", "p1", "tabA", "idle")], panes: () => [{ pane: "p1", branch: "auth-fix" }], focused: () => ({ tab: "tabA" }),
    exec: async () => ({ code: 0 }), hc: async () => ({ code: 0 }), readTextFile: async () => "", run: () => null,
    shared: () => null, setShared: () => null, theme: () => new Proxy({}, { get: () => "#202020" }), settings: () => ({ font_size: 12 }),
    window: () => ({ active: true }), props: () => ({}),
    ...review,
  };
  const Diff = new Function(...Object.keys(env), `${source}; return Diff;`)(...Object.values(env));
  return Diff.prototype;
}
