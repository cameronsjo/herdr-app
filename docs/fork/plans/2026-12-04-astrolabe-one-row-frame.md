---
status: in-flight
next: "review at head and the ready flip by the orchestrator -> merge by the operator; then the header follow-up (browser bar and move button onto sheet-pane, Done-when 7), filed by the operator"
branch: cam-2354-featherdr-app-astrolabe-layout-moves-to-the-one-row
pr: cameronsjo/herdr-app#134
updated: 2026-12-04
approved_session_id: bab0894a-f8ab-4b34-9bb9-fcca22706ddb
date: 2026-12-04
session_id: bab0894a-f8ab-4b34-9bb9-fcca22706ddb
model: claude-opus-5-5
harness: claude-code
machine: cf6e768835c7
---

# Astrolabe layout moves to the one-row frame (CAM-2354)

## Context

`defaults/layouts/astrolabe.json` still uses the old frame: a `workspace-chrome` brand row (46 px) and footer (69 px), the old `spaces` list, a 42 px `tabs` row, padded `work-body` with free-floating rounded panes, a 30 px `pane` header, and a 28 px `astrolabe-status` row under the work area. Upstream 0.1.19's stock frame (`defaults/layouts/main.json`) is a full-height 268 px sidebar (`sheet-side` top, lists, foot), one 46 px `sheet-tabs` row, and one rounded sheet (11 px corners) whose panes are split by hairlines under 32 px `sheet-pane` headers.

This change moves the astrolabe layout onto that frame. It is a frame swap: everything a person can see or answer in this layout today stays. The operator's rulings on the issue fix the target (Linear CAM-2354, rulings of 2026-12-04; decisions doc numbers 3, 9, 28, 30, 33; screens 1 and 20 of the screens canvas). Those sources are private; this plan cites them by number only.

Base: `origin/master` at `24b036c`. Under D1 options A and B only `defaults/layouts/astrolabe.json`, `scripts/fork-mods.test.ts` and `docs/fork/CHANGES.md` change; option C also changes `defaults/mods/sheet-pane/` and `defaults/mods/pane/` (T1c). No Rust changes, no approval or relay code.

## Decision D1: the pane header (ruled: A)

**Ruling, 2026-12-04 (the operator, relayed through the orchestrator at the plan gate): option A.** The header stays the `pane` mod at height 32; this PR is a layout-only frame swap, so no file under `defaults/mods/` changes, T1c is not built, and there are no Rust changes. Done-when line 7 is knowingly not met here; a follow-up the operator files moves the browser bar and move button onto `sheet-pane`. The status row stays 28 px, and the gate kept the plan's other choices (`sidebar_button` left out, `pane_gaps` and `space_marks` copied, stock `terminal_padding`, no `sidebar-lists` divider). The analysis below is as presented at the gate.

The issue's line "pane headers come from stock `sheet-pane`" and its rule "nothing visible or answerable today leaves" cannot both hold with `sheet-pane` as shipped:

- The astrolabe layout is the only shipped layout whose pane header is the `pane` mod (`git grep '"mod": "pane"' -- defaults/layouts` finds only `astrolabe.json`). `pane` is an upstream mod that carries two fork features as marked seams:
  - **The browser bar** (`FORK(browser)` in `defaults/mods/pane/main.js`, drawn by the fork-only `pane/browser.js`, 198 lines): back, forward, reload, the address field, zoom − NN% +, the viewport button, open in the default browser, and DevTools on a browser pane. The zoom keys (`cmd-=`, `cmd--`, `cmd-0`) work without it. Back, forward, reload, navigate and DevTools exist only as commands that require a browser id (`src/commands.rs`), which the palette does not list, so the bar is how a person drives a browser pane; viewport and open-in-default-browser take optional arguments and probably have palette entries (unverified).
  - **The move button** (`FORK(move)`): on hover over a terminal pane, opens the `move-pane` dialog. In this layout the right-click pane menu (`astrolabe-menu`, "Move to…", `defaults/mods/astrolabe-menu/main.js:56`) opens the same dialog, so without the button moving a pane stays one right-click away.
- Stock `sheet-pane` (`defaults/mods/sheet-pane/main.js`, 94 lines, identical to upstream) draws the program icon, name, a clickable "Zoomed · N panes" chip, `folder · branch`, a status mark (spinner, "Needs you", done dot), on hover split, zoom and close, and colors the header with a full-screen program's background (`program_background`). `pane` draws the folder without the branch, no Zoomed chip, and always paints the theme background with a bottom hairline (`pane/main.js:78-80`), so it ignores `program_background`.

Options:

- **A. Keep the `pane` header at 32 px.** Header content `{ "mod": "pane" }`, height 32. Nothing visible today leaves and no fork code is added, but **Done-when line 7 is not met**, and the header does not match the stock frame: no branch, no Zoomed chip, and with a full-screen program that paints its own background the active tab and the terminal take that color while the header between them stays theme-colored. Its bottom hairline may double the sheet's 1 px pane hairline. Needs a follow-up issue for line 7.
- **B. Stock `sheet-pane`, accept the loss.** Line 7 holds. The browser bar leaves this layout and, since no other shipped layout names `pane`, every shipped layout: browser panes keep only the zoom keys. The move button's dialog stays in the right-click menu. Breaks the frame-swap rule for the browser bar.
- **C. Stock `sheet-pane` plus the fork's seams, moved from `pane`.** `pane/browser.js` and its icons move to `sheet-pane/`, `sheet-pane/main.js` gains the marked `FORK(browser)` and `FORK(move)` seams `pane/main.js` has today, and `pane/main.js` returns to upstream's text (T1c). Both lines hold; the fork's lines in upstream files move rather than grow (`scripts/fork/seams` reports the footprint). Costs: it lifts the brief's "`sheet-pane` as shipped" rule; the `main` layout gains the browser bar and move button too; `sheet-pane` is upstream's newest mod (added 2026-11-30, changed 2026-12-01), so its seams will likely conflict more often than `pane`'s did (`docs/fork/CHANGES.md` already records two `pane` conflicts); and moving the browser bar's code is browser-pane work, which takes a security review of the bar's file set (the address shows what `browsers()` gives, with no query or fragment unless agent access is on). About 2 more hours.
- **D. A fork-owned clone of `sheet-pane` with the browser bar and move button** (for example `astrolabe-pane`), zero lines in upstream files. Line 7 is met in look but not in name ("stock `sheet-pane`"), and the clone drifts from upstream the way `astrolabe-agents` does; decision 33 ruled out a clone for the sidebar ends, and whether that extends to the header is the operator's call.

**Recommendation: C.** It is the only option that meets line 7 and keeps the browser bar, and it trades the fork's `pane` seams for `sheet-pane` seams instead of adding new ones. If the operator wants no upstream mod touched in this PR, B with a follow-up for C is the fallback; A is not recommended, because it ships with a fixed Done-when line unmet. Under A or B, the orchestrator or operator files the follow-up issue before T3 (this session files no issues).

## Goal

The astrolabe layout draws on upstream 0.1.19's one-row frame, as `main.json` does, keeping its three sidebar lists, its needs-you approval block, its status row, its Files and Changes panels and its terminal menu; tests pin the frame's sizes.

## Target layout

```text
root (row, background chrome, titlebar none, traffic_lights [12,16],
      terminal_padding [6,18], options: pane_gaps, space_marks,
      terminal_menu astrolabe-menu)
├─ sidebar (column, 268 px, min 44, max 480, not resizable)
│  ├─ sidebar-top     46 px  sheet-side {part: top}     window_drag
│  ├─ sidebar-lists   column, no divider (as today)
│  │  ├─ spaces       weight 1,   min 90   sheet-side {part: spaces}
│  │  ├─ agents       weight 1,   min 90   astrolabe-agents
│  │  └─ needs-you    weight 0.5, min 180  astrolabe-needs-you
│  └─ sidebar-footer  32 px  sheet-side {part: foot}
└─ work (column, not resizable)
   ├─ tabs          46 px  sheet-tabs                window_drag
   ├─ work-body     row, not resizable
   │  ├─ sheet-left-margin   row, 8 px, hidden, no children
   │  ├─ sheet   row, background "background", corners 11 (outside chrome),
   │  │          divider 1 px border
   │  │  ├─ main   block, background "border", content: tab active,
   │  │  │         pane {gap 1, background "background",
   │  │  │         border 1 "background", focus 1 "accent",
   │  │  │         focus_lone false, veil 0.15, lone true,
   │  │  │         header {content per D1, program_background true,
   │  │  │         height 32}}
   │  │  └─ panel  column, hidden, 368 px (min 280, max 900), padding [1,0]
   │  │     └─ panel-body  stack, active files
   │  │        ├─ files    files   {bare: true}
   │  │        └─ changes  changes {bare: true}
   │  └─ sheet-right-margin  row, 8 px, no children
   ├─ work-bottom   row, 8 px, no children
   └─ status        28 px  astrolabe-status
```

Rule for T1: every node takes **all** of `main.json`'s keys at `24b036c` for the node of the same id, then the tree above overrides them. The `main` block's keys are listed in full because they draw the frame (its `background: "border"` under `pane.gap: 1` is what paints the hairlines between panes). Under D1 A the header's `program_background` stays (it has no effect with `pane`). Differences from `main.json`, all on purpose:

- `sidebar-lists` holds three blocks (the operator's ruling), not `sheet-side {part: agents}`, and has **no divider**: `astrolabe-agents` and `astrolabe-needs-you` each draw their own 1 px top rule (`astrolabe-agents/main.js:489`, `astrolabe-needs-you/main.js:477`), so `main.json`'s divider would double it, and today's layout has none (the blocks are not drag-resizable today and stay so). The needs-you block keeps weight 0.5 and the 180 px floor, which `scripts/fork-mods.test.ts` pins.
- `panel-body` has no `needs-you` child: the welcome-screen test in `src/mods/render_tests/fork_needs_you.rs` asserts this layout has none, and the sidebar block is this layout's needs-you surface.
- `status` (28 px) sits under `work-bottom`.
- Root `options` carries `pane_gaps` and `space_marks` (copied verbatim from `main.json`), not `sidebar_button` or `helpers` (1a).
- `terminal_menu` is `astrolabe-menu`; no `preview`.

What changes for a person on this layout (the stock frame's, all accepted by the rulings):

- Sidebar 284 → 268 px; tab row 42 → 46 px; 8 px gaps and 10 px rounded panes → 1 px hairlines inside the 11 px sheet (`pane_gaps` "8" in Settings brings back gapped, rounded panes); pane header 30 → 32 px; `terminal_padding` `[14,12]` → `[6,18]`; root background `canvas` → `chrome`, no divider between sidebar and work. Together the header and padding cost about one terminal row per pane.
- The brand row and old footer leave: the Herdr mark and name; the go-to-tab search button (`cmd-p` / `ctrl-shift-k` still open `picker`); the footer's Add machine button (now in the foot's machine menu, `sheet-side/menus.js:106`, one more click). Settings and its update dot stay, in the foot. New: the foot's machine switcher, and the top row's "Search or run" field (the command palette; on macOS beside the window buttons it sits at the top of the spaces block instead).
- New in Settings for this layout: `pane_gaps` (default off) and `space_marks` (Color or Letter).
- Files and Changes draw `bare` inside the sheet, as in `main`: a 32 px header instead of 42 px, and no rounded card of their own (`files/main.js:279-283`).

## Settled from the code (brief items 1a to 1d)

### 1a. Layout ids and root options the mods read or write

Checked at `24b036c` with live-state probe 2 (below the claims table).

- `sheet-*` block ids:
  - `sidebar`: read by `sheet-side` (`main.js` render, `sidebar.js` `toggleSidebar`, `rememberWidth`) and `sheet-tabs` (`main.js` render, `syncSidebar`); resized, shown and hidden by both through `sidebar.js`.
  - `sheet-left-margin`: shown and hidden by both (`sidebar.js` `hideSidebar`/`showSidebar`; `sheet-tabs/main.js` render keeps it opposite to the sidebar). Starts `hidden: true`.
  - `panel`: read, shown and hidden by `sheet-tabs` (`showPanel`, `syncPanel`, `panelButton`).
  - `panel-body`: read and selected by `sheet-tabs` (`layout.select {stack: "panel-body", child}`); its child ids (`files`, `changes`) are the panel buttons' values. `sheet-tabs/fork-needs-you.js` looks for a `needs-you` child there, finds none, and draws no Needs you button.
  - `sheet-pane` reads no layout id.
- `astrolabe-*` mods: `astrolabe-agents` and `astrolabe-needs-you` read `sidebar`'s width to draw their rail (under 160 px, the same threshold as `sheet-side`'s `expanded`); `astrolabe-agents`' "»" resizes `sidebar` through its own `toggleSidebar` (`astrolabe-agents/main.js:25-31`), which keeps the global `sidebar.width` key (see 1c).
- Root values: `traffic_lights` (read by `sheet-tabs` for the left padding beside the window buttons) and `cloned_from.name` (written by the app on a cloned layout, read by `rememberWidth`).
- Root `options` read through `layoutOptions()` (an empty record when a layout has none):
  - `sidebar_button` (`sheet-side` and `sheet-tabs`, `sidebar.js` `sidebarMode`): **not added**. Without it `sidebarMode()` is `rail`, today's behavior. With it, Settings offers Hide, and a hidden sidebar removes the `astrolabe-needs-you` block, this layout's only approval card surface (the rail keeps its count; a hidden sidebar shows only the status row's text). An unanswered approval times out as a deny.
  - `space_marks` (`sheet-side/spaces.js` `lettersOn`): added, copied from `main.json`.
  - `helpers` (`sheet-side/agents.js:337` only, the `part: agents` list): not added. This layout draws `astrolabe-agents`, which reads no layout option (`git grep layoutOptions -- 'defaults/mods/astrolabe-*'` is empty).
  - `pane_gaps` (`main.json`'s; applied by the app to `sheet`, `main` and `panel`, read by no mod): added, copied verbatim. It defaults to off, so it changes nothing until picked, and its "8" is the way back to today's gapped look.
- Shared keys: `["sidebar.width", "<layout name>"]` (sheet-side's remembered width) and `workspace.panels` (which panel buttons show). No layout change needed.

### 1b. Where the status row sits

Below the sheet's 8 px bottom margin, inside the work column: `tabs` 46, `work-body`, `work-bottom` 8, `status` 28. It keeps the Done-when line's "8 px right and bottom margins" literal and the sheet's bottom corners on chrome; `astrolabe-status` draws a chrome background with a 1 px top rule (`astrolabe-status/main.js:61-62`). It spans the work column only; the sidebar stays full height. Its top rule sits 4 px below the sidebar foot's (28 px against 32 px): accepted, since the 28 px height is fixed by the issue; T4 looks at that corner.

### 1c. What an installed copy of the old layout does on the next start

`mods::sync_layouts` (`src/mods.rs:231`) runs at every start and compares the installed `layouts/astrolabe.json` with its fingerprint in `installed.json`:

- Unedited copy (fingerprint matches): replaced by the new layout, with no note.
- Edited copy: renamed to `astrolabe-edited.json` (or `astrolabe-edited-2.json` and so on, `available_name`), its layout clicks and layout options copied to that name, a note shown, and the new layout written as `astrolabe.json`.
- No recorded fingerprint: kept aside as `astrolabe.json.before-<version>`.

Layout clicks in `layouts/.state/astrolabe.json` (`src/layout_sync.rs`, `State.file`) drop for any field the file changed, so a saved sidebar width (any dragged or remembered value) is dropped and the sidebar starts at 268 px; clicks on ids that still exist with unchanged fields carry over, including the `spaces` and `agents` weights (both stay weight 1 in the file). Old-only ids (`brand`) are ignored. The running app keeps the old layout until it restarts.

After the first fold: `sheet-side`'s top toggle remembers the width under `["sidebar.width","astrolabe"]`, while `astrolabe-agents`' "»" (on macOS with `titlebar: none` the rail's only expand control, since `sheet-side`'s top draws no toggle there) restores the global `sidebar.width`, which the old layout's toggle set (often 284). So unfolding with "»" can bring back the old width. Not fixed here: the clone's toggle is `astrolabe-agents` code, which CAM-2380 replaces; T4 records what it does.

### 1d. Which tests change

- `scripts/fork-mods.test.ts`, "astrolabe layout JSON defines spaces, …" (line 764): two changes. `expect(mods).toContain("spaces")` changes to a check for the `sheet-side` block with `part: "spaces"`, since the layout no longer names the old `spaces` mod; the list-order expectation becomes the three blocks' mod plus part. The `astrolabe-agents`, `astrolabe-needs-you`, `astrolabe-status`, `files`, `changes` checks, the weight rule and the 180 px floor stay.
- "astrolabe layout names astrolabe-agents, astrolabe-needs-you and astrolabe-menu, and no upstream copy of them" (line 792): unchanged; it still holds.
- A new test pins the frame (T2).
- Rust tests relied on, unchanged: `the_welcome_offers_the_needs_you_panel_only_in_layouts_that_have_it` (`src/mods/render_tests/fork_needs_you.rs`, includes `astrolabe.json`), `shipped_layouts_and_keys` (`src/mods/render_tests.rs:1686`: every shipped layout parses as a `Node` and names only shipped mods), `shipped_layouts_name_every_node` (`src/layout_sync.rs:396`: every node has an id).
- Under D1 C, the shipped-mod render tests that draw `mods/pane` and `mods/sheet-pane` (`src/mods/render_tests.rs`, including the `FORK(move)` fixture arm) change with the seams (T1c).
- No security assertion is touched: the `astrolabe-ctl`, `operator.sock`, approve and deny scans in `scripts/fork-mods.test.ts` read mod sources this change does not edit.

## Done when → change → check

| # | Done when (issue) | Change | Check |
|-: | --- | --- | --- |
| 1 | Sidebar 268 px, full height | T1: `sidebar` 268 px, root's first child | T2 frame test |
| 2 | Top is stock `sheet-side` top, 46 px, fold button | T1: `sidebar-top` | T2: mod, `part: "top"`, 46 px; T4 screen check shows the fold button |
| 3 | Footer is stock `sheet-side` foot, 32 px | T1: `sidebar-footer` | T2: `part: "foot"`, 32 px; T4 screen check |
| 4 | Three blocks in order: `sheet-side` spaces, `astrolabe-agents`, `astrolabe-needs-you` | T1: `sidebar-lists` | T2: changed line-764 test (mod + part) |
| 5 | One 46 px `sheet-tabs` row, then the sheet (11 px corners, 8 px right and bottom margins) | T1: `work` column | T2 frame test |
| 6 | Active tab joins the sheet, as `sheet-tabs` draws it | T1: `tabs` directly above `work-body`, no gap, as `main.json` | T4 screen check |
| 7 | Pane headers from stock `sheet-pane`, 32 px | T1 per D1 (met under B, C; not under A) | T2: header mod and height; T4 screen check |
| 8 | Files and Changes panel children stay | T1: `panel-body` children `files`, `changes` (`bare: true`) | T2: child ids exactly `["files","changes"]`; `fork_needs_you` welcome test |
| 9 | `terminal_menu` stays `astrolabe-menu` | T1: root key kept | existing line-792 test |
| 10 | `astrolabe-status` row stays | T1: `status` 28 px | T2: `status` 28 px, last child of `work`, after `work-bottom` |

## Loop

Loop: none — a layout file creates no queue item, message, claim or flag. The one existing closer it hosts, the relay approval card in the `astrolabe-needs-you` block (an unanswered approval times out as a deny), stays in the sidebar, and the layout offers no setting that hides it (`sidebar_button` left out, 1a).

## Workarounds

3 workarounds, 0 on platforms the operator owns (the `sheet-*` mods are upstream's; the fork can only add seams to them). Highest: the separate needs-you sidebar block, Kept reliability 1×2 = 2, kept. Approval files 0 issues; under D1 A or B the orchestrator or operator files the header follow-up.

| Workaround | Limit, checked by | Owner | Kept | Fixed | Route |
|---|---|---|---|---|---|
| Relay approvals keep a fork sidebar block (`astrolabe-needs-you`) between the stock lists | `sheet-side` draws only the parts `top`, `spaces`, `agents`, `foot` (`defaults/mods/sheet-side/main.js` `render` switch), and no approval card | upstream | reliability 1×2 = 2: a separate list with its own look in a stock sidebar; approvals stay visible, which is what matters | n/a | kept — leaves with CAM-2359 after CAM-2380 and CAM-2393 (the operator's ruling) |
| `sidebar_button` left out so the approval block cannot be hidden | `sheet-side`'s Hide mode hides the whole `sidebar` node (`sheet-side/sidebar.js` `hideSidebar`), with no per-block exception | upstream | reliability 1×1 = 1: the person loses Hide in this layout; the rail still folds | n/a | kept — revisit when approvals have a second surface (CAM-2359) |
| Under D1 A only: the old `pane` header inside the stock sheet | `sheet-pane` draws no browser bar or move button (`defaults/mods/sheet-pane/main.js`) | upstream | reliability 2×2 = **4**: Done-when 7 unmet, a theme-colored header band against program colors, a possible doubled hairline | n/a (C is the fix) | kept only if the operator picks A — accepted by the operator at the D1 ruling; T4 checks the hairline and the program-color case |

Minor: `astrolabe-agents` (a clone of the old `agents` mod) instead of `sheet-side {part: agents}`, because the clone carries the fork's priority-by-repo sorts (`scripts/fork-mods.test.ts` "astrolabe clones" test) — reliability 1×1 = 1, kept until CAM-2380; it looks a little different from the stock lists, which the issue accepts, and its "»" restores the global width (1c).

## Alternatives declined

- **Merge the three lists into one tree now** — CAM-2380, by the operator's ruling.
- **Drop the needs-you block and use a Needs you panel child** — the block is the only approval surface in this layout; the welcome test pins that it has no panel child.
- **A cloned `sheet-side` top with fork controls** — the operator chose the stock top (decision 33).
- **Status row in place of the 8 px bottom margin** — breaks the "8 px bottom margin" Done-when line, and the sheet's bottom corners would sit on the row's rule.

## Panel

Panel: plan-reviewer (conflicts lens), plan-reviewer (task lens), red-team-reviewer, user-experience-reviewer, cameron-review ran — 40 findings, 38 folded in, 2 declined (see Panel review — findings declined)

Main corrections folded in: D1 rewritten (the move dialog stays in `astrolabe-menu`'s "Move to…", so B costs the browser bar only; A fails Done-when 7 and ignores `program_background`; C moves the `pane` seams rather than adding new ones; D added; recommendation changed from A to C); `sidebar_button` left out so Hide cannot hide the approval block; `sidebar-lists` divider dropped (the fork lists draw their own rules); `pane_gaps` copied; `astrolabe-agents`' rail toggle and width key named; T2 assertions made exact and every new assertion given a staged break; live-state probe 2 fixed so it can fail.

## Panel review — findings declined

- **Status row 32 px so its rule lines up with the sidebar foot's (UX)** — the 28 px height is fixed by the issue and the brief; T4 looks at the corner and the operator can rule on it there.
- **Under C, leave the browser bar's zoom − and + buttons out, since keys cover them (UX)** — C moves the bar as it is; trimming its controls is a separate design change, not part of a frame swap.

## Global constraints

- `sheet-side` and `sheet-tabs` are used as shipped; `sheet-pane` too unless the operator picks D1 C. None is cloned unless the operator picks D. No mod folder is deleted. The old frame's folders stay load-bearing: `sheet-tabs` and `sheet-pane` load `workspace-chrome`'s `sidebar.svg`, `plus.svg` and `spinner.svg`, `tabs`' `win-*.svg` and `pane`'s split, zoom, unzoom and close icons; `astrolabe-status` loads `workspace-chrome` icons.
- Layout JSON carries no `FORK(` marker; `docs/fork/CHANGES.md` records the change (§ Astrolabe layout, and § Unmarked seams is unchanged because `astrolabe.json` is a fork-only file).
- No approval or relay code changes. Under D1 C the browser bar's code moves, which takes the security review in T1c. Any other security-control change: stop and report.
- Rust builds and runs use an isolated home (`scripts/browser-dev-run`); never stop or restart the running app or `herdr-core`.
- Staged-break copies go to the session scratchpad, never beside the file in the repo; restore with `cp`, never destructive git.
- Design rules: no key approves; the app never makes or tracks a worktree; a control with a hotkey or palette entry gets no button; "pane", never "tile".

## Live-state claims

| # | Claim the plan relies on | Probe (one read-only command) | Step that acts on it | At pickup | At the acting step |
| -: | ---- | ---- | ---- | ---- | ---- |
| 1 | `main.json` is the stock one-row frame the Target copies | `git show origin/master:defaults/layouts/main.json` | T1 | | |
| 2 | The mods read the ids and options listed in 1a and no others | the command in the fenced block under this table (30 lines at `24b036c`: 26 in the `sheet-*` mods, 4 in `astrolabe-*`; zero output means the probe broke) | T1 | | |
| 3 | `astrolabe.json` is the only shipped layout naming the `pane` header | `git grep -n '"mod": "pane"' -- defaults/layouts` | D1 | | |
| 4 | `astrolabe-menu` opens `move-pane` ("Move to…") | `git grep -n 'move-pane' -- defaults/mods/astrolabe-menu/main.js` | D1 | | |
| 5 | `pane` paints its own background and bottom rule and never reads `program_background` | `git grep -n 'program_background\|border_b\|\.bg(t.background)' -- defaults/mods/pane/main.js` | D1 A | | |
| 6 | No `astrolabe-*` mod reads layout options | `git grep -n layoutOptions -- 'defaults/mods/astrolabe-*'` | T1 (options) | | |
| 7 | `astrolabe-agents` and `astrolabe-needs-you` draw their own top rule | `git grep -n 'border_t(1)' -- defaults/mods/astrolabe-agents/main.js defaults/mods/astrolabe-needs-you/main.js` | T1 (no divider) | | |
| 8 | `workspace-chrome` icons are loaded by other mods | `git grep -n 'mods/workspace-chrome/' -- defaults/mods/sheet-tabs defaults/mods/sheet-pane defaults/mods/astrolabe-status` | Constraint | | |
| 9 | `sync_layouts` replaces an unedited shipped layout and sets an edited one aside | `sed -n 231,281p src/mods.rs` | 1c, T3 | | |
| 10 | The welcome test asserts no Needs you card for this layout | `git grep -n 'astrolabe.json' -- src/mods/render_tests/fork_needs_you.rs` | T1, T4 | | |
| 11 | Free disk is over 20 GB before the Rust build | `df -h /` | T4 | | |

Probe 2 (kept out of the table, where a pipe needs escaping and the escaped form matches nothing):

```bash
git grep -nE -e 'findNode\(' -e 'find\(layout' -e 'layout\.(show|hide|resize|select)' -e 'layoutOptions\(\)' -- defaults/mods/sheet-side defaults/mods/sheet-tabs defaults/mods/sheet-pane 'defaults/mods/astrolabe-*'
```

## Orchestrator

**Driver:** opus — continues in this cos worker session; the edit is small (one JSON file, one test file, one doc section under A or B), but the dev-build screen check, D1's follow-through, and under C a browser-bar move with a security review need judgment.

**Estimate:** about 2 hours after D1 is ruled (A or B); about 4 hours under C.

## Tasks

### T1 — Rewrite `defaults/layouts/astrolabe.json` onto the frame

**Files:** Modify `defaults/layouts/astrolabe.json`.
**Dispatch:** In-context. **Report:** —

- [x] Build it from `main.json` at `24b036c` by the Target rule: each node takes all of `main.json`'s keys for its id, then the Target overrides. Then: three `sidebar-lists` blocks and no divider on `sidebar-lists`; no `agents` (`sheet-side {part: agents}`) block; `panel-body` children `files` and `changes` only (`bare: true`); `status` after `work-bottom`; root `options` exactly `pane_gaps` and `space_marks`; `terminal_menu: "astrolabe-menu"`; no `preview`.
- [x] Header `main.content.pane.header.content.mod`: `"pane"` under D1 A, `"sheet-pane"` under B, C.
- [x] `jq . defaults/layouts/astrolabe.json >/dev/null` parses; `jq -r '.. | .id? // empty' defaults/layouts/astrolabe.json | sort | uniq -d` prints nothing (no duplicate ids).

### T1c — Under D1 C only: move the browser bar and move button onto `sheet-pane`

Not built: D1 was ruled A (see Deviations). The follow-up that moves the browser bar and move button onto `sheet-pane` can start from this task.

**Files:** Move `defaults/mods/pane/browser.js` and the icons it and `move()` load (`back`, `forward`, `reload`, `zoom-in`, `zoom-out`, `viewport`, `external`, `devtools`, `move` `.svg`; list them with `git diff --name-status upstream/master -- defaults/mods/pane`) to `defaults/mods/sheet-pane/`; modify `defaults/mods/sheet-pane/main.js` (marked seams: the `BrowserBar` import, the browser-pane branch in `render`, the `openOverlay` import and the hover move button for a terminal pane, each `FORK(browser)` or `FORK(move)`); return `defaults/mods/pane/main.js` to upstream's text (`git show upstream/master:defaults/mods/pane/main.js`); update the shipped-mod render tests and `src/mods/render_tests.rs`'s `FORK(move)` fixture arm to draw `mods/sheet-pane`; the seams lists in `docs/fork/CHANGES.md` § Browser pane and § Move a pane to another tab or space, and park a pane.
**Dispatch:** In-context for the move; a fresh unnamed Opus security reviewer for the review.

- [ ] Move the files and seams; `scripts/fork/seams` before and after, footprint reported in the PR body (it should not grow).
- [ ] `cargo test --locked --features browser-webkit render_tests` and `bun test` green.
- [ ] Security review of the browser bar's file set at the final head (`sheet-pane/browser.js`, `sheet-pane/main.js`, the `browsers()` URL redaction it relies on in `src/browser/`): a fresh, unnamed Opus security-review agent handed those files.

### T2 — Tests: update the layout test, pin the frame

**Files:** Modify `scripts/fork-mods.test.ts`.
**Dispatch:** In-context. **Report:** —

- [x] In the line-764 test: replace `expect(mods).toContain("spaces")` with a check that a block's content is `{ mod: "sheet-side", props: { part: "spaces" } }`; change the order expectation to `["sheet-side:spaces", "astrolabe-agents", "astrolabe-needs-you"]` (mod, plus `:` and `props.part` when set). Keep the weight and 180 px floor checks.
- [x] New test, `FORK(astrolabe)`-commented, "astrolabe layout sits on the one-row frame":
  - `doc.children[0].id === "sidebar"`, `size.px === 268`;
  - `sidebar-top`: `sheet-side`, `part: "top"`, 46 px; `sidebar-footer`: `sheet-side`, `part: "foot"`, 32 px; `sidebar-lists` has no `divider`;
  - `work.children[0]` is `tabs`: `sheet-tabs`, 46 px;
  - `sheet.corners.radii` equals `[11,11,11,11]`; `sheet-right-margin` and `work-bottom` 8 px; `sheet-left-margin` 8 px and `hidden: true`;
  - `main.background === "border"`, `main.content.pane.gap === 1`, `main.content.pane.header.height === 32`, `main.content.pane.header.content.mod` equals the D1 literal (`"pane"` or `"sheet-pane"`);
  - `panel` and `panel-body` exist; `panel-body` child ids exactly `["files","changes"]`;
  - `status`: `astrolabe-status`, 28 px, `work`'s last child, right after `work-bottom`;
  - `Object.keys(doc.options).sort()` equals `["pane_gaps","space_marks"]`; `doc.preview` is undefined.
- [x] `bun test scripts/fork-mods.test.ts` green.
- [x] Staged breaks (owed: new regression assertions). `cp` the layout to the scratchpad first. Each break alone, then run the file, then restore with `cp`: (a) `sidebar` 284 px → the frame test fails on 268; (b) `status` moved above `work-bottom` → fails on the order; (c) the spaces block's `part` set to `"agents"` → the line-764 test fails; (d) `sidebar_button` added to `options` → the options assertion fails. Green on the restored file.

### T3 — Record the change in `docs/fork/CHANGES.md`

**Files:** Modify `docs/fork/CHANGES.md` (§ Astrolabe layout).
**Dispatch:** In-context. **Report:** —

- [x] Add as the section's latest entry:

  > Moved 2026-12-04 (Linear CAM-2354) onto upstream 0.1.19's one-row frame, built from `defaults/layouts/main.json`: a 268 px full-height sidebar with stock `sheet-side` top (46 px) and foot (32 px), one 46 px `sheet-tabs` row, and one sheet with 11 px corners and 8 px right and bottom margins, its panes split by hairlines under 32 px headers (`<header mod per D1>`). Between the sidebar's ends sit three blocks: `sheet-side` with `part: "spaces"`, `astrolabe-agents` and `astrolabe-needs-you` (weight 0.5, 180 px floor), with no divider since the two fork lists draw their own rules; relay approvals stay in the sidebar. The 28 px `astrolabe-status` row sits under the sheet's bottom margin. The panel keeps Files and Changes (`bare`) and no Needs you child. The root adds `main.json`'s `pane_gaps` (default off; "8" brings back gapped, rounded panes) and `space_marks` options, but not `sidebar_button`: its Hide would hide the needs-you block, this layout's only approval surface. The layout no longer names `workspace-chrome`, `spaces`, `tabs` (or `pane`, under D1 B and C); their folders stay, since `sheet-tabs`, `sheet-pane` and `astrolabe-status` load icons from `workspace-chrome`, `tabs` and `pane`. The brand row's go-to-tab button leaves (`cmd-p` stays) and Add machine moves into the foot's machine menu. The stock header and terminal padding take about one terminal row per pane. On the next start an unedited installed copy is replaced without a note, an edited one moves to `astrolabe-edited.json` (or the next free name), and the sidebar starts at 268 px. `scripts/fork-mods.test.ts` pins the frame's sizes.

- [x] Under D1 A or B, add one line naming the header follow-up issue the orchestrator or operator filed.

### T4 — Checks and the dev-build screen check

**Dispatch:** In-context. **Report:** —

- [x] `bun test scripts/fork-mods.test.ts scripts/fork/sheet-tabs-panel.test.ts` (the second pins the `panel-body` child rule this layout relies on)
- [x] `df -h /` shows over 20 GB free; then `cargo test --locked --features browser-webkit fork_needs_you` (runs `mods::render_tests::fork_needs_you::*`, the welcome test included)
- [x] `cargo test --locked --features browser-webkit shipped_layouts` (runs `shipped_layouts_and_keys` and `shipped_layouts_name_every_node`)
- [ ] `just test` (upstream CI's gate); compiler warnings no higher than `origin/master`'s.
- [ ] Dev-build screen check (made non-blocking at the gate; see Deviations): `scripts/browser-dev-run` (isolated home), switch to the astrolabe layout, `screencapture` each state and check:
  - full-height sidebar, the top's fold button, the foot; the three lists with one hairline above Agents and one above Needs you, not two;
  - one tab row, the active tab joined to the sheet; 8 px right and bottom margins; the status row under them; the bottom-left corner where the status rule (28 px) meets the foot's (32 px);
  - Files and Changes buttons open their panels;
  - fold to the rail with the top toggle, unfold with "»", and record the width it comes back at (1c); no Hide entry in Settings for this layout;
  - one pending approval (a benign throwaway item, answered with Deny; Approve is never pressed) shows its card in the needs-you block, and the rail shows its count;
  - `pane_gaps` set to "8": gapped, rounded panes with the D1 header;
  - under D1 A: no doubled line under the header, and a pane running a full-screen program with its own background (`htop` or a dark `vim` on a light theme); under C: a browser pane shows its bar and a terminal pane its move button;
  - quit the dev build.

### T5 — Polish, push, PR body

- [x] run the pre-PR polish pass (review and fix, the repo's tooling); fold findings
- [ ] Tick tasks, fill the live-state cells, add Deviations; commit with explicit paths; `git push --no-follow-tags origin cam-2354-featherdr-app-astrolabe-layout-moves-to-the-one-row`; assert `git ls-remote` equals the head SHA.
- [ ] Refresh the PR body with before and after screenshots, the check results and (under C) the seams footprint. The ready flip, after a review at head, is the orchestrator's.

## Deviations

- **2026-12-04 — D1 ruled A at the gate; T1c not built.** The plan recommended C. A ships with Done-when 7 unmet and the D1 A workaround row in force (accepted by the operator at the D1 ruling); a follow-up the operator files carries line 7. T3's follow-up line names it without an issue number.
- **2026-12-04 — T4 screen check made non-blocking.** This machine's shell has no screen-recording grant, so `screencapture` fails; the gate made the check one `herdr-app shot` attempt in the isolated dev build, with the pending-approval step dropped (no approval item is created or pressed).
- **2026-12-04 — T2 and T3 applied with the literal `pane`.** Their task text keeps the gate's D1-conditional wording (`"pane"` or `"sheet-pane"`, `<header mod per D1>`); the test asserts `{ mod: "pane" }`, and the CHANGES entry names `pane` and adds the header follow-up line without an issue number.
- **2026-12-04 — `just test` red locally on `herdr-shell` only; left to CI.** The bun suites and every `herdr-app` test pass. `herdr-shell` failed 8 tests in the build session; with `GIT_CONFIG_GLOBAL=/dev/null` (a global `tag.gpgSign` broke the fixtures' `git tag`) 5 still fail: two git-dependency fixtures, the module-lifecycle git fetch, a localhost WebSocket test and a script-editor render test. The branch changes nothing under `crates/` or `src/`, so the failures belong to the build session's sandbox, not this change; compiler warnings cannot rise for the same reason.
- **2026-12-04 — Screen check, partial.** `herdr-app shot` works in a scratch-home `--webkit` dev build. Checked: full-height sidebar with top and foot; Spaces, Agents and Needs you with one rule above each fork list; one tab row joined to the sheet; the status row under the sheet; the browser bar in the `pane` header; Files opens its panel; folded to the rail, the needs-you count and "»" show. Not checked: the width "»" restores (needs a click), `pane_gaps` "8", a full-screen program under the header, and the approval card (dropped at the gate). Screenshots stay out of the repo.
- **2026-12-04 — Review fix round 1 (review at `7d2b5f4`: one Important, three nits).** The frame test found nodes by id anywhere, so it pinned sizes but not order; it now pins the child order of the root, `sidebar`, `work-body` and `sheet`, and five staged breaks (work before sidebar, top and foot swapped, margins swapped, panel before main, and the review's combined swap) each turn only that test red. The CHANGES entry no longer says `spaces` stays for icons (no mod loads a file from it); no mod folder is removed, and an edited copy of the old layout still names all three old mods. `next:` now names what is left.
- **2026-12-04 — Merged `origin/master` (`f6651d6`)** and updated the clean-room handoff stub's `next:` and phase 1 status, as the build brief asked.

## Learnings
