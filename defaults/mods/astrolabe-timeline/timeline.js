// FORK(session-timeline): the Timeline pane's rules. Pure: no herdr import, so bun tests them
// without a host.

// The terminal label a Claude Code status line sets to its transcript's path:
//   hc label "$HC_TERMINAL_ID" transcript_path="$(jq -r .transcript_path)"
// Any process can set a label; the native list checks the path's shape before reading it.
export const LABEL = "transcript_path";

// The agent's terminal entry, by its address.
export const terminalOf = (terminals, address) => (address ? terminals.find((t) => t.address === address) ?? null : null);

// The transcript path the terminal's label names, trimmed, or "".
export function transcriptOf(terminal) {
  const v = terminal?.labels?.[LABEL];
  return typeof v === "string" ? v.trim() : "";
}

// The pane's heading: the agent's pane name, else its tab's name unless that is only its number,
// else its title, else its address.
export function agentName(agent, address) {
  if (!agent) return address || "No agent";
  const tab = agent.tab_name && !/^\d+$/.test(agent.tab_name) ? agent.tab_name : null;
  return agent.pane_name || tab || agent.title || agent.program?.name || agent.address || address;
}

// Why the list can't show, or null when it can.
export function blocker({ agent, on, path }) {
  if (!agent) return { title: "No agent in this tab", body: "Open the Timeline from a tab that has a Claude agent." };
  if (on) return { title: "Only on this Mac", body: "The Timeline reads transcripts on this Mac; this agent runs on another machine." };
  if (!path) {
    return {
      title: "No transcript for this agent yet",
      body: `Your Claude Code status line sets it. Add: hc label "$HC_TERMINAL_ID" ${LABEL}="$(jq -r .transcript_path)"`,
    };
  }
  return null;
}

// Minutes to add to UTC for this machine's clock now.
export const utcOffsetMinutes = (date = new Date()) => -date.getTimezoneOffset();

// ---- Recap: a model's summary of the session, run on demand and saved per session ----------

// The recap command, from `<app home>/astrolabe/timeline.json` `{"recap": [argv...]}`, else this.
// `{transcript}` and `{session}` in an argument become the transcript path and session id.
// It resumes a copy of the session (Claude Code's `--fork-session`) that is never saved
// (`--no-session-persistence`), so the session itself gets no new turn, and with no tools and
// no configured MCP servers, so the copy can only answer: it can't carry on the session's work.
export const RECAP_PROMPT =
  "Recap this session for the person who ran it. First line: one plain sentence on where it stands. " +
  "Then at most four bullets, each \"Label: detail\": side quests, detours, findings, what is left. No preamble.";
export const RECAP_DEFAULT = [
  "claude", "-p", "--resume", "{transcript}", "--fork-session", "--no-session-persistence",
  "--tools", "", "--strict-mcp-config", "--disallowedTools", "mcp__*", "--", RECAP_PROMPT,
];
const MAX_ARGS = 32;
const MAX_ARG = 8192;

// The session id: the transcript file's stem (a UUID), or null. The native list's shape
// (`transcript_from_label`): an absolute `.../projects/<folder>/<uuid>.jsonl` with no `..`, so the
// path can't read as a command-line option where the recap command puts it. Either separator
// counts, as on Windows; elsewhere a `\` path passes here and the list shows its note instead.
export function sessionOf(path) {
  if (typeof path !== "string" || !/^(\/|[A-Za-z]:[\\/])/.test(path)) return null;
  const parts = path.split(/[\\/]/);
  if (parts.includes("..") || parts.length < 4 || parts.at(-3) !== "projects" || !parts.at(-2)) return null;
  const m = /^([0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12})\.jsonl$/.exec(parts.at(-1));
  return m ? m[1] : null;
}

// Where a session's recap lives: the card's record (.json) and the model's whole answer (.md).
export const recapFiles = (home, session) => ({
  record: `${home}/astrolabe/recaps/${session}.json`,
  full: `${home}/astrolabe/recaps/${session}.md`,
});
export const configPath = (home) => `${home}/astrolabe/timeline.json`;

// timeline.json's text (null: no file) → { argv } or { error }.
export function parseConfig(text) {
  if (text == null) return { argv: RECAP_DEFAULT };
  let doc;
  try { doc = JSON.parse(text); } catch { return { error: "timeline.json isn't JSON." }; }
  const argv = doc?.recap;
  if (argv === undefined) return { argv: RECAP_DEFAULT };
  const ok = Array.isArray(argv) && argv.length > 0 && argv.length <= MAX_ARGS
    && argv.every((a) => typeof a === "string" && a.length <= MAX_ARG) && argv[0].trim() !== "";
  return ok ? { argv } : { error: `timeline.json "recap" must be a command: a list of 1 to ${MAX_ARGS} strings.` };
}

// The command with `{transcript}` and `{session}` filled in.
export const fillArgv = (argv, { transcript, session }) =>
  argv.map((a) => a.replace(/\{(transcript|session)\}/g, (_, k) => (k === "transcript" ? transcript : session)));

// The answer as saved for the Doc pane, which loads a remote image as soon as it shows; the
// answer is model-written from the session. Escaping every `<` and every `![` leaves no image
// form at all (inline, reference, nested, HTML): they show as text or a plain link.
export const withoutImages = (text) => String(text ?? "").replaceAll("<", "&lt;").replaceAll("![", "!\\[");

// Markdown emphasis and code marks off, whitespace collapsed, cut to `max` characters.
function plain(s, max) {
  const t = s.replace(/\*\*|__|`/g, "").replace(/[\u0000-\u001f\u007f-\u009f\u200b-\u200f\u2028-\u202e\u2060-\u2069\ufeff]/g, " ").replace(/\s+/g, " ").trim();
  return [...t].length > max ? `${[...t].slice(0, max - 1).join("")}…` : t;
}

// The model's answer → { lead, items: [{ label, text }] } for the card, or null when it has no text.
// The lead is the first line that is not a heading or a bullet; items are the first four bullets,
// split at a short "Label:".
export function parseRecap(text) {
  if (typeof text !== "string") return null;
  let lead = "";
  const items = [];
  for (const raw of text.split(/\r?\n/)) {
    const line = raw.trim();
    if (!line || /^#{1,6}\s/.test(line) || /^(-{3,}|\*{3,})$/.test(line)) continue;
    const bullet = /^(?:[-*+]|\d{1,2}[.)])\s+(.*)$/.exec(line);
    if (bullet) {
      if (items.length >= 4) continue;
      const body = plain(bullet[1], 200);
      const m = /^([^:]{1,24}):\s+(.+)$/.exec(body);
      items.push(m ? { label: m[1], text: m[2] } : { label: "", text: body });
    } else if (!lead) {
      lead = plain(line, 200);
    }
  }
  if (!lead && items.length) {
    const first = items.shift();
    lead = first.label ? `${first.label}: ${first.text}` : first.text;
  }
  return lead ? { lead, items } : null;
}

// The saved record → { at, lead, items } or null, checked like any file a person can edit.
export function readRecord(text) {
  let doc;
  try { doc = JSON.parse(text); } catch { return null; }
  if (!Number.isFinite(doc?.at) || doc.at < 0 || typeof doc.lead !== "string" || !doc.lead || !Array.isArray(doc.items)) return null;
  const items = doc.items.slice(0, 4).filter((i) => typeof i?.label === "string" && typeof i?.text === "string")
    .map((i) => ({ label: plain(i.label, 24), text: plain(i.text, 200) }));
  return { at: doc.at, lead: plain(doc.lead, 200), items };
}
