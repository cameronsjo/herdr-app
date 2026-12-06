---
status: in-review
next: "Opus security review of the file set -> CI green -> merge by the operator -> operator runs the staged handoff script"
branch: cam-2380-featherdr-app-sidebar-is-one-tree-project-tab-group
pr: "#177"
updated: 2026-12-06
approved_session_id: none (the orchestrator's plan gate passed at 8542bda, with Q1-Q5 accepted and corrections folded in below)
date: 2026-12-04
session_id: 4aab658d-ab2f-4dd0-be78-2db6ac13d1f3
model: claude-opus-5-5
harness: claude-code
machine: cf6e768835c7
---

# Astrolabe sidebar: one tree of project, tab group and agents (CAM-2380)

## Context

On the astrolabe layout the sidebar stacks three lists in `sidebar-lists`: stock `sheet-side` with `part: "spaces"`, the fork's `astrolabe-agents`, and `astrolabe-needs-you` (`defaults/layouts/astrolabe.json`). This change makes the first two one tree drawn by `astrolabe-agents`: a project, then one group per tab, then the agents in that tab. The `spaces` block leaves the layout; `astrolabe-needs-you` stays until CAM-2359.

Sources: Linear CAM-2380 (the contract), the orchestrator's rulings of 2026-12-04 (below), decisions doc numbers 3, 4, 19, 22 and 24, screens 1 and 16 of the screens canvas. Those sources are private; this plan cites them by number only.

Base: `origin/master` at `2ab216d`; `upstream/master` fetched 2026-12-06.

### Rulings already made (not reopened here)

- Project order comes from the projects file (CAM-2352, merged): the background `astrolabe-projects` copy keeps project spaces in file order with `space.move`, so `spaces()` order is file order wherever the file names a space, and plain `spaces()` order wherever it names none (§ Settled from code, 5).
- The Needs you chip and the jump never approve or deny. No key approves.
- This PR moves where a pending relay approval is visible; § Pending approvals shows every surface before and after.
- If nothing defines "parked", stop and hand it up. Something does (§ Settled from code, 6).
- `setAgentOrder` follows the tree.
- A sibling worker plans CAM-2381 in the same layout file; this plan's layout edit is one JSON path (§ Layout edit).

### Scope this plan hands up (Q1)

Three "Done when" lines depend on a join between a relay session and a pane that does not exist yet:

- "A relay ask for that agent's session shows on its row too."
- "Clicking a Needs you chip opens the review window", for a relay ask (a blocked terminal has no review window; its answer is in the terminal).
- The jump reaching a relay ask (it reaches a blocked terminal either way).

The brief says the reader that feeds the pane header's relay ask was merged with CAM-2393. It was not: CAM-2393 was narrowed by the operator's ruling of 2026-12-04, and its header reads no relay state (`docs/fork/CHANGES.md:297`; `docs/fork/plans/2026-12-04-cam-2393-new-pane-header-browser-bar-move.md` § Scope). The join is Linear CAM-2395 (the relay publishes a pane handle), In Progress with its plan at `cameronsjo/astrolabe#19`, and CAM-2395's text names CAM-2380's asks on agent rows as waiting on the same handle. Live-state claims 1-3 pin this.

**Recommendation (Q1): build everything else now, and file a follow-up blocked by CAM-2395** for the three relay items, with the conditions in Q1 below. This PR adds no relay parameter or reader ahead of it.

## Goal

On the astrolabe layout the sidebar is one tree (project, tab group, agents) drawn by `astrolabe-agents`, carrying over the fork's task line, cache timer, pair naming and Elsewhere rows unchanged, with a Parked row under it and the `sheet-side` `spaces` block gone from the layout; every place a pending approval or a blocked agent shows today still shows it.

## Prior art: what already does part of this

- `defaults/mods/astrolabe-agents/main.js` (561 lines; cloned from `agents/main.js`, drift-hashed in `scripts/fork-mods.test.ts` `CLONED_FROM`, L1885): rows with harness mark (`icon`, L127), name (`paneLabel`, L77), one status (`status`, L260: spinner, `Stalled`, reason chip via `needsYou` L557, idle ring, done dot), sub-agent tree and fold count (`tree` L222, `subRow` L233, `fold` L322), the narrow rail (L369), pin migration (L165), `setAgentOrder` (L312), sorts with section and space headers.
- `defaults/mods/agents/fork.js` = `astrolabe-agents/fork.js` = `sheet-side/agents-fork.js` (byte-identical, 426 lines; `cmp` exits 0): `withTask` (task line, L195), `timeColumn` + `cacheUntil` + `ttlFor` (cache timer, L321-375), `pairs` / `pairName` / `pairRows` (pairs, L230-319), `outside` (Elsewhere, L394), `detailOf` / `nameOf`, `soleSpace`, and the needs-you pane switches (`needsPane`, `approvalGroup`, `approvalRow`).
- `defaults/mods/sheet-side/spaces.js` draws the `spaces` block this change drops; its `rows()` (L605-631) also gives each new space a color and prunes stale ones. `sheet-side/menus.js` draws the space menu (rename, color, close; worktree entries already off on astrolabe, L126-131), which the tree reuses.
- `defaults/mods/astrolabe-projects/` (CAM-2352): publishes `astrolabe.projects` and `astrolabe.projects.order`, and moves project spaces into file order (`orderTick`, `main.js` L330-354; `orderMoves`, `projects.js` L315), only where the layout has the `work-main` stack (`main.js` L66-69).
- `defaults/mods/astrolabe-needs-you/main.js`: the background copy (on every layout, `src/window/fork_mods.rs` L20) already reads commands (`commandAction`, L68; loop L219-225) and builds a focus command for a blocked agent (`buildFocusCommand`, L191). The jump reuses both.
- `defaults/mods/parked/main.js` `parked()` (L35-46): the definition of parked; `park-pane` parks; the operator's keymap opens the list with `mod.open:parked`.
- `api/gpui-kit.d.ts` L1257-1261: `loop("opacity", {from, to, period})` runs a pulse natively; `win98/taskbar.js` L305 and L420 use it.
- `src/keys.rs` L1-23: `<mod>.<command>` key actions delivered to that mod's `nextCommand()`; `defaults/AGENTS.md` L1297-1300: a `mod.json` `commands` list puts a mod's commands in the palette under Mods, and a background mod receives them on any layout.
- forgectl: nothing. Upstream: `sheet-side`'s `agents` part and upstream `agents` (split Spaces and Agents lists; screen 20 is that reference only).

## Settled from code

1. **What each file draws today, and what the tree reuses.**
   - `astrolabe-agents/main.js`: the sidebar's Agents list (header with a sort button; Pinned, priority sections, space or project groups; pairs under a dim header; repo sub-headers; Elsewhere), the narrow rail, and, for a copy with `props.view === "needs-you"`, relay approvals as native cards (L498-499). No shipped layout opens that copy: the needs-you pane and panel are `agents` copies (`astrolabe-needs-you/main.js` L59).
   - `agents/fork.js`: the helpers above, for the `agents` list (main layout, the needs-you pane and panel).
   - `sheet-side/agents-fork.js`: the same helpers for `sheet-side`'s `agents` part, which no astrolabe block names.
   - Reused unchanged: `fork.withTask`, `fork.timeColumn` (with `cacheUntil`, `ttlFor`), `fork.outside`, `fork.pairs` and `fork.pairName`, `fork.detailOf`, `fork.nameOf`, and `main.js`'s `icon`, `paneLabel`, `clean`, `tree`, `subRow`, `fold`, `track` / `since`, `migratePins`.
   - Reused modified: `main.js`'s `status` (L260): the working mark (Q2) and the Needs you chip's opacity loop; `subRow` calls it too, so helper rows get the same marks. `toggleSidebar` (L26): the per-layout width key (§ The tree, Rail).
   - Not reused: `fork.pairRows` (the tab group row takes the pair header's place), section and repo headers, the sort menu, the needs-you view branches (D1).
   - Arguments the tree passes where a helper took a sort: `fork.pairs(list, true, (a) => RANK[a.status] ?? 0, (a) => this.since(a))`, so tabmates always pair and `pairName` names a member by its harness unless two run the same one; `fork.outside(t, "tree", collapsed, shared("fork.outside-agents"), status)`, where any id other than `"needs"` shows every outside agent.
2. **What `agents()` gives per agent** (`defaults/herdr.d.ts` L185-219): `address`, `pane`, `space`, `space_name`, `tab`, `tab_index`, `tab_name`, `status`, `since` (core's last state change, epoch ms, nullable), `program`, `title`, `pane_name`, `seq`, `pinned`, `focused`, and fork fields `reason` (`error`/`permission`/`question`/`auth`/`attention`), `attention` (label text), `stalled`. The task label is not on it: `terminals()[i].labels.task`, read by `fork.taskOf` (`fork.js` L143). The cache time is not on it: `labels.cache_until` (`fork.cacheUntil`, L345) or an estimate from `main.js`'s own stamp (`this.changed`, L137, L183), which `timeColumn` takes as `when`.
3. **Which reader feeds the pane header's relay ask.** None. `sheet-pane` (`main.js`, `fork.js`) reads no relay state; its Needs you chip is a `blocked` agent. Relay items carry a relay `sessionId` and herdr agents carry terminal addresses, and nothing joins them (`astrolabe-needs-you/main.js` `dedupeNeedsYou` falls back to `agent.address`; `src/fork/astrolabe_card.rs` L70 holds only `session_id`). Hence Q1.
4. **What the stock `sheet-side` mod reads that the layout must keep** once the `spaces` block is gone:
   - Node ids: `sidebar` (width, the 160 px rail threshold, `toggleSidebar`; `sidebar.js` L3, L5, L39) and `sheet-left-margin` (hide mode; `sidebar.js` L12). Both stay.
   - Parts: `sidebar-top` with `part: "top"` and `sidebar-footer` with `part: "foot"` stay.
   - Root options: `sidebar_button` stays absent (rail mode; `sidebar.js` L7; pinned by the frame test). `space_marks` was read only by `spaces.js` (L70); the tree reads it for project marks, so it stays live.
   - Shared keys: `space.colors` (the tree reads and maintains it, § The tree), `sidebar.width` and `["sidebar.width", <layout>]` (top part).
   - `sheet-tabs` reads `sidebar`, `sheet-left-margin`, `panel` and `panel-body` by id, the `sidebar_button` option and the `sidebar.width` keys (`sheet-tabs/main.js` L161-165, L244; `sidebar.js` L7-8; `fork-needs-you.js` L23); `sheet-pane` reads no layout node. All are kept.
   - No code looks the block up by id: the hits for a quoted `spaces` are `sheet-side/main.js` L15 (the `part` default), `src/mods.rs` L91, `src/layout.rs` L1182 and `src/layout_sync.rs` (the `spaces` mod name and node kinds), none of them this block (claim 7).
5. **Project order.** The tree's top level is `spaces()` in order. Where the projects file names a space, `astrolabe-projects`' background copy has already moved it into file order; where the file gives nothing (no file, no match, a parse error with no last good list), `spaces()` order stands. A project row's name is the space's name. The tree reads no projects state of its own and issues no `space.move`.
6. **Parked is defined.** `parked/main.js` L35-46: terminals on this computer, `state` live, with no pane in `panes()`, including a sub-agent nobody gave a pane. The tree counts with the same predicate, copied into `tree.js` (a mod cannot import another mod's code, `scripts/fork-mods.test.ts` L1882) and pinned equal by T5. The row opens the list with `run("mod.open", { name: "parked" })`.

## The tree

```text
sidebar (268 px)
├─ sidebar-top            sheet-side part=top         (unchanged)
├─ sidebar-lists
│  ├─ agents              astrolabe-agents            the tree
│  │   ▸ other-project            ● 1                 folded: one row
│  │       ◆ Codex   Question [Needs you]             blocked: still drawn
│  │   ▾ shown-project
│  │     ┃ tab "fix login"  (fill + gold left edge)   shown group
│  │     ┃   ◆ Claude Code   Approval [Needs you]     chip breathes 3.2 s
│  │     ┃   ◆ Codex         ⏱ 42m ·                  done, cache timer
│  │     ┃     fix the login test                     task line
│  │       ◆ docs (one agent: one row)        2 ⋯     helper count
│  │   Elsewhere 1
│  │     cmux-agent  ·  title        ●                outside agents
│  │   ─────────
│  │   Parked 3                                       only when > 0
│  └─ needs-you           astrolabe-needs-you         (unchanged, CAM-2359)
└─ sidebar-footer         sheet-side part=foot        (unchanged)
```

- **Project row** (a space): mark from `space_marks` (color square or letter) and `space.colors`, the name, a machine tag for a space on another machine, and, folded, the count of agents needing you plus its most urgent status. The shown space is open; every other folds to this one row, **except that a folded project still draws a row for each blocked agent and each pinned agent in it**, under its project row (Q5). Click: `space.select {id}`. Right click: the stock space menu, `openOverlay({ mod: "sheet-side", kind: "popup", width: 216, height: 260, props: { menu: "space", space: id } })`, as `spaces.js` L353 opens it.
- **Space colors**: the tree takes over `spaces.js` `rows()`' upkeep of `space.colors` (L605-631): a new space gets the least-used palette color, and a gone space's entry is pruned once every machine's layout is ready. The palette and default (`spaces.js` L62-66) are copied into `tree.js`, pure (`assignColors`), with T5 pinning the copy equal to `spaces.js`' values.
- **Group row** (a tab): the tab's name; the shown tab of the shown space has a `t.selected` fill and a 2 px `t.accent` left edge (the Artificer accent is the gold, `#dbbb6f` dark, `#7a5a10` light). Click: `tab.select {id}`. A tab with one agent draws that agent's row in place of the group row (clicking it focuses the pane, which also shows the tab). A tab with no agent draws the group row alone. A tab with two or more draws the group row with its agents under it; each member reads its harness where `fork.pairName` says so, else its own pane title.
- **Agent row**: harness mark, name (`paneLabel`, then `fork.detailOf`), and one status: the working mark (Q2), `Stalled`, a helper count (live sub-agents with no row of their own, from `tree`), the done dot or idle ring with the cache timer, or the ask reason with a Needs you chip. The task line sits under it (`fork.withTask`). Click: `pane.focus {pane}`. The chip's click focuses the pane too in this PR (Q1). No pin mark; the hover pin control stays (the only way to pin on this layout).
- **Helpers**: helper rows (`subRow`) fold into the count by default; a blocked helper always shows its own row with its blocked status, never only as a number.
- **Order** (pure, in `tree.js`): projects in `spaces()` order; within a project, tabs in tab order; within a tab, pinned agents first, then the tab's agent order from `agents()`. A kept sub-agent nested under its parent gets no row unless pinned (as today). `setAgentOrder` gets every row's address in drawn order, folded rows included, so `agent.next` / `agent.prev` walk the tree.
- **Elsewhere** after the projects: `fork.outside(...)`, unchanged, shown only when one exists.
- **Parked row** at the block's foot, outside the scroll, shown only when the count is above 0.
- **Rail** (sidebar under 160 px): the numbered rows of today, in tree order. Its "»" expand control stops restoring the global `sidebar.width` and uses the per-layout key `["sidebar.width", <layout>]` that `sheet-side`'s top toggle writes (`sheet-side/sidebar.js` `sidebarWidthKey`, L8), fixing the mismatch `2026-12-04-astrolabe-one-row-frame.md` L133 left to this issue; `toggleSidebar` is modified for that, not reused unchanged.
- **Projects with no open space** (named in the projects file, no space yet) do not show in the tree; the first-open view and the palette's Start rows start them, as CAM-2352 left them (`2026-12-04-cam-2352-projects-file-feeds-the-sidebar-first.md` L98). The tree lists what is open.
- **Motion**: the Needs you chip has `loop("opacity", { from: 0.55, to: 1, period: 3200 })`; nothing else in `astrolabe-agents` loops (Q2).
- **Click handlers** are pure functions in `tree.js` (`clickFor(node)` returns `{ command, args }`); `main.js` passes the result to `run`. T5 tests them with a recording stub, so no render-harness click support is needed.

### Jump to the oldest waiting ask (D2)

- Command `astrolabe-needs-you.oldest-ask`, handled by the **background** `astrolabe-needs-you` copy, which runs on every layout whether or not the sidebar shows (`src/mods.rs` `send_command` reaches only shown copies and background copies). `commandAction` (L68) gains `"oldest-ask"`; the payload after a `:` is ignored, so `oldest-ask:<x>` picks the same pane. The handler takes the blocked agent with the smallest `since` (core's time; an agent with no time sorts after every timed one, then by lower `seq`), and runs `buildFocusCommand` (L191) on it: `pane.focus` only. Nothing blocked: a toast, "Nothing needs you." Elsewhere rows have no pane and never count; a blocked kept sub-agent is in `agents()` and counts.
- Palette: `astrolabe-needs-you/mod.json` `commands` gains `{ "command": "astrolabe-needs-you.oldest-ask", "title": "Astrolabe: Jump to the oldest ask", "words": "needs you blocked ask waiting jump" }`.
- Key: `cmd-shift-j` in `defaults/keys.macos.json` and `ctrl-shift-j` in `defaults/keys.json`, in `global`. Free in the fork's and upstream's shipped keymaps and in the operator's `keys.json` (claim 8). It reaches fresh installs only: `src/keys.rs` `load_text` (L230-244) replaces a key file only when it is byte-equal to a stored original (L44-54), and none matches the fork's shipped files since the fork added its `browser` section, so even an untouched fork install keeps its file. The operator adds the line by hand (§ Handoff). See Q4.
- It only moves focus. On a terminal showing a permission prompt, the next Enter answers that prompt; `defaults/AGENTS.md` and the ledger say so.
- No button: it has a key and a palette entry.

## Decisions

### D1: `astrolabe-agents` becomes the tree only (recommend: yes)

- The sort menu, the five sorts and their helpers (`normRepo`, `repoOrder`, `sortRepo`, `byRepoThenPriority`, `startsRepoRun`, `SECTION`, `SECTION_STATUS`, `sortOf`, `sortMenu`) and the shared key `astrolabe.agents.sort` go: one tree is the sidebar's one order, and `setAgentOrder` follows it. What is lost is "most urgent first" across projects; the jump, the folded project's blocked rows and the `astrolabe-needs-you` block replace it, and the ledger says so.
- The `needsPane()` / `needsPanel()` branches in `main.js` (L96, L275, L280, L312, L498-507) go: no shipped layout opens an `astrolabe-agents` copy with `view: "needs-you"`, and the tree never draws an approval card. The needs-you pane and panel are `agents` copies and keep all of it. Recorded in the ledger.
- `CLONED_FROM`'s `astrolabe-agents/main.js` row goes: the file stops being a clone of upstream `agents` and becomes fork-owned. The ledger lists the upstream helpers it still carries (`icon`, `status`, `tree`, `subRow`, `fold`, `clean`, `paneLabel`, `track`, `migratePins`). The `fork.js` byte check and the `astrolabe-menu` row stay.
- `fork.js` stays byte-identical to `agents/fork.js`; the needs-you pane's "Needs you" sort is untouched.

### D2: the jump lives in the `astrolabe-needs-you` background copy (recommend: yes)

A command on `astrolabe-agents` would reach only a shown sidebar copy, so it fails as "unknown command" while the sidebar is hidden (`cmd-b`) and on every other layout. The background copy already has the command loop and the focus builder. Cost: one more command in a mod CAM-2359 changes; the background copy (badge, `astrolabe.state`) stays after CAM-2359 removes the sidebar block.

## Removed with the `spaces` block, each accounted for

| `sheet-side` `spaces` draws or does today | After |
|---|---|
| "Spaces" header with a + New space button | gone (no + buttons); `cmd-n` / `ctrl-shift-n` and the palette's New space remain |
| A row per space; click shows it | project row, same `space.select` |
| Per-space attention mark (`spaces.js` `glyph`: `●` in the status color when a space has a blocked or done agent) | a folded project row's blocked count and most-urgent `!` mark, plus a row per blocked agent (§ Pending approvals) |
| Space menu (rename, color, close) | project row's right click opens the same `sheet-side` menu |
| New spaces get a color; gone ones are pruned | the tree keeps `space.colors` the same way (§ The tree) |
| Drag to reorder spaces | gone; order comes from the projects file; a space it does not name is moved by adding it there (Q3) |
| Worktree spaces nested under their main checkout, moved with `space.move` | gone; the app makes no worktree on this layout (CAM-2383), and `astrolabe-projects` is now the only mod moving spaces here |
| Machine headers, folding, offline state, one-click Connect (`hc machine rm` then `add`), the login hint and logout warning | a machine tag on the project row; repair moves to the footer's machines menu or `hc machine` (Q5b) |
| Branch and ahead/behind per space | gone from the sidebar; the pane header shows `folder · branch` |
| "Search or run" field under the traffic lights (macOS) | gone; `cmd-shift-p` remains (a control with a key gets no button) |
| Scroll to the shown space | the tree scrolls to the shown project |

## Pending approvals: where they show, before and after

On the astrolabe layout. "Sidebar hidden" is `cmd-b` / `ctrl-shift-b` (`layout.toggle:sidebar`): everything under the `sidebar` node hides, and what is outside it stays (layout tree: `sidebar` holds `sidebar-top`, `agents`, `needs-you`, `sidebar-footer`; `work` holds `tabs`, the sheet and `status`).

| Surface | Before | After this PR | Sidebar hidden (after) |
|---|---|---|---|
| Sidebar `astrolabe-needs-you` block (native `approvalCard`; Review opens the Rust review window, the only Approve) | relay asks and blocked agents | unchanged; same block, now directly under the tree | hidden |
| Sidebar `sheet-side` `spaces` block, per-space attention mark (`spaces.js` `glyph`/`tone`, a `●` in the status color for a blocked or done space) | a space with a blocked agent shows the mark | removed with the block. Replaced by: a folded project row shows how many of its agents are blocked and a `!` mark for its most urgent status, and keeps a row with the Needs you chip for each blocked agent; the open project shows each agent's row (T5 render test "folded projects keep blocked and pinned rows", T4 `ag-o1` under `proj-s2`) | hidden |
| Sidebar agents list, blocked agent | Priority sort (the default): every blocked agent from every space in a top "Needs you" section, each with its reason chip; a blocked helper as its own row | each blocked agent keeps a row with its reason and the Needs you chip, in the shown project's tree or under its folded project's row; a blocked helper keeps its own row. No longer gathered in one top section (D1) | hidden |
| Sidebar agents list, relay ask | not shown | not shown; follows CAM-2395 (Q1, CAM-2541) | n/a |
| `astrolabe-status` row, "N need you" (`work` → `status`) | count | unchanged | shown |
| Dock badge (background `astrolabe-needs-you` copy) | count | unchanged | shown |
| `sheet-tabs` per-tab status dot (`sheet-tabs/main.js` L232, a 6 px dot in `t.blocked` for a tab whose status is blocked) | shown | unchanged (CAM-2381 replaces the tab row's contents; its table covers it) | shown |
| Pane header (`sheet-pane` L89, "Needs you" chip on a blocked agent's pane) | blocked agent only | unchanged | shown |
| Palette "Astrolabe: Open Needs You in a pane" (`astrolabe-needs-you.open`) | opens the needs-you pane | unchanged | works (background copy) |
| Needs-you pane (`agents` copy, `approvalGroup` + `approvalRow`), once opened | shows them | unchanged | shown |
| `new-menu` "Needs you" row (`new-menu/main.js` L117, opens the pane), reached from `sheet-tabs`' + | shown | unchanged here; CAM-2381 removes the + on this layout | shown until CAM-2381 |
| Palette "Astrolabe: Jump to the oldest ask" and `cmd-shift-j` / `ctrl-shift-j` (new) | none | focuses the blocked agent waiting longest; relay asks wait on CAM-2395 | works (background copy) |
| Needs-you panel in `panel-body` | not on this layout: `panel-body` holds only `files` and `changes` (`fork_needs_you.rs` asserts no such panel) | not on this layout | n/a |
| `sheet-tabs` Needs you panel button (`fork-needs-you.js`, drawn only when `panel-body` has a `needs-you` child, L23) | not on this layout | not on this layout | n/a |
| An `astrolabe-agents` copy with `view: "needs-you"` | relay approvals as native cards; no shipped layout opens one | the branch is removed (D1) | n/a |

No shipped surface that shows a relay approval changes or goes away. The one surface removed is the spaces block's per-space mark, and the tree's folded project row and kept rows replace it. CAM-2381 (#178) removes the tab row's + (and with it the `new-menu` row) and the right-edge panel on this layout; its own table carries those rows. `tree.js` and `main.js` import nothing from `herdr-native` and read neither `astrolabe.state` nor the relay's files; `fork.js`, unchanged, still imports `approvalCard` for the `agents` copies' needs-you view, which the tree never calls. T5's per-file allowlist pins all of it.

## Done when → change → check

| # | Done when | Change | Check |
|-: | --- | --- | --- |
| 1 | Tree: project → group per tab → agents; one-agent group is one row | T2 `buildTree`, T3 render | T5 `buildTree` table; T4 tree scene |
| 2 | Agent row: harness mark, name, one status | T3 rows, `status` | T4 row per status |
| 3 | Relay ask on the row, one reader with the pane header | **follow-up (Q1)** | the follow-up's tests |
| 4 | Task line | `fork.withTask`, unchanged | T4 tree scene with a `task` label |
| 5 | Cache timer: minutes left, cold mark | `fork.timeColumn`, unchanged | T4 tree scene with `cache_until` warm and past |
| 6 | Elsewhere last, only when one exists | `fork.outside`, unchanged | T4 tree scene with and without an outside agent |
| 7 | No pin mark; pinned first | T2 order | T5 order table; T4 no `pin-` id unhovered |
| 8 | Clicks: group shows tab, agent focuses pane, chip opens review | T2 `clickFor`; chip-to-review **follow-up (Q1)** | T5 `clickFor` table with a recording `run` |
| 9 | Shown group fill and gold edge; other projects fold | T3 | T4 (fill and left border on the shown group; a folded project with no blocked or pinned agent is one row) |
| 10 | One key jumps to the oldest ask | T1 key and `mod.json`; T2-needs-you `oldestAsk`, `commandAction` | T5 `oldestAsk` table, `commandAction("oldest-ask")` and `("oldest-ask:x")`, and the exact binding string in both key files matching the `mod.json` command |
| 11 | Parked row with a count, only when parked, opens the list | T2 `parkedCount`, `clickFor` | T5 count table and equality with `parked/main.js`' `parked()`; T4 row present and absent |
| 12 | No + buttons; stock footer | T1 layout; tree draws none | T4 (no `plus` icon in the block); frame test |
| 13 | `spaces` block removed; needs-you stays | T1 layout | layout test |
| 14 | Needs you breathes 3.2 s; nothing else loops | T3 | T5 source scan of `astrolabe-agents/*.js`: one `.loop(` with period 3200, no `.spin(`, no `.frames(` |
| 15 | `agent.next` / `agent.prev` follow the tree | T3 `setAgentOrder(treeOrder(tree))` | T5 `treeOrder` table; T4 records the `setAgentOrder` call |

The Asks button is CAM-2359's, not this PR's.

## Layout edit

One JSON path in `defaults/layouts/astrolabe.json`: delete the node with `id: "spaces"`, `$.children[0].children[1].children[0]` (under `sidebar` → `sidebar-lists`, file lines 213-226). Nothing else in the file changes: `sidebar-lists` keeps `agents` and `needs-you` with their sizes, and the root options keep `pane_gaps` and `space_marks`.

With CAM-2381: its edits are in the `work` subtree (`$.children[1]`), so the JSON paths are disjoint. Two couplings remain:

- Project order runs only while the layout has the `work-main` stack (`astrolabe-projects/main.js` L66-69), which sits inside `work`. CAM-2381 must keep it; claim 6 is re-run at whichever PR merges second.
- Both PRs will edit `scripts/fork-mods.test.ts` (layout tests), `docs/fork/CHANGES.md` § Astrolabe layout and the `defaults/AGENTS.md` astrolabe block. The second to merge takes `git merge origin/master` and keeps both sides' lines; the layout tests are re-read against the merged layout.

## Files this change edits

- Modify `defaults/layouts/astrolabe.json` (one node deleted)
- Add `defaults/mods/astrolabe-agents/tree.js` (fork-only; pure: `buildTree`, `treeOrder`, `clickFor`, `parkedCount`, `assignColors`, `projectMark`)
- Modify `defaults/mods/astrolabe-agents/main.js` (tree render, Parked row, color upkeep; sorts and needs-you branches out per D1)
- Modify `defaults/mods/astrolabe-needs-you/main.js` (`commandAction` gains `oldest-ask`; pure `oldestAsk`; the background loop's handler)
- Modify `defaults/mods/astrolabe-needs-you/mod.json` (`commands`)
- Modify `defaults/keys.json`, `defaults/keys.macos.json` (one `global` binding each; JSON seams)
- Modify `scripts/fork-mods.test.ts`
- Add `src/mods/render_tests/fork_sidebar_tree.rs`
- Modify `src/mods/render_tests.rs` (a `// FORK(astrolabe)` line and `mod fork_sidebar_tree;`, as L2-11)
- Modify `src/mods/render_tests/fork_agents.rs` (the one `astrolabe-agents` case, L202-231)
- Modify `defaults/AGENTS.md` (the astrolabe block: the command, the key, the tree, the Enter-after-jump note)
- Modify `docs/fork/CHANGES.md` (§ Astrolabe layout entry; § Unmarked seams line for the key files)
- Modify `docs/fork/plans/2026-12-04-astrolabe-clean-room-build.md` (the handoff stub's `next:` and phase 1 row)
- Modify this plan file (ticks, live-state cells, deviations)

Not touched: `defaults/mods/agents/fork.js`, `astrolabe-agents/fork.js`, `sheet-side/*`, `sheet-pane/*`, `sheet-tabs/*`, `parked/*`, `src/keys.rs`, any Rust outside `src/mods/render_tests*`.

## Pinned tests this change touches

- `scripts/fork-mods.test.ts` L1533 "astrolabe layout JSON defines spaces, …": `lists.children[0]` becomes `astrolabe-agents`; `order` becomes `["astrolabe-agents", "astrolabe-needs-you"]`; a new assertion that no node names `sheet-side` with `part: "spaces"`. The weight and 180 px floor assertions stay. The title drops "spaces".
- `scripts/fork-mods.test.ts` L1582 "astrolabe layout sits on the one-row frame": unchanged.
- `scripts/fork-mods.test.ts` L1882-1902 `CLONED_FROM`: the `astrolabe-agents/main.js` row and its comment go (D1); the `astrolabe-menu` row and the `fork.js` byte check stay.
- `scripts/fork-mods.test.ts` L1916, L1925, L1943, L1961, L2007, L2060 (the "Priority, by repo" helpers and "the sort lives under its own key"): deleted with the code they pin (D1). L1969 (a lone agent in a named tab) stays, since `paneLabel` stays. L752 (name-sync's `clean` matches `astrolabe-agents`') stays, since `clean` stays.
- `src/mods/render_tests/fork_agents.rs` L202 `the_astrolabe_agents_row_shows_a_named_tabs_name`: the first scene's assertions stay; the second scene drops `setShared('astrolabe.agents.sort', 'grouped')`, and its `!shared.contains("\"Shared tab\"")` (L230) flips: the group row shows "Shared tab", and each member row shows its own pane title (`"Settle the bucket layout"` stays asserted).
- Kept as is, and run: the approve / deny / `astrolabe-ctl` / `operator.sock` scan (L2144), the native-card tests (L2174, L2219, L2243), `commandAction("approve")` returning null (L2812), `src/keys.rs` tests.
- No security assertion is deleted or weakened. T5 adds a per-file import, command and shared-key allowlist over `astrolabe-agents/*.js` and the new `astrolabe-needs-you` handler.

## Loop

Loop: none. The tree creates no queue item, message, claim or flag. The one closer near it, the relay approval card in `astrolabe-needs-you` (an unanswered approval times out as a deny), does not move or change.

## Workarounds

4 workarounds, 2 on platforms the operator owns. Highest: the hand-copied layout, Kept 2×2 = 4.

| Workaround | Limit, checked by | Owner | Kept | Fixed | Route |
|---|---|---|---|---|---|
| The parked predicate and the space palette are copied into `tree.js` | a mod cannot import another mod's code (`scripts/fork-mods.test.ts` L1882) | herdr mod runtime | reliability 1×2 = 2: drift caught by T5's equality tests | n/a | kept |
| A relay ask is not on its agent's row yet | no relay session to pane join (claims 1-3) | relay (`cameronsjo/astrolabe`, CAM-2395) | visibility 1×1 = 1: every relay ask still shows in the needs-you block, pane, panel, status row and badge | CAM-2395, then the follow-up (Q1) | handed up as Q1 |
| The operator adds the jump key to his own `keys.json` by hand | `load_text` replaces only byte-equal shipped originals (`src/keys.rs` L230-244) | owned (this fork) | friction 1×1 = 1; the palette entry works meanwhile | add the fork's past shipped key files to `src/keys/shipped/` (Q4) | kept; Q4 |
| The operator replaces his installed `astrolabe.json` by hand | edited layouts are never replaced; shipped mods are (`src/mods.rs` L78), so until then his old layout shows its old `spaces` mod above the new tree | owned (this fork) | correctness 2×2 = 4: two space lists until he does | a layout upgrade path for edited copies (out of scope) | mitigated by Task 6 (staged handoff script) |

## Alternatives declined

- **Join a relay ask to a row by space or by harness now**: a guess that can put an ask on the wrong agent's row, on an approval surface.
- **A `relayAsk` parameter, always null, ahead of CAM-2395**: speculative; the follow-up's shape (a native chip) is not settled.
- **The jump on `astrolabe-agents`**: no-op while the sidebar hides and off this layout (D2).
- **A tree drawn by a new `sheet-side` part**: `sheet-side` is upstream's mod; seams there conflict at every sync, and the rows, cache timer and pairs live in `astrolabe-agents`.
- **Keep the `spaces` block above the tree**: three stacked lists is what the issue removes.
- **Keep the sorts behind the tree**: a second order and dead weight (D1).
- **A Jump button**: it has a key and a palette entry.

## Panel

Panel: plan-reviewer, red-team-reviewer, security-posture-reviewer (Opus), cameron-review ran — 52 findings, 50 folded in, 2 declined (see Panel review — findings declined)

Main corrections folded in:

- The allowlist is per file: `tree.js` and `main.js` strict; `fork.js` pinned to its existing `herdr-native { approvalCard }` import, `run` only `pane.focus`, `approvalCard` called with `m.id` only; shared keys in their own list; any unnamed `.js` file in the folder fails.
- The `fork_agents.rs` "Shared tab" assertion flips instead of being kept.
- A blocked agent in a folded project, and a blocked helper, keep their rows.
- The jump moved to the background `astrolabe-needs-you` copy, so it works with the sidebar hidden.
- The tree keeps `space.colors` as `spaces.js` did.
- The `needsPane` branches and the `CLONED_FROM` row leave `astrolabe-agents/main.js` on purpose.
- The always-null `relayAsk` parameter is dropped.
- Q2's working mark is a still dot, not a still spinner.
- Clicks are tested as pure `clickFor` results, not through the render harness, which clicks nothing and never resolves `nextCommand`.
- The key's reach (fresh installs only) and the stale installed layout became owned workaround rows with a staged handoff.
- The CAM-2381 couplings (`work-main`, shared docs and tests) are stated.
- Cites fixed (layout lines 213-226, frame test L1582, `sidebar.js` L7, L1882, claim 7's real hits).

## Panel review — findings declined

- **Ship no default key at all (plan-reviewer)**: the ruling asks for a named key shown free in the fork's and upstream's keymaps; fresh installs get it, and Q4 asks whether to make it reach existing ones.
- **Two windows: the key reaches the wrong window's copy (red-team N-4)**: the background copy is per window and `pane.focus` acts in the window that ran the command; a second window is not a shipped astrolabe case. Recorded here, not fixed.

## Global constraints

- `fork.js` copies stay byte-identical. New tree code lives in `astrolabe-agents/tree.js`.
- Per-file allowlist (T5): `tree.js` imports nothing; `main.js` imports from `herdr` only what it imports today plus `panes`, `layoutOptions` and `machines`, from `./fork.js` (namespace import, the one named exception) and `./tree.js`, never `herdr-native`, `exec`, `readTextFile` or `watchFolder`; `run` names only `pane.focus`, `tab.select`, `space.select`, `terminal.pin`, `terminal.peek`, `layout.resize`, and `mod.open` with `parked`; `openOverlay` names only `sheet-side` with `menu: "space"`; shared keys written: `space.colors`, `sidebar.width`, `["sidebar.width", <layout>]`, `sidebar.collapsed`. The `astrolabe-needs-you` handler adds only `pane.focus` / `tab.select` through `buildFocusCommand`. Any other security-control change: stop and report.
- No key approves; the jump only focuses. Motion: opacity, size and position only; one loop in `astrolabe-agents`. "Pane", never "tile".
- Rust builds and runs use an isolated home (`FRESH=1 scripts/browser-dev-run --background --webkit`); never stop or restart the running app or `herdr-core`.
- Staged-break copies go to the session scratchpad; restore with `cp`, never destructive git.
- Before merge, an Opus security review of the whole file set, not only the diff: `defaults/mods/astrolabe-agents/{main.js,tree.js,fork.js,mod.json}`, `defaults/mods/astrolabe-needs-you/{main.js,mod.json}`, `defaults/keys.json`, `defaults/keys.macos.json`, `defaults/layouts/astrolabe.json`, and the allowlist test.

## Live-state claims

| # | Claim the plan relies on | Probe (one read-only command) | Step that acts on it | At pickup (2026-12-06, `2ab216d`) | At the acting step |
| -: | ---- | ---- | ---- | ---- | ---- |
| 1 | `sheet-pane` reads no relay state | `git grep -n -e relay -e astrolabe.state -- defaults/mods/sheet-pane` (no output) | Q1 | holds | holds (0 hits) |
| 2 | Nothing joins a relay `sessionId` to a pane or terminal | `git grep -n sessionId -- defaults/mods src/fork/astrolabe_card.rs` (needs-you's fallback to `agent.address`; the card's `session_id` only) | Q1 | holds | holds: 16 hits, all in `astrolabe-needs-you`, `astrolabe-channel` and the card |
| 3 | CAM-2395 (the pane handle) is not merged | Linear CAM-2395 status; `gh pr view 19 -R cameronsjo/astrolabe --json state` | Q1, follow-up | In Progress; #19 open | astrolabe#19 open |
| 4 | The three `fork.js` copies are byte-identical | `cmp defaults/mods/agents/fork.js defaults/mods/astrolabe-agents/fork.js` | T3 | holds | holds |
| 5 | Parked is defined in `parked/main.js` L35-46 | `sed -n 35,46p defaults/mods/parked/main.js` | T2 | holds | holds |
| 6 | `astrolabe-projects` keeps project spaces in file order, while the layout has the `work-main` stack | `sed -n 66,69p defaults/mods/astrolabe-projects/main.js`; `git grep -n work-main -- defaults/layouts/astrolabe.json` | T2; re-run after CAM-2381 merges | holds | holds; CAM-2381 not merged |
| 7 | No code looks up the `spaces` block by id | `git grep -n -E "[\"']spaces[\"']" -- defaults src ':!*test*'` (hits: `sheet-side/main.js` L15, `src/mods.rs` L91, `src/layout.rs` L1182, `src/layout_sync.rs`; none is this block) | T1 | holds | holds: the wider hit list (`help`, `mirror.rs`, `telemetry.rs`, `window.rs`, the card, `main.json`, `AGENTS.md`) names the spaces list or a JSON key, never this block |
| 8 | `cmd-shift-j` and `ctrl-shift-j` are free | `git grep -n -e cmd-shift-j -e ctrl-shift-j -- defaults src/keys`; `git show upstream/master:defaults/keys.macos.json`; `grep -c shift-j ~/.config/herdr-app/keys.json` (0) | T1 | holds | holds; the operator's `keys.json` has no `shift-j` |
| 9 | Background mods receive `<mod>.<command>` on any layout | `sed -n 1297,1300p defaults/AGENTS.md`; `sed -n 995,1020p src/mods.rs` | T2-needs-you | holds | |
| 10 | `loop("opacity", …)` runs natively | `sed -n 1257,1261p api/gpui-kit.d.ts` | T3 | holds | |
| 11 | The operator's installed `astrolabe.json` is an older edited copy (names `spaces`, `pane`, `tabs`) | `grep -c '"mod": "spaces"' ~/.config/herdr-app/layouts/astrolabe.json` (1) | Handoff | holds | changed: his installed copy now equals the shipped file at `origin/master` (rewritten 2026-12-06 10:35, the Dec 4 copy kept beside it as `.before-…`), so the app replaces it itself (§ Handoff) |
| 12 | Free disk over 40 GB | `df -h /` | T6 | 278 GiB | 260 GiB |

## Verification

Commands, with what they give at `2ab216d` before the change:

| Command | Before (`2ab216d`) | After (expected) |
|---|---|---|
| `bun test scripts/fork-mods.test.ts` | 141 pass, 0 fail | 141 − 6 deleted + T5's new tests |
| `bun test --timeout 20000 scripts/fork-mods.test.ts scripts/fork/ scripts/agents.test.ts scripts/mod-storage.test.ts scripts/changes.test.ts scripts/files.test.ts scripts/palette.test.ts scripts/settings.test.ts scripts/default-layout-storage.test.ts` (the `fork-mods` workflow's set) | 464 pass, 0 fail, 17 files | 464 − 6 + T5's |
| `cargo test --locked --features browser-webkit -- mods::render_tests::fork_ window::fork_mods` | 39 passed, 0 failed | 39 + T4's tests |
| `cargo test --locked --features browser-webkit -- keys::` | 19 passed, 0 failed | 19 passed |
| `scripts/fork/seams upstream/master` | 159 fork-only files, 248 markers; unmarked: `Cargo.lock`, `THIRD-PARTY-NOTICES`, `defaults/keys.macos.json`, `defaults/layouts/main.json`, `docs/commands.md` | 161 fork-only files (`tree.js`, `fork_sidebar_tree.rs`), markers + 1; `defaults/keys.json` joins the unmarked list and § Unmarked seams |

Staged breaks (each alone, run the named suite, restore with `cp`, confirm green):

- (a) the `spaces` block restored in the layout → the layout test fails.
- (b) `buildTree` puts a pinned agent after an unpinned one → T5 order table fails.
- (c) `oldestAsk` picks the newest `since` → T5 `oldestAsk` table fails.
- (d) `parkedCount` drops the `state === "live"` check → T5 equality test fails.
- (e) a second `.loop(` in `main.js` → T5 motion scan fails.
- (f) `import { approvalCard } from "herdr-native"` in `tree.js` → T5 allowlist fails.
- (g) `run("app.quit")` in `main.js` → T5 allowlist fails.
- (h) `clickFor` returns `pane.focus` for a group → T5 `clickFor` table fails.
- (i) `setAgentOrder` given `agents()` order → T4 order assertion fails.
- (j) in a scratch copy, `fork.js` with a second `herdr-native` import, or `approvalCard(m)` instead of `approvalCard(m.id)` → T5 `fork.js` pin fails (staged on `agents/fork.js` and `astrolabe-agents/fork.js` together, so the byte check does not fire first).
- (k) a folded project drops its blocked agent's row → T4 folded-blocked assertion fails.

Screen check (T6): `FRESH=1 scripts/browser-dev-run --background --webkit`, two spaces with a two-agent tab and a one-agent tab, one agent blocked in the folded space, one parked terminal; `herdr-app shot` of the sidebar wide and on the rail; the palette entry run once; stop with `app.quit` through that root's CLI.

## Orchestrator

**Driver:** opus — continues on this branch after the plan gate; the change sits next to an approval surface and is on the security list.

**Estimate:** about 5 hours of build after Q1-Q5, plus the Opus review.

## Tasks

### T1 — Layout, keys, palette

**Files:** `defaults/layouts/astrolabe.json`, `defaults/keys.json`, `defaults/keys.macos.json`, `defaults/mods/astrolabe-needs-you/mod.json`.

- [x] Delete the `spaces` node (§ Layout edit).
- [x] `"cmd-shift-j": "astrolabe-needs-you.oldest-ask"` in `keys.macos.json` `global`; `"ctrl-shift-j": …` in `keys.json` `global`.
- [x] `mod.json` `commands` entry (§ Jump).

### T2 — Pure code

- [x] `astrolabe-agents/tree.js`: `buildTree({ spaces, agents, terminals, panes, nested, shown })` → `[{ project, open, rows, groups: [{ tab, shown, members }] }]` per § The tree (folded projects keep blocked and pinned rows); `treeOrder(tree)`; `clickFor(node)`; `parkedCount(terminals, panes)`; `assignColors(spaces, colors, ready)`; `projectMark(space, marks, colors)`.
- [x] `astrolabe-needs-you/main.js`: `commandAction` returns `"oldest-ask"` for `oldest-ask` with or without a payload; `oldestAsk(agents)` → the agent or null; the background loop runs `buildFocusCommand` on it, or toasts.

### T3 — `astrolabe-agents/main.js` draws the tree

- [x] Tree rows, Elsewhere, Parked row; rail rows in tree order; `setAgentOrder(treeOrder(tree))`; color upkeep; the chip's opacity loop; the working mark per Q2; sorts, `needsPane` branches and the sort popup out (D1); every reused helper called unchanged, with the arguments in § Settled from code, 1.

### T4 — Render tests: `src/mods/render_tests/fork_sidebar_tree.rs`

- [x] Scenes: two spaces; a two-agent tab with two Claude Code agents (each row its own title) and one with Claude Code and Codex (each its harness); a one-agent tab; an empty tab; a blocked agent with `reason: "permission"` in the folded space; a blocked helper; a pinned agent; a `task` label; `cache_until` warm and past; a parked terminal; an outside agent, and a scene without one. Assert ids, labels, the shown group's fill and left border, the folded project's rows, the `setAgentOrder` list, no `pin-` id unhovered, no `plus` icon. Built on `fork_agents.rs`' scene helpers with the `astrolabe-agents` path.
- [x] `fork_agents.rs` L202 edit (§ Pinned tests).

### T5 — `scripts/fork-mods.test.ts`

- [x] Layout test edits; `CLONED_FROM` row out; D1 tests out. Add: `buildTree` / `treeOrder` tables; `clickFor` table with a recording `run`; `oldestAsk` and `commandAction` tables; `parkedCount` against `parked/main.js`' own `parked()` on the same fixtures; `assignColors` against `spaces.js`' `PALETTE` and `DEFAULT_COLOR`; the exact key bindings matching the `mod.json` command; the motion scan; the per-file allowlist (Global constraints).

### T6 — Checks, screen check, docs, handoff script

- [x] § Verification commands; staged breaks; screen check; `defaults/AGENTS.md`; `docs/fork/CHANGES.md` entry (below); seams row; the handoff stub `docs/fork/plans/2026-12-04-astrolabe-clean-room-build.md` (`next:` and the phase 1 row); polish; push.
- [x] Stage the operator's handoff as one script in the session scratchpad (backup of `~/.config/herdr-app/layouts/astrolabe.json`, a diff against the shipped file, the copy, the `keys.json` line), checked with `bash -n` and a dry run against a temporary copy; hand over a bare `bash <path>`.

## Ledger entry (`docs/fork/CHANGES.md`, § Astrolabe layout)

> Changed 2026-12-0x (Linear CAM-2380): the sidebar is one tree. `astrolabe-agents` draws each space as a project, each tab as a group (a one-agent tab is that agent's row) and each agent with its harness mark, name and one status, carrying over the task line, cache timer, pair naming and Elsewhere rows from `fork.js` unchanged; a Parked row (the `parked` mod's own definition) sits under it. A project that is not shown folds to one row but keeps a row for each blocked or pinned agent in it. The `sheet-side` `spaces` block left the layout: no + New space, no drag to reorder (the projects file orders spaces; add a space there to move it), no worktree nesting, no search field under the traffic lights, no one-click machine Connect in the sidebar; the space menu opens from a project row's right click, and the tree keeps `space.colors`. The sort menu, the "Priority, by repo" sort and the `view: "needs-you"` branches left `astrolabe-agents`, which is now fork-owned (its `CLONED_FROM` row is gone; it still carries upstream's `icon`, `status`, `tree`, `subRow`, `fold`, `clean`, `paneLabel`, `track` and `migratePins`); the jump, the folded projects' blocked rows and the `astrolabe-needs-you` block replace the urgency order. `astrolabe-needs-you.oldest-ask` (palette; `cmd-shift-j` / `ctrl-shift-j` in fresh installs) focuses the blocked agent waiting longest and approves nothing; on a terminal showing a permission prompt, the next Enter answers it. A relay ask on its agent's row waits on CAM-2395. Footprint: (measured at T6).

And in § Unmarked seams: `defaults/keys.json` and `defaults/keys.macos.json` (JSON): `global` `ctrl-shift-j` / `cmd-shift-j` → `astrolabe-needs-you.oldest-ask`.

## Open questions (handed up, each with a recommendation)

- **Q1 — Relay asks on rows.** The three relay items wait on CAM-2395. Recommend: build the rest now, and the orchestrator files a follow-up blocked by CAM-2395 for the row's relay chip, the shared reader and the jump reaching relay asks, with these conditions: the ask-to-row link comes only from the relay's published pane handle, never from a shared key a mod can write; the chip is native (`approvalChip(id)` beside `approvalCard` in `src/fork/astrolabe_card.rs`), draws nothing for an id the relay does not hold, and carries no Approve (and, on a dense row, no Deny); the review modal shows which session asks; and the follow-up gets its own Opus review of `astrolabe_card.rs`, `astrolabe_modal.rs` and the chip.
- **Q2 — The working mark and "nothing else loops".** `.spin(900)` loops, and rotation is not an allowed motion. Recommend: in the sidebar, a still dot in `t.working` (a still spinner reads as frozen), and the Needs you chip is the one loop. The tab bar (`sheet-tabs/main.js` L231) and pane header (`sheet-pane/main.js` L88) still spin; recommend a follow-up for those rather than widening this PR into two more mods.
- **Q3 — Drag to reorder.** It goes with the `spaces` block. Recommend: accept; the projects file is the order, and one mod moving spaces is better than two competing.
- **Q4 — The key on existing installs.** It reaches fresh installs only. Recommend: accept, with the operator's one-line handoff; making it reach untouched fork installs needs the fork's past shipped key files in `src/keys/shipped/` (an upstream-owned Rust seam), not worth it for one key.
- **Q5 — Folded projects and machines.** (a) The contract says other projects fold to one row; this plan keeps a row per blocked or pinned agent under a folded project, so a blocked agent never hides in a count. Recommend: accept. (b) The sidebar loses one-click Connect, the login hint and the logout warning for a machine. Recommend: accept for this PR and file a follow-up putting them in the footer's machines menu.

## Handoff (operator steps after merge)

1. Run the staged script from T6 (`bash <path>`): it adds `"cmd-shift-j": "astrolabe-needs-you.oldest-ask"` to `~/.config/herdr-app/keys.json` (backup beside it), and copies the shipped layout over `~/.config/herdr-app/layouts/astrolabe.json` (backup and diff first) only when they differ. At the acting step his installed layout already equals the shipped one, and the app replaces an unedited installed layout itself when the shipped one changes (`src/mods.rs` `sync_layouts`), so the layout step is expected to be a no-op.
2. Use it for a day; that is the proving run.

## Deviations

Rulings at the plan gate (the orchestrator's, under the operator's standing word): Q1-Q5 accepted as recommended. The relay items are CAM-2541 (blocked by CAM-2395); the other spinners and the footer's machines menu are CAM-2542. The gate's corrections, folded in: the approvals table gained the spaces block's per-space mark, the tab dot, the palette and `new-menu` entries and a sidebar-hidden column, and marks the Needs-you panel and tab-row button "not on this layout"; T5 pins that `main.js` and `tree.js` reach none of `fork.approvalRow`, `fork.approvalGroup`, `fork.needsPane`, `fork.needsPanel`, `approvalCard` or `astrolabe.state`, with a staged break; the handoff workaround row reads "mitigated by Task 6"; `sheet-tabs`' and `sheet-pane`'s layout reads are listed as kept; a test shows the jump only focuses; T6 adds one full `cargo test --locked --features browser-webkit` run with this worktree's own `CARGO_BUILD_BUILD_DIR`.

Build:

- `buildTree(spaces, agents)` takes the shown list, with sub-agents nested under a parent already dropped by `main.js` (as before), instead of one options object; `projectRows(project)` is added to tree.js so the drawn rows are pure too. An agent whose tab its space does not list yet gets a group of its own instead of vanishing.
- `projectMark(space, letters, colors)` returns `{ color, letter, strong }`. `spaces.js`' `STRONG` letter colors are copied into tree.js and pinned equal too. A letter mark is the name's first character, upper-cased; `spaces.js`' leading-emoji mark is not carried over.
- Color pruning waits for every `machines()` layout to read `ready`. `spaces.js` also checked each machine's connection with `hc machine ls`; the tree may not `exec`, and `machines()` reads `unavailable` for an offline core, so an offline machine's spaces are still never pruned.
- The tree has no "Agents" header (it held only the sort button), the Parked row hides on the rail, and the rail's » falls back to the global `sidebar.width`, then 268, when this layout's key is unset. A group row shows its agent count.
- `fork_agents.rs`: the second scene's two agents run different harnesses (Claude Code and Antigravity), so each member row reads its harness, not "Settle the bucket layout" as § Pinned tests said. The assertions are now: the group row reads "Shared tab", and the member rows read "Claude Code" and "Antigravity".
- T4 cannot record the `setAgentOrder` call: the Rust harness returns the description, not the call log. `scripts/fork-mods.test.ts` gained a render test (`treeScene`) that runs the real `main.js` with `tree.js` and `fork.js` inlined against a stubbed element chain and records `setAgentOrder`; staged break (i) is run against it. That file's "Priority, by repo" render test is replaced by it.
- One more staged break than planned, (l): `fork.approvalRow(...)` added to `main.js` (gate correction 2).

Polish (the review, an Opus security pass and a performance pass, at `516c8cb`):

- Fixed: a blocked helper with no pane, under an agent that is not blocked, in a folded project, had no row and no count anywhere (the security pass and the review both found it; the old priority sort ranked a parent by its most urgent helper). `buildTree` takes a third argument, the agents with a blocked helper: each counts as blocked for its project's count and mark and stays as a kept row, and the helper's row hangs under it. Pinned by a render test and staged break (m).
- Fixed: an agent whose space `spaces()` does not list yet (a machine still loading) had no row and dropped out of the `agent.next` order; it now gets a folded project after the listed ones (staged break (n)). Agents in a tab the space does not list share one group per tab, not one each.
- Fixed: on the rail, a kept sub-agent (one with a pane) lost its numbered row, because helpers were folded into parents there too; the rail draws no helper rows, so it keeps them as rows. The scroll to the shown project now waits until the sidebar is wide when the shown space changed on the rail.
- Fixed (performance nit): each agent's helpers are walked once per render, and the fold count is built once per row.
- Declined: "colors are pruned while a paired machine is offline". `machines()` lists every machine slot (`src/window.rs` `documents`), and a disconnected slot reads `unavailable` (`src/mirror_sync.rs` `Slot::layout`), so pruning waits.
- Left as is (nits, recorded): white letters on a light custom color and a first-code-point letter (no emoji mark), as in the build deviations above; two same-harness agents with no live title in one tab both read the tab name; a lone blocked helper's connector lines are drawn for the full helper tree, as they were before.
- Closed in fix round 1 (below; the chip is now still). Was open (performance, Important): the Needs you chip's opacity loop wakes the whole sidebar view at about 30 Hz while any agent is blocked (`crates/herdr-shell/src/materialize.rs` `apply_loops`), where the old working spinner used the 10 Hz thin layer. The motion is the gate's ruling (Q2, one loop); the cost has not been measured. The pass's suggestions: measure CPU idle with one blocked agent on base and head, then either paint opacity loops on the thin layer like spinners, lower the wake rate for long periods (both upstream-owned Rust), or loop only one chip.

Fix round 1 (reviews at `dbc868c`):

- The Needs you chip no longer loops, so nothing in the list moves. Q2 kept one loop on the chip, but a loop makes the host wake the whole agents view about 30 times a second (`apply_loops` in upstream's `crates/herdr-shell`), helper and Elsewhere rows loop through the same `status()`, and an agent can stay blocked for hours. Drawing the chip still was the cheapest fix with no upstream change: its color and text carry the meaning, the rail's `!` already does, and the needs-you block shows the card. Moving the loop onto the spinners' 10 Hz layer would need upstream Rust. No motion is left, so no CPU measurement was owed. Pinned by a render test over a scene with a blocked agent, a blocked helper and a blocked Elsewhere row, wide and on the rail, that fails on any recorded `loop`, `spin` or `frames`, plus a source scan of `main.js`, `tree.js` and `fork.js`. Staged breaks (o), the chip's loop back, and (p), a spin on the working dot.
- The allowlist test read only literal command names. A second test now fires every click and mouse-down handler in that scene and checks each command `run()` really receives, plus `clickFor` for every node kind. Staged break (q): a built-up `"terminal." + "send_key"` in `go()` turns the new test red; the literal-only test alone stays green on it.
- The key reaches a new `keys.json` and one still byte-identical to a released default (`src/keys.rs` keeps v0.1.4, v0.1.5, v0.1.12 and v0.1.15 originals), not "fresh installs only" as Q4 and the first ledger text said. `CHANGES.md` and `AGENTS.md` are corrected.
- The handoff script writes `keys.json` through, keeping its mode and a symlink.
- Left for a follow-up: what `pane.focus {terminal}` does for a blocked agent with an address and no pane (the jump test pins only the command); no on-screen check yet; the jump focuses a terminal whose permission prompt the next Enter answers (disclosed in `AGENTS.md`, kept by design).

## Verification results

At the branch head, after merging `origin/master` (PR #176). The cargo runs used this worktree's own `CARGO_BUILD_BUILD_DIR`. The plan-phase "before" counts were run before that rule existed.

| Command | Before (`2ab216d`) | After |
|---|---|---|
| `bun test scripts/fork-mods.test.ts` | 141 pass | 148 pass, 0 fail (141 − 6 + 13) |
| the `fork-mods` workflow's bun set | 464 pass, 17 files | 483 pass, 0 fail, 18 files (+7 here, +12 from master's new `browser-dev-run` test) |
| `cargo test … -- mods::render_tests::fork_ window::fork_mods` | 39 passed | 42 passed (the three `fork_sidebar_tree` tests listed by name) |
| `cargo test … -- keys::` | 19 passed | 19 passed (`shipped_keys_load` reads the new lines) |
| `cargo test --locked --features browser-webkit --no-fail-fast` (T6) | not run | first run: 1042 passed, 1 failed, 5 ignored, 7 binaries. The failure was `shipped_layouts_and_keys`: the new key names a mod command its list did not allow. Fixed with one marked line in that list; the test then passed alone. Second full run: 1042 passed, 1 failed: `macos_check::…::checker_job_waits_for_demand_and_runs_once`, a real launchd job stuck at `xpcproxy` past its 10 s deadline. It passed in the first run, fails alone too (3 of 3), the branch does not touch `src/macos_check.rs`, and the machine's load average was about 380; not shown to be caused by this change, and not shown to be load either. CI runs it. |
| `scripts/fork/seams upstream/master` | 159 files, 248 markers | 164 files, 253 markers with master's; this change adds 2 files and 2 markers (both in `render_tests.rs`); `defaults/keys.json` joins the unmarked list and § Unmarked seams |

Staged breaks (a)-(n): each red alone and green restored. (i) stayed green at first, because the scene's agents were already in tree order; a reversed-list test now catches it.

Screen check: not run. `scripts/browser-dev-run` builds and launches its own app; it was left out to keep the machine free for the full `cargo test` run.

## Learnings

- A filtered cargo run proves only what its filter selects: `shipped_layouts_and_keys` (in `render_tests.rs`, outside the `fork_` filter) checks every shipped key's action against a list of allowed mod commands, and only the full run reached it.
- A staged break that stays green can mean the fixture, not the test, is too easy: here the scene listed agents in the same order the tree draws them, so "order by tree" and "order by list" agreed.
- The app replaces an installed layout itself when the operator never edited it (`sync_layouts` keeps a fingerprint per shipped layout), so a layout change needs a hand step only for an edited copy. Key files upgrade only when byte-identical (`src/keys.rs`).
