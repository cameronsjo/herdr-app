// FORK(astrolabe-diff): the Diff and PR pane (Linear CAM-2390). The tab row's Diff toggle opens it
// beside the agent; a PR row elsewhere opens it with props { pr, repo, folder, on }. It shows a PR (or,
// with none, the branch against its base) by file, reviews it whole, since the last look or one commit
// at a time, sends line notes to the agent that has the branch checked out, and merges.
// The diff drawing started from upstream's changes mod; its commit box is gone.
import { View, div } from "gpui-kit";
import { v_flex, h_flex, InputState, Input, Scrollbar, v_virtual_list } from "gpui-base";
import { agents, panes, focused, exec, hc, readTextFile, run, shared, setShared, theme, settings, window, props } from "herdr";
import { diffRows, parseNumstat, parsePr, PR_FIELDS, subtitle, title, mergeBlock, githubUrl, remoteRepo, ownerAgent, sendBlock, agentName, noteMessage, fixMessage, MODES, rangeFor, parseLog, lastLookKey } from "./review.js";

// Reads write nothing under .git (no index refresh or lock, no fsmonitor cookie). From changes.
const READ = ["--no-optional-locks", "-c", "core.fsmonitor=false", "-c", "diff.autoRefreshIndex=false"];
const SHA = /^[0-9a-f]{40}$/;
const LOOKS = "astrolabe-diff.looks";
const MAX_LINES = 3000, NOTE_H = 78, EDIT_H = 86;
const rowHeight = (size) => Math.ceil(size * 1.8), charWidth = (size) => size * 0.64;
const countLines = (text) => text ? text.split("\n").length - Number(text.endsWith("\n")) : 0;

function location() {
  const pin = props();
  if (typeof pin?.folder === "string" && pin.folder) return { cwd: pin.folder, on: pin.on ?? null };
  const f = focused(), pane = f?.pane ? panes().find((p) => p.pane === f.pane) : null;
  return { cwd: pane?.cwd || f?.cwd || null, on: null };
}

export default class Diff extends View {
  init(_props, cx) {
    this.mode = "whole"; this.files = []; this.rows = []; this.items = []; this.notes = []; this.nextNote = 1;
    this.commitIndex = 0; this.message = null; this.handle = cx.focus_handle();
    this.input = InputState.new({ placeholder: "A note for the agent. Enter saves, Esc cancels" });
    this.input.on("submit", (_e, cx) => this.saveNote(cx));
    this.input.on("focus", (_e, cx) => { this.typing = true; cx.notify(); });
    this.input.on("blur", (_e, cx) => { this.typing = false; cx.notify(); });
    this.load(cx, true);
    cx.timer.every(15000, (cx) => {
      if (window()?.active !== false && !this.loading && !this.busy && !this.editing) this.load(cx, false);
    });
  }

  git(args) { return exec("git", [...READ, ...args], { cwd: this.root, on: this.on }); }
  async ok(args) {
    const r = await this.git(args);
    if (r.code !== 0) throw new Error((r.stderr || r.stdout || `git ${args[0]} failed`).trim());
    return r.stdout;
  }
  gh(args) { return exec("gh", args, { cwd: this.root, on: this.on, timeout: 60000 }); }

  async fetchPr(number, branch) {
    if (!this.repo) return null;
    const r = await this.gh(["pr", "view", String(number ?? branch), "-R", this.repo, "--json", PR_FIELDS]).catch(() => null);
    if (!r || r.code !== 0) return null;
    try { return parsePr(r.stdout); } catch { return null; }
  }

  // Everything but the diff text: the repo, the PR, the base, the commits and the last look.
  load(cx, first) {
    if (this.loading) return;
    this.loading = true;
    cx.spawn(async (cx) => {
      try {
        const { cwd, on } = location();
        if (!cwd) { this.message = "No folder: open this pane beside a terminal"; return; }
        const top = await exec("git", ["rev-parse", "--show-toplevel"], { cwd, on });
        if (top.code !== 0) { this.message = "Not a git repository"; this.files = []; this.setLines([]); return; }
        this.root = top.stdout.trim(); this.on = on;
        this.branch = (await this.git(["branch", "--show-current"])).stdout.trim() || null;
        const head = (await this.git(["rev-parse", "--verify", "HEAD"])).stdout.trim();
        this.localHead = SHA.test(head) ? head : null;
        const wanted = props()?.pr;
        this.repo = typeof props()?.repo === "string" ? props().repo : remoteRepo((await this.git(["remote", "get-url", "origin"])).stdout);
        const pr = await this.fetchPr(Number.isInteger(wanted) ? wanted : null, this.branch);
        this.pr = pr && pr.head && SHA.test(pr.headOid) && SHA.test(pr.baseOid) ? pr : null;
        if (this.pr) await this.loadPrRange(this.pr);
        else await this.loadBranchRange();
        this.loadLook(first);
        if (this.commitIndex >= this.commits.length) this.commitIndex = Math.max(0, this.commits.length - 1);
        await this.loadFiles();
      } catch (e) {
        this.message = `Can't read this change: ${String(e?.message ?? e).slice(0, 300)}`;
      } finally {
        this.loading = false;
        cx.notify();
      }
    });
  }

  async have(oid) { return (await this.git(["cat-file", "-e", `${oid}^{commit}`])).code === 0; }

  async loadPrRange(pr) {
    if (!(await this.have(pr.headOid)) || !(await this.have(pr.baseOid))) {
      // Not checked out here: fetch the PR's head and its base into FETCH_HEAD only.
      const r = await exec("git", ["fetch", "--no-tags", "--quiet", "origin", `refs/pull/${pr.number}/head`, `refs/heads/${pr.base}`], { cwd: this.root, on: this.on, timeout: 120000 });
      if (r.code !== 0) throw new Error(`git fetch failed: ${(r.stderr || "").trim()}`);
    }
    this.base = pr.base;
    this.mergeBase = (await this.ok(["merge-base", pr.baseOid, pr.headOid])).trim();
    this.commits = parseLog(await this.ok(["log", "--reverse", "--max-count=300", "--format=%H%x00%P%x00%s", `${this.mergeBase}..${pr.headOid}`]));
  }

  // No PR: the branch against the remote's default branch, with uncommitted work.
  async loadBranchRange() {
    let base = null;
    for (const ref of ["origin/HEAD", "origin/main", "origin/master", "main", "master"]) {
      const r = await this.git(["rev-parse", "--verify", "--quiet", "--abbrev-ref", ref]);
      if (r.code === 0 && r.stdout.trim()) { base = r.stdout.trim(); break; }
    }
    this.base = base ? base.replace(/^origin\//, "") : null;
    const mb = base && this.localHead ? await this.git(["merge-base", base, "HEAD"]) : null;
    this.mergeBase = mb?.code === 0 ? mb.stdout.trim() : this.localHead;
    this.commits = this.mergeBase && this.localHead
      ? parseLog(await this.ok(["log", "--reverse", "--max-count=300", "--format=%H%x00%P%x00%s", `${this.mergeBase}..HEAD`])) : [];
  }

  // The head this person last opened this pane on, per repo and branch. Read once per pane, then
  // the head shown now is saved as the next last look.
  loadLook(first) {
    const head = this.pr ? this.pr.headOid : this.localHead, branch = this.pr ? this.pr.head : this.branch;
    if (!head || !branch) return;
    const key = lastLookKey(this.repo ?? this.root, branch);
    if (first) {
      const looks = shared(LOOKS) ?? {};
      this.lastLook = SHA.test(looks[key] ?? "") ? looks[key] : null;
      const next = { ...looks, [key]: head }, keys = Object.keys(next);
      for (const k of keys.slice(0, Math.max(0, keys.length - 200))) delete next[k];
      if (looks[key] !== head) setShared(LOOKS, next);
    }
    this.headNow = head;
  }

  state() {
    return { pr: this.pr, headOid: this.pr?.headOid ?? null, localHead: this.localHead, mergeBase: this.mergeBase,
      lastLook: this.lastLook, lastLookKnown: this.lastLookKnown, commits: this.commits, commitIndex: this.commitIndex };
  }

  async loadFiles() {
    if (this.lastLook && this.lastLookKnown === undefined) {
      const head = this.pr?.headOid ?? this.localHead;
      this.lastLookKnown = (await this.have(this.lastLook)) && (await this.git(["merge-base", "--is-ancestor", this.lastLook, head])).code === 0;
    }
    const range = rangeFor(this.mode, this.state());
    this.range = range; this.message = range.empty ?? range.note ?? null;
    if (range.empty || !range.from) { this.files = []; this.setLines([]); this.open = null; return; }
    const to = range.to ? [range.to] : [];
    const files = parseNumstat(await this.ok(["diff", "--numstat", "-z", "--no-renames", range.from, ...to]));
    if (!range.to) {
      const fresh = (await this.ok(["ls-files", "--others", "--exclude-standard", "-z"])).split("\0").filter(Boolean).slice(0, 500);
      for (const path of fresh) if (!files.some((f) => f.path === path)) files.push({ path, add: 0, del: 0, binary: false, fresh: true });
    }
    this.files = files.slice(0, 1000);
    if (this.open && !this.files.some((f) => f.path === this.open)) this.open = null;
    if (!this.open && this.files.length) this.open = this.files[0].path;
    if (this.open) await this.loadDiff(this.open).catch(() => this.setLines(["Cannot preview this diff (too large or unreadable)"]));
    else this.setLines([]);
  }

  async loadDiff(path) {
    const file = this.files.find((f) => f.path === path), range = this.range;
    if (!file || !range?.from) return;
    let lines;
    if (file.fresh) {
      const text = await readTextFile(`${this.root}/${path}`, { on: this.on }).catch(() => null);
      if (text === null) lines = ["Cannot preview this file (binary, too large, or unreadable)"];
      else if (text.includes("\0")) lines = ["Binary file · no text diff"];
      else {
        file.add = countLines(text);
        lines = [`@@ -0,0 +1,${file.add} @@`, ...text.slice(0, 400000).replace(/\n$/, "").split("\n").slice(0, MAX_LINES).map((l) => `+${l}`)];
      }
    } else {
      const out = await this.ok(["diff", "--no-ext-diff", "--no-textconv", "--no-color", range.from, ...(range.to ? [range.to] : []), "--", path]);
      const all = out.replace(/\n$/, "").split("\n"), start = all.findIndex((l) => l.startsWith("@@"));
      lines = start < 0 ? [file.binary ? "Binary file changed" : "No text diff available"] : all.slice(start);
    }
    if (this.open === path) this.setLines(lines.slice(0, MAX_LINES).map((l) => l.length > 4000 ? l.slice(0, 4000) + "… (line truncated)" : l));
  }

  setLines(lines) {
    this.rows = diffRows(lines);
    this.longest = Math.max(0, ...this.rows.map((r) => r.text.length));
    this.gutterChars = Math.max(4, String(Math.max(0, ...this.rows.map((r) => r.number ?? 0))).length);
  }

  pick(path, cx) {
    if (this.open === path) return;
    this.open = path; this.editing = null; this.setLines([]);
    cx.spawn(async (cx) => {
      try { await this.loadDiff(path); } catch (e) { this.message = `Cannot preview this diff: ${String(e?.message ?? e).slice(0, 200)}`; }
      cx.notify();
    });
    cx.notify();
  }

  setMode(mode, cx) {
    if (this.loading) return;
    this.mode = mode; this.editing = null; this.open = null;
    this.reloadFiles(cx);
  }

  step(by, cx) {
    const next = this.commitIndex + by;
    if (this.loading || next < 0 || next >= (this.commits?.length ?? 0)) return;
    this.commitIndex = next; this.open = null; this.editing = null;
    this.reloadFiles(cx);
  }

  reloadFiles(cx) {
    this.loading = true;
    cx.spawn(async (cx) => {
      try { await this.loadFiles(); } catch (e) { this.message = String(e?.message ?? e).slice(0, 300); }
      finally { this.loading = false; cx.notify(); }
    });
    cx.notify();
  }

  // Notes. A note belongs to a file and one line of one side; it stays until sent or removed.
  startNote(row, cx) {
    if (!this.open || row.number === undefined) return;
    this.editing = { path: this.open, line: row.number, side: row.side };
    this.input.set_value("");
    this.input.focus();
    cx.notify();
  }

  saveNote(cx) {
    const text = this.input.value().trim();
    if (this.editing && text) this.notes.push({ id: this.nextNote++, ...this.editing, text, sent: false });
    this.editing = null; this.input.set_value(""); this.handle.focus();
    cx.notify();
  }

  owner() { return ownerAgent(agents(), panes(), this.pr ? this.pr.head : this.branch, focused()?.tab ?? null); }

  // The one place text reaches a terminal. The owner and its status are read again at the click,
  // and the send goes out in the same turn as that check.
  send(text, sent, cx) {
    if (this.busy) return;
    const agent = this.owner(), block = sendBlock(agent);
    if (block) { this.message = block; cx.notify(); return; }
    this.busy = true;
    const pending = hc(["send", agent.address, text]);
    cx.spawn(async (cx) => {
      try {
        const r = await pending;
        if (r.code !== 0) throw new Error((r.stderr || r.stdout || "hc send failed").trim());
        for (const n of sent) n.sent = true;
        this.message = `Sent to ${agentName(agent)}`;
      } catch (e) { this.message = `Couldn't send: ${String(e?.message ?? e).slice(0, 200)}`; }
      finally { this.busy = false; cx.notify(); }
    });
    cx.notify();
  }

  openOnGithub() {
    const url = githubUrl(this.pr?.url);
    if (url) run("browser.open", { url, place: "right" });
  }

  // Merge takes two clicks within five seconds, then checks the PR again and merges only the head
  // this pane showed, as a merge commit.
  merge(cx) {
    const shown = this.pr;
    if (this.busy || mergeBlock(shown)) return;
    if (!this.armed || Date.now() > this.armed) { this.armed = Date.now() + 5000; cx.notify(); return; }
    this.armed = 0; this.busy = true; this.message = `Merging PR ${shown.number}…`;
    cx.spawn(async (cx) => {
      try {
        const now = await this.fetchPr(shown.number);
        const block = mergeBlock(now) ?? (now.headOid !== shown.headOid ? "New commits arrived since this pane loaded. Look again" : null);
        if (block) throw new Error(block);
        const r = await this.gh(["pr", "merge", String(shown.number), "-R", this.repo, "--merge", "--match-head-commit", shown.headOid]);
        if (r.code !== 0) throw new Error((r.stderr || r.stdout || "gh pr merge failed").trim());
        this.message = `Merged PR ${shown.number}`;
      } catch (e) { this.message = `Not merged: ${String(e?.message ?? e).slice(0, 300)}`; }
      finally { this.busy = false; this.load(cx, false); cx.notify(); }
    });
    cx.notify();
  }

  // What the list draws: diff rows, each line's notes under it, and the open editor.
  listItems() {
    const items = [], notes = this.notes.filter((n) => n.path === this.open), ed = this.editing?.path === this.open ? this.editing : null;
    for (const row of this.rows) {
      items.push({ row });
      if (row.number === undefined) continue;
      for (const n of notes) if (n.line === row.number && n.side === row.side) items.push({ note: n });
      if (ed && ed.line === row.number && ed.side === row.side) items.push({ edit: true });
    }
    return items;
  }

  gutter(size) { return Math.ceil(this.gutterChars * charWidth(size)) + 2; }

  diffRow(row, t, size, i) {
    const height = rowHeight(size);
    if (row.kind === "@") return div().id(`r${i}`).w_full().px(14).h(height).flex_none().truncate().text_color(t.dim).child(row.text);
    const add = row.kind === "+", del = row.kind === "-";
    return h_flex().id(`r${i}`).w_full().h(height).flex_none().gap(10).px(4)
      .when(add, (e) => e.bg(t.ansi2 + "22").text_color(t.ansi2))
      .when(del, (e) => e.bg(t.ansi1 + "22").text_color(t.ansi1).line_through())
      .when(row.number !== undefined, (e) => e.cursor_pointer().hover((s) => s.bg(t.hover)).on_click((_e, cx) => this.startNote(row, cx)))
      .child(div().w(this.gutter(size)).flex_none().text_right().text_color(t.dim).child(row.number === undefined ? "" : String(row.number)))
      .child(div().flex_1().min_w(0).truncate().child(row.text));
  }

  noteCard(n, t, owner, block) {
    const where = n.side === "old" ? `removed line ${n.line}` : `line ${n.line}`;
    return div().id(`note-${n.id}`).h(NOTE_H).flex_none().py(6).px(14).child(
      v_flex().size_full().px(12).py(8).gap(6).rounded(8).border_1().border_color(t.input).bg(t.background).font_family(settings().ui_font ?? "Recursive").text_size(13)
        .child(h_flex().gap(6).min_w(0).child(div().flex_none().font_semibold().child(`Your note on ${where}`)).child(div().flex_1().min_w(0).truncate().text_color(t.muted).child(n.text)))
        .child(h_flex().gap(14)
          .child(n.sent ? div().text_color(t.dim).child(`Sent to ${agentName(owner)}`)
            : div().id(`send-${n.id}`).text_color(block ? t.dim : t.accent).when(!block, (e) => e.cursor_pointer().hover((s) => s.text_color(t.foreground)))
              .when(Boolean(block), (e) => e.tooltip(block)).on_click((_e, cx) => this.send(noteMessage(n, this.pr), [n], cx))
              .child(owner ? `Send to ${agentName(owner)}` : "Send to the agent"))
          .child(div().id(`drop-${n.id}`).text_color(t.dim).cursor_pointer().hover((s) => s.text_color(t.foreground))
            .on_click((_e, cx) => { this.notes = this.notes.filter((m) => m !== n); cx.notify(); }).child("Remove"))));
  }

  editor(t) {
    const where = this.editing.side === "old" ? `removed line ${this.editing.line}` : `line ${this.editing.line}`;
    return div().id("note-editor").h(EDIT_H).flex_none().py(6).px(14).child(
      v_flex().size_full().px(12).py(8).gap(6).rounded(8).border_1().border_color(t.accent).bg(t.background).font_family(settings().ui_font ?? "Recursive").text_size(13)
        .on_key_down((e, cx) => { if (e.key === "escape") { this.editing = null; this.handle.focus(); cx.stop_propagation(); cx.notify(); } })
        .child(div().font_semibold().child(`Your note on ${where}`))
        .child(div().id("note-input").h(28).px(8).flex().items_center().rounded(6).border_1().border_color(this.typing ? t.accent : t.input)
          .on_mouse_down("left", (_e, cx) => cx.stop_propagation()).child(Input.new(this.input).h_full().text_size(13).text_color(t.foreground))));
  }

  button(t, id, label, { primary = false, block = null, onClick }) {
    const on = !block;
    return div().id(id).h(36).px(14).flex().items_center().rounded(4).border_1().text_size(13).font_medium()
      .border_color(primary && on ? t.solid : on ? t.accent : t.border)
      .when(primary && on, (e) => e.bg(t.solid).text_color(t.solid_foreground))
      .when(!primary && on, (e) => e.text_color(t.accent).hover((s) => s.bg(t.hover)))
      .when(!on, (e) => e.text_color(t.dim).tooltip(block))
      .when(on, (e) => e.cursor_pointer().on_click((_e, cx) => onClick(cx)))
      .child(label);
  }

  render(cx) {
    const t = theme(), size = settings().font_size ?? 12;
    const add = this.files.reduce((n, f) => n + f.add, 0), del = this.files.reduce((n, f) => n + f.del, 0);
    const items = this.listItems(), owner = this.owner(), block = sendBlock(owner);
    const unsent = this.notes.filter((n) => !n.sent);
    const mergeOff = this.busy ? "Busy" : mergeBlock(this.pr);
    const fixOff = this.busy ? "Busy" : !unsent.length ? "Add a note on a line first: click the line" : block;
    const sizes = items.map((it) => it.note ? NOTE_H : it.edit ? EDIT_H : rowHeight(size));
    const modeLabel = (m) => m.key === "whole" && !this.pr ? "Whole branch" : m.label;
    const commit = this.mode === "commits" ? this.commits?.[this.commitIndex] : null;
    return v_flex().id("astrolabe-diff").size_full().min_h(0).overflow_hidden().bg(t.background).text_color(t.foreground).text_size(13)
      .track_focus(this.handle)
      .child(h_flex().h(32).flex_none().px(16).gap(8).items_center().text_size(12).font_medium()
        .child(div().flex_none().max_w(420).truncate().child(title(this.pr, this.branch)))
        .child(div().flex_1().min_w(0).truncate().font_normal().text_color(t.muted).child(subtitle(this.pr, this.branch, this.base))))
      .child(h_flex().flex_1().min_h(0)
        .child(v_flex().id("diff-nav").w(250).flex_none().h_full().p(12).gap(4).border_r(1).border_color(t.border).text_size(12)
          .child(div().mb(4).text_color(t.muted).child(`${this.files.length} ${this.files.length === 1 ? "file" : "files"} · +${add} -${del}`))
          .child(div().flex_1().min_h(0).relative()
            .child(v_flex().id("diff-files").absolute().inset_0().overflow_y_scroll().gap(2).children(this.files.map((f) =>
              h_flex().id(`file-${f.path}`).px(8).py(4).gap(6).rounded(4).cursor_pointer().font_family(settings().font_family ?? "JetBrains Mono")
                .when(this.open === f.path, (e) => e.bg(t.selected).font_medium()).hover((s) => s.bg(t.hover))
                .on_click((_e, cx) => this.pick(f.path, cx))
                .child(div().flex_1().min_w(0).truncate().child(f.path))
                .child(div().flex_none().text_color(t.muted).child(f.binary ? "bin" : `+${f.add} -${f.del}`)))))
            .child(Scrollbar.vertical("diff-files").absolute().inset_0()))
          .child(div().mt(8).text_color(t.muted).child("Review by"))
          .children(MODES.map((m) => div().id(`mode-${m.key}`).py(2).cursor_pointer().text_color(this.mode === m.key ? t.foreground : t.muted)
            .when(this.mode === m.key, (e) => e.font_medium()).hover((s) => s.text_color(t.foreground))
            .on_click((_e, cx) => this.setMode(m.key, cx)).child(modeLabel(m))))
          .when(this.mode === "commits" && (this.commits?.length ?? 0) > 0, (e) => e.child(h_flex().mt(4).gap(8).items_center()
            .child(div().id("commit-prev").px(6).rounded(4).cursor_pointer().text_color(this.commitIndex > 0 ? t.foreground : t.dim).hover((s) => s.bg(t.hover)).on_click((_e, cx) => this.step(-1, cx)).child("‹"))
            .child(div().text_color(t.muted).child(`${this.commitIndex + 1} of ${this.commits.length}`))
            .child(div().id("commit-next").px(6).rounded(4).cursor_pointer().text_color(this.commitIndex < this.commits.length - 1 ? t.foreground : t.dim).hover((s) => s.bg(t.hover)).on_click((_e, cx) => this.step(1, cx)).child("›"))))
          .when(Boolean(commit), (e) => e.child(div().text_color(t.dim).truncate().child(commit.subject))))
        .child(v_flex().flex_1().min_w(0).min_h(0)
          .child(div().flex_1().min_h(0).relative().pt(12).font_family(settings().font_family ?? "JetBrains Mono").text_size(size)
            .child(div().id("diff-x").size_full().overflow_x_scrollbar()
              .child(div().w_full().min_w(Math.max(300, this.longest * charWidth(size) + this.gutter(size) + 40)).h_full()
                .child(v_virtual_list("diff-rows", items.length, sizes.length ? sizes : rowHeight(size), (i) => {
                  const it = items[i];
                  return it.note ? `n${it.note.id}` : it.edit ? "edit" : `r${i}`;
                }, (range) => items.slice(range.start, range.end).map((it, k) =>
                  it.note ? this.noteCard(it.note, t, owner, block) : it.edit ? this.editor(t) : this.diffRow(it.row, t, size, range.start + k))).size_full())))
            .child(Scrollbar.vertical("diff-rows").viewport_from_layout().absolute().inset_0())
            .when(!items.length, (e) => e.child(div().absolute().top(12).px(14).text_size(12).text_color(t.dim).font_family(settings().ui_font ?? "Recursive")
              .child(this.loading ? "Loading…" : this.message ?? (this.files.length ? "Select a file" : "No changes")))))
          .child(h_flex().flex_none().gap(10).px(14).py(10).items_center().border_t(1).border_color(t.border)
            .child(div().flex_1().min_w(0).truncate().text_size(12).text_color(t.muted).child(items.length ? this.message ?? "" : ""))
            .child(this.button(t, "ask-fix", "Ask agent to fix", { block: fixOff, onClick: (cx) => this.send(fixMessage(unsent, this.pr), unsent, cx) }))
            .child(this.button(t, "open-github", "Open on GitHub", { block: githubUrl(this.pr?.url) ? null : "No PR for this branch", onClick: () => this.openOnGithub() }))
            .child(this.button(t, "merge", this.armed && Date.now() < this.armed ? `Merge PR ${this.pr?.number}?` : "Merge", { primary: true, block: mergeOff, onClick: (cx) => this.merge(cx) })))));
  }
}
