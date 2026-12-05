---
status: in-progress
next: "review at head and the ready flip by the orchestrator -> merge by the operator"
branch: cam-2382-featherdr-app-a-tab-is-named-from-its-first-task
pr: "#137"
updated: 2026-12-04
approved_session_id: —
date: 2026-12-04
session_id: 06e08f06-df9d-451e-adbd-d3ed57fc2562
model: claude-sonnet-5-5
harness: claude-code 2.1.337
machine: cf6e768835c7
---

# A tab is named from its first task, and the sidebar shows that name (CAM-2382)

## Context

A tab nobody named shows its number, or a stand-in drawn from its agent's live title, which keeps changing. The operator wants a short name taken from the first agent's first task, with no model call (Linear CAM-2382; decisions doc number 21; design canvas screens 1 and 16; all private, cited by number or link only: [decisions](https://claude.ai/artifact/9XD9aQzuoD3ZKo8WaAtjy4), [canvas](https://claude.ai/artifact/8pQ6MuoikmmJmKRfbb3Lnn)).

Base: `origin/master` at `5f8bb8c`. The plan gate passed at `55987e9`; its rulings are under § Plan gate rulings, and the build follows on this branch.

## What already does part of this

- **The fork's `name-sync` mod** (`defaults/mods/name-sync/main.js`) already names a tab nobody named, but only from a terminal's own name (`hc run --name …`, or a tool that starts workers with a name). It looks every two seconds, renames with `tab.rename`, records what it saw in its local storage, follows a later terminal rename only while the tab still carries the old name, and leaves a tab someone renamed. An agent typed in a shell has no terminal name, so it gets nothing.
- **The sheet tab bar and the sheet sidebar already draw a stand-in.** `defaults/mods/sheet-tabs/main.js` (`label`) and `defaults/mods/sheet-side/agents.js` (`labelsFor`) show an unnamed tab's agent title. It is drawn, not stored, so it changes with the title and is not the tab's name anywhere else.
- **A named tab already reads the same in most places.** The tab bar, `sheet-side` (a lone agent in a named tab) and the agents list's pair header (`defaults/mods/agents/fork.js`, `pairTitle`) read the tab's `name`. The exception is `defaults/mods/astrolabe-agents/main.js`, the Astrolabe layout's agents list: a lone agent in a named tab shows its `agent-title` label or live title (`paneLabel`).
- **The relay keeps a topic of its own** for the sessions it tracks (`cameronsjo/astrolabe` at `a7e4170`, `crates/astrolabe-relay/src/sessions.rs`, `topic_from_prompt`, on a branch not yet merged): the first non-blank line of the first prompt sent through it, trimmed, at most 200 characters. herdr-app does not receive it.
- **A hook in the operator's personal configuration, outside this repository,** already renames a default-named tab from Claude Code's terminal title at the agent's first stop, on the operator's machines. It is the nearest thing to this feature and the natural place to publish the first task (question Q2).
- **forgectl** names the terminals it launches, so `name-sync` already names its workers' tabs. Nothing in forgectl names a tab from a prompt. **Upstream** has `tab.rename` and `tab.new {task}` and nothing that derives a name from either, and ships no agent hook that could publish one.

## What the app can see of a first task

No data a mod receives carries a prompt. `agents()` gives each agent's pane, tab, program, `app`, `status` and `title`; `terminals()` gives the core record, with the terminal's `name`, `labels`, `argv` and status report. A status report's message is activity text (what the agent is doing now), not the prompt. `argv` holds a task only when the app started the agent with one (`tab.new {task}`, `space.new {task}`), wrapped in a shell with no mark saying which argument is the task, and never holds a prompt typed into a running agent.

So the first task has to be published by whatever sees the prompt, or approximated. For the tab's first agent:

| Order | Source | Who sets it | Notes |
| -: | ---- | ---- | ---- |
| 1 | the terminal's `topic` label | a prompt hook or a launcher: `hc label <terminal> 'topic=…'` | the relay's rule applies: first non-blank line, trimmed |
| 2 | the terminal's `agent-title` label | tools that title an agent which never retitles its terminal | already read by `astrolabe-agents` |
| 3 | `agents()` `title`, Claude Code only | Claude Code | only for an owner that has worked, and only a title that says something |

**Has worked:** the mod has seen the owner with `app` `claude-code` and a `status` other than `idle`, and records that (`worked`). A latch is needed because a finish the person watched goes straight to `idle` (`Model::set_word` in `src/model.rs`). A resumed session that is only waiting has not worked, so its tab stays unnamed until it does. A task shorter than the two seconds between looks can be missed.

**Says something:** the same test `astrolabe-agents` uses (`liveTitle`): with the leading status glyph gone (`clean`, copied from that file), not empty, not the program's name or key, not the terminal's address, not a path, no `@`. Added here: not a title that starts with lower-case `claude` followed by the end, a space or a hyphen (a shell showing the command line). Before Claude Code reports, `app` is not `claude-code`.

Source 3 is the harness's summary, not the first message, so it can differ from the relay's topic. It is the one exception to the rule that the two never disagree, ruled in at the plan gate. Other harnesses typed in a shell name their tab only through source 1 or 2.

**A fallback waits one look.** When the first usable source is 2 or 3, the mod records `held`. On the next look it renames with that look's first usable source: a `topic` that has arrived, else the fallback as it reads then. A look with no usable source clears `held`. This gives a prompt hook or a launcher time to win. A `topic` published after the tab is named is never read, so an agent that publishes one in the middle of its own work usually comes too late.

## Goal

A tab nobody named gets a short name once, from its first agent's first task, whether the agent was started by the app or typed in a shell; this work never replaces a name that already exists; and the sidebar shows the tab's `name`.

## Design

```text
every 2 s (name-sync, background copy)
  terminals() ─┬─> plan()      unchanged: a terminal's own name ──┐
  panes()     ─┤                                                  ├─> tab.rename
  spaces()    ─┼─> taskPlan()  new: the first agent's first task ─┘
  agents()    ─┤        state: localStorage "tasks"
  machines()  ─┘

tab.name (one field in the layout document)
  └─> tab bar, sheet-side, agents pair header, astrolabe-agents lone row
```

`plan()` is left as it is, so its pinned tests do not change. `taskPlan(terminals, agents, tabs, where, machines, settled, state)` is a new pure function that returns the renames and the new state. `where` is `tabsByTerminal(panes())`, built once per look and shared with `plan()`. A record is `{done: true}` or `{owner, worked?, held?}`, keyed by tab id; a tab's machine is the prefix of its id, none for this computer. For each tab:

1. A tab that is `named` (by anyone, this mod included) is recorded `{done: true}`. A done tab is never named again, so a person's rename, and a person's clearing of a name, both stay.
2. **Nothing else is decided for a tab unless its machine is `ready` in `machines()` and `terminals()` lists a terminal on it.** `agents()` keeps a machine's old entries while its terminals are not listed, so without this the mod would act on stale titles and miss a terminal's own name. The record is left as it was.
3. A tab holding a live terminal with a name of its own is skipped: that name is `plan()`'s to give, including when two named terminals make it wait.
4. With no record, the first agent seen in the tab (`agents()` `tab`, whose terminal `terminals()` lists) becomes its **owner**; two seen at once are ordered by their place in `where`. A second agent never takes over while the owner is in the tab.
5. An owner that is no longer an agent **in this tab** (it exited, its pane closed, or its pane moved to another tab) is dropped, and the next agent becomes the owner with a fresh `{owner}`: `worked` and `held` never carry over.
6. The owner's source is read from the table above. `topic` renames at once; a fallback renames on the second look (`held`).
7. `tab.rename` runs, and the tab is recorded done only once it shows as named, so a rename that failed is tried again.
8. A record is dropped when its tab is gone and either its machine is `ready` and lists other tabs, or its machine is a remote one no longer in `machines()` once the mod has run for a minute (`settled`). Tab ids are random and never reused.

Cheap checks come first (done, readiness, named terminal).

**The name** (`taskName`), in this order:

1. Take the first 4096 characters of the source and split them at `\n`.
2. Take the first line whose `trim()` is not empty (the relay's rule).
3. Replace control, bidi and invisible characters with a space (`DROP`), collapse runs of white space to one space, and trim. A line that is then empty, or only digits (it would read as a tab number), names nothing; no later line is tried.
4. Split into graphemes (`Intl.Segmenter` where it exists, else `clusters`; the app's engine has none). At most 32 graphemes: that is the name.
5. Longer: keep the first 31 graphemes. Unless the 32nd is a space, cut back to the last space when at least 16 graphemes come before it. Drop trailing spaces and `. , : ; ! ? - – — ( [ { " ' / |`, then add `…`.

Examples: `Fix the login test so it stops timing out on slow runners` gives `Fix the login test so it stops…`; `Rename internationalization_configuration_loader` gives `Rename internationalization_con…`.

`DROP`, `JOINED`, `segmenter` and `clusters` are copied from `defaults/mods/agents/fork.js`, and `clean` and the two path-test patterns from `astrolabe-agents/main.js`, because a mod cannot import another mod's code. A test pins the copies: each of the four definitions and the `clean` line appear verbatim in both files, and so do the literals `/^[~/]|^[A-Za-z]:\\/` and `/^[^\p{L}\p{N}~/]+/u`. The cut itself is new code.

**A rename by the person, against the mod's own:** the app stores no author for a name, so the mod never tries to tell them apart: it writes a task name only into a tab it has never seen named. Where it can still set a name once over a person's clearing: within the two seconds before it saw the name; on a screen (another computer, or a reset store) that never saw it; and on its first look after the update, for a tab cleared earlier that has no named terminal. Two screens showing one remote tab each decide on their own.

**The sidebar:** in `astrolabe-agents`, a lone agent in a named tab leads with the tab's name. A pane name a person gave still wins, and two agents sharing a tab keep their own titles under the pair header, which already shows the tab's name. `sheet-side` already does this. A tab this work leaves unnamed still shows the drawn stand-in of `sheet-tabs` and `sheet-side`.

## What changes for the operator

- A tab with one typed Claude Code agent takes a name a few seconds after it starts working, and keeps it when the title moves on.
- On the Astrolabe layout, a lone agent's row in **any** named tab, hand-named ones included, shows the tab's name. Its live title or `agent-title` label, which may say why it is blocked, then shows in neither the sidebar row nor the pane header (the header shows the program's or the pane's name).
- The first look after the update names existing unnamed tabs that have a source (question Q3).
- The first line of a prompt (`topic`) or a title becomes a stored tab name: in the layout document (on the other machine's core for a remote space), in `herdr-app ls`, and on screen in shares and screenshots. A pasted token or link in a first line would go there too; the mod removes invisible characters and does not look for secrets. Tab names are not sent in telemetry, which reports tab counts only.

## Done when → change → check

| Done when (in this plan's words) | Change | Check |
| ---- | ---- | ---- |
| 1. A new tab gets a short name from its first agent's first task, with no prompt to the person and no model call | T1 | `name-sync: the first line of the first task, cleaned and cut, names the tab`; `name-sync: a tick renames from a task and stores what it saw` |
| 2. An agent typed in a shell names its tab | T1 | `name-sync: a Claude Code title names the tab once the agent has worked`; the T4 scratch-app check with a stand-in (a live agent is not run) |
| 3. A second agent in the tab does not rename it | T1 | `name-sync: the first agent in the tab owns its name` |
| 4. A rename by the person wins and stays | T1 | `name-sync: a tab once seen named is never named again`; the unchanged test `name-sync leaves a tab someone named, unless it still carries the old name` |
| 5. The sidebar shows the same name as the tab, kept in one place | T2 | `astrolabe-agents: a lone agent in a named tab leads with the tab's name`; `the_astrolabe_agents_row_shows_a_named_tabs_name`; the T4 screen check |
| 6. Both agent notes say how a tab gets its name: `name-sync`, `tab.rename`, `agents()` `title` and the first-line rule | T3 | `name-sync: both agent notes say how a tab gets its name` |

## Pending relay approvals: where they show, before and after

No file that draws or answers an approval changes, and nothing moves.

| Surface | Before | After |
| ---- | ---- | ---- |
| Sidebar `astrolabe-needs-you` block: the relay's card, Review, Deny | shown | unchanged |
| Needs you pane and its card | shows the card | unchanged |
| Folded sidebar and Dock badge counts | count it | unchanged |
| Review window (the only Approve) | opens from Review | unchanged |
| Tab bar Needs you button | opens the pane | unchanged |
| A blocked agent's row in `astrolabe-agents`, and its tab in the tab bar | live title | the tab's name, once the tab has one; the blocked mark is unchanged |

A terminal's own approval row in `astrolabe-needs-you` takes its title from `agents()` `title`, which this work does not change.

## Loop

| Thing created | Opened by (surfaces) | Closed by (surfaces) | Who closes |
| ---- | ---- | ---- | ---- |
| A per-tab record in the `name-sync` mod's local storage (`tasks`) | the mod's first look at a tab with an agent or a name | T1, design step 8 | the mod |
| A tab name taken from a task | `name-sync`, on this computer's tabs and mirrored ones | existing — `tab.rename` (double-click the tab) renames or clears it; closing the tab removes it | the person |

The `topic` label is only read here. Nothing in this work creates one; a label lives and ends with its terminal.

## Workarounds

4 workarounds, 4 on platforms the operator owns. Highest owned: naming from Claude Code's title when no `topic` is published, Kept correctness 3×1 = **3**, kept. Approval files no issues.

| Workaround | Limit, checked by | Owner | Kept | Fixed | Route |
| ---- | ---- | ---- | ---- | ---- | ---- |
| Use Claude Code's terminal title as a stand-in for the first task, after waiting one look for a `topic` | nothing a mod receives carries a prompt: `AgentInfo` and `terminals()` in `defaults/herdr.d.ts` | owned | correctness 3×1 = **3** | maintainability 1×1 = **1** | kept — a title is a summary, so the name can differ from the relay's topic; a rename fixes it, and a published `topic` replaces it (Q1, Q2) |

Minor: treating any name once seen as final, because a tab stores no author (`Tab` in `src/model.rs`; adding one would widen an upstream struct); looking every two seconds, because a background copy is not redrawn when terminals change (the mod's own header); copying the label-cleaning and title tests, because a mod cannot import another mod's code (`docs/fork/CHANGES.md` § Astrolabe layout), with a test pinning the copies.

## Alternatives declined

- **Read the prompt from `argv` or the foreground command** — covers only a prompt given on the command line, needs a rule per harness for which argument it is, and nothing for a typed prompt.
- **Read the harness's transcript files** — undocumented, private to each harness, and far more reach than a tab name needs.
- **Label `tab.new {task}` in Rust** — covers only app-started agents and adds a seam in an upstream file; this lane is mods first.
- **Name only from a published `topic`** — exact, but a typed agent stays unnamed until a publisher is wired on each machine and harness (question Q1).
- **Follow the title as it changes** — the name would never settle.
- **Draw the stand-in in the Astrolabe sidebar without storing it** — the row and the tab would still have no shared name.

## Related

- cameronsjo/herdr-app#10 and cameronsjo/herdr-app#34: the `name-sync` mod and its follow-ups (`docs/fork/CHANGES.md` § One name follows one agent onto its tab).
- Linear CAM-2380 (a later sidebar tree) reads the same `tab.name`.

## Panel

Panel: plan-reviewer (conflicts and drift), plan-reviewer (task defects), red-team-reviewer, user-experience-reviewer (the agent notes read as an agent would, folded into its brief), performance-reviewer, owner-lens reviewer ran — 68 findings as filed (one raised by two seats counts twice), 57 folded in, 9 declined (see Panel review — findings declined), 2 asking for no change

No security-posture seat: the change introduces, weakens, removes and newly exposes no security control, and the approval path is unchanged.

The panel's main findings changed the design: a title could beat a `topic` published a moment later (now a one-look wait), a watched agent goes straight to idle (now a `worked` latch), and an owner moved to another tab kept naming the one it left.

Panel (second pass, on the revised tasks, before the build): plan-reviewer (task defects), red-team-reviewer ran — 17 findings as filed, 17 folded in, 0 declined. The main ones: no decision for a machine that is not ready and listed, a fresh record for a new owner, tests that ran only the cut path the app never takes, and a screen check that would have passed without the sidebar change.

## Panel review — findings declined

- **The title workaround needs a mitigation** — its score is Risk 3 × Impact 1, below the template's threshold (4, or Impact 3).
- **Give each minor workaround its own table row** — rows scoring below 2 belong on the `Minor:` line; the copied helper did gain a pin test.
- **Confirm a person can rename a mirrored tab, or name only tabs of ready machines** — the person and the mod use the same `tab.rename`, refused alike while a machine's layout is unavailable, and the mod retries.
- **Skip a `topic` that reads as a path, a command or a greeting** — filtering it would make the tab differ from the relay's rule; raised in Q1 instead.
- **Add a command that names a tab from its task again** — a new command and palette entry for a rare case; renaming the tab fixes a poor name.
- **Treat a tab named after its program as unnamed, as `sheet-tabs` draws it** — a stored name is a name, and the app cannot tell a person's from a caller's.
- **Note that an open PR also edits `src/window/fork_mods.rs`** — this plan does not edit that file.
- **Back off a rename that keeps failing, and add a length shortcut before the cut** (two advisories) — `plan()` retries the same way, and the cut runs about once per tab.

## Global constraints

- Not edited: `defaults/layouts/astrolabe.json`, `defaults/mods/sheet-pane/`, `defaults/mods/pane/`, the handoff stub, `defaults/mods/sheet-tabs/`, `defaults/mods/sheet-side/`, `defaults/mods/agents/`, `defaults/mods/astrolabe-agents/fork.js` (pinned byte-equal to `agents/fork.js`), `defaults/mods/astrolabe-needs-you/`, `src/window.rs`, `src/window/`, `src/model.rs`, every file under `crates/`. The work needs none of them.
- No model call, no network call, no process start, no file read: the mod reads what the app already holds.
- No approval or relay code changes. No security assertion in any test is removed or loosened.
- Fork text in `defaults/AGENTS.md` and `src/SKILL.md` stays inside the existing `FORK(background-mods)` blocks.
- Rust runs and dev builds use an isolated home; never stop or restart the running app or `herdr-core`.
- Merge `origin/master` to catch up; never rebase. An open PR (cameronsjo/herdr-app#126) also edits `defaults/AGENTS.md`, `docs/fork/CHANGES.md` and `scripts/fork-mods.test.ts`; whichever merges second keeps both sides.

## Files to edit

| File | Owner | Change |
| ---- | ---- | ---- |
| `defaults/mods/name-sync/main.js` | fork | `taskPlan`, `taskName` and copied helpers; the tick runs them and stores `tasks`; header comment, dropping its line about the pane header showing the title |
| `defaults/mods/astrolabe-agents/main.js` | fork | `paneLabel` puts a named tab's name first for its lone agent; the comments that state the row's label order say so |
| `scripts/fork-mods.test.ts` | fork | tests added |
| `src/mods/render_tests/fork_agents.rs` | fork, tests only | one test added |
| `defaults/AGENTS.md` | upstream, inside a fork block | the `name-sync` text |
| `src/SKILL.md` | upstream, inside a fork block | the terminal-name bullet becomes two tab-name bullets |
| `docs/fork/CHANGES.md` | fork | the ledger entry below; the row's label order in the `astrolabe-agents` bullet of § Astrolabe layout; the pane header sentence in § One name follows one agent onto its tab |
| `docs/fork/plans/2026-12-04-cam-2382-a-tab-is-named-from-its-first-task.md` | fork | checkboxes, probes, deviations |

## Pinned tests

- **No existing test changes.** `plan` and `tabsByTerminal` keep their behaviour, so the seven `name-sync` tests stay as they are, as does `astrolabe-agents: the sort lives under its own key`.
- **No security assertion is deleted or loosened.** The URL safety gate test and the "no shipped mod execs `astrolabe-ctl` to approve or deny" tripwire are untouched.
- **Added to `scripts/fork-mods.test.ts` (13):** `name-sync: the first line of the first task, cleaned and cut, names the tab`; `name-sync: a Claude Code title names the tab once the agent has worked`; `name-sync: a published task beats a title that came first`; `name-sync: the first agent in the tab owns its name`; `name-sync: a tab once seen named is never named again`; `name-sync: a rename that hasn't shown is tried again`; `name-sync: a tab with a named terminal waits for that name`; `name-sync: nothing is decided for a machine that isn't ready and listed`; `name-sync: forgets closed tabs and removed machines, keeps a listed one's`; `name-sync: a tick renames from a task and stores what it saw`; `name-sync: its copied cleaning matches the sources`; `name-sync: both agent notes say how a tab gets its name`; `astrolabe-agents: a lone agent in a named tab leads with the tab's name`.
- **Added to `fork_agents.rs` (1):** `the_astrolabe_agents_row_shows_a_named_tabs_name`.

## Ledger entry (`docs/fork/CHANGES.md`, after § One name follows one agent onto its tab)

> ### A tab is named from its first task (Linear CAM-2382)
>
> `name-sync` also names a tab nobody named, once, from the first task of the first agent in it, when no terminal in it has a name of its own. The task is the terminal's `topic` label, else its `agent-title` label, else, for Claude Code that has worked, the terminal title; a fallback waits one look so a `topic` can arrive. The name is the first non-blank line, trimmed (the rule the Astrolabe relay uses for a session topic), cleaned and cut to 32 characters. The title fallback is a summary and can differ from the relay's topic. The first agent keeps the claim while it is in the tab; a second never renames. It decides nothing for a machine that is not ready with its terminals listed, because `agents()` keeps old entries there. A tab ever seen with a name is never named again, so a person's rename or clear stays; a terminal named after that does not replace it. The app stores no author and the record is per screen, so a cleared name can be set once more within the two-second look, by a screen that never saw it, or at the first look after this change. `astrolabe-agents` leads a lone agent's row with its named tab's name, so `agents/fork.js`'s "a tab the person named" now covers tabs this mod named. Keep on every sync and layout change: `astrolabe-agents` is a clone, so a re-port of upstream's `agents` must keep that order in `paneLabel`; the later sidebar tree reads `tab.name` too. `name-sync` copies the label cleaning from `agents/fork.js` and the title test from `astrolabe-agents`, pinned by a test. Seams: none new; the two agent notes change inside their `FORK(background-mods)` blocks.

## Agent notes

In `defaults/AGENTS.md`, inside the `FORK(background-mods)` block, the `name-sync` parenthesis in the list of mods becomes `` `name-sync` (names tabs, see below) `` and this bullet follows the block's mods bullet:

```markdown
- `name-sync` names tabs by itself:
  - a tab nobody named takes the name of its one named terminal, and a tab still called by that terminal's old name follows a new one;
  - a tab with no named terminal takes a name once from the first task of the first agent in it: the terminal's `topic` label (the first non-blank line, trimmed, of the first user message, the rule the Astrolabe relay uses; set it before the agent starts work, `hc label <terminal> 'topic=<that line>'`), else its `agent-title` label, else, for Claude Code that has worked, its terminal title (`agents()` `title`);
  - a second agent never renames, and a tab that has had a name gets no task name. `tab.rename` replaces any name.
```

In `src/SKILL.md`, the terminal-name bullet of the `FORK(background-mods)` block becomes:

```markdown
- A tab names itself (`name-sync`). A terminal started with a name (`hc run --name fix-login …`)
  names its tab when it is the only named terminal there. With no named terminal, the first agent's
  first task names the tab, once: its `topic` label, which is the first non-blank line of the first
  user message, trimmed (the rule the Astrolabe relay uses); else its `agent-title` label; else,
  for Claude Code that has worked, its terminal title (`agents()` `title`). A launcher or prompt
  hook sets `topic` before the agent starts work: `hc label <terminal> 'topic=<that line>'`, quoted
  so the shell expands nothing. `topic` names the tab; `task` is the line under a row and names nothing.
- Rename a tab with `herdr-app do tab.rename --id <tab> --name <name>`. Your own tab is the one in
  `herdr-app ls` that lists your `$HC_TERMINAL_ID`; without `--id` it renames the tab the person is
  looking at. It replaces any name, so rename when the person asks, or to give agents sharing a tab
  their shared goal; otherwise leave a name that is there.
```

## Verification

Run from the worktree. Rust commands need `ZIG` set to a Zig 0.16 binary and the `vendor/ghostty` submodule (`git submodule update --init --depth 1 vendor/ghostty`). "Before" is `5f8bb8c` on 2026-12-04, on macOS. If `master` has moved at pickup, merge it and take the "before" counts again. Rows 7 and 8 read commits, so they run after the build is committed.

| # | Command | Before | Expected after |
| -: | ---- | ---- | ---- |
| 1 | `bun install --frozen-lockfile` | installs | installs |
| 2 | `bun test scripts/fork-mods.test.ts` | 81 pass, 0 fail | 94 pass, 0 fail |
| 3 | `bun test --timeout 20000 scripts/fork-mods.test.ts scripts/fork/ scripts/agents.test.ts scripts/mod-storage.test.ts scripts/changes.test.ts scripts/files.test.ts scripts/palette.test.ts scripts/settings.test.ts scripts/default-layout-storage.test.ts` (the `fork-mods` check) | 333 pass, 0 fail | 346 pass, 0 fail |
| 4 | `bun run test:scripts` | 248 pass, 0 fail | 248 pass, 0 fail |
| 5 | `cargo test --locked --features browser-webkit -p herdr-app mods::render_tests` | 70 passed, 0 failed | 71 passed, 0 failed |
| 6 | `GIT_CONFIG_GLOBAL=/dev/null cargo test --locked --no-fail-fast --features browser-webkit -p herdr-app -p herdr-shell` | `herdr-app` unit tests 1005 passed, 0 failed; `herdr-shell` 745 passed, 6 failed; 13 lines starting `warning` | `herdr-app` unit tests 1006 passed, 0 failed; no `herdr-shell` failure outside the 6; no more warnings |
| 7 | `scripts/fork/seams upstream/master` | 1323 added, 128 removed, 45 files, 242 markers | the same 45 files; more lines in `defaults/AGENTS.md` and `src/SKILL.md` |
| 8 | `git diff --exit-code origin/master...HEAD -- defaults/layouts defaults/mods/pane defaults/mods/sheet-pane defaults/mods/sheet-tabs defaults/mods/sheet-side defaults/mods/agents defaults/mods/astrolabe-agents/fork.js defaults/mods/astrolabe-needs-you src/window.rs src/window src/model.rs crates` | exit 0 | exit 0 |

Row 6's six local failures, all in `herdr-shell`, which this work does not touch: `dependencies::tests::package_dependencies_read_package_main_or_default_to_index_js`, `dependencies::tests::package_main_must_name_a_file_confined_to_the_checkout`, `engine::quickjs::module_lifecycle_tests::loading_an_application_fetches_its_manifest_git_dependencies`, `tests::render::a_readonly_script_editor_remains_selectable`, `tests::network::websocket_sends_ordinary_and_custom_protocol_headers` (passed when run alone) and `tests::template::what_automatic_templating_of_the_safe_helpers_would_buy` (compares two timings; failed again alone). The fork's `ci` workflow passed on `master` at `5f8bb8c`.

## Live-state claims

| # | Claim the plan relies on | Probe (one read-only command) | Step that acts on it | At planning | At the acting step |
| -: | ---- | ---- | ---- | ---- | ---- |
| 1 | No type a mod receives carries a prompt | `git grep -n -i -e prompt -e message -- defaults/herdr.d.ts` (hits are dialog and command arguments only) | T1 | CONFIRMED | CONFIRMED (hits are dialog, command and feedback arguments only) |
| 2 | Tab ids are random and never reused | `git grep -n -A5 'pub fn fresh_id' -- src/model.rs` | design step 8 | CONFIRMED | CONFIRMED |
| 3 | A tab reports whether it has a name | `git grep -n '"named"' -- src/model.rs` | design step 1 | CONFIRMED | CONFIRMED |
| 4 | Nothing in the tree reads or writes a `topic` label | `git grep -n -E -e "[\"'.]topic\b" -e "topic=" -- defaults src` (no hit); control, the same with `task`, hits 8 files | T1, T3 | CONFIRMED | CONFIRMED on `origin/master` (this branch adds the first readers) |
| 5 | The relay's topic is the first non-blank line, trimmed, at most 200 characters | in a `cameronsjo/astrolabe` checkout: `git grep -n -A5 'pub fn topic_from_prompt' a7e4170 -- crates/astrolabe-relay/src/sessions.rs` | T1, T3 | CONFIRMED (unmerged branch, so re-run) | CONFIRMED |
| 6 | Settled Claude Code titles reach the app without a status glyph | for each terminal of `hc ls --json`, `hc get <id> --json`: the title's first code point where `status.app` is `claude-code` | T1 source 3 (it strips a glyph anyway) | CONFIRMED: 13 of 13 began with a letter | CONFIRMED: 12 of 12 titles began with a letter; one terminal had none |
| 7 | The pane header shows an agent's pane or program name, not its title | `git grep -n 'const name = p.name' -- defaults/mods/sheet-pane/main.js` | What changes for the operator | CONFIRMED | CONFIRMED |
| 8 | Telemetry carries tab counts, not names | `git grep -n -i tab -- src/telemetry.rs` | What changes for the operator | CONFIRMED | CONFIRMED |
| 9 | A finish the person watched goes straight to `idle` | `git grep -n -B2 -A2 'A finish you didn' -- src/model.rs` | the `worked` latch | CONFIRMED | CONFIRMED |
| 10 | A working Claude Code shows its program name, or a summary, as its title, never a shell's command line | a live-agent screen check | T1 source 3 | not run (planning may not start agents); T1's title cases are provisional until it is | unchecked: not run, needs a live agent |
| 11 | After Claude Code exits in a shell, it leaves `agents()` | a live-agent screen check | T1 source 3 | not run | unchecked: not run, needs a live agent |
| 12 | `machines()` lists each machine as `{name, layout}`, this computer's with `name` null from startup | `git grep -n -e '"layout": slot.layout()' -e 'local.connection(true' -- src/window.rs` | design steps 2 and 8 | CONFIRMED | CONFIRMED |

## Orchestrator

**Driver:** sonnet — no escalation triggers; two small mod edits and their tests in one serial run, and no security control changes.

**Estimate:** about 3 hours, much of it Rust build time.

## Tasks

### T1 — `name-sync` names a tab from its first agent's first task

**Files:** Modify `defaults/mods/name-sync/main.js`, `scripts/fork-mods.test.ts`.

**Interfaces:** Produces `taskPlan(terminals, agents, tabs, where, machines, settled, state) -> { renames: [{id, name}], state }` and `taskName(value) -> string | null`.

**Dispatch:** In-context. **Report:** —

- [x] Write the eleven `name-sync` tests of § Pinned tests (all but the agent-notes one). Fixtures follow the shapes of `agents()`, `terminals()` and `machines()`. Cases:
  - the name: a `topic` with leading blank lines and a second line; both cut examples of § Design with their exact results; control and bidi characters; a line that cleans to nothing; `42`; a multi-code-point grapheme at the 31st and 32nd place. Run these twice, once with `Intl: undefined` in `load`'s env, so the shipped `clusters` path is tested;
  - sources: `topic` over `agent-title` over title; a Claude title while idle and never worked (nothing), after working then idle (named); titles `Claude Code`, `✳ Claude Code`, `✳`, `claude --resume x`, `me@host:~`, `~/src`, the address (nothing) and `⠋ Fix login` (`Fix login`); a non-Claude title (nothing);
  - the wait: a title first and a `topic` on the next look (the `topic` wins); a title that changed on the second look (the later one); a title gone unusable on the second look (nothing, and the next usable one waits again);
  - the owner: two agents, only the second with a `topic` (nothing), then the first gone, and the first moved to another tab; an owner that worked and left, with an idle Claude Code remaining (nothing until it works);
  - a tab seen named, then cleared; a rename asked for and not yet shown;
  - one and two named terminals in a tab that also holds an agent with a `topic` (nothing);
  - a remote machine with a working Claude agent and a good title but no terminals listed, and one with layout `loading` or `unavailable` (no rename, no record);
  - a closed tab's record dropped; a listed machine with no tabs kept; a removed remote machine's dropped only when `settled`; this computer's never dropped by the `machines()` rule;
  - the tick with stubbed `terminals`, `agents`, `spaces`, `panes`, `machines`, `run`, `checking`, `localStorage`;
  - the pin of § Design.
- [x] Run row 2: the new tests red.
- [x] Implement as § Design says. Import `agents` and `machines`. `init` loads `tasks`, keeping only well-formed records. The tick runs `plan` and `taskPlan` over one reading of each list, counts looks for `settled` (30), and writes `tasks` only when it changed.
- [x] Run row 2: 0 failures (92 pass).
- [x] Staged breaks, each alone from a copy kept inside the worktree and restored with `cp`, each shown to redden its test: take the whole value in place of the first line; replace `clusters` with a split into code points; require "not idle now" in place of the latch; read titles of any harness; rename a fallback on first sight; let a later agent replace the owner; count an owner in any tab as present; keep `worked` across an owner change; never record done; record done when the rename is asked for; drop the named-terminal skip; drop the readiness check; never drop a record; do not write `tasks` in the tick; change `DROP` in the copy.

### T2 — The Astrolabe agents list shows the tab's name

**Files:** Modify `defaults/mods/astrolabe-agents/main.js`, `scripts/fork-mods.test.ts`, `src/mods/render_tests/fork_agents.rs`.

**Dispatch:** Serial after T1 (shared test file) · In-context. **Report:** —

- [x] Add `astrolabe-agents: a lone agent in a named tab leads with the tab's name`, loading `paneLabel` through the existing `astrolabeAgents` helper, with a tab name that differs from the live title: lone and named gives the tab's name over `agent-title` and the title; a pane name still wins; not lone, or unnamed, as before.
- [x] Add `the_astrolabe_agents_row_shows_a_named_tabs_name`: `pair_scene_in` with `astrolabe-agents`, `json!(props())` and an `agent-title` label on the lone agent `c2`. Within the `ag-c2` row the tree has the tab's name (`Lone task`) and not that label. The helper's sort argument does not reach this mod, which sorts by its own key; the default is Priority.
- [x] Run both: red.
- [x] `paneLabel(a, tab, named, alone)`: `clean(a.pane_name) || (alone && tab?.named ? tab.name : "") || named || liveTitle(a) || tab?.name || a.program?.name || ""`. Both call sites pass `tabCounts.get(a.tab) === 1`. Update the comment above it, the one in `row()` that lists the order (above `const full`), and the file header's "rows named by their own pane" if it no longer holds.
- [x] Run rows 2 to 5: 0 failures (row 2 at 93 pass). Staged breaks: pass `alone` as `false` at the call sites → the render test red; move the tab-name term after `named` → both red.

### T3 — Docs

**Files:** Modify `docs/fork/CHANGES.md`, `defaults/AGENTS.md`, `src/SKILL.md`, `scripts/fork-mods.test.ts`.

**Dispatch:** Serial after T2 · In-context. **Report:** —

- [x] Add `name-sync: both agent notes say how a tab gets its name`: in the `FORK(background-mods)` block of each of `defaults/AGENTS.md` and `src/SKILL.md` (from that comment to the next `<!-- FORK(` or the end of the file; both files already say some of these words elsewhere), with white space collapsed, expect `name-sync`, `topic=`, `tab.rename`, `agents()` and `first non-blank line`. Run: red.
- [x] Add § Ledger entry; update the label order in the `astrolabe-agents` bullet of § Astrolabe layout (for a lone agent in a named tab, the tab's name comes right after the pane's name); in § One name follows one agent onto its tab, correct the reason the pane border label was not ported (the pane header shows the program's name before its title); apply § Agent notes. Re-run live-state claim 5.
- [x] Run rows 2 and 3: green (row 2 at 94 pass). Staged break: remove `topic=` from the `src/SKILL.md` block, and the agent-notes test is red.

### T4 — Checks, screen check, polish, push

**Dispatch:** Serial after T3 · In-context. **Report:** —

- [x] Verification rows 1 to 6; commit with explicit paths; rows 7 and 8. Fill the live-state cells.
- [x] Scratch-app check with no agent. `df -h /` over 40 GB free; `FRESH=1 scripts/browser-dev-run --background --webkit`; take the scratch root from its `home:` line and drive it only through `<scratch root>/herdr-app`. Run `do layout.switch --name astrolabe`: a new home starts on `main`, whose sidebar this work does not change. A stand-in is a shell script that waits a few seconds, sets a terminal title longer than 32 characters and reports `claude-code` working (OSC 7501, as `scripts/notes-clips/` does). Open it with `tab.new` and `argv` only, no `name`, and confirm the tab shows its number first. Expect: the tab takes the title cut with `…`, and the Astrolabe agents row reads the cut name, not the full title; after `tab.rename` and a second stand-in in a `pane.split`, the name stays; a cleared name stays cleared. Screenshot with `<scratch root>/herdr-app shot <scratch root>/t4-<n>.png`. No Claude Code runs in the dev build, so the operator's tab-naming hook, a Claude Code stop hook, has nothing to start it there. The scratch home does not isolate the relay, so click no approval. Quit with `<scratch root>/herdr-app do app.quit`, then under the scratch session (`HC_SESSION=hbd-<suffix>`, `XDG_STATE_HOME=<scratch root>/state`) `hc server status` must report no running core, and no process may still run from the scratch root.
- Not run (needs a live agent): a typed `claude` naming its tab, and live-state claims 10 and 11.
- [x] Run the pre-PR polish pass over the build; fold findings.
- [x] Tick tasks, add Deviations, commit, push, assert the remote head equals the local one, refresh the PR body with the results.

## Plan gate rulings

Given at the gate on `55987e9` by the orchestrating session under the operator's standing word, and reported to the operator.

1. **Q1: yes.** The terminal title names a tab as the last source when no `topic` is published. It is the one exception to "same rule as the relay".
2. **Q2:** the `topic` publisher is tracked as Linear CAM-2408 and is not in this PR. This build reads `topic` first, then the fallbacks, and touches no hook.
3. **Q3: yes.** The first look after the update names existing unnamed tabs.
4. **Q4: accepted.**
5. A raw first line is stored as a tab name, trimmed and cut as § Design says. Filtering is the publisher's job (CAM-2408). A tab named after its program counts as named.
6. **Screen check:** T4 runs only what needs no agent in the dev build. The live-agent part is not run, and live-state claims 10 and 11 stay unchecked. If the scratch app cannot be shown to be the only `herdr-app` the operator's tab-naming hook could reach, no dev app is started.

## Questions handed up at the gate

- **Q1. May a tab be named from Claude Code's title when nothing published the first task?** Nothing the app holds carries a typed prompt, so the relay's rule can only be applied by whatever publishes the line; a title is not that line and can differ from the relay's topic. **Recommended:** yes, as the last source, because without it a typed agent names no tab until Q2's publisher exists. T1 builds source 3 only on a yes. On a no, source 3, the latch, their tests and breaks drop, and done-when 2 is met only once a publisher ships. Related: the relay's rule applied as written gives weak names for some first lines (a path, a slash command, `hi`); the plan keeps the rule rather than filter.
- **Q2. Who publishes `topic`?** Best ruled before the build. **Recommended:** change the operator's existing tab-naming hook into a prompt-submit hook that publishes `topic` once per session, in the same rollout, as its own tracked issue (this phase may file none). That applies the relay's rule exactly and ends a race: while the old hook stays, whichever writes a tab's name first keeps it, and its names are cut differently. The publisher, not the mod, decides whether to withhold a line that looks like a secret. Not checked: whether the prompt-submit event fires for a prompt given on the command line.
- **Q3. Should the first look after the update name tabs that already exist?** **Recommended:** yes. Where `sheet-tabs` draws the tabs (the Astrolabe layout included) such a tab already shows its agent's title, so what changes is that the name stops moving; elsewhere a number becomes a name. Either way it is the summary of that moment, not the first task, an idle resumed session waits until it works, and a tab cleared before the update can be named. A rename fixes any of these. Naming only tabs made after the update needs a baseline per machine and more state.
- **Q4. The live title and the `agent-title` label leave the Astrolabe row of a lone agent in any named tab, blocked rows included.** **Recommended:** accept: one tab, one name, as `sheet-side` already shows it; a second line with the live text belongs to the later sidebar tree (CAM-2380), which owns that row's layout. The other choice keeps today's row until then, and done-when 5 is not met by this work.

## Deviations

- **T1, title test:** besides the lower-case `claude` rule, the literal title `Claude Code` is refused, so a Claude Code agent that reports no program does not name its tab after the harness.
- **T1, tests:** the title test also covers statuses other than `working` (`blocked`, `done`, `error`) and a terminal that changes harness after Claude Code worked there. The first of these caught a build that latched only on `working`, short of § Has worked.
- **T2, call sites:** both go through one `labelOf` helper, so `alone` is computed in one place.
- **T2, render test:** a second scene puts two agents in a named tab under the grouped sort, because no planned test failed when the call site always said `alone`. `pair_scene_in` reads a `pair-tab` key from its labels to name that tab.
- **T3, agent notes:** the long `defaults/AGENTS.md` bullet is two bullets. The `src/SKILL.md` bullet keeps its older sentence about nobody having named the tab and a rename that follows.
- **Review fold, the `topic` command:** both notes give `hc label <terminal> "topic=$line"` and say the line is never pasted into command text. The planned single-quoted form breaks on an apostrophe, and the shell can then run part of the line.
- **Review fold, the ledger:** the entry shipped in `docs/fork/CHANGES.md` differs from § Ledger entry. A cleared tab gets no task name, but a terminal named or renamed in it afterwards still names it, as before this work; and only the copied cleaning and path test are pinned.
- **Review fold, two names:** a first line that cuts to nothing but the ellipsis names nothing, and a tab name made only of digits does not lead a lone agent's row. Each has a test case. The render test's lone tab now has a name unlike its agent's title.
- **Polish, docs:** both agent notes also say that a tab from the + agent menu is named this way, and the Astrolabe list's and `name-sync`'s file headers now name which row reads the tab's name. The README's tab-naming line says a first task names a tab too, which the plan did not list.
- **Review round 1, name length:** the plan capped a name at 32 characters only, and one character can be any number of code points (`a` with 4000 combining marks passed uncut). A name is now also at most 64 UTF-16 code units, cut only where the splitter ends a character, and a run of combining marks keeps its first four, so real text with a longer run loses the rest (accepted). A first character of 64 units or more is refused, unless it is the whole line and exactly 64. Half a character left by the 4096-unit read is dropped. The agents list render test also reads only the row it names.
- **T4, launch:** the scratch app was started with the `HC_*` variables of the building terminal removed. `scripts/browser-dev-run` keeps them, and its exit step runs `hc server stop`.
- **T4, cleanup check:** `hc server status` is not a read here: on macOS it started the stopped scratch core again, which brought the four kept stand-in terminals back as shells. Those were killed and removed, the core stopped, and the process list used as the check.
- **T4, added case:** a tab renamed before its stand-in reported kept that name, and its lone agent's row read it in place of the longer title. That row, not the first tab's, shows the sidebar change on screen: the sidebar's width truncates the cut name and the full title alike.

## Learnings

- A test helper with a defaulted parameter cannot be passed `undefined` to mean "no `Intl`": the default applies, and the cut path the app runs went untested until a staged break stayed green.
- Restoring a staged break with a copy that keeps the old modification time leaves `cargo` with the broken mod embedded. Restore with a plain copy.
- A render assertion on a name proves nothing while the tab, the terminal and the agent all carry the same text. Give the one under test its own.
