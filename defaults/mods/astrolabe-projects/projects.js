// FORK(astrolabe-projects): the projects file's rules, with no herdr import so
// bun tests import it directly (Linear CAM-2352).
//
// <app home>/astrolabe/projects.json lists projects in display order:
//
//   {"defaults": {"harness": "claude", "model": "opus", "mode": "manual"},
//    "projects": [{"name": "app", "folder": "~/Projects/app"}]}
//
// `mode` is a grant: it reaches a harness's command line, so only the modes in
// ALLOW pass, and startArgv checks them again itself. Everything here is pure.

export const LIMITS = { bytes: 65536, projects: 50, name: 40, model: 80, machine: 64, folder: 1024 };

// Per harness: its label, its allowed modes with how each is shown, the mode an
// absent one means, and spellings the file may use for an allowed mode.
export const HARNESSES = {
  claude: {
    label: "Claude Code",
    modes: { manual: "asks first", plan: "plan only", acceptEdits: "accepts edits" },
    fallback: "manual",
    aliases: { default: "manual" },
  },
  codex: {
    label: "Codex",
    // Codex's own config (~/.codex, a trusted folder's .codex/config.toml) can
    // widen workspace-write (writable roots, network), so the label says so.
    modes: { "read-only": "read-only", "workspace-write": "writes as Codex config allows" },
    fallback: "read-only",
    aliases: {},
  },
  // Pi has no permission or sandbox flag: it runs at its own config, so the
  // file may give it no mode, and it is shown as having no permission control.
  pi: { label: "Pi", modes: {}, fallback: null, aliases: {}, unrestricted: "no permission control" },
};

// The allowed modes per harness, as the file may write them (aliases included).
export const ALLOW = Object.fromEntries(
  Object.entries(HARNESSES).map(([h, v]) => [h, [...Object.keys(v.modes), ...Object.keys(v.aliases)]]),
);

const TOP_KEYS = ["$schema", "defaults", "projects"];
const DEFAULT_KEYS = ["harness", "model", "mode"];
const PROJECT_KEYS = ["name", "folder", "machine", "harness", "model", "mode"];
const NAME = /^[A-Za-z0-9._ -]+$/;
const MODEL = /^[A-Za-z0-9][A-Za-z0-9._:/\[\]-]{0,79}$/;
const MACHINE = /^[A-Za-z0-9._-]{1,64}$/;
// Control, format, bidi and invisible characters (the set outside-agents drops).
const INVISIBLE = /[\u{0}-\u{1f}\u{7f}-\u{9f}\u{ad}\u{34f}\u{61c}\u{115f}\u{1160}\u{180e}\u{200b}-\u{200f}\u{2028}-\u{202e}\u{2060}-\u{2064}\u{2066}-\u{206f}\u{3164}\u{feff}\u{ffa0}\u{fff9}-\u{fffb}\u{e0000}-\u{e007f}]/u;

const own = (o, k) => Object.prototype.hasOwnProperty.call(o, k);
const isObject = (v) => v !== null && typeof v === "object" && !Array.isArray(v);
const quoted = (v) => JSON.stringify(String(v)).slice(0, 60);

// UTF-8 bytes in `text`, counting no further than `max + 1`.
export function bytes(text, max) {
  let n = 0;
  for (const c of text) {
    const cp = c.codePointAt(0);
    n += cp < 0x80 ? 1 : cp < 0x800 ? 2 : cp < 0x10000 ? 3 : 4;
    if (n > max) return n;
  }
  return n;
}

// Line and column (from 1) of a JSON error, when the engine's message names a
// position or a line and column; else null.
function where(text, message) {
  const lc = /line (\d+)[^\d]+column (\d+)/i.exec(message);
  if (lc) return { line: Number(lc[1]), column: Number(lc[2]) };
  const at = /(?:position|offset|at character) (\d+)/i.exec(message);
  if (!at) return null;
  const before = text.slice(0, Number(at[1])).split("\n");
  return { line: before.length, column: before.at(-1).length + 1 };
}

// The mode `raw` names for `harness`, normalized ("default" → "manual"), or
// undefined when the harness does not allow it.
function allowedMode(harness, raw) {
  const h = HARNESSES[harness];
  if (!h || typeof raw !== "string") return undefined;
  if (own(h.modes, raw)) return raw;
  if (own(h.aliases, raw)) return h.aliases[raw];
  return undefined;
}

// Why a folder is refused, or null. A folder on another machine must be absolute:
// this computer's home says nothing about that machine's.
function folderFault(folder, machine) {
  if (typeof folder !== "string" || !folder) return "folder is missing";
  if (folder.length > LIMITS.folder) return `folder is over ${LIMITS.folder} characters`;
  if (INVISIBLE.test(folder)) return "folder has control or invisible characters";
  if (machine != null && !folder.startsWith("/")) return "a folder on another machine must start with /";
  if (!folder.startsWith("/") && !folder.startsWith("~/")) return "folder must start with / or ~/";
  return null;
}

function nameFault(name) {
  if (typeof name !== "string" || !name) return "name is missing";
  if (Array.from(name).length > LIMITS.name) return `name is over ${LIMITS.name} characters`;
  if (!NAME.test(name) || name.trim() !== name) return "name may hold only letters, digits, spaces, . _ and - (no space at either end)";
  return null;
}

// Checks one of `defaults`' values; returns {value, fault}.
function checkDefault(key, value) {
  if (value === undefined) return { value: undefined, fault: null };
  if (key === "harness") return own(HARNESSES, value) ? { value, fault: null } : { value: undefined, fault: `defaults: harness ${quoted(value)} is not one of ${Object.keys(HARNESSES).join(", ")}` };
  if (key === "model") return typeof value === "string" && MODEL.test(value) ? { value, fault: null } : { value: undefined, fault: `defaults: model ${quoted(value)} is not a model name` };
  // A default mode must be allowed for some harness; a project whose harness
  // does not take it uses that harness's own fallback.
  const ok = typeof value === "string" && Object.keys(HARNESSES).some((h) => allowedMode(h, value) !== undefined);
  return ok ? { value, fault: null } : { value: undefined, fault: `defaults: mode ${quoted(value)} is not allowed for any harness` };
}

const badFile = (reason, at = null) => ({ bad: { reason, ...(at ?? {}) }, projects: null, defaults: null, raw: null });

// Parses the file's text. A bad file: {bad: {reason, line?, column?}}. A good
// one: {bad: null, raw, defaults, projects}, each project with its position (from
// 1), openable, startable and the reason it isn't.
export function parse(text) {
  if (typeof text !== "string") return badFile("the file is missing");
  const size = bytes(text, LIMITS.bytes);
  if (size > LIMITS.bytes) return badFile(`the file is over ${LIMITS.bytes / 1024} KiB`);
  let raw;
  try {
    raw = JSON.parse(text);
  } catch (e) {
    const message = String(e?.message ?? e);
    return badFile(`not valid JSON (${message.slice(0, 120)})`, where(text, message));
  }
  if (!isObject(raw)) return badFile("the file must hold one JSON object");
  for (const k of Object.keys(raw)) if (!TOP_KEYS.includes(k)) return badFile(`unknown key ${quoted(k)}; allowed: ${TOP_KEYS.join(", ")}`);
  if (!Array.isArray(raw.projects)) return badFile(`"projects" must be a list`);
  if (raw.projects.length > LIMITS.projects) return badFile(`the file lists ${raw.projects.length} projects; the limit is ${LIMITS.projects}`);
  const d = raw.defaults ?? {};
  if (!isObject(d)) return badFile(`"defaults" must be an object`);
  for (const k of Object.keys(d)) if (!DEFAULT_KEYS.includes(k)) return badFile(`defaults: unknown key ${quoted(k)}; allowed: ${DEFAULT_KEYS.join(", ")}`);
  const defaults = {};
  const defaultFaults = {};
  for (const k of DEFAULT_KEYS) {
    const { value, fault } = checkDefault(k, d[k]);
    defaults[k] = value;
    if (fault) defaultFaults[k] = fault;
  }
  const seen = new Map();
  const projects = raw.projects.map((p, i) => project(p, i + 1, defaults, defaultFaults, seen));
  return { bad: null, raw, defaults, projects };
}

// One entry of `projects`, checked.
function project(p, position, defaults, defaultFaults, seen) {
  const out = { position, name: null, folder: null, machine: null, harness: null, model: null, mode: null, openable: false, startable: false, reason: null };
  const refuse = (reason) => ({ ...out, reason });
  if (!isObject(p)) return refuse("not an object");
  for (const k of Object.keys(p)) if (!PROJECT_KEYS.includes(k)) return refuse(`unknown key ${quoted(k)}. Allowed: ${PROJECT_KEYS.join(", ")}`);
  const nf = nameFault(p.name);
  if (nf) return refuse(nf);
  out.name = p.name;
  const lower = p.name.toLowerCase();
  if (seen.has(lower)) return refuse(`name already used by project ${seen.get(lower)}; names must differ ignoring case`);
  seen.set(lower, position);
  if (p.machine !== undefined && (typeof p.machine !== "string" || !MACHINE.test(p.machine))) return refuse("machine may hold only letters, digits, . _ and - (1 to 64)");
  out.machine = p.machine ?? null;
  const ff = folderFault(p.folder, out.machine);
  if (ff) return refuse(ff);
  out.folder = p.folder;
  out.openable = true;

  // What a start would run; a fault here leaves the project openable.
  const noStart = (reason) => ({ ...out, reason });
  if (p.harness === undefined && defaultFaults.harness) return noStart(defaultFaults.harness);
  const harness = p.harness ?? defaults.harness ?? "claude";
  if (!own(HARNESSES, harness)) return noStart(`harness ${quoted(harness)} is not one of ${Object.keys(HARNESSES).join(", ")}`);
  out.harness = harness;
  if (p.model === undefined && defaultFaults.model) return noStart(defaultFaults.model);
  const model = p.model ?? defaults.model ?? null;
  if (model !== null && (typeof model !== "string" || !MODEL.test(model))) return noStart(`model ${quoted(model)} is not a model name`);
  out.model = model;
  const h = HARNESSES[harness];
  if (p.mode !== undefined) {
    if (!h.fallback) return noStart(`${harness} takes no mode (it has no permission control)`);
    const m = allowedMode(harness, p.mode);
    if (m === undefined) return noStart(`mode ${quoted(p.mode)} is not allowed for ${harness} (allowed: ${ALLOW[harness].join(", ")})`);
    out.mode = m;
  } else if (defaultFaults.mode) {
    return noStart(defaultFaults.mode);
  } else {
    out.mode = h.fallback ? (allowedMode(harness, defaults.mode) ?? h.fallback) : null;
  }
  if (out.machine !== null) return noStart("starts on another machine are not supported yet");
  return { ...out, startable: true };
}

// How a project's mode is shown ("asks first", "no permission control").
export function modeShown(p) {
  const h = HARNESSES[p?.harness];
  if (!h) return null;
  return h.fallback ? h.modes[p.mode] ?? null : h.unrestricted;
}

// The argv a start sends. Checks its own input against ALLOW and throws on
// anything outside it, whoever called it. `command` first: a shell function or
// alias of the same name (the login shell runs the argv) never runs instead.
export function startArgv(p) {
  const harness = p?.harness;
  if (!own(HARNESSES, harness)) throw new Error(`harness ${quoted(harness)} is not allowed`);
  const h = HARNESSES[harness];
  const model = p.model ?? null;
  if (model !== null && (typeof model !== "string" || !MODEL.test(model))) throw new Error(`model ${quoted(model)} is not a model name`);
  const m = model === null ? [] : ["--model", model];
  if (harness === "pi") {
    if (p.mode != null) throw new Error("pi takes no mode");
    return ["command", "pi", ...m];
  }
  if (typeof p.mode !== "string" || !own(h.modes, p.mode)) throw new Error(`mode ${quoted(p.mode)} is not allowed for ${harness}`);
  if (harness === "claude") return ["command", "claude", ...m, "--permission-mode", p.mode];
  return ["command", "codex", "--no-daemon", ...m, "--sandbox", p.mode, "--ask-for-approval", "on-request"];
}

// `folder` with ~ expanded against `homeDir` and trailing slashes dropped.
export function expandHome(folder, homeDir) {
  let f = String(folder ?? "");
  if (f === "~" || f.startsWith("~/")) f = homeDir.replace(/\/+$/, "") + f.slice(1);
  return f.replace(/\/+$/, "") || "/";
}

// `folder` with the home written as ~ (as "Other…" stores it).
export function tildeHome(folder, homeDir) {
  const h = homeDir.replace(/\/+$/, "");
  const f = String(folder).replace(/\/+$/, "") || "/";
  if (h && (f === h || f.startsWith(`${h}/`))) return `~${f.slice(h.length)}` || "~";
  return f;
}

// The file in its canonical form: two-space indent, one project per line, keys
// and entries in their original order.
export function canonical(raw) {
  const lines = Object.keys(raw).map((k) => {
    if (k !== "projects" || !Array.isArray(raw.projects)) return `  ${JSON.stringify(k)}: ${JSON.stringify(raw[k])}`;
    if (!raw.projects.length) return `  "projects": []`;
    return `  "projects": [\n${raw.projects.map((p) => `    ${JSON.stringify(p)}`).join(",\n")}\n  ]`;
  });
  return `{\n${lines.join(",\n")}\n}\n`;
}

// A name for a new project from its folder's last part, cut to the name rules,
// else "project"; " 2", " 3"... when taken (ignoring case).
export function nameFor(folder, taken) {
  const last = String(folder).replace(/\/+$/, "").split("/").pop() ?? "";
  let base = Array.from(last.replace(/[^A-Za-z0-9._ -]+/g, "").trim()).slice(0, LIMITS.name - 4).join("").trim();
  if (!base) base = "project";
  const used = new Set(taken.map((t) => String(t).toLowerCase()));
  if (!used.has(base.toLowerCase())) return base;
  for (let n = 2; ; n++) if (!used.has(`${base} ${n}`.toLowerCase())) return `${base} ${n}`;
}

// "Other…": the file's new text with `folder` added last, or {error}. `text` is
// the file now, or null when it is missing: then the new file holds only the
// new project (shared state, which any mod can write, never reaches the file).
// The raw object is edited, so every entry and key the person wrote stays,
// refused ones included. The result must parse with the new project accepted.
export function append(text, folder, homeDir) {
  let raw;
  if (text == null) {
    raw = { $schema: "./projects.schema.json", projects: [] };
  } else {
    const parsed = parse(text);
    if (parsed.bad) return { error: `Fix projects.json before adding a project: ${parsed.bad.reason}.` };
    raw = parsed.raw;
  }
  const taken = raw.projects.map((p) => (isObject(p) && typeof p.name === "string" ? p.name : null)).filter(Boolean);
  const name = nameFor(folder, taken);
  raw.projects.push({ name, folder: tildeHome(folder, homeDir) });
  const out = canonical(raw);
  const check = parse(out);
  if (check.bad) return { error: `Can't add ${name}: ${check.bad.reason}.` };
  const added = check.projects.at(-1);
  if (!added.openable) return { error: `Can't add ${name}: ${added.reason}.` };
  return { text: out, name };
}

// A short digest of everything a start grants (harness, model, mode, folder,
// machine): the palette's command carries it, and the start refuses when the
// file's project no longer has the same one. FNV-1a, 32 bits: it detects a
// change, it is not a secret (whoever can forge it can write the file).
export function grant(p) {
  const s = JSON.stringify([p?.harness ?? null, p?.model ?? null, p?.mode ?? null, p?.folder ?? null, p?.machine ?? null]);
  let h = 0x811c9dc5;
  for (let i = 0; i < s.length; i++) {
    h ^= s.charCodeAt(i);
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return h.toString(16).padStart(8, "0");
}

// Whether space `s` belongs to project `p`: same machine, made in the folder, or
// its first terminal is there now (`ps`: panes(), with tab and cwd).
export function belongs(s, p, ps, homeDir) {
  if (!p?.openable || (s.machine ?? null) !== (p.machine ?? null)) return false;
  const want = p.machine === null ? expandHome(p.folder, homeDir) : p.folder.replace(/\/+$/, "") || "/";
  const norm = (f) => (p.machine === null ? expandHome(f, homeDir) : String(f).replace(/\/+$/, "") || "/");
  if (s.folder && norm(s.folder) === want) return true;
  const tabs = new Set((s.tabs ?? []).map((t) => t.id));
  const cwd = ps.find((x) => tabs.has(x.tab) && x.cwd)?.cwd;
  return cwd != null && norm(cwd) === want;
}

// The space.move calls ({id, index} from 1, applied in order) that put the
// `wanted` ids in that order relative to each other, in the slots those ids
// hold in `order` now. No other space moves. [] when the order already holds.
export function orderMoves(order, wanted) {
  const set = new Set(wanted);
  const slots = order.map((id, i) => (set.has(id) ? i : -1)).filter((i) => i >= 0);
  const queue = wanted.filter((id) => order.includes(id));
  const target = [...order];
  slots.forEach((slot, k) => { target[slot] = queue[k]; });
  const now = [...order];
  const moves = [];
  for (let i = 0; i < target.length; i++) {
    if (now[i] === target[i]) continue;
    const from = now.indexOf(target[i]);
    moves.push({ id: target[i], index: i + 1 });
    now.splice(i, 0, now.splice(from, 1)[0]);
  }
  return moves;
}
