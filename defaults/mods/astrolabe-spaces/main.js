// FORK(astrolabe): Astrolabe's spaces file (Linear CAM-2352).
//
// Reads <appHome>/astrolabe/spaces.json (Cameron's project spaces: name, folder, default
// model, permission mode, order), checks it against spaces.schema.json's rules, and
// publishes the result as shared "astrolabe.spaces" for the top bar and any other mod:
//
//   { ok: true,  path, spaces: [{ name, folder, path, model, permissionMode, order }] }
//   { ok: false, path, spaces: [], error: "one sentence naming the problem" }
//
// `folder` is as written; `path` is it with ~ expanded. Spaces come sorted by `order`, then
// file order. A missing or bad file publishes ok: false and posts one toast per distinct
// problem, never a crash. The first time the file is missing, this copies the shipped
// spaces.sample.json there (factory, forgectl, herdr-app, astrolabe, the-estate); after that a
// missing file is reported, not re-seeded, so deleting it on purpose sticks.
//
// Only the background copy (src/window/fork_mods.rs BACKGROUND) reads, seeds, publishes and
// takes astrolabe-spaces.reload. A copy a layout names only draws the shared result.

import { View, div } from "gpui-kit";
import { v_flex } from "gpui-base";
import { appHome, checking, home, nextCommand, notify, props, readTextFile, setShared, shared, theme, watchFolder, writeTextFile } from "herdr";

const SHARED_KEY = "astrolabe.spaces";
const SEEDED_KEY = "astrolabe.spaces.seeded";
const MODES = ["default", "acceptEdits", "plan", "bypassPermissions"];
const DEFAULT_MODEL = "opus";
const DEFAULT_MODE = "default";
const MAX_SPACES = 50;
const MAX_NAME = 40;
// A missing astrolabe/ folder rejects the watch: try again, backing off to the second.
const WATCH_RETRY_MS = [5000, 60000];
// The first read waits this long after load, as outside-agents' does. The read and the seed
// write run on real threads, which the window tests' scheduler refuses before this.
const START = 2000;

function expandHome(folder, homeDir) {
  const base = String(homeDir ?? "").replace(/\/+$/, "");
  if (folder === "~") return base || "/";
  if (folder.startsWith("~/")) return `${base}/${folder.slice(2)}`;
  return folder;
}

function absoluteFolder(folder) {
  return folder.startsWith("/") || folder === "~" || folder.startsWith("~/") || /^[A-Za-z]:[\\/]/.test(folder);
}

// The file's text → { ok, spaces, error }. Pure: no host calls, so the tests load it alone.
function parseSpaces(text, homeDir) {
  const fail = (error) => ({ ok: false, spaces: [], error });
  if (text == null) return fail("missing");
  let doc;
  try {
    doc = JSON.parse(text);
  } catch (e) {
    return fail(`it isn't valid JSON (${String(e?.message ?? e).split("\n")[0]})`);
  }
  if (!doc || typeof doc !== "object" || Array.isArray(doc)) return fail("it must be a JSON object with \"version\" and \"spaces\"");
  if (doc.version !== 1) return fail(`"version" must be 1${"version" in doc ? `, not ${JSON.stringify(doc.version)}` : ""}`);
  if (!Array.isArray(doc.spaces)) return fail("\"spaces\" must be a list");
  if (doc.spaces.length > MAX_SPACES) return fail(`"spaces" has ${doc.spaces.length} entries; the most is ${MAX_SPACES}`);
  const seen = new Set();
  const out = [];
  for (const [i, s] of doc.spaces.entries()) {
    const at = `spaces[${i}]`;
    if (!s || typeof s !== "object" || Array.isArray(s)) return fail(`${at} must be an object`);
    const name = typeof s.name === "string" ? s.name.trim() : "";
    if (!name) return fail(`${at} needs a "name"`);
    if (name.length > MAX_NAME) return fail(`${at}.name is longer than ${MAX_NAME} characters`);
    const key = name.toLowerCase();
    if (seen.has(key)) return fail(`two spaces are named "${name}"`);
    seen.add(key);
    const folder = typeof s.folder === "string" ? s.folder.trim() : "";
    if (!folder) return fail(`space "${name}" needs a "folder"`);
    if (!absoluteFolder(folder)) return fail(`space "${name}": "folder" must start with / or ~/`);
    if ("model" in s && (typeof s.model !== "string" || !s.model.trim())) return fail(`space "${name}": "model" must be a non-empty string`);
    if ("permissionMode" in s && !MODES.includes(s.permissionMode)) {
      return fail(`space "${name}": "permissionMode" must be one of ${MODES.join(", ")}`);
    }
    if ("order" in s && !Number.isInteger(s.order)) return fail(`space "${name}": "order" must be a whole number`);
    out.push({
      name,
      folder,
      path: expandHome(folder, homeDir),
      model: "model" in s ? s.model.trim() : DEFAULT_MODEL,
      permissionMode: s.permissionMode ?? DEFAULT_MODE,
      order: "order" in s ? s.order : null,
      index: i,
    });
  }
  out.sort((a, b) => {
    if (a.order !== null && b.order !== null && a.order !== b.order) return a.order - b.order;
    if (a.order !== null && b.order === null) return -1;
    if (a.order === null && b.order !== null) return 1;
    return a.index - b.index;
  });
  return { ok: true, spaces: out.map(({ index, ...rest }) => rest), error: null };
}

// The one sentence a person reads, for a result that isn't ok.
function problemText(result, path) {
  if (result.error === "missing") return `No spaces file at ${path}. Copy mods/astrolabe-spaces/spaces.sample.json there, then run "Astrolabe: Reload spaces file".`;
  return `${path} can't be used: ${result.error}.`;
}

function readSeeded() {
  try {
    return localStorage.getItem(SEEDED_KEY) === "1";
  } catch {
    return false;
  }
}

function markSeeded() {
  try {
    localStorage.setItem(SEEDED_KEY, "1");
  } catch {
    // No storage: the worst case is one more seed attempt, which never overwrites a file.
  }
}

export default class AstrolabeSpaces extends View {
  init(_props, cx) {
    this.background = props()?.background === true;
    this.dir = `${appHome()}/astrolabe`;
    this.path = `${this.dir}/spaces.json`;
    this.sample = `${appHome()}/mods/astrolabe-spaces/spaces.sample.json`;
    this.published = undefined; // the JSON last published
    this.warned = null; // the problem last toasted, so each one shows once
    this.reads = 0; // load() calls started, so an older read never publishes over a newer one

    if (checking() || !this.background) return;

    cx.spawn(async () => {
      for (;;) {
        const command = String((await nextCommand()) ?? "").split(":")[0];
        if (command === "reload") {
          this.warned = null; // an explicit reload shows a still-bad file's problem again
          await this.load();
        }
      }
    });

    cx.spawn(async (cx) => {
      await new Promise((done) => cx.timer.after(START, done));
      await this.load();
      let retry = WATCH_RETRY_MS[0];
      for (;;) {
        let changed;
        try {
          changed = await watchFolder(this.dir);
        } catch {
          await new Promise((done) => cx.timer.after(retry, done));
          retry = Math.min(retry * 2, WATCH_RETRY_MS[1]);
          await this.load();
          continue;
        }
        if (!Array.isArray(changed)) break;
        retry = WATCH_RETRY_MS[0];
        await this.load();
      }
    });
  }

  async read() {
    try {
      return await readTextFile(this.path);
    } catch {
      return null;
    }
  }

  // Copies the sample in, once ever. Never overwrites: writeTextFile with null only creates.
  async seed() {
    if (readSeeded()) return false;
    markSeeded();
    try {
      const sample = await readTextFile(this.sample);
      if (sample == null) return false;
      await writeTextFile(this.path, sample, null);
      return true;
    } catch {
      return false;
    }
  }

  async load() {
    const read = ++this.reads;
    let text = await this.read();
    if (text == null && (await this.seed())) text = await this.read();
    if (read !== this.reads) return;
    const result = parseSpaces(text, home());
    const value = result.ok
      ? { ok: true, path: this.path, spaces: result.spaces }
      : { ok: false, path: this.path, spaces: [], error: problemText(result, this.path) };
    const json = JSON.stringify(value);
    if (json !== this.published) {
      this.published = json;
      setShared(SHARED_KEY, value);
    }
    if (value.ok) {
      this.warned = null;
    } else if (value.error !== this.warned) {
      this.warned = value.error;
      notify({ title: "Astrolabe spaces", body: value.error, level: "warning" });
    }
  }

  render() {
    const t = theme();
    const value = shared(SHARED_KEY);
    if (!value) return div();
    if (!value.ok) return v_flex().size_full().p(10).text_size(12).text_color(t.blocked).child(value.error);
    return v_flex()
      .size_full()
      .p(10)
      .gap(4)
      .text_size(12)
      .children(value.spaces.map((s) => div().text_color(t.foreground).child(`${s.name} · ${s.folder}`)));
  }
}
