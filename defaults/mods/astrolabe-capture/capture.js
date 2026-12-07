// FORK(astrolabe-capture): the Capture box's pure parts (Linear CAM-2387, design screen 5):
// where a thought goes, the exact text written there, and the checks on it. No herdr import,
// so scripts/fork/astrolabe-capture.test.ts runs each on plain fixtures.

// The four places a thought can go, in the order the box shows them. Inbox is the default.
export const DESTINATIONS = [
  { id: "inbox", label: "Inbox" },
  { id: "task", label: "Task" },
  { id: "note", label: "Vault note" },
  { id: "agent", label: "Hand to an agent" },
];

// One line of text drawn in the box: control, format and bidi characters dropped, cut to `n`.
export const clip = (v, n) => {
  if (typeof v !== "string") return "";
  return Array.from(v.replace(/[\p{Cc}\p{Cf}\u{2028}\u{2029}]+/gu, " ").trim()).slice(0, n).join("");
};

// The longest thought the box files, in characters.
export const MAX_CHARS = 4000;

// The typed thought as filed: line breaks kept (as \n), tabs kept, every other control, format
// and bidi character dropped, trailing space trimmed. Null when nothing is left.
export function thoughtOf(text) {
  if (typeof text !== "string") return null;
  const s = text
    .replace(/\r\n?/g, "\n")
    .replace(/[\u{2028}\u{2029}]/gu, "\n")
    .replace(/[\p{Cc}\p{Cf}]/gu, (c) => (c === "\n" || c === "\t" ? c : ""))
    .replace(/[ \t]+$/gm, "")
    .replace(/^\n+|\n+$/g, "");
  return s.trim() ? Array.from(s).slice(0, MAX_CHARS).join("") : null;
}

// The value Enter leaves in a textarea: the line break it just put at the cursor taken back out.
// `at`: the cursor, in UTF-16 units (a JS string index).
export function withoutEnter(value, at) {
  const s = String(value ?? "");
  return at > 0 && s[at - 1] === "\n" ? s.slice(0, at - 1) + s.slice(at) : s;
}

const pad = (n) => String(n).padStart(2, "0");
// "2026-12-07 14:05", local time.
export const stamp = (ms) => {
  const d = new Date(ms);
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
};

// The agent the person was in, as the box names it: its pane's name, its tab's, else its title.
export function agentLabel(a) {
  return clip(a?.pane_name, 40) || clip(a?.tab_name, 40) || clip(a?.title, 40) || clip(a?.program?.name, 40);
}

// The text appended to the inbox or the task list: one Markdown list item; a thought of several
// lines keeps them, indented under the item.
export function entryOf(dest, thought, from, at) {
  const [first, ...rest] = thought.split("\n");
  const tail = [from ? `from ${from}` : "", stamp(at)].filter(Boolean).join(", ");
  const head = `${dest === "task" ? "- [ ] " : "- "}${first} (${tail})`;
  return `${[head, ...rest.map((l) => (l ? `  ${l}` : ""))].join("\n")}\n`;
}

// A vault note: its file name ("2026-12-07 1405 asks panel should group.md") and its text.
export function noteOf(thought, from, at) {
  const words = clip(thought.split("\n")[0], 200).replace(/[\\/:*?"<>|#^[\]]+/g, " ").replace(/\s+/g, " ").trim();
  const short = Array.from(words).slice(0, 48).join("").trim().replace(/[. ]+$/, "") || "capture";
  const d = new Date(at);
  const name = `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}${pad(d.getMinutes())} ${short}.md`;
  const text = `---\ncaptured: ${stamp(at)}\n${from ? `from: ${JSON.stringify(from)}\n` : ""}---\n\n${thought}\n`;
  return { name, text };
}

// <app home>/astrolabe/capture.json: where each kind goes on this Mac. Every key is optional;
// a value is an absolute path or one starting with "~/". → {inbox, tasks, notes, problem}
// (problem: why the file was not used, or null).
export function settingsOf(text, appHome) {
  const base = `${String(appHome).replace(/[\\/]+$/, "")}/astrolabe`;
  const defaults = { inbox: `${base}/inbox.md`, tasks: `${base}/tasks.md`, notes: `${base}/notes`, problem: null };
  const out = { ...defaults };
  if (text == null) return out;
  let v;
  try { v = JSON.parse(text); } catch { return { ...defaults, problem: "capture.json is not valid JSON; using the defaults" }; }
  if (!v || typeof v !== "object" || Array.isArray(v)) return { ...defaults, problem: "capture.json is not an object; using the defaults" };
  for (const key of Object.keys(v)) {
    if (key === "$schema") continue;
    if (!["inbox", "tasks", "notes"].includes(key)) return { ...defaults, problem: `capture.json: unknown key "${clip(key, 40)}"; using the defaults` };
    const p = v[key];
    if (typeof p !== "string" || !/^(\/|~\/)/.test(p) || /[\p{Cc}]/u.test(p) || p.split("/").includes("..") || p.length > 400) {
      return { ...defaults, problem: `capture.json: "${key}" must be an absolute path or start with ~/; using the defaults` };
    }
    // Only Markdown files, and no hidden file or folder (a shell's startup file, say).
    if ((key !== "notes" && !p.endsWith(".md")) || p.split("/").slice(1).some((part) => part.startsWith("."))) {
      return { ...defaults, problem: `capture.json: "${key}" must be a .md file outside hidden folders; using the defaults` };
    }
    out[key] = p.replace(/\/+$/, "");
    if (out[key] === "" || out[key] === "~") return { ...defaults, problem: `capture.json: "${key}" names no folder; using the defaults` };
  }
  return out;
}

export const expandHome = (p, home) => (p.startsWith("~/") ? `${String(home).replace(/\/+$/, "")}/${p.slice(2)}` : p);

// Shell scripts that write a thought outside the app home. Paths and text reach them only as
// positional parameters, never as script text.
// APPEND "$1" text to "$2" file, making its folder: never through a link, and on a line of its own
// when the file doesn't end in one. NEW writes "$1" to the new file "$2" in folder "$3".
export const APPEND = 'mkdir -p -- "$(dirname -- "$2")" && if [ -L "$2" ]; then echo "it is a link" >&2; exit 1; fi && { [ ! -s "$2" ] || [ -z "$(tail -c 1 -- "$2")" ] || printf "\\n" >> "$2"; } && printf "%s" "$1" >> "$2"';
export const NEW = 'mkdir -p -- "$3" && set -C && printf "%s" "$1" > "$3/$2"';

// "Hand to an agent" starts a new agent; it never types into a running one, whose Enter could
// answer a permission prompt. The box shows the project, harness and mode first (`targetOf`);
// the thought waits in shared HANDOFF_KEY for the astrolabe-projects background copy, which
// starts that project only when its grant is unchanged and it covers the agent's folder.
export const HANDOFF_KEY = "astrolabe.capture.handoff";
// Each harness and its modes in words, as the palette shows them (frame/palette/fork.js `PROJECT_WORDS`).
const WORDS = {
  claude: { label: "Claude Code", modes: { manual: "asks first", plan: "plan only", acceptEdits: "accepts edits" } },
  codex: { label: "Codex", modes: { "read-only": "read-only", "workspace-write": "writes as Codex config allows" } },
  pi: { label: "Pi", modes: {}, unrestricted: "no permission control" },
};

// astrolabe-projects `grant`, byte for byte: what the start re-checks. Any mod can write the
// published list, so the box recomputes it from the fields it shows and skips a record whose
// grant doesn't match them, as the palette does.
export const grantOf = (p) => thoughtCheck(JSON.stringify([p?.harness ?? null, p?.model ?? null, p?.mode ?? null, p?.folder ?? null, p?.machine ?? null]));

// The project "Hand to an agent" would start, from astrolabe-projects' published list (shared
// "astrolabe.projects"): the startable local project whose folder holds `cwd`, the deepest when
// folders nest. → {name, grant, harness, mode, model, words} or null. The start checks it again against its own parse
// of projects.json, the grant included, and refuses when the folder is not that project's.
export function targetOf(data, cwd, home) {
  if (typeof cwd !== "string" || !cwd.startsWith("/")) return null;
  const h = String(home ?? "").replace(/\/+$/, "");
  let best = null;
  for (const p of Array.isArray(data?.projects) ? data.projects : []) {
    if (p?.startable !== true || p.machine != null || typeof p.name !== "string" || !/^[A-Za-z0-9._ -]{1,40}$/.test(p.name)) continue;
    const w = typeof p.harness === "string" && Object.hasOwn(WORDS, p.harness) ? WORDS[p.harness] : null;
    if (p.model != null && (typeof p.model !== "string" || !/^[A-Za-z0-9][A-Za-z0-9._:/\[\]-]{0,79}$/.test(p.model))) continue;
    if (!w || typeof p.folder !== "string" || typeof p.grant !== "string" || grantOf(p) !== p.grant) continue;
    const mode = p.harness === "pi" ? (p.mode == null ? w.unrestricted : null) : typeof p.mode === "string" && Object.hasOwn(w.modes, p.mode) ? w.modes[p.mode] : null;
    if (!mode) continue;
    const f = (p.folder === "~" || p.folder.startsWith("~/") ? h + p.folder.slice(1) : p.folder).replace(/\/+$/, "") || "/";
    if (f === "/" || f === h || !(cwd === f || cwd.startsWith(`${f}/`))) continue;
    if (best && best.folder.length >= f.length) continue;
    // The whole model is shown: the start compares it exactly, so nothing past a cut can differ.
    const model = p.model ? `, ${p.model}` : "";
    best = { name: p.name, grant: p.grant, harness: p.harness, mode: p.mode ?? null, model: p.model ?? null, folder: f, words: `${w.label} (${mode}${model}) in ${p.name}` };
  }
  if (!best) return null;
  const { folder: _f, ...shown } = best;
  return shown;
}

// FNV-1a, 32 bits, as 8 hex digits: astrolabe-projects `thoughtCheck`, byte for byte.
export function thoughtCheck(thought) {
  const s = String(thought ?? "");
  let h = 0x811c9dc5;
  for (let i = 0; i < s.length; i++) {
    h ^= s.charCodeAt(i);
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return h.toString(16).padStart(8, "0");
}
