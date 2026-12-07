// FORK(astrolabe-capture): the Capture box (Linear CAM-2387, design screen 5). One key
// (`mod.open:astrolabe-capture`, also in the palette) opens a box over the work. The person
// types one thought, picks where it goes (Inbox by default), and Enter files it; Esc cancels.
// Either way the box closes and the pane they were in gets the keyboard back.
//
// Where things go on this Mac: <app home>/astrolabe/capture.json (capture.js `settingsOf`),
// else inbox.md, tasks.md and notes/ beside it. Inside the app home the box writes with
// writeTextFile (compare-and-swap); outside it, through /bin/sh with the text and paths as
// positional parameters only. "Hand to an agent" sends the thought to the agent the person was
// in (`hc send`, which pastes and presses Enter), and only while that agent is done or idle:
// a blocked agent shows a prompt that typed text could answer.

import { View, div } from "gpui-kit";
import { h_flex, v_flex, TextareaState, Textarea } from "gpui-base";
import { agents, appHome, checking, closeOverlay, exec, focused, hc, home, notify, props, readTextFile, run, theme, window, writeTextFile } from "herdr";
import { APPEND, DESTINATIONS, NEW, agentLabel, clip, entryOf, expandHome, handRefusal, noteOf, settingsOf, thoughtOf, withoutEnter } from "./capture.js";

const MONO = "JetBrains Mono";
// Enter is ignored this long after the box opens, so a key still held from opening files nothing.
const ENTER_GUARD_MS = 250;

export default class Capture extends View {
  init(_props, cx) {
    const f = focused();
    // Where the person was: the pane to give the keyboard back to, and its agent if any.
    this.pane = f?.pane ?? null;
    this.terminal = f?.terminal ?? null;
    this.dest = "inbox";
    this.problem = null;
    this.busy = false;
    this.done = false;
    this.opened = Date.now();
    this.input = TextareaState.new({ placeholder: "", rows: 3 });
    this.input.set_soft_wrap(true);
    this.input.on("change", (_e, cx) => { if (this.problem) { this.problem = null; cx.notify(); } });
    this.input.on("submit", (e, cx) => {
      // Enter files; Shift+Enter and Cmd+Enter keep the line break the textarea just put in.
      if (e?.shift || e?.secondary) return;
      const at = this.input.selected_range()?.start ?? 0;
      this.input.set_value(withoutEnter(this.input.value(), at));
      if (Date.now() - this.opened < ENTER_GUARD_MS) return;
      this.file(cx);
    });
    if (checking()) return;
    this.input.focus();
  }

  // The agent the person was in, read fresh: its status can change while the box is open.
  agent() {
    return this.terminal ? (agents() ?? []).find((a) => a.address === this.terminal) ?? null : null;
  }

  // Closes the box and gives the keyboard back to the pane the person was in.
  leave() {
    if (this.done) return;
    this.done = true;
    closeOverlay(props()?.overlay);
    if (this.pane) run("pane.focus", { pane: this.pane });
  }

  async close() {
    // Esc or a click beside the box closed it: the pane still gets the keyboard back.
    if (!this.done && this.pane) run("pane.focus", { pane: this.pane });
    this.done = true;
    this.input?.release();
  }

  // Files the thought where `dest` says, then leaves; a refusal keeps the box open and says why.
  file(cx) {
    if (this.busy || this.done) return;
    const thought = thoughtOf(this.input.value());
    if (!thought) return;
    this.busy = true;
    cx.notify();
    cx.spawn(async (cx) => {
      try {
        const said = await this.send(thought);
        this.leave();
        notify({ title: "Capture", body: said });
      } catch (e) {
        this.problem = clip(String(e?.message ?? e), 300) || "Can't file that.";
      } finally {
        this.busy = false;
        cx.notify();
      }
    });
  }

  // Writes or hands over one thought. → what happened, for a toast. Throws why it can't.
  async send(thought) {
    const a = this.agent();
    const from = a ? agentLabel(a) : "";
    const at = Date.now();
    if (this.dest === "agent") {
      const no = handRefusal(a);
      if (no) throw new Error(`Can't hand it over: ${no}. Pick another place, or Esc.`);
      // `--` keeps a thought that starts with "-" from reading as an option.
      const r = await hc(["send", a.address, ...(thought.startsWith("-") ? ["--"] : []), thought]);
      if (r.code !== 0) throw new Error(`Can't hand it to ${from}: ${clip(r.stderr || r.stdout, 200) || `hc exited ${r.code}`}`);
      return `Handed to ${from}.`;
    }
    const app = appHome().replace(/[\\/]+$/, "");
    const homeDir = home();
    const set = settingsOf(await readTextFile(`${app}/astrolabe/capture.json`).catch(() => null), app);
    if (set.problem) notify({ title: "Capture", body: set.problem, level: "warning" });
    if (this.dest === "note") {
      const { name, text } = noteOf(thought, from, at);
      const folder = expandHome(set.notes, homeDir);
      await this.newFile(folder, name, text, app);
      return `Saved a note in ${clip(set.notes, 200)}.`;
    }
    const path = expandHome(this.dest === "task" ? set.tasks : set.inbox, homeDir);
    await this.append(path, entryOf(this.dest, thought, from, at), app);
    return `Filed to ${this.dest === "task" ? "tasks" : "the inbox"}: ${clip(path, 200)}.`;
  }

  async append(path, text, app) {
    if (inside(path, app)) {
      for (let attempt = 0; attempt < 2; attempt++) {
        const now = await readTextFile(path).catch(() => null);
        const before = now == null || now === "" || now.endsWith("\n") ? now ?? "" : `${now}\n`;
        try {
          await writeTextFile(path, before + text, now);
          return;
        } catch (e) {
          const why = String(e?.message ?? e);
          if (attempt === 1 && /changed/i.test(why)) throw new Error(`Can't write ${clip(path, 200)}: it kept changing. Try again.`);
          // A missing folder: the shell below makes it.
          if (!/changed/i.test(why)) break;
        }
      }
    }
    if (window()?.platform === "windows") throw new Error(`Filing outside ${clip(app, 200)} needs /bin/sh, so it is off on Windows. Point capture.json inside it.`);
    const r = await exec("/bin/sh", ["-c", APPEND, "sh", text, path], { timeout: 10000 });
    if (r.code !== 0) throw new Error(`Can't write ${clip(path, 200)}: ${clip(r.stderr, 160) || `exit ${r.code}`}`);
  }

  async newFile(folder, name, text, app) {
    if (inside(folder, app)) {
      try {
        await writeTextFile(`${folder}/${name}`, text, null);
        return;
      } catch (e) {
        if (!/no such|not found|exist/i.test(String(e?.message ?? e)) || window()?.platform === "windows") throw new Error(`Can't save ${clip(name, 80)}: ${clip(String(e?.message ?? e), 160)}`);
      }
    }
    if (window()?.platform === "windows") throw new Error(`Saving outside ${clip(app, 200)} needs /bin/sh, so it is off on Windows. Point capture.json inside it.`);
    const r = await exec("/bin/sh", ["-c", NEW, "sh", text, name, folder], { timeout: 10000 });
    if (r.code !== 0) throw new Error(`Can't save ${clip(name, 80)} in ${clip(folder, 200)}: ${clip(r.stderr, 160) || `exit ${r.code}`}`);
  }

  render(_props, cx) {
    const t = theme();
    const a = this.agent();
    const from = a ? agentLabel(a) : "";
    const handNo = handRefusal(a);
    const key = (k) => div().font_family(MONO).text_size(11).px(6).py(1).border_1().border_color(t.border).rounded(4).child(k);
    const chip = (d) => {
      const on = this.dest === d.id;
      const off = d.id === "agent" && handNo != null;
      return div()
        .id(`capture-dest-${d.id}`)
        .px(12)
        .py(6)
        .rounded(999)
        .border_1()
        .text_size(12)
        .border_color(on ? t.accent : t.border)
        .text_color(off ? t.dim : t.foreground)
        .when(on, (el) => el.bg(t.selected))
        .when(off, (el) => el.tooltip(`Not now: ${handNo}`))
        .cursor_pointer()
        .hover((s) => s.bg(t.hover))
        .on_click((_e, cx) => {
          this.dest = d.id;
          this.problem = null;
          cx.notify();
        })
        .child(d.label);
    };
    const button = (id, label, k, primary, onClick) =>
      h_flex()
        .id(id)
        .h(36)
        .px(14)
        .gap(8)
        .items_center()
        .rounded(4)
        .border_1()
        .border_color(t.accent)
        .text_size(13)
        .font_weight(500)
        .cursor_pointer()
        .when(primary, (el) => el.bg(t.accent).text_color(t.accent_foreground))
        .when(!primary, (el) => el.text_color(t.accent).hover((s) => s.bg(t.hover)))
        .on_click(onClick)
        .child(label)
        .child(key(k));
    const box = v_flex()
      .id("capture")
      .w(620)
      .p(18)
      .gap(14)
      .rounded(12)
      .bg(t.popover)
      .border_1()
      .border_color(t.foreground)
      .shadow_md()
      // A click inside the box is not a click beside it.
      .on_mouse_down("left", (_e, cx) => cx.stop_propagation())
      .child(
        h_flex()
          .gap(10)
          .items_center()
          .child(div().font_family(MONO).text_size(16).font_weight(600).text_color(t.foreground).child("Capture"))
          .child(div().flex_1())
          .when(Boolean(from), (el) => el.child(div().id("capture-from").text_size(12).text_color(t.dim).truncate().child(`You were in: ${from}`))),
      )
      .child(div().text_size(12).text_color(t.dim).child("Type or dictate. One thought is enough."))
      .child(Textarea.new(this.input).w_full().p(12).rounded(8).border_1().border_color(t.border).bg(t.background).text_color(t.foreground).text_size(15))
      .child(
        h_flex()
          .id("capture-dests")
          .gap(6)
          .items_center()
          .child(div().mr(4).text_size(12).text_color(t.dim).child("Goes to"))
          .children(DESTINATIONS.map(chip)),
      )
      .when(Boolean(this.problem), (el) => el.child(div().id("capture-problem").text_size(12).text_color(t.blocked).child(this.problem)))
      .child(
        h_flex()
          .gap(10)
          .items_center()
          .child(div().flex_1())
          .child(button("capture-cancel", "Cancel", "Esc", false, () => this.leave()))
          .child(button("capture-file", this.busy ? "Filing…" : "File it", "Enter", true, (_e, cx) => this.file(cx))),
      );
    // The whole window: a light veil, the box hanging 150 px below the top.
    return v_flex()
      .id("capture-veil")
      .size_full()
      .items_center()
      .pt(150)
      .bg("#00000040")
      .on_mouse_down("left", () => this.leave())
      .on_key_down((e, cx) => {
        if (e.key === "escape") {
          cx.stop_propagation();
          this.leave();
        }
      })
      .child(box);
  }
}

// Whether `path` is inside the app home (where writeTextFile may write).
function inside(path, app) {
  return typeof path === "string" && path.startsWith(`${app}/`) && !path.split("/").includes("..");
}
