// FORK(astrolabe-diff): the Diff and PR pane's pure parts (Linear CAM-2390). No herdr import, so
// every rule here (what a note sends, who may get it, when Merge is allowed) is tested in bun.

// Numbers each diff line once, so a frame only draws the rows on screen. From upstream's changes mod.
const untab = (text) => text.replace(/[^\t]*\t/g, (s) => s.slice(0, -1).padEnd((s.length - 1) - (s.length - 1) % 4 + 4));
export function diffRows(lines) {
  let old = 0, next = 0;
  return lines.map((line) => {
    const match = /^@@ -(\d+)(?:,\d+)? \+(\d+)/.exec(line);
    if (match) { old = +match[1]; next = +match[2]; return { kind: "@", text: line }; }
    const kind = line[0];
    if (kind === "-") return { kind, side: "old", number: old++, text: untab(line.slice(1)) || " " };
    if (kind === "+") return { kind, side: "new", number: next++, text: untab(line.slice(1)) || " " };
    if (kind === " ") { old++; return { kind, side: "new", number: next++, text: untab(line.slice(1)) || " " }; }
    return { kind: "", text: line };
  });
}

// Git may not reach a remote. Reading an object a checkout lacks makes git fetch it from a
// "promisor" remote (a partial clone, or config alone: `remote.<name>.promisor`), and that fetch
// obeys the repo's config (`core.sshCommand`, `http.<url>.proxy`, `ext::` URLs), which an agent can
// write. A command-line `-c` beats the repo's config for the same key, and a protocol's own key
// beats `protocol.allow`, so each protocol git knows is named. Herdr's `exec` sets no environment,
// so `GIT_NO_LAZY_FETCH` can't be used.
export const NO_FETCH = ["-c", "protocol.allow=never", ...["file", "git", "ssh", "http", "https", "ext"].flatMap((p) => ["-c", `protocol.${p}.allow=never`])];

// `git config --get-regexp` output for partial-clone keys: true when git would fetch missing
// objects on demand. A key with no value is a true boolean.
export function partialClone(stdout) {
  return (stdout ?? "").split("\n").some((line) => {
    const [key, ...rest] = line.trim().split(" "), value = rest.join(" ").trim();
    if (!key) return false;
    if (key.toLowerCase() === "extensions.partialclone") return value !== "";
    return !/^(false|no|off|0)$/i.test(value);
  });
}

// A file diff with no hunk (a mode change, an empty file, a submodule): the header lines that say
// what changed. Empty when git said nothing this pane knows how to draw.
export const headerLines = (lines) => lines.filter((l) => /^(old mode|new mode|new file mode|deleted file mode|Binary files|Submodule |Subproject commit)/.test(l));

// `git diff --numstat -z --no-renames`: "add\tdel\tpath\0" per file; "-" counts mean binary.
export function parseNumstat(stdout) {
  const files = [];
  for (const entry of (stdout ?? "").split("\0")) {
    const [a, d, ...parts] = entry.split("\t");
    if (!parts.length) continue;
    files.push({ path: parts.join("\t"), add: Number(a) || 0, del: Number(d) || 0, binary: a === "-" });
  }
  return files;
}

// One word for a PR's checks. A cancelled or timed-out run counts as failing, as the merge gate reads it.
const RED = new Set(["FAILURE", "CANCELLED", "TIMED_OUT", "ACTION_REQUIRED", "ERROR", "STARTUP_FAILURE", "STALE"]);
const GREEN = new Set(["SUCCESS", "NEUTRAL", "SKIPPED"]);
export function checksState(rollup) {
  if (!Array.isArray(rollup) || !rollup.length) return "none";
  let pending = false;
  for (const c of rollup) {
    const word = String(c?.conclusion || c?.state || "").toUpperCase();
    if (RED.has(word)) return "failing";
    if (!GREEN.has(word) || (c?.status && c.status !== "COMPLETED")) pending = true;
  }
  return pending ? "pending" : "green";
}

// `gh pr view --json ...` into what the pane draws. Anything missing reads as not mergeable.
export function parsePr(raw) {
  const j = typeof raw === "string" ? JSON.parse(raw) : raw;
  if (!j || typeof j.number !== "number") return null;
  return {
    number: j.number, title: String(j.title ?? ""), url: String(j.url ?? ""),
    head: String(j.headRefName ?? ""), base: String(j.baseRefName ?? ""),
    headOid: String(j.headRefOid ?? ""), baseOid: String(j.baseRefOid ?? ""),
    state: String(j.state ?? ""), draft: j.isDraft === true, mergeable: String(j.mergeable ?? ""),
    checks: checksState(j.statusCheckRollup),
  };
}
export const PR_FIELDS = "number,title,url,headRefName,baseRefName,headRefOid,baseRefOid,state,isDraft,mergeable,statusCheckRollup";

const CHECK_WORDS = { green: "checks green", failing: "checks failing", pending: "checks running", none: "no checks" };
// `repo` (owner/name), when given, leads: it is the repo Merge acts on, and the repo's own config
// (origin's URL, insteadOf) picks it, so the person must see it.
export function subtitle(pr, branch, base, repo) {
  const where = repo ? `${visible(repo)} · ` : "";
  if (pr) {
    const state = pr.state === "MERGED" ? "merged" : pr.state === "CLOSED" ? "closed" : pr.draft ? "draft" : CHECK_WORDS[pr.checks];
    return `${where}${visible(pr.head)} → ${visible(pr.base)} · ${state}`;
  }
  return branch ? `${where}${visible(branch)} → ${visible(base) || "?"} · no PR yet` : "";
}
export const title = (pr, branch) => pr ? `PR ${pr.number} · ${visible(pr.title).slice(0, 300)}` : visible(branch) || "Changes";

// Why Merge is off, or null. Merge also binds to the head this pane showed (--match-head-commit).
export function mergeBlock(pr) {
  if (!pr) return "No PR for this branch";
  if (pr.state === "MERGED") return "Already merged";
  if (pr.state !== "OPEN") return "The PR is closed";
  if (pr.draft) return "The PR is a draft";
  if (pr.checks === "failing") return "Checks are failing";
  if (pr.checks === "pending") return "Checks are still running";
  if (pr.checks === "none") return "No checks ran on this PR";
  if (pr.mergeable === "CONFLICTING") return "The PR has conflicts";
  if (pr.mergeable !== "MERGEABLE") return "GitHub hasn't said the PR can merge yet";
  if (!/^[0-9a-f]{40}$/.test(pr.headOid)) return "No head commit to bind the merge to";
  return null;
}

// Only a github.com PR page opens: the address comes from gh, which reads the repo's remote.
export const githubUrl = (url) => /^https:\/\/github\.com\/[\w.-]+\/[\w.-]+\/pull\/\d+$/.test(url ?? "") ? url : null;

// owner/name from a remote address (https or ssh), or null.
export function remoteRepo(url) {
  const m = /github\.com[:/]([\w.-]+)\/([\w.-]+?)(?:\.git)?\/?$/.exec((url ?? "").trim());
  return m ? `${m[1]}/${m[2]}` : null;
}

// The agent that owns a branch: an agent whose pane has that branch checked out, in this tab first.
// The pane's folder must be inside this repo, on the same machine (a remote address is "vps/t7").
export function ownerAgent(agents, panes, branch, tab, root, on) {
  if (!branch || !root) return null;
  const inRepo = (cwd) => typeof cwd === "string" && (cwd === root || cwd.startsWith(root.endsWith("/") ? root : root + "/"));
  const here = (a) => on ? String(a.address).startsWith(`${on}/`) : !String(a.address).includes("/");
  const onBranch = (agents ?? []).filter((a) => here(a) && (panes ?? []).some((p) => p.pane === a.pane && p.branch === branch && inRepo(p.cwd)));
  return onBranch.find((a) => a.tab === tab) ?? onBranch[0] ?? null;
}

const agentName = (a) => a?.pane_name || a?.tab_name || a?.program?.name || "the agent";

// Why a note can't go to this agent now, or null. A note is pasted and then Enter is pressed
// (`hc send`), so it goes only to an agent sitting at its own prompt, and has sat there for
// SETTLED ms: a blocked agent shows a question or an approval, and that Enter would answer it.
// The wait covers a prompt that appears a moment before the agent reports it.
export const SETTLED = 3000;
export function sendBlock(agent, now = Date.now()) {
  if (!agent) return "No agent here has this branch checked out";
  if (agent.status === "blocked") return `${agentName(agent)} is waiting on you. Answer it in its pane first`;
  if (agent.status === "working") return `${agentName(agent)} is working. Send when it stops`;
  if (agent.status !== "idle" && agent.status !== "done") return `${agentName(agent)} isn't at its prompt`;
  if (typeof agent.since !== "number") return `${agentName(agent)} doesn't say how long it has been waiting`;
  if (now - agent.since < SETTLED) return `${agentName(agent)} just stopped. Send in a moment`;
  return null;
}
export { agentName };

// Characters that draw as nothing or reorder text: controls, zero-width and direction marks.
const HIDDEN = /[\u0000-\u001f\u007f-\u009f\u00ad\u061c\u180e\u200b-\u200f\u2028-\u202e\u2060-\u2064\u2066-\u2069\u3164\ufeff\u{e0000}-\u{e007f}]/gu;

// Text that reaches a terminal as a paste, on one line. Control characters (ESC above all, which
// could end a bracketed paste and type keys) and line breaks become spaces, because a terminal
// without bracketed paste turns a line break into Enter. The length is capped.
export function clean(text, max = 2000) {
  const s = String(text ?? "").replace(HIDDEN, " ");
  return s.length > max ? s.slice(0, max) + "…" : s;
}

// Text from the repo or GitHub, for the screen: those characters drawn as visible escapes.
export const visible = (text) => String(text ?? "").replace(HIDDEN, (c) => `\\u{${c.codePointAt(0).toString(16)}}`);

// A note names the commit its line numbers belong to (`at`, a short sha, or "working tree").
const where = (n) => `${clean(n.path, 300)} ${n.side === "old" ? "removed line" : "line"} ${n.line}${n.at ? ` (at ${clean(n.at, 40)})` : ""}`;

// Every message starts with fixed words, so a note can never start with "/" or "!" (a slash
// command or a shell escape at Claude Code's prompt).
export function noteMessage(note, pr) {
  const about = pr ? ` on PR ${pr.number}` : "";
  return `Review note${about}, ${where(note)}: ${clean(note.text)}`;
}
export function fixMessage(notes, pr) {
  const about = pr ? `PR ${pr.number}` : "this branch";
  const items = notes.map((n, i) => `(${i + 1}) ${where(n)}: ${clean(n.text)}`);
  return clean(`Please fix these review notes on ${about}, then commit: ${items.join("; ")}`, 8000);
}

// Review by: the commits a mode compares, always commit to commit (the work tree is never diffed:
// its filters and attributes are the repo's to set, so an agent's uncommitted work isn't shown).
// Returns { from, to, note } or { empty } when nothing is new.
export const MODES = [
  { key: "whole", label: "Whole PR" },
  { key: "since", label: "Since your last look" },
  { key: "commits", label: "One commit at a time" },
];
export const EMPTY_TREE = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
export function rangeFor(mode, s) {
  const head = s.pr ? s.headOid : s.localHead;
  if (!head) return { empty: "No commits yet" };
  if (mode === "since") {
    if (!s.lastLook) return { from: s.mergeBase, to: head, note: "First look: this is the whole change" };
    if (s.lastLook === head) return { empty: "Nothing new since your last look" };
    if (!s.lastLookKnown) return { from: s.mergeBase, to: head, note: "Your last look is gone from the history (a force-push?): this is the whole change" };
    return { from: s.lastLook, to: head };
  }
  if (mode === "commits") {
    const c = s.commits?.[s.commitIndex ?? 0];
    if (!c) return { empty: "No commits yet" };
    return { from: c.parent || EMPTY_TREE, to: c.sha };
  }
  if (s.mergeBase === head) return { empty: s.pr ? "This PR has no commits" : "No commits on this branch yet" };
  return { from: s.mergeBase, to: head };
}

// `git log --format=%H%x00%P%x00%s` oldest first: { sha, parent, subject }.
export function parseLog(stdout) {
  return (stdout ?? "").split("\n").filter(Boolean).map((line) => {
    const [sha, parents, ...rest] = line.split("\0");
    return { sha, parent: (parents ?? "").split(" ")[0] || null, subject: rest.join(" ") };
  }).filter((c) => /^[0-9a-f]{40}$/.test(c.sha));
}

export const lastLookKey = (repo, branch) => `astrolabe-diff.look:${repo}:${branch}`;
