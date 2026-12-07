// FORK(astrolabe-trouble): when something breaks, say what happened, what is safe, and the
// next step (Linear CAM-2391). Pure: no herdr import, so scripts/fork-mods.test.ts runs every
// function here on plain fixtures. main.js feeds it agents(), panes() and machines().
//
// Shared "astrolabe.trouble", published by the background copy:
//   { crashed: { [pane]: Crash }, offline: [machine name], at }
//   Crash: { pane, terminal, name, app, program, space, tab, cwd, status, at }
// The pane header (sheet-pane/trouble.js) and the sidebar (astrolabe-agents/trouble.js) draw it.

// An agent was working or waiting on you, then stopped reporting while its pane stayed.
const LIVE = new Set(["working", "blocked"]);

// What the background copy remembers of each pane's agent, from one look at agents().
function snapshot(a, pane) {
  return {
    pane: a.pane,
    terminal: a.address,
    name: a.pane_name || pane?.name || null,
    app: a.app ?? null,
    program: a.program?.name ?? null,
    space: a.space ?? null,
    tab: a.tab ?? null,
    cwd: pane?.cwd ?? null,
    status: a.status,
  };
}

// One look. `memory`: the last look's agents by pane; `crashed`: the crashes still shown.
// → { memory, crashed, changed }: changed is true when `crashed` differs from the one given.
//
// A pane's agent that vanished while working or blocked, with the pane still showing the same
// terminal, crashed. Only this computer's agents: a remote one vanishes when its machine goes
// away, which is the offline state, not a crash. A crash clears when an agent reports in that
// pane again, when the pane closes, or when its terminal changes.
export function track(memory, crashed, agents, panes, now) {
  const byPane = new Map((Array.isArray(panes) ? panes : []).map((p) => [p.pane, p]));
  const next = {};
  const out = { ...crashed };
  let changed = false;
  for (const a of Array.isArray(agents) ? agents : []) {
    if (!a?.pane || typeof a.address !== "string") continue;
    next[a.pane] = snapshot(a, byPane.get(a.pane));
    if (out[a.pane]) { delete out[a.pane]; changed = true; }
  }
  for (const [pane, was] of Object.entries(memory ?? {})) {
    if (next[pane]) continue;
    const p = byPane.get(pane);
    if (!p || p.terminal !== was.terminal || was.terminal.includes("/")) continue;
    if (!LIVE.has(was.status)) continue;
    out[pane] = { ...was, cwd: p.cwd ?? was.cwd, at: now };
    changed = true;
  }
  for (const [pane, c] of Object.entries(out)) {
    const p = byPane.get(pane);
    if (p && p.terminal === c.terminal) continue;
    delete out[pane];
    changed = true;
  }
  return { memory: next, crashed: out, changed };
}

// Remote machines whose core does not answer: machines() reports layout "unavailable".
// This computer (name null) is never offline: the app talks to its core directly.
export function offline(list) {
  return (Array.isArray(list) ? list : [])
    .filter((m) => m && typeof m.name === "string" && m.name && m.layout === "unavailable")
    .map((m) => m.name)
    .sort();
}

// The banner's words for the offline machines.
export function bannerText(names) {
  if (!names?.length) return null;
  const who = names.length === 1 ? names[0] : `${names.length} machines`;
  return {
    title: `${who} unreachable.`,
    body: "Remote sessions and the Factory are paused, not lost. Local work is fine.",
  };
}

// The sidebar's note for the offline machines.
export function sidebarNote(names) {
  if (!names?.length) return null;
  const who = names.length === 1 ? names[0] : names.join(", ");
  return `${who} unreachable. Its sessions are paused until it answers.`;
}

// ---- restart where it left off ----

// The four wrappers the app puts around an agent's argv (src/window.rs unix_agent_argv):
// the shell runs the agent, then stays. argv = [sh, flag, WRAPPER, sh, ...cmd].
const WRAPPERS = new Set([
  '"$@"; exec "$0" -i',
  '"$@"; exec "$0" -li',
  "command $argv[2..]; exec $argv[1] -i",
  "command $argv[2..]; exec $argv[1] -li",
]);

// Claude Code's modes as projects.json allows them (astrolabe-projects/projects.js HARNESSES,
// pinned equal by scripts/fork-mods.test.ts). No bypass mode is in it.
export const CLAUDE_MODES = ["manual", "plan", "acceptEdits", "default"];
const MODEL = /^[A-Za-z0-9][A-Za-z0-9._:/\[\]-]{0,79}$/;

// The command a crashed agent's shell runs to pick up where it left off, from the argv the app
// started it with: { line } or { why }. Only an argv the app's own start built is accepted:
// `command claude`, then only `--model <name>` and `--permission-mode <allowed mode>`, then at
// most one first message (the task), which is not sent again. So the line holds only checked
// words and never reaches a bypass mode. Codex and Pi have no resume this can rely on.
export function resumeLine(argv, app) {
  const cannot = (who) => ({ why: `${who} can't resume here. Start a new one from the palette.` });
  if (!Array.isArray(argv) || argv.length < 6 || !argv.every((x) => typeof x === "string")) return { why: "Herdr did not start this agent, so it can't restart it." };
  if (!["-ic", "-lic"].includes(argv[1]) || !WRAPPERS.has(argv[2]) || argv[3] !== argv[0]) return { why: "Herdr did not start this agent, so it can't restart it." };
  const cmd = argv.slice(4);
  if (cmd[0] !== "command") return { why: "Herdr did not start this agent, so it can't restart it." };
  if (cmd[1] === "codex") return cannot("Codex");
  if (cmd[1] === "pi") return cannot("Pi");
  if (cmd[1] !== "claude") return cannot(app || "This agent");
  const words = ["command", "claude"];
  let mode = null;
  let i = 2;
  while (i < cmd.length) {
    const [flag, value] = [cmd[i], cmd[i + 1]];
    if (flag === "--model" && typeof value === "string" && MODEL.test(value) && !words.includes("--model")) {
      words.push(flag, value);
      i += 2;
    } else if (flag === "--permission-mode" && CLAUDE_MODES.includes(value) && mode === null) {
      mode = value;
      words.push(flag, value);
      i += 2;
    } else if (i === cmd.length - 1 && !flag.startsWith("-")) {
      i += 1; // the first message: not sent again
    } else {
      return { why: "It was started with options Herdr doesn't give, so it won't restart it." };
    }
  }
  if (mode === null) return { why: "It was started without a permission mode, so it won't restart it." };
  return { line: [...words, "--continue"].join(" ") };
}

// The nudge a stalled agent gets: fixed words, so nothing from the screen or a label goes in.
export const NUDGE = "Are you still working? Reply with one line on where you are.";

// `astrolabe-trouble.<command>`: restart:<pane>, nudge:<terminal>, retry:<machine>.
// → { action, id } or null. Ids are the app's own: p12, t3, a machine name.
const PANE = /^[A-Za-z0-9_-]{1,64}$/;
const TERMINAL = /^[A-Za-z0-9_-]{1,64}$/;
const MACHINE = /^[A-Za-z0-9._-]{1,64}$/;
export function commandOf(text) {
  const s = String(text ?? "");
  const [action, id, ...rest] = s.split(":");
  if (rest.length) return null;
  if (action === "restart" && PANE.test(id ?? "")) return { action, id };
  if (action === "nudge" && TERMINAL.test(id ?? "")) return { action, id };
  if (action === "retry" && MACHINE.test(id ?? "")) return { action, id };
  return null;
}
