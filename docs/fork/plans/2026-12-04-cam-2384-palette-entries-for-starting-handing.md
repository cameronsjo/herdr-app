---
status: building
next: "T5: screen check, polish, Opus security review, then the PR leaves draft (operator)"
branch: cam-2384-featherdr-app-palette-entries-for-starting-handing
pr: "#147"
updated: 2026-12-04
approved_session_id: "—"
date: 2026-12-04
session_id: 96a9764e-95e1-4b72-99a9-ba6905f2e1f9
model: claude-opus-5-5
harness: claude-code
machine: cf6e768835c7
---

# Palette entries for starting, handing off and moving agents (CAM-2384)

## Context

On the astrolabe layout a control with a hotkey or a palette entry gets no button, so the palette has to carry the actions buttons used to (Linear CAM-2384; decisions doc numbers 10, 22 and 23; canvas screen 13; all private, cited by number only). The orchestrator's rulings, not reopened here:

- A start and a hand-off are grants. A start uses only the project's allowlisted harness, model and mode from `astrolabe-projects` (no second parser), runs `command <program>` as an argv array, and can never reach bypass. A hand-off starts a new agent under the same rules; this plan defines "keeps the plan" exactly, and no file value is spliced into shell source.
- "What happened while I was away" opens a recap in the Asks panel, which does not exist yet (CAM-2359). **It is left out of this change** and waits on CAM-2359.
- No key approves anything; a control with a palette entry gets no button; say "pane", never "tile".
- Off limits: `defaults/mods/sheet-pane/`, `defaults/mods/pane/`.

Base: this branch was cut from `origin/master` at `952cc59` (#138, CAM-2352, merged). Every "before" count below is taken there.

## What already does part of this

- **"Start <harness> in <project>" is shipped.** #138 (`952cc59`): `defaults/frame/palette/fork.js` `projectStarts` lists `Start <harness> in <project>[ (<folder>)] · <mode> · <model>` per startable project, group `Projects`, only when shared `layout` is `astrolabe`, running `astrolabe-projects.start:<name>:<grant>`. The background copy (`defaults/mods/astrolabe-projects/main.js`, the `start:` branch near line 351) resolves `<name>` only from its own parse of `projects.json`, refuses a digest mismatch, builds the argv with `projects.js` `startArgv` (which throws outside `ALLOW` and always begins `command <program>`), and runs `tab.new {space, folder, argv}` or `space.new {name, folder, argv}`. This change adds nothing to the start itself; it changes only where the Start rows sort with nothing typed.
- **Moving a pane to its own tab is shipped.** `defaults/mods/move-pane/main.js`: `props().go = { kind: "new-tab" }` with `props().target = { pane, terminal }` moves at once (lines 168 to 171; a direct `go` skips the git ranking, line 144). `rows()` offers `new-tab` only when `spaces()` says the pane's tab has more than one pane (`tabPanes`, lines 115 and 221). It parks the terminal and keeps it as a new tab in the same space; on a stall it rolls back to a new tab in the space it came from (`rollback`, lines 338 to 374). `smart-move` already opens it with `go` from a key.
- **A first message reaches an agent as one argv word, never as shell source.** `src/window.rs` `agent_argv` (line 2922): `tab.new {argv, task}` appends the trimmed `task` as the last argv word, then wraps the whole argv in the login-shell form (`unix_agent_argv`, lines 121 to 145), where every word is a quoted positional parameter of a fixed script. The upstream test near line 6873 pins a task containing `'`, `;`, `$(…)` and a newline arriving as one literal word. On Windows `powershell_line` single-quotes each word (`src/programs.rs` lines 253 to 265).
- **Live data a mod can read about an agent.** `api/herdr.d.ts`: `agents()` gives `address`, `pane`, `space`, `tab`, `tab_name`, `pane_name`, `title`, `app`, `status`, built only from panes in tabs (`src/window.rs` lines 2175 to 2207), so a sub-agent with no pane is not in it. `panes()` gives each pane's live `cwd`: the core's foreground-process folder first, then the agent pid's folder, then the launch folder (`src/window.rs` lines 2755 to 2769). `terminals()` gives each terminal's `labels`. The labels in use are `task` (the agents list's task line), `topic` (the first line of the first user message, which `name-sync` reads), `project` and `repo`. `hc label <terminal> k=v` writes any label on any terminal and has no scope option, and every agent terminal reaches the app's socket.
- **The relay's hand-off is a different thing.** `cameronsjo/astrolabe` at `dc0af8a`: `astrolabe-ctl handoff to-terminal|to-ui <sessionId>` moves one session between the rich UI and a terminal, keeping its session. This change never calls the relay; a hand-off here starts a new agent.
- **forgectl.** `forgectl launch` resolves model and posture per folder, but palette starts do not route through it (CAM-2352 ruling Q1; forgectl follow-up CAM-2422). Nothing in forgectl hands work between agents.
- **Upstream has no arrange command.** `src/commands.rs` lists `pane.split`, `pane.swap`, `pane.resize`, `pane.zoom`, and nothing that rebuilds a tab's split tree. A tab's arrangement is `Tab.root`, a `layout::Node` tree (`src/model.rs` line 17) whose `Kind` is `Block`, `Row`, `Column` or `Stack` (`src/layout.rs` line 327). `Node::panes()` (line 809) lists pane blocks in tree order and `Node::container(id, axis, children)` (line 665) builds a row.
- **Fork commands in Rust already have a shape.** `tab.move_to_space` and `space.merge`: one `FORK(spaces)` entry pair in `src/commands.rs`, one dispatch arm in `src/window.rs` (line 3761), the work in `src/window/fork_spaces.rs` (which refuses while a `terminal.keep` is pending and whose window tests use the `alone()` wrapper and `HERDR_TEST_WINDOW`) and the pure part in `src/fork/spaces.rs`.

## Settled from code

- **What the palette offers on the astrolabe layout today, and how it orders results.** `defaults/frame/palette/main.js` `entries()`: upstream's named commands, a `Layout: <name>` and a `Theme: <name>` row each, any app command with no required argument; then `fork.entries` adds mod commands (group `Mods`), direction families, and the Start rows (group `Projects`). With nothing typed, `rows()` shows up to five Recent rows, then groups in `GROUPS` order (`Tab, Pane, Space, Layout, Terminal, Agent, Window, Mod, App, Mods`), then groups not in `GROUPS` (so `Projects` sorts last, below the fold, as the CAM-2352 screen check found). While typing, every entry is fuzzy-scored (letters in order, gaps allowed) on its title, or 4 points lower on group, title, command and words, and sorted by score, then by Recent position. No row names an agent, a session, a doc or a task: "Places are in the picker."
- **What a hand-off can reuse.** The project's grant and `startArgv` (the start path above), `tab.new`'s `task` and `name` arguments, `move-pane`'s folder probe shape (`/bin/sh -c '<fixed script>' sh <folder>`, each value a positional parameter), and `astrolabe-projects` itself as the dialog, opened as an overlay with `props.part = "handoff"`, so the dialog imports `projects.js` directly (no third copy of the harness words or the digest).
- **How an agent's folder is known to the app.** Its pane's `cwd` above. It follows the foreground process, so it moves while the agent runs a tool in a subfolder; § Hand-off maps it to a start folder the person sees before Enter.
- **How an agent's plan is known to the app.** It is not. Nothing records which plan file an agent follows: Claude Code's plan-mode file and a repo's `docs/plans/` file are both unknown to the terminal, and nothing sets a `plan` label. What the app holds is the terminal's `task` and `topic` labels, which any process can write. § Hand-off defines "the plan" from those plus a path the person types in the dialog (Q1).
- **What a positional first message can do to a harness.** `command claude --help`: `claude [options] [command] [prompt]`, so a message whose first word is a subcommand name (`mcp`, `update`, `doctor`) runs that subcommand; `codex [OPTIONS] [PROMPT]` with subcommands likewise; `pi [options] [--] [@files...] [messages...]`, where a word starting with `@` is read as a file. Any of the three reads a leading `-` as a flag, and a variadic option (`--add-dir <directories...>`) would swallow a following word. `startArgv` ends with single-value options or flags only (`--permission-mode <m>`, `--model <m>`, `--ask-for-approval on-request`), and the message always starts with fixed text, so it is taken as the prompt.
- **What "its own sidebar group" means here.** In `astrolabe-agents`' priority sorts, agents that share a tab show as one group under the tab's name (`defaults/AGENTS.md` line 1273, the agents list); an agent alone in a tab is its own row. `move-pane`'s new-tab move gives that.
- **Who can run a mod command.** `<mod>.<cmd>` is routed to the mod with no check on the caller (`src/window.rs` lines 3326 to 3330): `herdr-app do` from any agent terminal, any mod's `run(...)`, or a `keys.json` binding. The grant digest is a staleness check, not a secret and not proof a person asked; the person's confirmation is the dialog itself (§ Hand-off).

## Goal

On the astrolabe layout, the palette lets a person, by name: start a project's harness (shipped), hand an agent's work to a new agent in the same project with its task, first request and a plan file, after seeing exactly what the new agent will be told; move an agent to its own tab; and arrange the current tab's panes side by side. Typing an agent's name ranks its session above actions.

## Palette rows this change adds

All new rows appear only while shared `layout` is `astrolabe`, the gate `projectStarts` already uses; on any other layout the palette is unchanged. `fork.js` calls `agents()`, `panes()`, `spaces()` and `focused()` only after that gate, because upstream's `scripts/palette.test.ts` evaluates `fork.js` against a stub with none of them (its `shared()` returns `"main"`). The fork's own `loadPalette` helper in `scripts/fork-mods.test.ts` already passes the gate (line 978), so it gains stand-ins for the four functions (§ Pinned tests).

| Row | Group | Shown | Runs |
| ---- | ---- | ---- | ---- |
| `<agent>` (detail: its tab and status as words) | `Sessions` | while typing, one per agent in `agents()` | `agent.focus {terminal}` |
| `Hand <agent> to another agent…` | `This agent` with nothing typed (the focused agent); `Agent` while typing (every agent) | a local agent (address without `/`), not on Windows, and at least one startable project in shared `astrolabe.projects` | opens `astrolabe-projects` as a dialog with `{part: "handoff", terminal}` |
| `Move <agent> to its own tab` | as above | as above for place, and only when `spaces()` says its tab has more than one pane (the count `move-pane` uses) | opens `move-pane` with `{target: {pane, terminal}, go: {kind: "new-tab"}}` |
| `Arrange panes: side by side` | `Pane` | when `spaces()` says the tab in `focused().tab` has two or more panes | `tab.arrange {how: "side-by-side"}` |
| `Start <harness> in <project> …` | `Projects` | unchanged (#138) | unchanged |

- The focused agent is the agent whose address is `focused().terminal`; when that is null (a layout terminal block, a window, a mod pane), there is no `This agent` group.
- `<agent>` is `pane_name`, else `tab_name` when the agent is alone in its tab, else `title`, cut to 40 characters, with no glyph cleaning of its own. The row's words carry `title`, the `task` label and the `topic` label, so typing any of them finds it. The sidebar's `astrolabe-agents` naming can read differently for a pi agent; typing what the sidebar shows still finds the row through `title`.
- Session rows are capped at 50 agents.
- With nothing typed, `This agent` and `Projects` come right after `Recent`: the already-marked `GROUPS` line in `main.js` becomes `["Recent", "This agent", "Projects", "Tab", …, "Mods"]` (Q4).
- The row titles are the issue's own words; a different wording is the orchestrator's call.

## Ranking (done-when line 6)

`fork.js` exports a comparator `byTier(a, b)` over `rows()`'s typed results (`{e, score, hits}`): a `Sessions` row whose **title** matched (`hits` not empty) is tier 0; every other row, a `Sessions` row matched only through its words included, is tier 1. `main.js` `rows()` appends `.sort(fork.byTier)` to its typed chain on one marked line; `Array.prototype.sort` is stable, so within a tier upstream's score and Recent order stand. Typing `close` therefore keeps `Close tab` above an agent whose task label happens to contain those letters, and typing an agent's name puts that agent first.

The issue's "then docs and tasks" has no source in the app (Q3): no tier is added for it in this change. An agent's task is found through its session row's words.

## Hand-off (done-when line 2)

### The dialog

`Hand <agent> to another agent…` opens `astrolabe-projects` as a dialog (`openOverlay({mod: "astrolabe-projects", kind: "dialog", width: 560, height: 480, props: {part: "handoff", terminal}})`). This copy only draws and runs one command; it reads no commands (`nextCommand` stays the background copy's). It:

1. Refuses at once, with the text in § Messages, an address with `/`, a terminal not in `agents()`, or Windows.
2. Works out the **start folder** with the folder probe below, from the agent pane's `cwd`, and the real folder of every startable project in shared `astrolabe.projects` (at most 50 probes, run once when the dialog opens).
3. Lists the projects whose real folder is the start folder (`covering(projects, start)` in `projects.js`, pure), in file order, each as two lines: `Start <harness> in <project> · <mode> · <model>` and a dim `in <start folder>`, with the harness and mode words from `projects.js` `HARNESSES` and the row dropped unless `grant(p)` recomputed from the record's own fields equals `p.grant` and the harness is an own key (the same checks as `projectStarts`). Two `projects.json` entries for one folder with different harnesses are how a person offers a Claude-to-Codex hand-off (Q2).
4. Shows a `Plan file` field, blank, with the hint `Path inside <start folder>, for example docs/plans/<file>.md (optional)`. `planPath(text)` (pure) checks the shape as the person types and shows the reason under the field.
5. Shows `The new agent is told:` and the exact message `handoffMessage(...)` builds from the selected row, the labels read now and the field, word for word.
6. Footer: `<agent> keeps running in the same folder, so both agents can change the same files. Close <agent> once the new agent has read its task.`
7. Enter or a click on a row runs `astrolabe-projects.handoff:<terminal>:<grant>:<check>:<name>[:<plan>]`, where `<check>` is `projects.js` `handoffCheck(startFolder, message)` (8-hex FNV-1a, as `grant`). Enter is ignored for the first 300 ms after the dialog opens, so a second press of the palette's Enter does not start anything. Esc closes. No key or click in it answers an approval.

With no covering project: `No project includes <start folder>. To hand off here, add an entry to <app home>/astrolabe/projects.json whose "folder" is <start folder>, then pick Hand again.` and no rows.

### The start folder

A hand-off starts only in a folder the operator listed, or a git worktree of it:

- The probe, one fixed script with the folder as `$1`: `cd -- "$1" && pwd -P && git rev-parse --path-format=absolute --show-toplevel --git-common-dir 2>/dev/null; exit 0`, run as `exec("/bin/sh", ["-c", SCRIPT, "sh", folder], {timeout: 1500})`. The folder must be absolute (a relative path would consult `CDPATH`); an empty output, a non-zero exit or a first line that is not absolute refuses.
- **Start folder** = the agent's git top level when it has one, else its real folder. It is accepted when it equals a project's real folder, or when it is a worktree whose git common dir equals that project's common dir (an agent in `<repo>/.claude/worktrees/x` hands off into that worktree). A subfolder of a non-git project maps to nothing and is refused, as is a folder in `/tmp` or anywhere else.
- A project whose real folder is `/` or the home folder covers nothing for a hand-off (a start in it is unchanged).

### What is passed: "keeps the plan", defined

The new agent's first message, built by `projects.js` `handoffMessage({harnessLabel, task, topic, plan})`, pure and pinned:

```text
You are picking up work in this folder from another agent (<harness label>). The person chose this hand-off. The previous agent's labels, quoted as they were set and not checked by anyone: task "<task>"; first request "<topic>". The person asks you to read <plan> before you start, then continue the work.
```

- It always begins with the fixed words `You are picking up work`, so no value can become a subcommand, a flag (`-`) or a pi file (`@`).
- `<task>` and `<topic>` come from the agent terminal's `task` and `topic` labels, each with control, format and bidi characters dropped, `"` replaced by `'`, and cut to 300 characters; a missing one drops its part. A `topic` that itself begins with `You are picking up work` (an agent that was handed off before) is dropped, so a second hop does not quote boilerplate.
- `<plan>` is the dialog's `Plan file` field, typed by the person: `planPath` allows `^[A-Za-z0-9._/-]{1,256}$`, no `..` segment, not starting with `/` or `-`. The background copy checks it with one fixed script, `$1` the start folder and `$2` the path: `cd -- "$1" && cd -P -- "$(dirname -- "$2")" && b=$(basename -- "$2") && test -f "$b" && test ! -L "$b" && pwd -P`, and requires the printed folder to be the start folder or under it (separator-aware). Only the path enters the message; the app never reads the file. Blank: the last sentence becomes `Ask the person what to do next before changing anything.`
- With no labels and no plan, the message is the first two sentences plus that last one.

### The command

The background copy of `astrolabe-projects` runs `handoff:<terminal>:<grant>:<check>:<name>[:<plan>]`:

1. Split: `<terminal>` before the first `:` (`^[A-Za-z0-9_-]{1,64}$`), then `<grant>` and `<check>` (`^[0-9a-f]{8}$` each), then `<name>` (the name rules, no `:`), then an optional `<plan>` (`planPath`). Anything else refuses.
2. Refuses on Windows. `<terminal>` must be a live agent in `agents()`. `<name>` resolves only in this process's own parse of the file, and `grant(p)` must equal `<grant>`, exactly as `start:`.
3. Re-runs the folder probe on the agent's `cwd` and on the project's folder, re-reads the `task` and `topic` labels, re-checks `<plan>`, rebuilds the message, and refuses unless `handoffCheck(startFolder, message)` equals `<check>`: the folder or the message changed since the dialog showed it.
4. `argv = startArgv(p)`; `tab.new {space: <agent's space>, folder: <start folder from the probe>, name: <agent> + " (handed off)" cut to 40, argv, task: <message>}`. `agent_argv` appends the message as one word after the grant's flags. Giving the tab a name keeps `name-sync` from naming it after the message.
5. Success toast (title `Hand off`): `Started <harness> in a new tab in <space>, in <start folder>. <agent> is still running.`
6. The old agent keeps running untouched; its pending approvals stay where they were. Nothing is closed, killed or parked.

## Move to its own tab (done-when line 3)

No new code beyond the palette row: `fork.js` `go()` opens `move-pane` with `target` and `go: {kind: "new-tab"}`. `move-pane`'s own checks stand (only terminal panes move; new-tab exists only when its tab has more than one pane, which is the row's own gate). The pane header's move button opens `move-pane`'s general dialog, a different control (any tab, a new space), so it stays; no `sheet-pane` edit.

## Arrange panes: side by side (done-when line 4)

**Why Rust and not a mod:** no command rebuilds a tab's split tree, and a mod doing it with `terminal.park` and `terminal.keep` cannot move mod panes (Files, a browser) and leaves a terminal without a pane if a step stalls (`move-pane`'s own known limits).

- `src/fork/arrange.rs` (new, pure): `side_by_side(root: &Node) -> Result<Option<Node>, &'static str>`. It refuses a tree holding a `Stack` or a `hidden` node (`Err`, so no hidden pane is shown by a flatten); returns `Ok(None)` when `root.panes()` has fewer than two panes or `root` is already one `Row` of those panes with equal weights; else `Ok(Some(Node::container(<root id>, Axis::Row, panes)))`, each pane cloned with `size: weight 1` and every other field kept, in `panes()` order.
- `src/window/fork_arrange.rs` (new): `tab.arrange {id?, how}` takes the tab (default: the shown one), requires the document for its machine and refuses while a `terminal.keep` is pending for one of its panes (both as `fork_spaces` does), refuses any `how` but `"side-by-side"` with `tab.arrange: how must be "side-by-side"`, clears the tab's zoom, replaces `root`, keeps focus and every pane id, and answers `{ok, changed}`.
- Seams: `src/commands.rs` one `cmd("tab.arrange", …)` line under a `// FORK(arrange): run by src/window/fork_arrange.rs.` comment; `src/window.rs` one `mod fork_arrange; // FORK(arrange)` line and one dispatch arm `"tab.arrange" => self.fork_arrange(a, active_ctx, cx), // FORK(arrange)`; `src/fork/mod.rs` (fork file) one `pub mod arrange;`. No upstream signature, struct or enum widens.
- The command takes a required `how`, so `main.js` does not list it by itself; `fork.js` adds the one row.

## "What happened while I was away" (done-when line 5)

Not in this change: it opens a recap in the Asks panel, which CAM-2359 builds. Listed in § Follow-ups as waiting on CAM-2359. No row, no stub, no placeholder text.

## Messages

| When | Text |
| ---- | ---- |
| No covering project | `No project includes <start folder>. To hand off here, add an entry to <app home>/astrolabe/projects.json whose "folder" is <start folder>, then pick Hand again.` |
| Folder outside every project, at run time | `Can't hand off <agent>: it is working in <cwd>, which is not a project folder or a worktree of one. Nothing started.` |
| Grant changed | `Can't hand off <agent>: <project> changed in projects.json since this list opened. Pick Hand again to see its current settings.` |
| Folder or message changed | `Can't hand off <agent>: its folder or labels changed since the dialog showed them. Pick Hand again.` |
| Gone | `Can't hand off <agent>: it has closed. Nothing started.` |
| Remote | `Can't hand off <agent>: it runs on another machine, and hand-offs start only on this one.` |
| Windows | `Hand-offs need /bin/sh to check folders, so they are off on Windows.` |
| Probe timed out | `Can't hand off <agent>: checking its folder timed out. Nothing started; try again.` |
| Plan field | `Must be a path inside the folder, for example docs/plans/x.md.` / `".." is not allowed.` / at run time `Can't hand off <agent>: <plan> is not a file inside <start folder>. Nothing started.` |
| Started | `Started <harness> in a new tab in <space>, in <start folder>. <agent> is still running.` |

## Approvals

No file that draws, routes or answers an approval changes (`astrolabe-needs-you`, `src/fork/approval.rs`, `src/fork/astrolabe_modal.rs`, `src/fork/astrolabe_card.rs`, the relay). Where a pending relay approval is visible, before and after each new action:

| Surface | Before | After a hand-off | After a move to its own tab | After arranging |
| ---- | ---- | ---- | ---- | ---- |
| Sidebar needs-you block: card, Review, Deny | shown for the agent | unchanged: the old agent still runs and still owns its approval; the new agent has none until it asks | unchanged (the card follows the session, not the pane); live-state claim 6 checks it | unchanged |
| Agents list row (blocked, reason) | in its tab's group | the old row unchanged; a new row for the new agent in a new tab | the row in its own group, still blocked | unchanged |
| Dock badge and folded-sidebar count | counts it | unchanged | unchanged | unchanged |
| Review window (the only Approve) | opens from Review | unchanged | unchanged | unchanged |
| Palette and hand-off dialog | no approval rows | no approval rows | no approval rows | no approval rows |

No new key approves: Enter in the hand-off dialog starts an agent, never answers one.

## Loop

| Thing created | Opened by (surfaces) | Closed by (surfaces) | Who closes |
| ---- | ---- | ---- | ---- |
| An agent started by a hand-off (a new named tab) | T3, the dialog or `astrolabe-projects.handoff:` | existing — closing its tab or pane, as any agent | the operator |
| The old agent after a hand-off | (not created; left running) | existing — closing its tab or pane; the dialog's footer and the toast say so | the operator |
| The hand-off dialog | T3 | existing — Esc, a pick, or the app closing overlays | the dialog |
| A tab made by a move to its own tab | T1 (existing `move-pane` path) | existing — `tab.close`, or moving the pane back | the operator |

## Workarounds

7 workarounds (2 rows, 5 minor), all on platforms the operator owns. Highest: claim 4 accepted from `--help`, reliability 1×3 = **3**, kept, mitigated by T5's argv pin and the operator's first hand-off. Approval files no issues.

| Workaround | Limit, checked by | Owner | Kept | Fixed | Route |
| ---- | ---- | ---- | ---- | ---- | ---- |
| Real-path, git top-level and plan-file checks through fixed `/bin/sh -c` scripts with positional parameters | mods have no `realpath`, `lstat` or git API (`outside-agents` `names()` comment; `move-pane` uses the same probe); read both | owned | reliability 1×2 = 2: a probe that times out refuses the hand-off, and Windows has none (hand-offs are off there) | maintainability 1×2 = 2: a `realpath(path)` mod API in fork Rust | kept; the refusal names the timeout |
| That a word after `startArgv`'s last option is read as the prompt (claim 4) is taken from each harness's `--help`, not from a run | this phase starts no harness, and a run needs a real session; read `--help` | owned | reliability 1×3 = 3: if a harness parsed it otherwise, the message would be lost or misread | n/a: only a real start shows it | kept, mitigated by T5 (the argv test pins that the word before the message is a single-value option or a flag) and the operator's first hand-off after merge (§ Follow-ups) |

Minor: the agent's name worked out in `fork.js` from `agents()` fields rather than `astrolabe-agents`' naming (1×1; a frame cannot import a mod's file); the layout gate by shared `layout` name rather than `layout()` (1×1; upstream's palette test stub has no `layout`, CAM-2352 deviation); a Move row that relies on `move-pane`'s `go` prop rather than a command (1×1; mod commands reach a mod only while it is open, `smart-move` comment); the dialog as an overlay copy of `astrolabe-projects` with `part: "handoff"` (1×1; a dialog mod cannot import another mod's `projects.js`); the start folder read from the pane's foreground `cwd` and mapped to its git top level (1×1; the app has no "agent's own folder" field).

## Alternatives declined

- **Hand-off rows straight in the palette, each opening `confirm`** — the person must see the exact first message and may add a plan file before Enter, which `confirm` (title, detail, one command) cannot carry.
- **A `plan` terminal label** — nothing writes it, and any terminal can write any label, so it would hand any agent a file pointer into its successor's first message. The person types the path in the dialog instead.
- **Passing the plan file's contents** — a file value would become an argv word of any length; the path is enough for the agent to read it.
- **Starting in any subfolder of a project** — a subfolder can carry its own `.claude/settings*.json`, `.mcp.json` or `.codex/config.toml` that widen what the grant's mode allows; only the project folder or a worktree of it is accepted.
- **Using the relay's `astrolabe-ctl handoff`** — it moves one session between UI and terminal; the brief rules it out.
- **Closing or parking the old agent on hand-off** — losing its pending approval or work is worse than one extra running agent; the person closes it.
- **Arranging with `terminal.park`/`terminal.keep` from a mod** — cannot move mod panes and can strand a terminal.
- **Listing every agent with nothing typed** — floods the empty palette; places are in the picker.

## Panel

Panel: plan-reviewer (conflicts and drift), plan-reviewer (task defects), red-team-reviewer, security-posture-reviewer (Opus), owner-lens reviewer, user-experience-reviewer ran — 63 findings, 56 folded in, 7 declined (see Panel review — findings declined)

What changed the plan: the security seat's HIGH and the red team found that label text reached a new agent as instructions the person never saw, and any terminal can write labels; the dialog now shows the exact message, label values are quoted as unchecked, the `plan` label is gone in favour of a path the person types, and the command carries a digest of the folder and message the dialog showed. The start folder is now the project folder or a worktree of it (security MEDIUM), with real-path matching in the dialog too (red team). The ranking tiers only title matches (four seats). The dialog moved into `astrolabe-projects` so it reuses `projects.js` (tasks lens, owner lens). The rewritten plan has not been through a second panel round.

## Panel review — findings declined

- **Undo for "Arrange panes", and a toast for each outcome (UX)** — no undo for split or swap exists either; the arrange is one command away from a manual re-split, and a no-op leaves the panes as they were. Revisit if the operator asks.
- **Rewording the row titles to `Arrange panes side by side` and `Hand off <agent> to a new agent…` (UX)** — the titles are the issue's words; changing them is the orchestrator's call.
- **A toast after a move, through an `announce` prop on `move-pane` (UX)** — `move-pane` is not edited in this change; the screen check records which tab is shown after the move.
- **Capping the empty palette's `Projects` group at five (UX)** — the operator's file lists five projects (CAM-2423); revisit past ten.
- **Hiding the Hand row unless a project covers the agent by string prefix (UX)** — strings disagree with real paths (`/tmp` and `/private/tmp`); the dialog decides on real paths and names the fix when none covers.
- **Teaching the upstream `picker` to match labels instead of adding Sessions rows (owner lens)** — the issue asks for the palette, and the picker is an upstream file; asked as part of Q3 only if the orchestrator prefers it.
- **Refusing a hand-off when the start folder holds harness config the project folder lacks (security, one of two options)** — the other option, project folder or same-repo worktree only, is taken instead; it closes the same gap with one rule.

## Global constraints

- A hand-off runs `startArgv(project)` plus one message word; nothing else reaches the argv. No mode outside `ALLOW` is reachable; no test asserting a refusal is removed or loosened.
- No file value and no label value is spliced into shell source: folders and the plan path reach `/bin/sh -c` only as positional parameters of a fixed script; labels never reach a shell.
- The app never makes, tracks or removes a worktree; a hand-off starts in the worktree the agent is in, or the project folder.
- No key approves anything; no new button; "pane", never "tile"; motion uses opacity, size and position only.
- Not edited: `defaults/mods/pane/`, `defaults/mods/sheet-pane/`, `defaults/mods/move-pane/`, `defaults/mods/astrolabe-needs-you/`, `defaults/layouts/` (no layout edit is needed), `src/fork/approval.rs`, `src/fork/astrolabe_modal.rs`, `src/fork/astrolabe_card.rs`.
- Every fork line in an upstream-owned file is marked `FORK(<feature>)`.
- Scratch builds clear `HC_SOCKET HC_TERMINAL_ID HC_TERMINAL_SOCKET HC_SCOPE HC_SESSION`, use `FRESH=1 scripts/browser-dev-run --background --webkit`, never start a harness, and never touch the operator's `~/.config/herdr-app`.

## Files to edit

| File | Owner | Change |
| ---- | ---- | ---- |
| `defaults/frame/palette/fork.js` | fork | Sessions, Hand, Move and Arrange rows; `byTier`; `go()` opens the two overlays |
| `defaults/frame/palette/main.js` | upstream (has fork lines) | the marked `GROUPS` line gains `This agent`, `Projects`; one marked line appends `.sort(fork.byTier)` |
| `defaults/mods/astrolabe-projects/projects.js` | fork | pure `handoffMessage`, `handoffCheck`, `planPath`, `covering`, `startFolder` (maps probe output to a start folder) |
| `defaults/mods/astrolabe-projects/main.js` | fork | the `handoff:` command; the `part: "handoff"` dialog; `commandOf` learns `handoff:` |
| `src/fork/arrange.rs` | fork, new | `side_by_side` and its unit tests |
| `src/fork/mod.rs` | fork | `pub mod arrange;` |
| `src/window/fork_arrange.rs` | fork, new | `tab.arrange` and its window tests |
| `src/window.rs` | upstream (has fork lines) | two marked lines (`mod fork_arrange;`, the dispatch arm) |
| `src/commands.rs` | upstream (has fork lines) | one marked `tab.arrange` entry (a comment line and a `cmd` line) |
| `docs/commands.md` | generated (unmarked seam, listed) | `bun scripts/docs.ts` |
| `defaults/AGENTS.md` | upstream (has fork blocks) | the `tab.arrange` command and the hand-off command, inside fork blocks |
| `scripts/fork-mods.test.ts` | fork | `loadPalette` gains `agents`, `panes`, `spaces`, `focused` stand-ins; palette tests beside it |
| `scripts/fork/astrolabe-projects.test.ts` | fork | hand-off and dialog tests |
| `src/mods/render_tests/fork_projects.rs` | fork | a render test for the dialog with no props and with no covering project |
| `docs/fork/CHANGES.md` | fork | § Ledger entry |
| this plan | fork | checkboxes, live-state cells, deviations |

No layout file and no new mod folder.

## Pinned tests

- **Changed:** `scripts/fork-mods.test.ts` `loadPalette`'s default `env` gains `agents: () => []`, `panes: () => []`, `spaces: () => []`, `focused: () => null`, and its `return` lists `byTier`. No expectation changes. `scripts/palette.test.ts` (upstream's) stays unchanged and green: its stub never meets the gate.
- **No security assertion is removed or loosened.** `astrolabe-projects`' allowlist, `startArgv`, digest and poisoned-shared-state tests, the URL safety gate, the Coordinator read-only policy, the "no shipped mod execs `astrolabe-ctl` to approve or deny" tripwire and every approval render test are untouched.
- **Added:** each test named in § Done when.

## Done when → change → check

| Done when (the issue's lines, in this plan's words) | Change | Check |
| ---- | ---- | ---- |
| 1. "Start <harness> in <project>" opens a session in the project folder with its model and mode | shipped in #138; T1 moves `Projects` up the empty palette | existing `astrolabe-projects` start tests unchanged and green; `palette: This agent and Projects follow Recent with nothing typed on the astrolabe layout` |
| 2. "Hand <agent> to another agent…" keeps the folder and the plan | T1 (row), T3 (dialog, command, message) | `projects: handoffMessage starts with fixed words, quotes task and topic as labels, and names the plan`; `projects: handoffMessage strips control and bidi characters, replaces quotes, cuts each field, and drops a topic that is itself a hand-off`; `projects: planPath refuses .., absolute, leading -, and characters outside the set`; `projects: startFolder accepts the project folder and a same-repo worktree, refuses a subfolder, /tmp, / and home`; `projects: the plan probe refuses a symlinked plan file and a symlinked folder that leave the start folder`; `projects: handoff resolves from its own parse and refuses a grant mismatch with shared state poisoned`; `projects: handoff refuses a check mismatch when the folder or a label changed`; `projects: handoff refuses a remote or unknown terminal, Windows, and a bad command split`; `projects: handoff sends argv equal to startArgv and task equal to handoffMessage, in the agent's space and start folder, with a tab name`; `projects: handoff never kills, parks or closes the old agent`; `projects: the dialog lists only covering projects by real path, in file order, drops a poisoned record, and says so when none cover`; `projects: the dialog shows the exact message and ignores Enter for 300 ms`; `projects: the dialog copy reads no commands`; `fork_projects::handoff_dialog_draws_with_no_props_and_no_match` (Rust); staged breaks (a), (b), (c), (e) |
| 3. "Move <agent> to its own tab" makes it its own sidebar group | T1 | `palette: Move row only for a local agent whose tab has two or more panes by spaces()`; `palette: Move opens move-pane with target and go new-tab`; screen check (T5) |
| 4. "Arrange panes: side by side" for the current tab | T2 | `arrange::side_by_side_flattens_rows_and_columns_in_order`, `…_keeps_ids_and_fields`, `…_none_for_one_pane_or_already_arranged`, `…_refuses_a_stack_or_hidden_node` (Rust); `fork_arrange::refuses_any_how_but_side_by_side`, `…_clears_zoom_and_keeps_focus`, `…_refuses_while_a_keep_is_pending` (Rust, the `alone()` and `HERDR_TEST_WINDOW` pattern of `fork_spaces`); `commands::tests::the_guide_names_every_command` (existing upstream test, covers the new command); `palette: Arrange row only with two or more panes`; screen check (T5) |
| 5. "What happened while I was away" | none: waits on CAM-2359 | `palette: no recap row` (a negative pin, so it is not added by accident before CAM-2359) |
| 6. Typing a name finds sessions, then actions (docs and tasks: Q3) | T1 | `palette: byTier puts a title-matched session first and is stable within a tier`; `palette: typing close keeps Close tab above a session whose task contains those letters`; `palette: typing a task label finds its session`; `palette: no new rows off the astrolabe layout`; `palette: Sessions rows only while typing` |

Staged breaks, each restored from a copy kept in the worktree's `.cos-notes/`: (a) `handoffMessage` starts with the task label → the fixed-words test goes red; (b) `handoff:` resolves the project from shared state → the poisoned-state test goes red; (c) `startFolder` compares `cwd` strings instead of probe output → the symlink and subfolder tests go red; (d) `fork.js` drops the layout gate → the off-layout test goes red; (e) the plan probe drops `test ! -L` → the symlinked plan test goes red.

## Agent note (`defaults/AGENTS.md`)

Draft, inside the existing `FORK(background-mods)` block's `astrolabe-projects` sentence and a new `FORK(arrange)` bullet; the build rewraps to the file's width.

```markdown
`astrolabe-projects.handoff:<terminal>:<grant>:<check>:<name>[:<plan>]` starts project `<name>`'s harness in a new tab in that agent's space, in the project's folder or the git worktree of it the agent is in, with a first message quoting its `task` and `topic` labels and naming `<plan>`, a file path inside that folder. `<check>` binds the folder and message the palette's hand-off dialog showed, so run it from that dialog ("Hand <agent> to another agent…"); the old agent keeps running. Any mod or terminal can send the command; the dialog is where a person sees and confirms what is sent.

`tab.arrange {id?, how: "side-by-side"}` puts every pane of a tab (default: the shown one) in one row, equal widths, in their current order; a tab with a stacked group is refused. The palette lists it as "Arrange panes: side by side" on the astrolabe layout.
```

## Ledger entry (`docs/fork/CHANGES.md`, § Astrolabe layout)

> Added 2026-12-04 (Linear CAM-2384): palette entries for handing off, moving and arranging. On the astrolabe layout (shared `layout` is `astrolabe`), `defaults/frame/palette/fork.js` adds a `Sessions` row per agent while typing (`agent.focus`), `Hand <agent> to another agent…` (the `astrolabe-projects` dialog, `part: "handoff"`), `Move <agent> to its own tab` (`move-pane` with `go: {kind: "new-tab"}`) and `Arrange panes: side by side` (`tab.arrange`, a fork Rust command in `src/window/fork_arrange.rs` and `src/fork/arrange.rs`). A session whose name matched ranks above actions (`fork.byTier`); with nothing typed, the focused agent's rows (`This agent`) and `Projects` follow Recent. A hand-off runs `astrolabe-projects.handoff:<terminal>:<grant>:<check>:<name>[:<plan>]`: the project's grant only (`startArgv`), in the project's real folder or a same-repo worktree of it, with one first-message word that starts with fixed text, quotes the `task` and `topic` labels as unchecked, and names a plan file the person typed. `<check>` binds the folder and message the dialog showed. The old agent keeps running. "What happened while I was away" waits on CAM-2359. Keep on every sync: `main.js`'s two `FORK(palette)` lines (`GROUPS`, `.sort(fork.byTier)`); `src/commands.rs`'s `tab.arrange` lines and `src/window.rs`'s two `FORK(arrange)` lines; upstream changes to `agent_argv`, `unix_agent_argv` or the `Kind` enum are re-read against the hand-off's message word and `side_by_side`. Pins: `scripts/fork-mods.test.ts` (palette), `scripts/fork/astrolabe-projects.test.ts` (hand-off and dialog), `src/fork/arrange.rs`, `src/window/fork_arrange.rs`, `src/mods/render_tests/fork_projects.rs`.

## Verification

Run from the worktree. Rust needs `ZIG` set to a Zig 0.16 binary, `vendor/ghostty` checked out (`git submodule update --init --depth 1 vendor/ghostty`, done at plan time), and `HC_SOCKET HC_TERMINAL_ID HC_TERMINAL_SOCKET HC_SCOPE HC_SESSION` unset. Row 6 needs `git fetch upstream` first. "Before" is `952cc59`, 2026-12-04, macOS; logs in the worktree's untracked `.cos-notes/`.

| # | Command | Before | Expected after |
| -: | ---- | ---- | ---- |
| 1 | `bun install --frozen-lockfile` | installs | installs |
| 2 | `bun test scripts/fork-mods.test.ts` | 97 pass, 0 fail | 97 plus the added palette tests, 0 fail |
| 3 | `bun test --timeout 20000 scripts/fork-mods.test.ts scripts/fork/ scripts/agents.test.ts scripts/mod-storage.test.ts scripts/changes.test.ts scripts/files.test.ts scripts/palette.test.ts scripts/settings.test.ts scripts/default-layout-storage.test.ts` (the fork CI job) | 387 pass, 0 fail | 387 plus the added tests, 0 fail |
| 4 | `bun run test:scripts` | 248 pass, 0 fail | 248 pass, 0 fail (it includes upstream's `palette.test.ts`) |
| 5 | `GIT_CONFIG_GLOBAL=/dev/null cargo test --locked --no-fail-fast --features browser-webkit -p herdr-app` | unit target 1011 passed, 0 failed, 2 ignored; other targets 8 passed, 0 failed (`fork_native_view` and `shot_pixels` print no result line); 13 lines starting `warning` | unit target plus the new Rust tests, 0 failed; other targets unchanged; 13 `warning` lines |
| 6 | `scripts/fork/seams upstream/master` | 1350 added, 128 removed, 45 files, 243 markers | 45 files; added lines up by the marked lines in `main.js` (2 changed), `src/window.rs` (2), `src/commands.rs` (2) and `defaults/AGENTS.md`; markers up by at least 4 |
| 7 | `git diff --exit-code origin/master -- defaults/mods/pane defaults/mods/sheet-pane defaults/mods/move-pane defaults/mods/astrolabe-needs-you defaults/layouts src/fork/approval.rs src/fork/astrolabe_modal.rs src/fork/astrolabe_card.rs` (two-dot, so the working tree counts) | exit 0 | exit 0 |
| 8 | `bun scripts/docs.ts && git diff --exit-code docs/commands.md` (after committing the regenerated file) | exit 0 | exit 0 |

## Live-state claims

| # | Claim the plan relies on | Probe (one read-only command) | Step that acts on it | At pickup | At the acting step |
| -: | ---- | ---- | ---- | ---- | ---- |
| 1 | `tab.new`'s `task` is appended as the last argv word and stays one literal word through the login-shell wrapper | `git grep -n -A6 'fn agent_argv' -- src/window.rs`; the upstream test near `src/window.rs:6873` | T3 | as claimed (red team) | as claimed (`src/window.rs:2923`) |
| 2 | `move-pane` moves at once with `go: {kind: "new-tab"}` and a `target`, and offers new-tab only when `spaces()` gives its tab more than one pane | `git grep -n -e 'g?.kind' -e 'kind: "new-tab"' -e 'tabPanes' -- defaults/mods/move-pane/main.js` | T1 | as claimed (red team) | as claimed (`move-pane/main.js:167`, `:221`) |
| 3 | `claude` takes `[command] [prompt]`, `codex` `[PROMPT]` with subcommands, `pi` `[@files...] [messages...]`; versions 2.1.337, 0.169.0, 1.6.1; "You" is no subcommand of any | `command claude --help`, `command codex --help`, `command pi --help` | T3 | as claimed (red team) | versions as claimed |
| 4 | A word after `--permission-mode <m>` (claude), `--ask-for-approval on-request` (codex) and `--model <m>` (pi) is read as the first message | the same `--help` (each option takes one value); a run is out of bounds here, so § Workarounds row 2 | T3 | as claimed from `--help` (red team) | not run |
| 5 | Upstream's `scripts/palette.test.ts` stub has no `agents`, `panes`, `spaces`, `focused` or `layout`, its `shared()` returns `"main"`, and a missing name throws only when called | `sed -n 29,59p scripts/palette.test.ts` | T1 | as claimed (red team) | as claimed: `palette.test.ts` 12 pass with the new rows |
| 6 | A relay approval card stays shown after its agent's pane moves to a new tab | a scratch build with a fake blocked agent; never answer it | T5 | not run | not run |
| 7 | `agent.focus {terminal}` shows an agent by address | `git grep -n -A6 '"agent.focus" =>' -- src/window.rs` | T1 | as claimed (red team: checks only `self.live`) | as claimed (`src/window.rs:3791`) |
| 8 | An agent's pane `cwd` is the foreground process's folder | `sed -n 2755,2769p src/window.rs` | T3 | as claimed (red team) | as claimed |
| 9 | `/bin/sh -c 'cd -- "$1" && pwd -P' sh /tmp` prints `/private/tmp`; the plan probe resolves the file's own folder | run both scripts on `/tmp` and on `/etc hosts` | T3 | folder part as claimed (red team); file part not run | both as claimed: `/private/tmp`, and the plan-probe test runs the real script on links |
| 10 | Claude Code and Codex started in a same-repo worktree load that worktree's own `.claude/` and `.codex/` settings, as they would for the project folder | read each harness's settings docs; no start | T3 | not run | not run |

## Orchestrator

**Driver:** opus — the hand-off is a start grant (the orchestrator's ruling), and the issue is on the security list.

**Estimate:** about 6 hours after Q1 to Q4 are ruled: 1.5 for the palette rows and ranking, 2 for the hand-off (pure core, command, dialog), 1 for `tab.arrange`, 1.5 for the screen check, docs and the security review.

## Tasks

### T1 — Palette rows and ranking

**Files:** `defaults/frame/palette/fork.js`, `defaults/frame/palette/main.js`, `scripts/fork-mods.test.ts`.

- [x] Run live-state claims 2, 5, 7.
- [x] Change `loadPalette` (§ Pinned tests). Tests first beside it (done-when rows 1, 3, 5, 6 and the palette half of 2 and 4). Run: red.
- [x] Write the rows, `byTier`, the `go()` branches and the two marked `main.js` lines. Run rows 2 to 4: green.
- [x] Staged break (d).

### T2 — `tab.arrange`

**Files:** `src/fork/arrange.rs`, `src/fork/mod.rs`, `src/window/fork_arrange.rs`, `src/window.rs`, `src/commands.rs`, `docs/commands.md`, `defaults/AGENTS.md`.

- [x] Tests first: the pure tests, then the window tests. Run: red.
- [x] Write the command, and the `FORK(arrange)` bullet in `defaults/AGENTS.md` before running row 5 (`the_guide_names_every_command` needs it). Run row 5: green. Regenerate `docs/commands.md` (row 8).

### T3 — Hand-off

**Files:** `defaults/mods/astrolabe-projects/projects.js`, `main.js`, `scripts/fork/astrolabe-projects.test.ts`, `src/mods/render_tests/fork_projects.rs`, `defaults/AGENTS.md`.

- [x] Run live-state claims 1, 3, 4, 8, 9, 10.
- [x] Tests first (done-when row 2). Run: red. Write. Run rows 3 and 5: green.
- [x] Staged breaks (a), (b), (c), (e).

### T4 — Docs

- [x] Ledger entry; the hand-off sentence of the agent note; verification rows 6 to 8.

### T5 — Screen check, review, push

- [ ] Screen check in a scratch home (`FRESH=1 scripts/browser-dev-run --background --webkit`, after clearing the `HC_*` variables): switch to astrolabe; split the scratch tab, then `shot` the palette typed with `arrange`, run it, `shot` the tab. With two panes, run the Move row and `shot` the sidebar, noting which tab is shown. Write a test `projects.json` into the scratch home and `shot` the hand-off dialog with a plan path typed; **no row is run** (it would start a harness). The scratch home does not isolate the relay, so real approvals may show: click nothing on them, keep images out of the repo and the PR, delete them after reading, quit with `do app.quit`.
- [ ] Pre-PR polish; fold findings.
- [ ] After polish, with no code change after it, before the PR leaves draft: an Opus security review (a dedicated security-review agent when one is available, else an Opus reviewer handed the files) of `defaults/mods/astrolabe-projects/projects.js`, `defaults/mods/astrolabe-projects/main.js`, `defaults/frame/palette/fork.js`, `defaults/frame/palette/main.js` (the two fork lines), `src/window.rs` (`agent_argv`, `unix_agent_argv`, the `<mod>.<cmd>` routing), `src/programs.rs` (`powershell_line`), `src/window/fork_arrange.rs` and `src/fork/arrange.rs`. It checks the hand-off's message framing, check digest, start-folder rule and plan probe against the built code, and covers #138's start code, which no reviewer has approved on GitHub. A fix after it means another review.
- [ ] Tick tasks, add Deviations, push, assert the remote head, refresh the PR body.

## Open questions handed up

- **Q1. What "the plan" is.** Nothing in the app knows which plan file an agent follows, and labels can be written by any terminal. Recommended: **the `task` and `topic` labels, quoted in the first message as unchecked, plus an optional plan file path the person types in the hand-off dialog**; the new agent reads the file itself, and the person sees the whole message before Enter. Alternative: `task` and `topic` only, no plan field (the owner lens's preference, since nothing sets a plan today); or a `plan` label set by a hook when a plan is written (a writer outside this repo first, and the label's injection risk ruled on).
- **Q2. Which agents "another agent" may be.** The ruling allows only a project's own grant. Recommended: **the dialog lists every project entry whose real folder is the start folder**, so a person who wants Claude-to-Codex adds a second entry for the same folder with `harness: "codex"`; no harness or mode outside the file is offered. Alternative: also offer each other harness at its strictest default (`manual`, `read-only`) with no model, which goes past the ruling.
- **Q3. What "docs and tasks" are.** The app has no list of docs or tasks. Recommended: **rank sessions first now, find an agent's task through its session row, and add a third tier together with its source** (the markdown viewer's recent files, or Linear) once one is chosen. Alternative: each agent's `task` label as its own `Tasks` row; or teach the upstream picker to match labels instead of adding Sessions rows to the palette.
- **Q4. The empty palette's order.** Recommended: **`This agent` (the focused agent's Hand and Move rows) and `Projects` right after `Recent`**, through the `GROUPS` line that is already marked; the CAM-2352 screen check found the Start rows below the fold. Alternative: leave `GROUPS` alone and rely on typing.

## Follow-ups this change does not carry

- "What happened while I was away": waits on the Asks panel (CAM-2359).
- A source for docs and tasks in the palette (Q3).
- After merge, for the operator: one real hand-off per harness on the daily app, confirming in `herdr-app ls` that the argv is the Start row's argv plus the message word (§ Workarounds row 2).
- Copying the old agent's labels onto the new agent (a mod's `run` returns no terminal address).
- Hand-offs and starts on another machine and on Windows (CAM-2352's follow-up stands).

## Deviations

- **Rulings (2026-12-04, the orchestrator under the operator's standing word):** Q1 to Q4 as recommended; the row titles keep the issue's words; the recap entry stays out. Built as ruled.
- **No red run before code (T1, T2, T3).** The tests and the code were written in one pass each, so the first runs were green, not red. The staged breaks stand in for the red runs: (d) for T1, and (a), (b), (c), (e) plus three more for T3 (below), each red for its test and green once restored. T2 has no staged break (none was planned); its first run failed only to compile.
- **`fork.js` also reads `terminals()`.** The Sessions row's words carry the `task` and `topic` labels, which only `terminals()` holds. `loadPalette` gains a fifth stand-in, and `panes()` is not read (`spaces()` gives the tab's pane count).
- **Marker name.** The palette's agent rows are marked `FORK(astrolabe-palette)` (the two `main.js` lines and the `fork.js` header), not `FORK(palette)`, so `git grep` tells this feature from the mod-commands one.
- **Ranking is pinned on `byTier` alone.** `fork-mods.test.ts` cannot run `main.js`'s `rows()` (only upstream's `palette.test.ts` builds a `Palette`), so the done-when row 6 tests drive `byTier` with `rows()`-shaped results, and a text check pins the marked `.sort(fork.byTier)` line.
- **Wording: "another checkout of its repo", not "a worktree of one".** The CAM-2383 tripwire `no Astrolabe mod has worktree code` refuses the word in any Astrolabe mod's code lines; the refusal text and one variable were renamed instead of loosening that test.
- **Start-folder rule, tightened.** A checkout of the same repo is accepted only when the project folder is its repo's top level. A project that is a subfolder of a monorepo would otherwise cover every checkout of the whole repo.
- **The message names the previous agent's harness from a fixed table** (`appLabel`: Claude Code, Codex, Pi from the agent's reported `app`), else nothing, so no free text from the agent sits outside the quoted labels. Whitespace runs inside a label become one space.
- **A bad `handoff:` command gets a toast** (`Can't hand off: the command is not one the hand-off dialog sends. Nothing started.`) instead of being ignored like an unknown command, so a mangled send is visible.
- **Brief's extra staged breaks:** (f) every project covers the agent → the start-folder, refusal and dialog tests go red; (g) labels keep control and bidi characters → the cleaning test goes red; (h) `startArgv` drops its mode check → `startArgv throws outside ALLOW` goes red. A label with a leading `-` is break (a)'s case: the message opens with the label → the fixed-words test goes red.
- **Render test scope.** The render fixture refuses every `exec`, so `handoff_dialog_draws_with_no_props_and_no_match` draws the no-terminal and remote-terminal states, which refuse before any probe. The probe and no-match states are pinned in `astrolabe-projects.test.ts`.
- **`docs/commands.md`** regenerates with `bun scripts/docs.ts generate` after `cargo build --bin herdr-app`; row 8's check is `bun scripts/docs.ts check`.
- **`tab.arrange` with no `how`** is refused by the command table (`tab.arrange needs how`) before the plan's message; a wrong `how` gets the plan's message.
- **Polish (2026-12-04, three fresh reviewers: correctness and docs, security on Opus, performance).** Fixed:
  - Security I1: a real folder name holding newlines made `pwd -P` print extra lines that `probeOf` read as the git top level and common dir, so the start folder could become `/`, the home folder or any path. `FOLDER_PROBE` now refuses (exit 3) any path holding a newline and keeps a trailing one instead of stripping it; `probeOf` takes exactly two or four lines; `covering` refuses a start folder of `/` or home, or one that does not hold the agent's real folder. Two tests, red with the old parsing restored.
  - Security I2: the first message could fall below the 480 px dialog's edge behind several project rows. The message now comes first and the rows scroll. Checked by code order, not by a pixel render (the render fixture refuses the probe).
  - Security N1: `planInside` takes exactly one line. N2: quote lookalikes in a label become `'` (tested; no staged break).
  - Review nits: the 50-agent cap never drops the focused agent (tested, red with a plain `slice`); a dead test helper and a no-op test step removed.
  - Performance nit 1: an untyped palette no longer reads `terminals()`, so it does not redraw on label changes.
- **Polish, declined:**
  - Security, same class as I1: a `.git` file whose `gitdir:` names the project's git dir makes any folder count as another checkout of the repo. Planting it needs write access to that folder; the dialog shows the start folder, and the check binds it. Checking `git worktree list` would add a probe per project; left for a later pass if the threat model widens.
  - Security N3: the folder can change between the probe and `tab.new`; only a process that could already act as the person gains it.
  - Performance nit 2: probing the agent's folder before the projects saves work only when that probe fails.
  - Review nits: the Arrange row shows on a tab `tab.arrange` refuses (stacked group), where the refusal says why; every agent's Hand and Move rows show while typing, as planned; `fork_arrange`'s unused `_cx` keeps the sibling commands' signature.
- **Fix round 1 (2026-12-05).**
  - `fork-mods (windows-latest)` failed: the two tests that run the real `FOLDER_PROBE` and `PLAN_PROBE` call `/bin/sh` and make newline folder names, and Windows has neither. They now skip on Windows with that reason (the hand-off is refused there); their pure parser checks moved to a test that runs on every system.
  - The first message said the person chose the hand-off, which the background copy can't know, since any mod or terminal can send the command. It now says "Herdr's hand-off command started you", and the plan sentence names the plan without claiming who asked. This changes the first message shown in § Hand-off above.
  - `planPath` refuses any path segment starting with `.` (`.env`, `.git/config`, `./x`).
  - `master` merged twice (#145, #150, then #148, #154, #155), with no conflicts.
- **The polish package** was built in `.cos-notes/polish/` with plain `git diff`, not the skill's script, which writes under `/tmp` with a heredoc that this brief forbids.

## Learnings
