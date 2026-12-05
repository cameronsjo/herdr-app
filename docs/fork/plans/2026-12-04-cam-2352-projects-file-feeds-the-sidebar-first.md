---
status: in-progress
next: "review at head → ready flip by the orchestrator → merge by the operator"
branch: cam-2352-featherdr-app-projects-file-feeds-the-sidebar-first
pr: "#138"
updated: 2026-12-04
approved_session_id: "—"
date: 2026-12-04
session_id: 16235fb9-602e-4155-8e88-32536230b68b
model: claude-opus-5-5
harness: claude-code
machine: cf6e768835c7
---

# A projects file feeds the sidebar, first open and palette starts (CAM-2352)

## Context

The operator wants one file to list their projects, and three places to read it: the sidebar's order, what the main area shows when nothing is open, and the defaults a palette start uses (Linear CAM-2352; decisions doc numbers 27, 10 and 12; screens 22 and 2; all private, cited by number only). The orchestrator's rulings add: the `mode` field is a grant, so the plan states which modes the file may carry, refuses the rest visibly, and says who can write the file; say "pane", never "tile".

Base: this branch was cut from `origin/master` at `5f8bb8c`; the build merged `origin/master` at `8c783b8` (#137) first, and every "before" count below is taken on that merge.

Rulings (the orchestrator's, 2026-12-04): Q1 no forgectl, a start runs `command <program>` (the forgectl follow-up is CAM-2422); Q2 Pi allowed as a stated exception labelled `no permission control`; Q3 schema and a generic sample only, no private project names or folders in this repo, the real list is CAM-2423, no seed-once logic, and done-when line 8 is met outside this repo; Q4 "Other…" on the first-open view only. The two declined security findings stand; the diff review rules on both.

## What already does part of this

- **Reading and watching a JSON file in the app home, as a background mod: `outside-agents`.** `defaults/mods/outside-agents/main.js` makes its folder under `appHome()`, writes a README there only when it is missing and the folder is not a symlink (`test -L`), watches the folder before its first read, re-arms the watch after each batch, retries every 5 s after a failure, keeps its last list in shared state, and runs with no layout block through `BACKGROUND` in `src/window/fork_mods.rs`. The new mod takes this shape.
- **Compare-and-swap writes: `writeTextFile(path, text, expected)`.** `src/mod_files.rs` `write()`: with `expected` set, it refuses when the current text differs ("The file changed outside Herdr…"), writes a temporary file, checks again, then renames it over the target, so a reader never sees half a file from that path. With `expected` null it opens the file with `create_new` and writes in place, so a watcher can read a half-written new file. There is a narrow window between the last check and the rename in which an editor's save is overwritten, and an editor holding an old buffer can later save over an append; the mod cannot close either.
- **Going to a folder's space or making one: `open-folder`.** `defaults/mods/open-folder/main.js` `existing()` finds this computer's space made in a folder or whose first terminal is in it (it counts local spaces only), and `normal()` expands `~` with the local `home()` before `space.new`. The new mod adapts both (Workarounds): it adds the machine to the match and expands `~` itself.
- **Starting an agent today passes the command and nothing else.** `defaults/mods/new-menu/main.js` `startAgent` runs `tab.new {space, argv: agent.run}` with `defaults/programs.json`'s `run` (`["claude"]`, `["codex", "--no-daemon"]`, `["pi"]`). Upstream's `worktree` and `win98` mods also pass `argv`; no mod passes a model or a mode.
- **A start runs through the person's login shell.** `agent_argv` in `src/window.rs` wraps every local argv as `<$SHELL> -lic '"$@"; exec "$0" -li' <$SHELL> <argv…>` on macOS (`unix_agent_argv`; fish uses `command $argv[2..]`; an unknown shell gets `/bin/sh -c`), and a start on another machine goes through `remote_shell::launch`, which does the same there. The argv words stay quoted positional parameters, so no word from the file is parsed as shell code. But in zsh and bash `"$@"` calls a shell function, and on this machine `claude` is a zsh function that runs `forgectl launch` (`whence -w claude` → `claude: function`), which adds `--allow-dangerously-skip-permissions` from forgectl's `allow_danger = true`. `command <program>` as the first two words skips functions in all three wrappers.
- **forgectl already ranks and refuses modes.** `cameronsjo/forgectl` at `2a6a60b4`, `docs/commands/launch.md` and ADR-0010: worker launches refuse Claude's `dontAsk` and `bypassPermissions`, allow `auto` only behind a per-machine opt-in and a hardening floor, and refuse Codex's `danger-full-access` and `never`. Pi takes no permission flag ("pi has no permission or sandbox flag, so it runs with pi's own config and extensions"). Its `[[launch.project]]` blocks set model and mode per folder by longest path prefix, with no display order. There is no per-invocation flag that turns `allow_danger` off.
- **The installed harnesses' flags.** Claude Code 2.1.337 lists `--permission-mode` choices `acceptEdits`, `auto`, `bypassPermissions`, `manual`, `dontAsk`, `plan` (no `default`; forgectl still accepts `default` as the same posture as `manual`), and `--model`. Codex 0.169.0 has `--sandbox read-only|workspace-write|danger-full-access`, `--ask-for-approval on-request|never`, `--no-daemon`, `--model`. Pi has `--model <pattern>` and no permission flag.
- **The palette lists mod commands from a fork file.** `defaults/frame/palette/fork.js` adds each mod's static `mod.json` commands; `main.js` reaches it through lines marked `FORK(palette)`. One entry per project needs a few lines there.
- **`sheet-side` already writes space order.** `defaults/mods/sheet-side/spaces.js` `ordered()` moves each worktree space under the first space of its repo with `space.move`, and waits 1 s and for every touched machine's layout to be `ready` before retrying a move that lost a sync conflict. `space-groups` moves a space and its worktree spaces as one block.
- **The relay starts nothing.** `cameronsjo/astrolabe` at `dc0af8a`: `astrolabe-ctl` takes `status`, `ps`, `stop`, `kill`, `approve`, `deny`, `pane-url`, `handoff`.
- **Upstream has no projects concept.** The main area's empty state is Rust (`src/window.rs`, the `Content::Context` arm's `None` branch, "No space open"), and a `stack` with `layout.select` already hides and shows a `{"tab": "active"}` block (the comment above `shows_tab()`; `defaults/AGENTS.md` § layout node types). Shared state persists in `<app home>/shared.json`, and any mod can read or set any key (`src/mods.rs` `setShared`).

## Settled from code

- **What "first open" is today.** With no tab to show, `src/window.rs` draws "No space open" and a hint in the `{"tab": "active"}` block (the astrolabe layout's `main`). The frame's welcome is a different, one-time window. This plan reads "first open (nothing running)" as: no space has a tab.
- **How a mod reads and watches a file under `~/.config`.** `readTextFile` returns the text or null when missing, and throws otherwise. `watchFolder` resolves the folder first (`canonicalize` in `src/files.rs` `next_change`), so it fails on a missing folder; the mod makes the folder before the first watch and retries every 5 s while it cannot. A batch naming the folder itself means the watch overflowed.
- **What happens on a partial write.** An editor that rewrites in place, and this mod's own `create_new` writes, can fire a watch event on a half-written file. A failed parse is read again after 300 ms before it counts as bad; until a read parses, the last good list stays in use.
- **What a palette start passes to a harness today.** Nothing: there is no palette start. The only start path is `new-menu`'s `tab.new {space, argv}`, which reaches the login-shell wrapper above.
- **How "Other…" writes the file safely.** § "Other…" below: the raw JSON is edited, the result must parse with the new project accepted, and the write is compare-and-swap with one retry.

## Goal

`~/.config/herdr-app/astrolabe/projects.json` lists the operator's projects in display order. On the astrolabe layout, the sidebar keeps project spaces in file order, the main area shows one pane per project and "Other…" when no space has a tab, and the palette offers "Start <harness> in <project>", which starts that project's harness with its model and an allowlisted mode. Anything outside the allowlist is refused with a visible message.

## The file

Path: `<app home>/astrolabe/projects.json`; the app home is `$HERDR_APP_HOME`, else `$XDG_CONFIG_HOME/herdr-app`, else `~/.config/herdr-app` (`app_dir()` in `src/mods.rs`; kept at mode 0700 by `write_workspace()`).

The shipped sample (`projects.sample.json`) is generic (Q3): a `defaults` of claude, opus, manual and two `~/Projects/example…` projects, one of them codex read-only.

Rules, stated by `projects.schema.json` and enforced by `projects.js` `parse`:

- **Top level:** `$schema` (kept, not read), `defaults` (optional), `projects` (required, an array). Any other top-level key, not JSON, over 64 KiB, or more than 50 projects makes the file **bad**: the last good list stays, with one message.
- **A project:** `name` (required, 1 to 40 characters of letters, digits, space, `.`, `_`, `-`; unique ignoring case; the first one wins), `folder` (required; starts with `/`, or `~/` when there is no `machine`; no control, format or bidi characters, the set `outside-agents` `clip` drops), `machine` (optional, 1 to 64 characters of `A-Z a-z 0-9 . _ -`), `harness`, `model`, `mode` (optional, falling back to `defaults`, checked against § The mode grant).
- **A refused project** (an unknown key, `worktree` included, or a bad name, folder or machine) is still drawn on the first-open view, labelled by position (`Project 3: unknown key "folde". Allowed: name, folder, machine, harness, model, mode.`), opens nothing, and is left out of the sidebar order and the palette. A project whose only fault is its harness, model or mode is **openable but not startable**: its pane opens its space and says why it has no start.
- `defaults`: `harness`, `model`, `mode`, each optional and checked the same way; a bad value refuses the start of every project that falls back to it. An unknown key in `defaults` makes the file bad. A default mode that is allowed for some harness but not for a project's harness gives that project its harness's own default (`manual`, `read-only`, none for Pi).

## The mode grant

A mode in the file reaches a harness's command line, so the file may carry only modes in which the harness asks the person before it edits outside what the mode names. Per harness (`projects.js` `ALLOW` and `startArgv`):

| Harness | `mode` values allowed | Shown as | argv the mod sends |
| ---- | ---- | ---- | ---- |
| `claude` | `manual` (also written `default`), `plan`, `acceptEdits`; absent means `manual` | asks first, plan only, accepts edits | `command claude [--model <m>] --permission-mode <manual\|plan\|acceptEdits>` |
| `codex` | `read-only`, `workspace-write`; absent means `read-only` | read-only, writes as Codex config allows | `command codex --no-daemon [--model <m>] --sandbox <mode> --ask-for-approval on-request` |
| `pi` | none: the field must be absent | no permission control | `command pi [--model <m>]` |

- **Refused:** every other value, among them Claude's `auto`, `dontAsk` and `bypassPermissions`, Codex's `danger-full-access` and `never`, a sandbox value that is not one (`untrusted`, `full-auto`), any mode on a `pi` project, any harness but the three, and a `model` not matching `^[A-Za-z0-9][A-Za-z0-9._:/\[\]-]{0,79}$` (it can never begin with `-`). A project with a `machine` gets no start in this change (Q4's alternative; § Follow-ups), so no file value reaches `remote_shell::launch`.
- **`startArgv` checks its own input against `ALLOW` and throws** on anything outside it; it never relies on a caller having parsed first. The staged break for the allowlist is made in `startArgv`.
- **`command` is the first word** (recommended answer to Q1), so a shell function or alias named `claude`, `codex` or `pi` (the operator's `claude` → `forgectl launch`) does not run, and nothing adds `--allow-dangerously-skip-permissions`. The program still comes from the login shell's `PATH`, and the person's shell profile still runs before it, as for every agent the app starts. The words after `command` are only the table's flags, the model and the mode: never `programs.json`'s `run`, an environment prefix, `--dangerously-skip-permissions`, `--allow-dangerously-skip-permissions`, `--dangerously-bypass-approvals-and-sandbox`, `--full-auto`, Codex's `-c`/`--config`, `-p`/`--profile` and `--enable`, or Pi's `--approve`/`-a` and `-e`/`--extension`. A login profile that redefines `command` itself defeats the prefix; the operator's profile is trusted, as for every start. Under fish the wrapper already prefixes `command`, so the argv runs as `command command <program>`: on macOS that reaches `/usr/bin/command`, which skips functions; where no such program exists the start fails to run. Either way it never runs looser. The argv tests pin the exact arrays, including `--ask-for-approval on-request`.
- **The folder is part of the grant.** It becomes the agent's working folder and decides which project settings, hooks, MCP servers and instructions it loads, which can let a mode run more without asking than its name says. So the folder is shown wherever a start is offered: the first-open pane draws it, and the palette title adds it when its last part differs from the project's name (`Start Claude Code in forgectl (~/evil) · asks first · opus`).
- **Who can write the file:** the operator's account. It sits in the app home, mode 0700, beside `mods/`, whose code runs inside the app, and the app's socket is owner-only (`src/browser/socket.rs`, `src/control.rs`). Any process running as the operator could already write a mod or run `herdr-app do tab.new --argv …`; the file adds no path to start a looser agent than those. The allowlist stops the confused-deputy case: a file written by an agent or a careless edit turning the operator's own click into a permissive start. If `projects.json` is a symlink (a dotfiles checkout), whoever can write the link's target writes the grant; the schema's description says so, and the allowlist still holds. The schema's description also repeats `outside-agents`'s rule: never grant a sandboxed agent the app home.
- **The grant shown is the grant run.** The palette entry runs `astrolabe-projects.start:<name>:<grant>`, where `<grant>` is an 8-hex digest (`projects.js` `grant`) of the project's harness, model, mode, folder and machine. The background copy resolves `<name>` only in a list this process parsed from the file, never from shared state; with none yet (a fresh start with a bad or missing file) every start is refused (`Can't start <name>: projects.json has not been read since Herdr started.`). It refuses when the digest it computes differs from `<grant>` (`projects.json changed since the palette opened; open it again`), and only then calls `startArgv`. A list another mod writes into shared `astrolabe.projects` can at most change what the palette displays; it cannot change what starts.
- **No start happens without a person or a script asking.** Loading, watching, reordering, drawing and "Other…" never pass an `argv`. A start runs from the palette entry, or from `herdr-app do astrolabe-projects.start:<name>:<grant>` through the owner-only socket. `send_command` returns ok even when the background copy is not running, so a script cannot tell a start happened from the command's exit; the agent guide says so.

## Shared state

The background copy publishes; the first-open view and the palette only read.

- `astrolabe.projects`: `{ "path": <file path>, "message": <string or null>, "projects": [ { "position", "name", "folder", "shownFolder", "machine", "openable", "startable", "exists", "harness", "harnessName", "model", "mode", "modeShown", "grant", "reason" } ] }`, every string already cut to its rule. Replaced on each good read; on a bad or missing file only `message` changes. Its "last good list" survives a restart through `shared.json` for display only.
- `astrolabe.projects.order`: which space belongs to which project and the file order last applied, so a restart, a drag or a `cd` moves nothing.

## Sidebar order (T3)

The astrolabe sidebar's list is upstream's `sheet-side`, which draws spaces in core order and already nests worktree spaces under their repo's first space. The mod does not edit `sheet-side`; it moves spaces with `space.move`, on the astrolabe layout only.

- **The only rule it enforces: project spaces appear in file order relative to each other.** Other spaces, worktree spaces among them, are never moved by this mod, so `sheet-side`'s nesting and the person's placement of non-project spaces stand, and the two writers do not take turns.
- **When it moves anything:** when a project space first appears, and when the file's project order changes. The project spaces then fill the positions project spaces already hold, in file order (so a new one lands between its neighbours in file order, and non-project spaces never move). Never on a tick that changed neither, never after a restart (`astrolabe.projects.order`), and never because a terminal's folder changed: whether a space belongs to a project is decided once, when the space appears (made in the folder, or its first terminal there at that moment, on the project's machine).
- **How:** `orderMoves(current, wanted)` returns `[{id, index}]`, index from 1, applied in order (the `space-groups` `moves` convention), and none when the order already holds. Like `sheet-side`, it waits 1 s and for each touched machine to be `ready` before retrying moves that did not take.
- A person who drags one project space past another keeps that order until the next file-order change or a new project space.

Projects with no open space do not show in the sidebar; they show on the first-open view and in the palette. CAM-2380's tree decides how they appear later.

## First open (T4)

- **Layout edit, `defaults/layouts/astrolabe.json` (a fork file):** `main` becomes the first child of a new stack `work-main`, whose second child `first-open` is a block with content `{"mod": "astrolabe-projects", "props": {"part": "first-open"}}`. The stack takes `main`'s place in the `sheet` row; `main` keeps every property; the stack's `active` is `main`. The layout's `terminal_menu` stays `astrolabe-menu`.
- **One owner, one test.** The background copy alone switches the stack, on a 500 ms timer, with one predicate: `noTab = !spaces().some(s => (s.tabs ?? []).length > 0)`. It acts only when the shown layout has a stack `work-main` (so an edited copy without it, such as `astrolabe-edited.json`, gets nothing), not in its first 2 s after start, and only after `noTab` holds on two ticks in a row, so a window still loading its spaces does not flash first-open. It calls `layout.select` only when `layout()`'s `work-main.active` differs from what the predicate wants (live-state claim 5). After any `space.new` or `tab.new` it runs itself (a pane click, "Other…", a start), it selects `main` at once. The first-open view also selects `main` when it renders and sees a tab, which covers a tab made while it is shown.
- **What it draws.** A heading line, `Projects from <path>` (dim). The file's message, when there is one. One pane per project in file position order: the name; the folder (home shown as `~`); the machine when set; a line saying what a click does (`Opens a shell here`); a dim line `Start: <harness> · <mode shown> · <model>, from the palette (<palette key>)` with the key read from the key listing as the "No space open" hint does, or `No start: <reason>`, or for a refused entry its position and reason and no click. A local folder that does not exist (`test -d` once per load) shows `Folder not found` and opens nothing. Then the "Other…" pane. No motion beyond opacity, size and position.
- **A click on a project** goes to its space or makes one: `space.new {name, folder: <~ expanded locally>, machine}`, no `argv`. It starts a shell, as `open-folder` does; starting an agent is the palette's.
- **When the mod is not running and a tab stays hidden,** the way back is `herdr-app do layout.select --stack work-main --child main`. It is in the agent guide and the ledger; `layout.reset astrolabe` also works but moves an edited layout aside.

## "Other…" (T5)

1. `pickFolder`; nothing chosen: stop.
2. A folder already listed (same machine, same folder after `~` expansion): open that project instead.
3. Read the file. Bad: stop with `Fix projects.json before adding a project: <reason>.` Missing: start from an empty `projects` list; shared state, which any mod can write, never reaches the file. The toast then says `projects.json was missing; it now lists only <name>.`
4. Edit the **raw** parsed JSON: push `{"name": <the folder's last part cut to the name rules, else "project", with " 2", " 3" … when taken>, "folder": <home written as ~>}` onto `projects`. Every other key and every existing entry, refused ones included, keeps its value; `$schema` stays.
5. Serialize canonically (two-space indent, one project per line) and run `parse` on the result: the new project must be accepted and the file must stay good (under 50 projects and 64 KiB), else stop with the reason.
6. Write with `expected` set to the text read (null when missing). Refused because the file changed: read again and redo from step 3 once, then stop with `projects.json changed while adding <name>. Try again.`
7. Show once `Added <name> to projects.json. Edit it to set harness, model or mode.` and open its space.

The schema's description says "Other… rewrites this file with two-space indent; content and order are kept".

## Messages

A message is shown on the first-open view at once, and as an `error` toast only after the same problem has lasted 2 s (an autosaving editor passes through broken states). Toasts are sent only while the astrolabe layout is shown; a problem found off it shows when the person switches to it.

| State | Text (draft) |
| ---- | ---- |
| Missing, with a last list | `<path> is missing. Herdr shows the list it last read. Copy projects.sample.json in the same folder to projects.json, or save {"projects": []} there to show no projects.` |
| Missing, no last list | `<path> is missing. Copy projects.sample.json in the same folder to projects.json, or use Other… to start a new list.` |
| Not JSON | `<path>, line <l>, column <c>: <reason>. Herdr keeps using the list it last read until the file is fixed.` |
| Unknown top-level key | `<path>: unknown key "<key>"; allowed: $schema, defaults, projects. …` (same tail) |
| Too big, too many | `<path> is <n> KiB, over the 64 KiB limit.` / `<path> lists <n> projects; the limit is 50.` (same tail) |
| A refused entry | `Project <n> ("<name>"): <rule>.` For example `mode "auto" is not allowed for claude (allowed: manual, plan, acceptEdits)`, `name already used by project 2; names must differ ignoring case`. |
| "Other…" refused | `Fix projects.json before adding a project: <reason>.` / `projects.json changed while adding <name>. Try again.` |
| A start refused | `Can't start <name>: <reason>.` |

## Approvals

No file that draws, routes or answers an approval changes. The stack around `main` is the only approval-adjacent change.

| Surface | Before | After |
| ---- | ---- | ---- |
| Sidebar needs-you block: card, Review, Deny | shown | unchanged, in both stack states |
| Folded sidebar: the count | shown | unchanged |
| Dock badge (the background copy of `astrolabe-needs-you`) | counts it | unchanged |
| Needs you pane | in a tab, in `main` | unchanged; while no space has a tab the main area shows the first-open view, and a Needs you pane cannot exist then because it lives in a tab |
| + menu "Needs you" row, `astrolabe-needs-you.open` | opens the pane | unchanged; when that makes the first tab, the next 500 ms tick selects `main`. If `astrolabe-projects` is not running, the pane stays behind the first-open view until the recovery command above |
| Review window (the only Approve) | opens from Review | unchanged |

## Loop

| Thing created | Opened by (surfaces) | Closed by (surfaces) | Who closes |
| ---- | ---- | ---- | ---- |
| `projects.schema.json`, `projects.sample.json` | T2, written when missing and the target is not a symlink; rewritten (compare-and-swap) when the shipped text changed | existing — app-owned; the operator may delete them, and the next start writes them again | the mod |
| A project entry added by "Other…" | T5 | existing — the operator deletes the line | the operator |
| Shared `astrolabe.projects`, `astrolabe.projects.order` | T2, T3 | existing — replaced by each good read and each applied order; saving `{"projects": []}` empties both | the mod, the operator |
| The `work-main` stack's selected child (kept in `layouts/.state/`) | T4 | existing — re-selected by the mod on each change of state; `herdr-app do layout.select --stack work-main --child main` | the mod, the operator |

Spaces and agents a person opens or starts are theirs, closed as any space or agent is.

## Workarounds

8 workarounds (2 rows, 6 minor), 8 on platforms the operator owns. Highest owned: the stack switch from a timer, Kept reliability 1×3 = **3**, kept, mitigated by T4. Approval files no issues.

| Workaround | Limit, checked by | Owner | Kept | Fixed | Route |
| ---- | ---- | ---- | ---- | ---- | ---- |
| The background copy switches the `work-main` stack from a 500 ms timer | a copy with no block gets no render calls (`src/window/fork_mods.rs` header) and mods have no "tabs changed" event; read both | owned | reliability 1×3 = 3: if the mod is not running while first-open is selected, a new tab, a Needs you pane included, stays hidden until the recovery command | maintainability 1×2 = 2: a marked seam in the `None` arm of `src/window.rs` drawing a named mod instead of "No space open" | kept, mitigated by T4 (the view's own render-time switch back, the immediate switch after the mod's own starts, the recovery command in the agent guide and ledger) |
| `command <program>` as the first argv words, so a shell function cannot reroute a start | the login-shell wrapper calls functions (`unix_agent_argv`, `remote_shell::launch`); read both | owned | reliability 1×2 = 2: a start skips the operator's `claude` wrapper (forgectl's binary pin, environment and effort) | n/a for this change: the alternative is Q1's routing through forgectl, a product decision | kept (Q1 ruled: `command`, never forgectl) |

Minor: adapting `open-folder`'s `normal()` and `existing()` into `projects.js`, with the machine added (1×1; a mod cannot import another mod's file, `docs/fork/CHANGES.md` § Astrolabe layout); ordering with `space.move` from outside `sheet-side`, project spaces relative to each other only (1×1; `sheet-side/spaces.js` takes no order input); one palette entry per project through `fork.js` (1×1; `mod.json` commands are static, `commandsOf`); scoping by the `work-main` stack and `terminal_menu === "astrolabe-menu"` (1×1; `layout()` gives no layout file name); the 300 ms re-read of a half-written file and the 2 s first look and 5 s retry from `outside-agents` (1×1; watch events carry no "write finished", and `watchFolder` fails on a missing folder); `exec("test", ["-L", …])` before writing the schema and sample (1×1; mods have no `lstat`, `outside-agents` `names()` comment).

## Alternatives declined

- **A fork Rust seam that draws a mod in place of "No space open"** — needs a marked line in `src/window.rs` and a fork-side table; the stack uses upstream's own primitive and no Rust.
- **Editing `sheet-side` to sort by the file** — fork lines in a large upstream mod every sync re-ports; `space.move` keeps the order in core.
- **Enforcing project spaces before all other spaces** — would fight `sheet-side`'s worktree nesting on every pass.
- **A separate "Projects" list in the sidebar** — CAM-2380's tree replaces the sidebar.
- **Building the argv from `programs.json`'s `run`** — a personal override could add any flag to a project start.
- **forgectl's `[[launch.project]]` as the list** — longest-prefix override blocks with no display order, in TOML, which no mod parses. Whether forgectl should own model and mode is Q1.

## Panel

Panel: plan-reviewer (conflicts and drift), plan-reviewer (task defects), red-team-reviewer, security-posture-reviewer (Opus), owner-lens reviewer, user-experience-reviewer ran — 70 findings, 61 folded in, 5 declined, 4 handed up as Q1 to Q4 (see Panel review — findings declined)

The red team's two blocking findings changed the mode grant: a start runs through the login shell, where the operator's `claude` function reroutes to `forgectl launch` with `--allow-dangerously-skip-permissions` (now `command <program>`, Q1), and Claude 2.1.337 has no `default` mode (now `manual`). The security seat's poisoned-shared-state finding moved every start onto the background copy's own parse with the shown mode checked. The rewritten plan has not been through a second panel round.

## Panel review — findings declined

- **Drop the 50-project and 64 KiB caps (YAGNI)** — kept: they bound the parse and the palette, and the issue's file has five entries.
- **Refuse to read a symlinked `projects.json`** — a dotfiles checkout is a likely home for it (Q3); the schema states that a link hands the grant to the target's writers, and the allowlist still caps it.
- **Have the palette re-check each shared record against the allowlist** — `fork.js` cannot import `projects.js`, and a third copy of the table drifts; the start re-checks against its own parse and the shown mode instead, so a poisoned record can change only what is displayed.
- **Rename "Other…" to "Other folder…"** — the issue's word; kept.
- **Use the feature on the daily app inside this change** — this session never restarts the running app; moved to § Follow-ups for the operator after merge.

## Global constraints

- The file never starts anything by itself; only the palette entry or `herdr-app do astrolabe-projects.start:<name>:<mode>` starts an agent, after `startArgv` checks the allowlist.
- No mode outside § The mode grant reaches an argv; no test asserting a refusal is removed or loosened.
- No worktree is made, tracked or removed; the file has no worktree field.
- Everything visible (order, stack, palette entries, toasts) acts only on the astrolabe layout; the background copy idles elsewhere.
- The block copy of `astrolabe-projects` reads no commands (the background copy owns them, as with `astrolabe-needs-you`).
- Not edited: `defaults/mods/pane/`, `defaults/mods/sheet-pane/`, `defaults/mods/sheet-side/`, `defaults/mods/space-groups/`, `defaults/mods/new-menu/`, `defaults/mods/open-folder/`, `defaults/mods/astrolabe-needs-you/`, `src/fork/`.
- Every fork line in an upstream-owned file is marked `FORK(<feature>)`.
- Rust runs and dev builds use an isolated home; never stop or restart the running app or `herdr-core`.
- Design rules: no key approves; the panes start nothing, so a start has only its palette entry and no button; "pane", never "tile"; motion uses opacity, size and position only.

## Files to edit

| File | Owner | Change |
| ---- | ---- | ---- |
| `defaults/mods/astrolabe-projects/mod.json` | fork, new | `place: none`, title; no `commands` |
| `defaults/mods/astrolabe-projects/projects.js` | fork, new | pure, no `herdr` import: `parse` (with line and column), `ALLOW`, `startArgv`, `canonical`, `append`, `belongs`, `orderMoves`, `expandHome` |
| `defaults/mods/astrolabe-projects/main.js` | fork, new | background copy: schema and sample, watch, last good list, messages, sidebar order, stack switch, `start:`; block copy: the first-open view and "Other…" |
| `defaults/mods/astrolabe-projects/projects.schema.json` | fork, new | JSON Schema of § The file; `harness` and `mode` enums with a description per value |
| `defaults/mods/astrolabe-projects/projects.sample.json` | fork, new | per Q3 |
| `defaults/layouts/astrolabe.json` | fork | `main` into the `work-main` stack with `first-open` |
| `defaults/frame/palette/fork.js` | fork | start entries from shared `astrolabe.projects`, group `Projects`, on the astrolabe layout |
| `src/window/fork_mods.rs` | fork | `astrolabe-projects` added to `BACKGROUND` |
| `src/mods/render_tests/fork_projects.rs` | fork, new, tests only | two render tests |
| `src/mods/render_tests.rs` | upstream (has fork lines) | one marked `mod fork_projects;` (a marker line and a `mod` line) |
| `scripts/fork-mods.test.ts` | fork | tests added; the `sheet` children expectation changed |
| `defaults/AGENTS.md` | upstream | one bullet in the `FORK(background-mods)` block (§ Agent note) and its exception sentence |
| `docs/fork/CHANGES.md` | fork | the ledger entry below |
| this plan | fork | checkboxes, live-state cells, deviations |

## Pinned tests

- **Changed:** `astrolabe layout sits on the one-row frame` expects `ids("sheet")` to be `["work-main", "panel"]` and adds `ids("work-main")` equal to `["main", "first-open"]`. Every other expectation stays.
- **No security assertion is removed or loosened.** The URL safety gate, the Coordinator read-only policy, the "no shipped mod execs `astrolabe-ctl` to approve or deny" tripwire and every approval render test are untouched.
- **Added:** each test named in § Done when. `every_background_mod_ships` and `a_background_copy_loads_and_gets_its_commands` (`src/window/fork_mods.rs`) cover the new `BACKGROUND` entry without edits.

## Done when → change → check

| Done when (in this plan's words) | Change | Check |
| ---- | ---- | ---- |
| 1. The file lives at `<app home>/astrolabe/projects.json`, with a schema and a sample beside it | T1, T2 | `astrolabe-projects: the sample parses and every value passes the allowlist`; `astrolabe-projects: the schema's enums equal ALLOW`; `astrolabe-projects: start writes the schema and sample when missing, updates them by compare-and-swap, and never through a symlink` |
| 2. Each project has a name, a folder, an optional machine, and harness, model and mode; file order is display order | T1 | `astrolabe-projects: parse keeps file order and fills defaults`; `astrolabe-projects: parse refuses an unknown key, a worktree field, a bad name, folder or machine by position, and keeps the rest`; `astrolabe-projects: a ~ folder with a machine is refused` |
| 3. On the astrolabe layout the sidebar shows project spaces in file order | T3 | `astrolabe-projects: orderMoves puts project spaces in file order and moves nothing else`; `astrolabe-projects: a person's move, a restart or a cd in a project space moves nothing`; `astrolabe-projects: no space.move off the astrolabe layout`; T6 screen check |
| 4. With no tab, one pane per project and "Other…"; "Other…" adds an entry | T4, T5 | `first_open_draws_a_pane_per_project_and_other` (Rust); `astrolabe layout puts main and first-open in one stack`; `astrolabe-projects: the stack switches on the noTab predicate, skips loading, and only when work-main exists`; `astrolabe-projects: add keeps refused entries and unknown keys`; `astrolabe-projects: add refuses a bad file, a full file and an empty name, and seeds a missing file from the last list`; `astrolabe-projects: add retries once when the file changed`; T6 screen check |
| 5. A palette start uses the project's harness, model and mode | T5 | `astrolabe-projects: startArgv sends exactly the table's argv per harness, starting with command`; `astrolabe-projects: startArgv throws outside ALLOW`; `astrolabe-projects: start resolves from its own parse, not shared state`; `astrolabe-projects: start refuses when the mode differs from the one shown`; `palette: one start entry per startable project on the astrolabe layout, mode before model, mode never cut, none elsewhere` |
| 6. A missing or bad file shows one message and keeps the last good list; nothing crashes | T2 | `astrolabe-projects: a bad, oversized or missing file keeps the last good list and messages once`; `astrolabe-projects: a half-written file, the mod's own create included, is read again before it counts as bad`; `first_open_shows_the_file_message_above_the_last_good_list` (Rust) |
| 7. The file starts nothing by itself and has no worktree field | T1 to T5 | `astrolabe-projects: load, reorder, the stack switch, a pane click and Other… pass no argv` (extended in each task); the parse test's `worktree` case; the allowlist test |
| 8. Seeded with the operator's five projects, in the issue's order | outside this repo (Q3 ruling, CAM-2423) | `astrolabe-projects: the sample names no real project` |

## Agent note (`defaults/AGENTS.md`, `FORK(background-mods)` block)

Draft text, shown on one line here; the block in `defaults/AGENTS.md` wraps its lines, so the build rewraps it to match.

```markdown
  `astrolabe-projects` reads `<app home>/astrolabe/projects.json` (schema `projects.schema.json` beside it: `name`, `folder`, optional `machine`, `harness`, `model`, `mode`; file order is display order). On the astrolabe layout it keeps project spaces in file order in the sidebar, shows one pane per project in the `first-open` child of the `work-main` stack while no space has a tab, and lists `Start <harness> in <project> · <mode> · <model>` in the palette. `herdr-app do astrolabe-projects.start:<name>:<grant>` starts that project's harness in its space, or makes one; `<grant>` is the digest the palette entry carries, a start refuses when the file's project no longer matches it, and a refusal shows in the app only (the command's exit does not report it). `mode` allows only `manual` (or `default`), `plan`, `acceptEdits` for claude and `read-only`, `workspace-write` for codex; pi takes none and is shown as `no permission control`. To add a project, edit the file. If a tab stays hidden behind the projects view, run `herdr-app do layout.select --stack work-main --child main`.
```

The exception sentence ("Don't also name one of these in a layout block…") names `astrolabe-projects`'s block copy beside `astrolabe-needs-you`'s: it only draws and reads no commands. The build checks the exit-status claim before shipping it.

## Ledger entry (`docs/fork/CHANGES.md`, § Astrolabe layout)

> Added 2026-12-04 (Linear CAM-2352): a projects file. `astrolabe-projects` (fork mod, in `BACKGROUND`) reads `<app home>/astrolabe/projects.json` and writes `projects.schema.json` and `projects.sample.json` beside it. On a layout with the `work-main` stack and `terminal_menu: "astrolabe-menu"`, it keeps project spaces in file order relative to each other with `space.move` (other spaces untouched, so `sheet-side`'s worktree nesting stands), shows one pane per project and "Other…" in the stack's `first-open` child while no space has a tab, and the palette lists "Start <harness> in <project> · <mode> · <model>". A start runs `command claude --permission-mode manual|plan|acceptEdits`, `command codex --no-daemon --sandbox read-only|workspace-write --ask-for-approval on-request`, or `command pi`, each with the project's `--model`; `command` keeps a shell function (the operator's `claude` → `forgectl launch`) from rerouting it. Pi is shown as `no permission control`. Any other mode, harness or model shape is refused with a message, and the project stays openable. A start resolves only from the mod's own parse of the file and refuses when the digest of harness, model, mode, folder and machine differs from the one the palette entry carries. Only a generic sample ships; the operator's list lives outside this repo (CAM-2423). A missing or bad file keeps the last good list and shows one message. The file has no worktree field and starts nothing by itself. Recovery when a tab stays hidden: `herdr-app do layout.select --stack work-main --child main`. Keep on every sync and layout change: a layout that replaces the astrolabe tree keeps a `work-main` stack holding `main` and `first-open`, or first open stops showing (nothing breaks); `astrolabe-projects` stays in `BACKGROUND` and its block copy reads no commands; upstream changes to `unix_agent_argv` or `remote_shell::launch` are re-read against the `command` prefix. Seams: `src/mods/render_tests.rs` (upstream's), one `mod` line; `defaults/AGENTS.md`, the background-mods block. Pins: `scripts/fork-mods.test.ts` (parser, allowlist, argv, order moves, stack predicate, "Other…", palette entries); `src/mods/render_tests/fork_projects.rs` (the first-open view).

## Verification

Run from the worktree. Rust needs `ZIG` set to a Zig 0.16 binary and `vendor/ghostty` checked out (`git submodule update --init --depth 1 vendor/ghostty`; it was not checked out in this worktree, and the first run failed in `crates/ghostty-sys/build.rs` until it was). "Before" is the merge of `origin/master` at `8c783b8` into this branch, on 2026-12-04 on macOS; logs in the worktree's untracked `.cos-notes/`. New tests live in `scripts/fork/astrolabe-projects.test.ts`, which row 3 runs (it takes `scripts/fork/`) and row 2 does not.

| # | Command | Before | Expected after |
| -: | ---- | ---- | ---- |
| 1 | `bun install --frozen-lockfile` | installs | installs |
| 2 | `bun test scripts/fork-mods.test.ts` | 95 pass, 0 fail | the merged base's count plus the added tests, 0 fail; after: 97 pass, 0 fail (+2 palette tests; the rest are in row 3's `scripts/fork/`) |
| 3 | `bun test --timeout 20000 scripts/fork-mods.test.ts scripts/fork/ scripts/agents.test.ts scripts/mod-storage.test.ts scripts/changes.test.ts scripts/files.test.ts scripts/palette.test.ts scripts/settings.test.ts scripts/default-layout-storage.test.ts` (the fork CI job) | 347 pass, 0 fail | the merged base's count plus the added tests, 0 fail; after: 387 pass, 0 fail (+40) |
| 4 | `bun run test:scripts` (does not include `fork-mods.test.ts`) | 248 pass, 0 fail | 248 pass, 0 fail; after: 248 pass, 0 fail |
| 5 | `GIT_CONFIG_GLOBAL=/dev/null cargo test --locked --no-fail-fast --features browser-webkit -p herdr-app` | unit target 1007 passed, 0 failed, 2 ignored; six other targets 8 passed, 0 failed; 13 lines starting `warning` | unit target 2 more passed, 0 failed; others unchanged; no more warnings; after: unit 1011 passed, 0 failed, 2 ignored (+4: the `command` pin, three render tests); others 8 passed; 13 `warning` lines |
| 6 | `scripts/fork/seams upstream/master` | 1341 added, 128 removed, 45 files, 242 markers | 45 files; added lines up by 2 in `src/mods/render_tests.rs` plus the `defaults/AGENTS.md` lines; markers up by 1 (render tests), plus any new marker in `defaults/AGENTS.md` |
| 7 | `git diff --exit-code origin/master...HEAD -- defaults/mods/pane defaults/mods/sheet-pane defaults/mods/sheet-side defaults/mods/space-groups defaults/mods/new-menu defaults/mods/open-folder defaults/mods/astrolabe-needs-you src/fork` | exit 0 | exit 0 |

## Live-state claims

| # | Claim the plan relies on | Probe (one read-only command) | Step that acts on it | At pickup | At the acting step |
| -: | ---- | ---- | ---- | ---- | ---- |
| 1 | `writeTextFile` with `expected` refuses a changed file and renames a temporary file; with null it writes in place | `git grep -n -e 'changed outside Herdr' -e 'rename(&temp' -e 'create_new' -- src/mod_files.rs` | T2, T5 | as claimed (panel) | not run |
| 2 | `watchFolder` fails on a missing folder | `git grep -n 'canonicalize' -- src/files.rs` | T2 | as claimed (panel) | not run |
| 3 | No shipped mod passes a model or mode in an argv | `git grep -n -e '--model' -e 'permission-mode' -- defaults/mods defaults/frame` | T5 | not run | not run |
| 4 | A copy keeps running while its stack child is hidden | `git grep -n 'the other child of a stack' -- defaults/AGENTS.md` | T4 | as claimed (panel) | not run |
| 5 | `layout()` carries the `work-main` stack's `active` child | a scratch build: switch to astrolabe, read `layout()` from the mod's log line | T4 | not run (code says yes: `publish_layout` serializes `Kind::Stack`) | not run |
| 6 | `<mod>.<cmd>:<a>:<b>` reaches the background copy's `nextCommand` as `<cmd>:<a>:<b>` | `git grep -n -A6 'goes to that mod' -- src/window.rs` | T5 | as claimed (panel) | not run |
| 7 | A local start runs as `<$SHELL> -lic '"$@"…' <$SHELL> command claude …`, and `command` skips the `claude` function | `git grep -n -A12 'fn unix_agent_argv' -- src/window.rs`; `zsh -ic 'command -v claude; whence -w claude'`; under fish the wrapper already prefixes `command`, so the argv becomes `command command claude …`, which needs a check (`fish -c 'command command true'`) or a fish-specific argv | T1, T5 | zsh part as claimed (verified while folding); fish not run | as claimed: `zsh -c` / `bash -c` / `/bin/sh -c` with a function named like the program and `command <program> --version` print the real binary's version (claude 2.1.337, codex 0.169.0, pi 1.6.1); fish is not installed here, and its result depends on the platform (both outcomes acceptable) |
| 8 | Claude lists `manual`, `plan`, `acceptEdits` for `--permission-mode`; Codex lists `read-only`, `workspace-write` and `on-request`; Pi has `--model` | `claude --help`, `codex --help`, `pi --help` | T1 | as claimed (red team: Claude 2.1.337, Codex 0.169.0) | as claimed at T1: Codex 0.169.0 `--sandbox read-only, workspace-write, danger-full-access`, `-a`, `--no-daemon`, `-m`; Pi 1.6.1 `--model`; Claude's choices as in § What already does part of this |
| 9 | Only the astrolabe layout sets `terminal_menu`; an edited copy may lack `work-main` | `git grep -n terminal_menu -- defaults/layouts`; `git grep -n -A10 'fn sync_layouts' -- src/mods.rs` | T3, T4 | as claimed (panel) | not run |
| 10 | A fresh scratch home starts with a space holding a terminal | `sed -n 10,16p scripts/browser-dev-run` | T6 | as claimed (panel) | not run |

## Orchestrator

**Driver:** opus — the mode allowlist is a security control (the orchestrator's ruling), and the issue is on the security list.

**Estimate:** about 5 hours after Q1 to Q4 are ruled: 1.5 for the pure core and its tests, 2 for the mod, layout and palette, 1.5 for the Rust build, render tests, screen check, docs and security review.

## Tasks

Tests that load `main.js` use `load()` from `scripts/fork-mods.test.ts`, which strips import lines, so each passes the `projects.js` exports and these stand-ins through `env`: `readTextFile`, `writeTextFile`, `watchFolder`, `exec`, `run`, `notify`, `shared`, `setShared`, `layout`, `spaces`, `panes`, `appHome`, `home`, `pickFolder`, `window`, `checking`, `nextCommand`, `props`, and a `cx` with `spawn`, `timer.after` and `timer.every`.

### T1 — The file's rules, the allowlist and the argv (pure)

**Files:** Create `defaults/mods/astrolabe-projects/projects.js`, `projects.schema.json`, `projects.sample.json`. Modify `scripts/fork-mods.test.ts`.

- [x] Run live-state claims 7 and 8 first; adjust `ALLOW` if a listed value is gone.
- [x] Tests first (rows 1, 2, 5, 7, 8): `parse` on the sample, unknown top-level and project keys, `worktree`, bad and duplicate names (first wins, refusal by position), relative folders, bidi characters in a folder, `~` with a machine, 51 projects, over 64 KiB, not JSON with line and column; `ALLOW`: each refused value of § The mode grant gives no start and a message naming it, `default` maps to `manual`; `startArgv` exact arrays per harness with and without a model, starting with `command`, `--ask-for-approval on-request` pinned, throwing outside `ALLOW` and on a model starting with `-`; the schema's enums equal `ALLOW`. Run: red.
- [x] Write `projects.js` with no `herdr` import (bun imports it directly). Run: green.
- [x] Staged break in `startArgv`: allow `bypassPermissions` → the allowlist and schema tests go red; restore from a copy kept in the worktree; green. (4 red: schema enums, refused modes, `startArgv` throws, no bypass flag; 18 green after restore.)

### T2 — Read, watch, keep the last good list

**Files:** Create `mod.json`, `main.js`. Modify `src/window/fork_mods.rs`, `scripts/fork-mods.test.ts`.

- [x] Tests: the schema and sample are written when missing, updated with `expected` when the shipped text changed, and never when the folder or the file is a symlink; a bad, oversized or missing file keeps the last good list and messages once (the toast only after 2 s and only on the astrolabe layout); a half-written file, the mod's own create included, is read again after 300 ms; nothing passes an argv; the block copy reads no commands. Run: red.
- [x] Write the background copy on the `outside-agents` shape and publish § Shared state. Add `astrolabe-projects` to `BACKGROUND`. Run: green.

### T3 — Sidebar order

**Files:** Modify `main.js`, `projects.js`, `scripts/fork-mods.test.ts`.

- [x] Tests: `orderMoves` returns 1-based `{id, index}` moves that put project spaces in file order and move no other space; a new project space lands after the previous project's; nothing moves after a restart (stored order), a person's drag, or a `cd` in a project space's first terminal; nothing moves off the astrolabe layout; a move that did not take is retried after 1 s once its machine is `ready`. Run: red, write, green.

### T4 — First open

**Files:** Modify `defaults/layouts/astrolabe.json`, `main.js`, `scripts/fork-mods.test.ts`. Create `src/mods/render_tests/fork_projects.rs`; modify `src/mods/render_tests.rs`.

- [x] Change the one-row frame test (§ Pinned tests); add `astrolabe layout puts main and first-open in one stack`, the stack predicate test (two ticks, the 2 s start, `work-main` present, a select only when `active` differs, `main` at once after the mod's own start) and the two render tests (setup sets shared `astrolabe.projects`; the view reads it in `render`). Run: red.
- [x] Edit the layout; write the switch and the view. Run: green.

### T5 — "Other…" and palette starts

**Files:** Modify `main.js`, `projects.js`, `defaults/frame/palette/fork.js`, `scripts/fork-mods.test.ts`.

- [x] Tests: every step of § "Other…", including a refused entry, an unknown key and `$schema` surviving an add as values, a 50-project file refused, an all-non-ASCII folder named `project`, a missing file seeded from the last list, one retry; `start:<name>:<mode>` resolves from the mod's own parse with shared state poisoned (`mode: "bypassPermissions"`, `harness: "opencode"`), refuses a mode mismatch and an unknown name, refuses a project with a machine, and sends `tab.new {space, argv}` or `space.new {name, folder, machine, argv}`; palette entries: one per startable project in group `Projects`, mode before model, the whole mode kept with a 40-character name and an 80-character model, the folder added when its last part differs from the name, raw mode, harness and folder in `words`, none off the astrolabe layout. Run: red, write, green.
- [x] Staged breaks, each restored from a copy: (a) `fork.js` drops the layout check → the palette test red; (b) `start` reads the project from shared state → the poisoned-state test red; (c) the block copy reads commands → its test red.

### T6 — Checks, screen check, docs, review, push

- [x] Verification rows 1 to 5; fill the live-state cells.
- [x] Screen check in a scratch home (`FRESH=1 scripts/browser-dev-run --background --webkit`, after clearing `HC_SOCKET HC_TERMINAL_ID HC_TERMINAL_SOCKET HC_SCOPE HC_SESSION`), with a test `projects.json` written into that home: `do layout.switch --name astrolabe`; close the scratch space (`do space.close --id <id> --confirmed true`), then `shot` shows the panes and "Other…"; write a bad file, `shot` shows the message and the same panes; make two project spaces in reverse order with `do space.new --folder <folder> --focus false`, `shot` shows them in file order. The scratch home does not isolate the relay, so the window may show real pending approvals: click nothing, keep the images out of the repo and the PR, delete them after reading, quit with `do app.quit`.
- [x] Ledger entry; § Agent note, after checking its exit-status sentence.
- [x] Commit with explicit paths; verification rows 6 and 7.
- [x] Pre-PR polish pass; fold findings.
- [x] After polish, with no code change after it: a security review of the control's whole file set at head: `projects.js`, `main.js`, `projects.schema.json`, `defaults/frame/palette/fork.js`, `defaults/layouts/astrolabe.json`, `src/window/fork_mods.rs`, and the paths the control relies on (`src/window.rs` `agent_argv`, `unix_agent_argv` and the `<mod>.<cmd>` routing in `run_as`; `src/remote_shell.rs` `launch`; `src/hc.rs` `run`; `src/mods.rs` `app_dir`, `write_workspace` and shared persistence; `src/control.rs`, `src/browser/socket.rs`). A dedicated security-review agent at Opus when one is available, else an Opus reviewer handed these files. A fix after it means another review.
- [x] Tick tasks, add Deviations, push, assert the remote head equals the local one, refresh the PR body with results and the seam footprint.

## Open questions handed up (all ruled 2026-12-04; see § Context)

- **Q1. Should a palette start go through forgectl?** Today a start of `claude` in a herdr terminal runs the operator's zsh function, which runs `forgectl launch` with `allow_danger = true` (adds `--allow-dangerously-skip-permissions`, so bypass is one key away) and forgectl's own posture (`permission_mode = "plan"`). Recommended: **no, start `command <program>`**, so the grant is exactly the file's allowlisted mode and bypass is never reachable from a palette click; file a forgectl issue for a per-launch way to turn `allow_danger` off, after which a start could route through `forgectl launch` and gain its binary pin, environment and effort. Alternative: route through `forgectl launch --model <m> --permission-mode <mode>` now and accept that bypass is reachable; or let forgectl own model and mode, with the file holding only the list and order.
- **Q2. Pi has no permission control.** Pi runs at its own config and extensions; the relay is not involved in a palette start. Recommended: **allow `pi` as a stated exception**, labelled in the palette and on the pane as `no permission control` (`Start Pi in relay · no permission control · <model>`), with the schema saying so; the issue's own example is a Pi start. Alternative: refuse `harness: "pi"` until Pi has a mode the table can carry. The security review rules on whichever is chosen.
- **Q3. Where the real seed lives.** `cameronsjo/herdr-app` is public, and some of the five seed projects are private repositories whose names and folder layout do not belong in it. Recommended: **ship the schema and the generic sample here, and put the operator's five projects in the private dotfiles (chezmoi) as `~/.config/herdr-app/astrolabe/projects.json`**, so both working machines get it; the seed-once logic and flag are dropped, and done-when line 8 is met by that dotfiles change (outside this repo, by whoever the orchestrator names). Note for chezmoi: "Other…" edits the live file, so it needs `chezmoi re-add` afterwards. Alternative: ship the five as the sample and seed once, as the issue literally says.
- **Q4. "Other…" only while nothing is open.** Once any tab exists, adding a project means editing the file. Recommended: **keep "Other…" on the first-open view only**, and show `Projects from <path>` there so the file is findable; a palette entry for adding would, under the design rule, remove the "Other…" pane the issue asks for. Alternative: a palette entry `Add project folder…`, with the first-open pane then reduced to text naming it.

Settled by the panel and not reopened: projects with no space stay out of the sidebar (CAM-2380 decides); Claude's `auto` is refused; palette starts show on the astrolabe layout only; a pane click opens a shell and starts nothing; "Other…" rewrites in canonical form.

## Follow-ups this change does not carry

- Starts on another machine: whether `remote_shell::launch` keeps argv words literal on the far side, and how `~` resolves there, needs a probe against a real machine (a folder containing `;` and a space must fail as a missing folder). Until then a project with a `machine` opens but has no start.
- A per-launch way to turn forgectl's `allow_danger` off, after which a start could route through `forgectl launch` (CAM-2422).
- The operator's real project list, outside this repo (CAM-2423).
- Choosing another harness, hand-off and moving agents from the palette (CAM-2384).
- The sidebar as one tree of project, tab group and agents (CAM-2380).
- After merge, for the operator: switch the daily app with `scripts/browser-daily`, use one palette start per harness, and confirm the argv in `herdr-app ls`.

## Deviations

- **T6, screen check: run on a build of `110eef3` with `main.js` from `66ff0ae` copied into the scratch home** (the app reloads a mod's files; only tests changed in Rust after that). Seen: the first-open view with two projects, a refused entry ("Project 3: unknown key \"worktree\"…") and a missing folder ("Folder not found"), and "Other…"; a bad file's message with line and column, the toast after the delay, and the last list kept; two project spaces made in reverse order shown in file order, and the stack back on `main` once a tab existed. Not seen: the palette's Start rows (with an empty query the Projects group sorts after every built-in group, below the fold; typing into the scratch app was out of bounds), and the later fixes (the start's folder, the palette's digest check), which the tests cover. The first-open cards cut a long Start line or refusal reason at one line. No agent was started; the screenshots were read and deleted.

- **T6, security review at `66ff0ae` (Opus): crit=0 high=0 med=1 low=2, all fixed.** M1: a start into a space that already exists passed no folder to `tab.new`, so the agent started wherever that space's focused pane had `cd`'d to, not in the project folder the grant names; it now passes the folder and checks it exists on both paths. L1: the palette's Start words came from shared state while the digest bound only the file's fields; `projectStarts` now recomputes the digest from the record's own fields, drops a row that does not match, and takes the harness and mode words from `PROJECT_WORDS`, a copy of `projects.js`'s table (a frame cannot import a mod's file; a test pins both copies equal). L2: the schema and sample writes' `test -L` check can race a link swapped in before the write; the comment now says so (only a process of this user can do that, and the bytes are the shipped ones). Rulings on the two declined panel findings: both stay declined (a symlinked `projects.json` takes the same trust as the file itself; the per-record re-check is the mod's own parse plus `startArgv`, and the missing piece was M1). A fix after the review means another review: a fresh Opus pass reviews the fix delta. Second pass at `b19936f`: M1 and L2 closed, L1 closed for the harness and mode words; crit=0 high=0 med=0 low=2: the row's folder came from the record's display copy, not the bound `folder`, and an inherited key (`toString`, `__proto__`) as the harness threw in `projectStarts` and broke the palette. Both fixed (the row shows the bound `folder`; own-key lookups; a model over 24 characters gets an ellipsis); a third fresh pass at `5b0dede` found both closed and nothing new: crit=0 high=0 med=0 low=0, one nit (a folder over 80 characters is cut with no mark; display only, left as a follow-up).

- **T6, polish: fixes folded in from the correctness and performance reviews.** "Other…" writes only `<app home>/astrolabe/projects.json` (it had taken the path from shared state, which any mod can write); the command loop catches a failing command, so one throw no longer ends every later start; the first-open view's `render` no longer runs `layout.select` (the background copy's 500 ms tick does the switch, so the plan's "selects `main` when it sees a tab" is now that tick's job); a start with no space yet refuses a folder that is gone; `orderTick` reads `panes()` only when a space is new and `shared(ORDER)` once; a reload whose text is unchanged stops before the parse and the `test -d` sweep; the stack switch asks once per state instead of every tick when a select does not take. Declined: matching the write error's wording (`/changed/i`) mirrors `src/mod_files.rs`'s own message; merging the two timers (a nit, cost already gated by the layout check).

- **T5: the palette's Start rows go by the layout's name (`shared("layout") === "astrolabe"`), not by `terminal_menu` and a `work-main` stack in `layout()`.** Upstream's `scripts/palette.test.ts` runs `fork.js` against its own herdr stub, which has no `layout`; importing it failed seven upstream tests. The name is what `layout.clone` already reads there. A copy of the astrolabe layout under another name gets no Start rows; a start itself never depended on the stack.
- **T4: `window::fork_mods::tests::background_copy` advances 1.5 s in all instead of 2 s.** The test loads each shipped background mod before swapping in its probe, and its comment requires staying under the mods' two-second start; at exactly 2 s this mod's first `readTextFile` ran on a real thread, which the test scheduler refuses (a 3 s start passed, a 2 s start failed).
- **T4: the render tests reuse `fork_needs_you.rs`'s `draw_with` and `astrolabe_layout`, made `pub(super)`,** instead of a copy in `fork_projects.rs`.
- **T6: `defaults/AGENTS.md`'s background-mods sentence now also names `outside-agents`,** which runs in the background but was missing from that list (it is documented further down).

- **T1, 2026-12-04: a second Opus security-posture look at the rewritten mode grant (brief step 2) found no Critical; its four MEDIUMs are folded in.** (1) "Other…" on a missing file writes only the new project, never anything from shared state. (2) A start resolves only from a list this process parsed; with none, it is refused. (3) The start command carries a digest of the whole grant (harness, model, mode, folder, machine), not only the mode: `start:<name>:<grant>`. (4) Codex's own config can widen `workspace-write`, so it is shown as `writes as Codex config allows` and the schema says so. Its LOWs: the never-sent flag list grew (Codex `-c`/`-p`/`--enable`, Pi `--approve`/`-e`), the `command`-redefinition and fish notes are in § The mode grant, and the stale Q-ruling text is fixed. Not done: its suggested live probe of a Codex project config's precedence, since this phase starts no harness; the label change covers it.
- **T1: tests live in `scripts/fork/astrolabe-projects.test.ts`, not `scripts/fork-mods.test.ts`.** The fork CI job already runs `scripts/fork/`; the 1800-line file keeps only the changed layout pin. Verification row 2 therefore does not grow; row 3 does.
- **T1: `projects.js` was written before its tests, not after.** The staged break above is the red evidence instead.
- **T1: an unknown key inside `defaults` makes the whole file bad** (the plan left it open), and a default mode allowed for another harness falls back to the project's harness default instead of refusing its start.
- **T1: `orderMoves` fills the slots project spaces already hold, in file order,** instead of placing a new project space "just after the previous project's". It never moves a non-project space, which the old wording could not promise when the previous project had no space.
- **T1: a JSON error carries a line and column only when the engine's message names a position** (`projects.js` `where`); otherwise the message quotes the engine's text.

## Learnings
