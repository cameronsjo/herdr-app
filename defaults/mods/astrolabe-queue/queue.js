// FORK(astrolabe-queue): the Work queue's rules (CAM-2388). Pure: no herdr import, so every rule
// here is tested in bun without a host.
//
// The tracker is read through a command the person names in `<app home>/astrolabe/queue.json`,
// never from the mod: a mod can't keep a secret, so the tracker's key stays with that command.

export const STATES = ["ready", "in_progress", "in_review"];
export const STATE_LABEL = { ready: "Ready", in_progress: "In progress", in_review: "In review" };

// What each harness button starts. Only flags the projects file also allows (astrolabe-projects
// HARNESSES): a hand-off never reaches bypass. `command` keeps a shell function named like the
// harness from running instead.
export const HARNESS_ARGV = {
  claude: ["command", "claude", "--permission-mode", "manual"],
  pi: ["command", "pi"],
  codex: ["command", "codex", "--no-daemon", "--sandbox", "workspace-write", "--ask-for-approval", "on-request"],
};
export const SPEC_ARGV = ["command", "claude", "--permission-mode", "plan"];
export const HARNESS_LABEL = { claude: "Claude", pi: "Pi", codex: "Codex" };

const ID = /^[A-Za-z][A-Za-z0-9_]{0,15}-\d{1,7}$/;
const PLACEHOLDER = /\{(project|id|harness)\}/g;

// Text from the tracker shows in the pane and goes into a first message and a tab name:
// one line, no control bytes or invisible marks, bounded.
export const tidy = (s, max = 200) => String(s ?? "").replace(/[\u0000-\u001f\u007f-\u009f\u00ad\u180e\u200b-\u200f\u2028-\u202e\u2060-\u2069\u3164\ufeff\u{e0000}-\u{e007f}]/gu, " ").replace(/\s+/g, " ").trim().slice(0, max);

// queue.json: {tracker?, list: argv, start?: argv, factory?: argv}. Each argv is an array of
// strings; `{project}`, `{id}` and `{harness}` fill whole or part words. Returns {config} or {error}.
export function parseConfig(text) {
  if (text == null) return { error: "missing" };
  let raw;
  try { raw = JSON.parse(text); } catch (e) { return { error: `queue.json is not JSON: ${e.message}` }; }
  if (!raw || typeof raw !== "object" || Array.isArray(raw)) return { error: "queue.json must be an object" };
  const argv = (key, required) => {
    const v = raw[key];
    if (v == null) return required ? `queue.json needs "${key}"` : null;
    if (!Array.isArray(v) || !v.length || !v.every((x) => typeof x === "string" && x.length && !x.includes("\0"))) return `"${key}" must be a list of words`;
    return null;
  };
  for (const [key, required] of [["list", true], ["start", false], ["factory", false]]) {
    const e = argv(key, required);
    if (e) return { error: e };
  }
  const tracker = typeof raw.tracker === "string" && raw.tracker.trim() ? tidy(raw.tracker, 40) : "tracker";
  return { config: { tracker, list: raw.list, start: raw.start ?? null, factory: raw.factory ?? null } };
}

// The argv with its placeholders filled. A value that could read as an option, or an id that
// isn't one, refuses the whole command (null).
export function fill(argv, values) {
  if (values.id != null && !ID.test(values.id)) return null;
  for (const v of Object.values(values)) if (typeof v !== "string" || !v || v.startsWith("-") || /[\0\n]/.test(v)) return null;
  const out = argv.map((w) => w.replace(PLACEHOLDER, (_, k) => values[k] ?? `{${k}}`));
  return out.some((w) => /\{(project|id|harness)\}/.test(w)) ? null : out;
}

// The list command's output: {"tasks": [{id, title, state, needs_spec?, pr?: {number, url}}]}.
// Rows with a bad id or state are dropped and counted.
export function parseTasks(stdout) {
  let raw;
  try { raw = JSON.parse(stdout); } catch { return { error: "The tracker command did not print JSON." }; }
  const list = Array.isArray(raw) ? raw : raw?.tasks;
  if (!Array.isArray(list)) return { error: 'The tracker command printed no "tasks" list.' };
  const tasks = [];
  let dropped = 0;
  for (const t of list.slice(0, 500)) {
    if (!t || typeof t !== "object" || typeof t.id !== "string" || !ID.test(t.id) || !STATES.includes(t.state)) { dropped++; continue; }
    const pr = t.pr && typeof t.pr.url === "string" && /^https:\/\/github\.com\/[^\s]+\/pull\/\d+$/.test(t.pr.url)
      ? { number: Number.isInteger(t.pr.number) ? t.pr.number : Number(t.pr.url.split("/").pop()), url: t.pr.url } : null;
    tasks.push({ id: t.id, title: tidy(t.title) || t.id, state: t.state, needsSpec: t.needs_spec === true, pr });
  }
  return { tasks, dropped };
}

export const counts = (tasks) => Object.fromEntries(STATES.map((s) => [s, tasks.filter((t) => t.state === s).length]));

// Ready first, then in progress, then in review; tracker order inside each.
export const ordered = (tasks, only) => STATES.filter((s) => !only || s === only).flatMap((s) => tasks.filter((t) => t.state === s));

// The tab a hand-off opens: named "<id> <title>", so the in-progress row finds its agent.
export const tabName = (task) => tidy(`${task.id} ${task.title}`, 60);

// The agent working a task: one in a tab named for it (a hand-off's), else one whose tab or
// task label starts with the id.
export function agentFor(task, agents) {
  const starts = (s) => typeof s === "string" && (s === task.id || s.startsWith(`${task.id} `) || s.startsWith(`${task.id}:`));
  return agents.find((a) => starts(a.tab_name)) ?? agents.find((a) => starts(a.pane_name)) ?? null;
}

// The first message a hand-off sends.
export function handMessage(task, kind) {
  const what = `${task.id}: ${tidy(task.title)}`;
  return kind === "spec"
    ? `Write the spec for ${what}. Read the task in the tracker first. Put the spec in a plan file and stop for review before any code.`
    : `Work on ${what}. Read the task in the tracker first.`;
}

// The tab.new arguments a hand-off runs, or null.
export function handOff(task, harness, space, folder) {
  const argv = harness === "spec" ? SPEC_ARGV : HARNESS_ARGV[harness];
  if (!argv || !space || !folder) return null;
  if (harness !== "spec" && task.state !== "ready") return null;
  return { name: tabName(task), space, folder, argv: [...argv], task: handMessage(task, harness === "spec" ? "spec" : "work") };
}

// The project name a tracker command is asked for: the space's folder name.
export const projectOf = (folder) => (folder ?? "").replace(/\/+$/, "").split("/").pop() || null;

const APP_LABEL = { "claude-code": "Claude Code", claude: "Claude Code", codex: "Codex", pi: "Pi" };
export const appLabel = (agent) => APP_LABEL[agent?.app] ?? (agent?.app ? tidy(agent.app, 20) : "agent");

// The State column: its words and a tone ("need", "work" or null).
export function stateWords(task, agent) {
  if (task.state === "ready") return { text: task.needsSpec ? "Ready · needs a spec" : "Ready", tone: null };
  if (task.state === "in_review") return { text: "In review", tone: null };
  if (!agent) return { text: "In progress", tone: null };
  if (agent.status === "blocked") return { text: "In progress · needs you", tone: "need" };
  if (agent.status === "working") return { text: "In progress · working", tone: "work" };
  return { text: `In progress · ${agent.status}`, tone: null };
}

// The words on an agent link: "<tab> · <program>", the tab name without the task id.
export function agentWords(task, agent) {
  const tab = tidy(String(agent.tab_name ?? "").replace(new RegExp(`^${task.id}[: ]\\s*`), ""), 30) || tidy(agent.pane_name, 30) || task.id;
  return `${tab} · ${appLabel(agent)}`;
}

export const prWords = (task, agent) => [`PR ${task.pr.number}`, agent ? agentWords(task, agent) : null].filter(Boolean).join(" · ");
