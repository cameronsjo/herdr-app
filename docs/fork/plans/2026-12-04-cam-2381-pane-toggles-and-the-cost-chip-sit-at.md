---
status: built
next: "orchestrator's diff review and Opus security review of the control files -> merge by the operator"
branch: cam-2381-featherdr-app-pane-toggles-and-the-cost-chip-sit-at
pr: "#178"
updated: 2026-12-06
approved_session_id: —
date: 2026-12-06
session_id: 0a3d730a-462b-4e54-bed1-61082e7ccb9b
model: claude-opus-5-5
harness: claude-code
machine: cf6e768835c7
---

# Pane toggles and the cost chip at the right of the astrolabe tab row (CAM-2381)

## Context

Since CAM-2354 the astrolabe layout (`defaults/layouts/astrolabe.json`) sits on upstream 0.1.19's one-row frame, and its 46 px `tabs` block runs upstream's `sheet-tabs` mod. The design asks for that row to hold the tabs, six pane toggles (Web, Doc, Diff, Files, Queue, Factory) and the cost chip, and nothing else (decisions doc #9, #18, #22, #29; screens canvas, screen 1 and the tab-row part). Sources: Linear CAM-2381 and the orchestrator's rulings in this run's brief. Those sources are private; this plan cites them by number only.

Base: `origin/master` at `2ab216d`; `upstream/master` at `a5b0c75`.

## Goal

On the astrolabe layout, the tab row shows tabs (the group's colored squares and its name, nothing else), then the toggles whose panes exist today, then an empty place for the cost chip (hidden until CAM-2386, Q2). Each toggle opens or closes its pane in the shown tab and is lit while one is open. The right-edge `panel` (Files, Changes) leaves the layout. The main layout and upstream's `sheet-tabs` do not change.

## What already does part of this

- **Upstream `sheet-tabs` draws the row today** (`defaults/mods/sheet-tabs/main.js`). On each tab: the lead pane's program icon (line 227), the name from `label()` (line 15), an unzoom mark (230), a working spinner (231), a 6 px dot for `blocked` or `done` (232), and a close × on the active tab (233). After the tabs: a + button that opens the `new-menu` popup (276). At the right end: Files and Changes panel buttons (279-280) that select a child of the `panel-body` stack and show `panel` (`showPanel`, line 67), restored per space from the mod's `panels` store (`syncPanel`, line 132), then window caption buttons on Windows and Linux (283-286). With the sidebar hidden, a Show sidebar button sits at the left (266). Its `sidebar.js` keeps the sidebar width and the `sheet-left-margin` in step with the sidebar.
- **What the fork adds to it**: the Needs you panel button and its count (`sheet-tabs/fork-needs-you.js`; seams in `main.js`: the marker at line 5 above the import on line 6, the width terms at 188, the button at 281) and a space-switch guard (line 140). The button draws only when `workspace.panels` lists `needs-you` *and* the layout's `panel-body` has a `needs-you` child (`needsYouShown`, `fork-needs-you.js:22`). The astrolabe `panel-body` has no such child (pinned by `scripts/fork-mods.test.ts` "astrolabe layout sits on the one-row frame"), so **the astrolabe tab row draws no Needs you button today**.
- **A mod can open a mod as a pane**: `pane.split {direction, pane, mod, props}` (`src/commands.rs:47`; called at `src/window.rs:3553`, `split_mod` defined at `:3025`) takes any mod name. `src/mods/render_tests/fork_needs_you.rs:97` already splits an `agents` copy that way. The split focuses the new pane (`split_with`, `src/model.rs:346`).
- **A browser pane opens with** `browser.open {url, place, pane}` (`src/commands.rs:56`, run by `src/window/fork_browser.rs:670`); left out, `profile` is the person's and `chrome` is full (`fork_browser.rs:678`, `:128`). It closes with `browser.close {browser}`.
- **A mod can tell what is open in a tab**: `panes()` (`defaults/herdr.d.ts:236-270`) lists every pane with its `tab`, its `mod` for a mod pane and its `browser` for a browser pane; `browsers()` (`herdr.d.ts:273-300`, published at `src/mods.rs:1538`) adds each browser's `profile` and `chrome`. Those two give the lit state; no new API.
- **The changes view can open as a pane** the same way as Files: `changes` is an ordinary mod and `pane.split` takes it. Both follow the focused pane's folder (`location()`, `changes/main.js:49`, `files/main.js:51`).
- **Cost**: nothing in the fork, forgectl or upstream publishes pace or spend to a mod today (`git grep -n -i 'cost\|spend' -- defaults/mods/astrolabe-* defaults/mods/sheet-*` finds none). CAM-2386 owns the cost chip's data and the Cost pane.
- **Group colors**: no color source fits the design's marks: `defaults/programs.json` gives 110 programs `"color": "#ffffff"` and the few others are icon inks, upstream-owned and not theme-aware. CAM-2380 (the sidebar tree, planned in parallel) draws the same marks.

## Settled from code

### Each toggle's pane, command, hotkey and palette entry

| Toggle | Pane today | Opens with | Lit while | Hotkey | Palette entry | Shown |
|---|---|---|---|---|---|---|
| Web | browser pane | `browser.open {url: "about:blank", place: "right", pane}` | the shown tab has a browser with `profile: "person"` and `chrome: "full"` | none | none (`browser.open` needs a `url`, so the palette's catch-all skips it: `defaults/frame/palette/main.js:170`) | on macOS (Workarounds) |
| Doc | not built (its own issue) | — | — | — | — | no row in the table |
| Diff | the shipped `changes` view (Q1) | `pane.split {direction: "right", pane, mod: "changes", props: {bare: true, folder, on}}` | the shown tab has a pane with `mod: "changes"` | none | none | yes (Q1 B) |
| Files | the shipped `files` view | `pane.split {direction: "right", pane, mod: "files", props: {bare: true, folder, on}}` | the shown tab has a pane with `mod: "files"` | none | none (`files/mod.json` lists no palette entry) | yes |
| Queue | not built (its own issue) | — | — | — | — | no row |
| Factory | not built (its own issue) | — | — | — | — | no row |

Decision #22 says a control with a hotkey or a palette entry gets no button. The toggles are the design's stated exception: they show state, which panes are open in this tab. None of the shown three has a hotkey or a palette entry today, so none duplicates one.

The toggle table holds only toggles whose pane exists; Doc, Queue and Factory each add their own row in their own issue. That is how "hidden, not dead" holds: there is no code for an unbuilt toggle to draw.

### Toggle behavior, every state

- **Split target.** `pane` is the focused pane when it is in the shown tab, else the tab's first terminal pane, so the split never falls to the implicit path that fails when a layout block has focus (`defaults/herdr.d.ts:342-353`).
- **Folder.** `folder` and `on` in the split's `props` are the target pane's `cwd` and the space's `machine`. A new pane takes focus (`src/model.rs:346`), and a focused mod pane reports `cwd: null` (`src/window.rs:2219`), so without them `location()` falls back to the space's folder on the first frame. Q6.
- **No shown tab** (the `first-open` view of a space with no tab): the strip draws no toggles; `toggleAction` returns null.
- **Close, Files and Diff.** `pane.close {pane}` on one pane of that mod in the shown tab per click (the focused one, else the last), **except** a pane that is the tab's only pane: `pane.close` on a tab's last pane sends `tab.close`, and on a space's last tab that sends `space.close` (`src/window.rs:3484-3487`). For a lone pane the toggle returns no action and is drawn as not closable: still lit, dimmed, no click, and its tooltip and label say it is the last pane in this tab and to close the tab instead.
- **Close, Web.** One person-profile, full-chrome browser per click: the focused one if it qualifies, else the last such in `panes()` order, by `browser.close {browser}`. An agent-profile or chromeless browser (the relay session page that `astrolabe-needs-you/main.js:308` opens, an `astrolabe-channel` page) neither lights Web nor is closed by it. The lone-pane rule applies here too.

### Layout ids and options the `sheet-*` mods read

- `sheet-tabs` and its clone read `sidebar` and `sheet-left-margin` (`sidebar.js:12`, `main.js:165`), and `panel` and `panel-body` (`main.js:244`), plus the root's `traffic_lights` and `layoutOptions().sidebar_button`. The clone drops `panel` and `panel-body`; the rest stay.
- `sheet-side` reads `sidebar` and `sheet-left-margin` (`sheet-side/sidebar.js:12`), and the root's `space_marks` option. Unchanged; the layout keeps `space_marks` and `pane_gaps` (the frame test pins the root options to exactly those two).
- `astrolabe-projects` reads `work-main` and `first-open` (`astrolabe-projects/main.js:31`, `:94`). Unchanged.
- `frame/welcome` reads `panel` and `panel-body`; its `togglePanel` returns before any layout command when `panel` is missing (`frame/welcome/main.js:170`). Page 3 still draws the Files and Changes cards on astrolabe, and a click only sets `workspace.panels`, a global preference only the main layout's tab bar reads; its "buttons in the tab bar" line is upstream's text (`git show upstream/master:defaults/frame/welcome/main.js`, line 448). Not changed here: hiding the cards takes a second seam in an upstream file, and would leave page 3 empty on astrolabe; the right page for astrolabe introduces the toggles, which belongs with the onboarding pass. Recorded in the ledger. The welcome test that astrolabe offers no Needs you card is unchanged and stays green.
- The root's `pane_gaps` option `set` entries style `panel` (`pane_gaps.set["4"|"8"|"12"].panel`). With no `panel` node they match nothing (`src/layout/option_sets.rs:284` skips a missing id); T3 removes them so the layout names no missing node.

## Decisions handed up (each with a recommendation)

- **Q1. Diff, and the Changes panel child.** The shipped `changes` view opens as a pane today. **Recommend B**: the Diff toggle opens `changes` as a pane until CAM-2390 replaces it with the Diff and PR pane, and the right-edge `panel` leaves whole, which meets every Done-when line. If T1's spike shows `changes` failing as a pane, the build stops and hands it up rather than building A: A (keep `panel` with Changes only) needs a Changes button and `layout.select`/`layout.show` runs the design does not have, or the panel is unreachable.
- **Q2. What the cost chip shows until CAM-2386.** Two rules pull apart: decision #18 keeps the chip always on screen; "hidden, not dead" hides what is not built. **Recommend show it** as a readout, not a control: the word "Cost" and an empty 44 px pace track, no number, no percent, no currency sign; no hover, no click; accessibility label "Cost: not connected yet". It claims nothing it does not have. The owner-lens seat leans the other way (hide until CAM-2386, one rule for every unbuilt thing). Operator's call. **Ruled at the gate: hide it** (one rule for everything unbuilt). The row keeps an empty `cost-slot` place before the caption buttons so CAM-2386 adds only the chip. This deviates from the issue's "a placeholder is fine" (see Deviations).
- **Q3. What the squares mean, and where their colors come from.** The design shows one small square per agent in the tab before its name. **Recommend**: one 7 px square per agent pane in the tab (panes whose `program.agent` is set), colored by program key on theme colors (`claude` → `t.ansi5`, `codex` → `t.ansi6`, `pi` → `t.ansi4`, any other agent → `t.ansi3`), so themes follow; a tab with no agent shows none. The table lives in its own file, `defaults/mods/astrolabe-tabs/marks.js`, owned by this PR; CAM-2380 copies it byte for byte and adds the equality test (the `agents/fork.js` pattern), or uses it as-is if it lands second.
- **Q4. The Show sidebar button.** Cmd-B and the View menu's Toggle Sidebar do its job, so decision #22 would drop it. **Recommend keep**: with the sidebar hidden it is the one visible button back to the sidebar's `astrolabe-needs-you` block, the layout's approval surface.
- **Q5. The main layout's Needs you button.** **Recommend keep**: it lives in upstream's `sheet-tabs`, which the main layout still uses and this PR does not touch. The astrolabe row never drew it.
- **Q6. Files and Diff panes open on the agent's folder.** **Recommend** (decided now, confirmed by T1): the toggle passes the target pane's `cwd` and the space's machine as `props.folder` and `props.on`, and each mod's `location()` gets one marked seam that returns them when present. The pane then stays on the folder it was opened for, like a terminal does. Upstream's panel blocks pass no such props, so their behavior is unchanged.
- **Q7. What the + button reached.** The + is the only opener of `new-menu` (`sheet-tabs/main.js:276`, `tabs/main.js:150`). Its rows and what remains on astrolabe: Terminal → Cmd-T; New space → Cmd-N and the palette; Needs you → the palette entry "Astrolabe: Open Needs You in a pane" (`astrolabe-needs-you/mod.json`); per-agent starts (number keys) → the palette's "Start … in …" rows for projects in the projects file (CAM-2352), and nothing for an agent outside a listed project. **Recommend accept** the loss for unlisted folders, recorded in the ledger, with CAM-2384 (palette entries for starting) as the route back. **Ruled: accepted; premise rechecked at build.** CAM-2384 merged (#147, in this branch's base): it adds the palette's `Hand <agent> to another agent…`, `Move <agent> to its own tab` and `Arrange panes: side by side` rows (`defaults/frame/palette/fork.js`, `src/fork/arrange.rs`), not starts. Starting an agent today: the palette's `Start <harness> in <project>` rows and the first-open view, for projects in the projects file (CAM-2352); in any other folder, a terminal (Cmd-T) and the agent's own command. The ledger line says so.

## Design

### The clone

`sheet-tabs` is upstream's, so T2 clones it to `defaults/mods/astrolabe-tabs/` and the astrolabe layout names the clone; upstream's mod keeps its text and its fork seams for the main layout.

- `main.js`: a whole clone of `sheet-tabs/main.js`, then cut and extended (below). `scripts/fork-mods.test.ts` `CLONED_FROM` records the source's sha256 (`c4c2f9932a82…`) and fails when it changes; the entry's note says that a change only in a part the clone cut (+, ×, tab marks, panel logic, Needs you) is re-pinned without a port.
- `sidebar.js`: byte for byte `sheet-tabs/sidebar.js` (a mod cannot import another mod's code); an equality test pins it.
- `toggles.js`: fork-only pure helpers with no `herdr` import: the toggle table (key, label, icon, kind, width), `shownToggles(platform)`, `litToggles(toggles, panes, browsers, tab)`, `lonePane(panes, tab)`, and `toggleAction(key, panes, browsers, space, tab)` returning one `{command, args}` or null (the focused pane comes from `panes()`' `focused` flag). Unit-tested in bun with no host.
- `marks.js`: fork-only, no `herdr` import: `agentMarks(panes, tab, theme)` and the program-key color table (Q3).
- `mod.json`: `{ "place": "none", "title": "Astrolabe tabs" }`.
- Icons load from their existing folders (`mods/sheet-tabs/foot-*.svg`, `mods/workspace-chrome/…`); no asset is copied.

### What the clone draws

```text
[≡]  [■■ auth + rate]  [■ docs-pass]  ·····  [Web] [Diff] [Files]  []  [_ □ ×]
 ^ Show sidebar, only    tabs: squares + name    toggles, lit =      ^      captions:
   while it is hidden                           filled chip         empty   Windows/Linux only
                                                                    cost place (CAM-2386)
```

- Kept from `sheet-tabs`: tab select, drag to reorder, double-click rename, right-click menu, wheel and swipe to switch tabs, the active tab joining the sheet (feet, program background), the sidebar sync and Show sidebar button (Q4), caption buttons where the platform has them. The caption buttons (minimize, maximize, close window on Windows and Linux, which draw no title bar of their own) are an accepted exception to "tabs, toggles and the cost chip, nothing else": without them those windows have no close button.
- Cut: the program icon, unzoom mark, spinner, done dot and close × on tabs (the blocked dot stays, fix round 1); the + button; the Files and Changes panel buttons; `showPanel`, `choosePanel`, `savePanel`, `syncPanel` and `savedPanels`; the Needs you import, width terms and button. Zoom still shows as the pane header's Zoomed chip; working and blocked still show in the sidebar and pane headers.
- Added: the squares (Q3) before each name; the toggle strip from `toggles.js`, dispatched by one `run(action.command, action.args)` call site; an empty `cost-slot` place for the chip (Q2, hidden until CAM-2386). A lit toggle is a filled chip (`t.selected` background, `t.foreground` text), never an underline or border. The room math keeps the active tab's room first, as upstream's does; the toggles' labels give way to icons.

### The layout edit (exact JSON paths)

- `/children/1/children/0/content`: `{"mod": "sheet-tabs"}` → `{"mod": "astrolabe-tabs"}` (the `tabs` block).
- `/children/1/children/1/children/1/children/1`: the `panel` node and its `panel-body` subtree removed.
- `/options/pane_gaps/set/4/panel`, `/options/pane_gaps/set/8/panel`, `/options/pane_gaps/set/12/panel`: removed.

Nothing under `/children/0` (the sidebar) changes; CAM-2380's edit lives there, so the JSON merges in either order. The two PRs do share pinned test bodies in `scripts/fork-mods.test.ts` ("astrolabe layout JSON defines …" holds sidebar assertions; "sits on the one-row frame" holds both): expect a text conflict there, resolved by keeping both sets of assertions.

## Pending relay approvals: where they show, before and after

| Surface | Before | After | After, sidebar hidden (Cmd-B) |
|---|---|---|---|
| Sidebar `astrolabe-needs-you` block (native `approvalCard`; Review opens the Rust review window, the only place Approve is) | shows it | unchanged | hidden, as before; Show sidebar (Q4) brings it back |
| Rail count (sidebar folded) | shows the count | unchanged | hidden, as before |
| `astrolabe-status` row ("N need you", 2 s recount, reads shared `astrolabe.state`) | shows the count | unchanged | unchanged |
| Dock badge (the `astrolabe-needs-you` background copy) | shows the count | unchanged | unchanged |
| Pane header Needs you chip (`sheet-pane/main.js:89`, a `blocked` agent's pane; display only) | shows it in the shown tab | unchanged | unchanged |
| Relay session page (agent-profile browser pane that a Needs you card's Open runs, `astrolabe-needs-you/main.js:302-308`) | opens beside the focused pane | unchanged; the Web toggle never lights from it or closes it | unchanged |
| Tab row Needs you button | not drawn on astrolabe (no `needs-you` child in `panel-body`) | not drawn; the clone has no code for it | not drawn |
| Tab status dot (which *background* tab holds a `blocked` agent, `sheet-tabs/main.js:232`) | shows on that tab (blocked and done) | **kept for blocked** (fix round 1 ruling): a still 6 px dot in the blocked color, `tab-blocked-<tab>`, never squeezed out; done has none | **kept**: with the sidebar hidden the row still says which tab is waiting; render test `astrolabe_tabs_mark_a_background_tab_that_holds_a_blocked_agent`, staged break (s) |
| New menu's Needs you row (`astrolabe-needs-you.open`), reached by + | reachable | + leaves; the palette entry "Astrolabe: Open Needs You in a pane" stays (T4 pins it) | the palette entry |
| Show sidebar button | shown while hidden | kept (Q4) | kept |
| Sidebar agents list: the per-agent Needs you chip (`astrolabe-agents/main.js:265`, `status()` for a `blocked` agent, the reason via `needsYou` `:560`) and the "Needs you" section header (`SECTION`, `:115`, `:457`) | shows them | unchanged: the file is not in this diff (`git diff --stat origin/master -- defaults/mods/astrolabe-agents` is empty); `src/mods/render_tests/fork_agents.rs` still covers it | hidden with the sidebar, as before |
| Spaces list: the per-space mark (`sheet-side/spaces.js:93` `glyph()`, a `●` in the status color for a `blocked` or `done` space, drawn at `:603`) | shows it | unchanged by this PR (file not in this diff). CAM-2380 removes the `spaces` block from the layout and moves the per-project count of agents needing you onto its project row | hidden with the sidebar, as before |
| The Needs you pane once opened (`astrolabe-needs-you.open` splits an `agents` copy with `props.view = "needs-you"`, `astrolabe-needs-you/main.js:55-60`; it draws the relay's approvals as native `approvalCard`s, `agents/fork.js:39-77`, the same file as `astrolabe-agents/fork.js`) | shows the approvals and blocked agents, in the tab where it was opened | unchanged: no toggle names `agents`, so no toggle lights from it, splits it, or closes it (`toggleAction` closes only `files`, `changes` or a person's browser; T4 sweep), and both files are not in this diff | unchanged: it is a pane, not part of the sidebar |

CAM-2380 changes only the spaces-list row above (its plan § The tree): the agents list becomes its tree with the Needs you chip kept; the `astrolabe-needs-you` block, the status row, the Dock badge, the pane header chip and the Needs you pane stay as they are in both PRs.

No surface that can act on an approval moves; the tab row never drew an approve control and the clone draws none. T4's allowlist pins that the clone imports nothing from `herdr-native`, cannot hide the approval blocks or the status row, and cannot write `astrolabe.state`.

## Done when → change → check

| # | Done when | Change | Check |
|-: | --- | --- | --- |
| 1 | A toggle opens or closes that pane in the current tab | T2 `toggleAction` + the strip's one dispatch | T4 bun: each toggle's action for open, closed, lone-pane and no-tab states; T6 dev build: click each, see the pane open and close |
| 2 | Files opens upstream's file tree as a pane, not a right-edge panel | T2 Files → `pane.split {mod: "files"}`; T3 drops `panel` | T4 bun: Files' action is `pane.split` with `mod: "files"` and the target's folder; T5 frame test: no `panel` node |
| 3 | The right-edge `panel` (Files, Changes) leaves the layout, once Files and Diff open as panes | T3 | T5 frame test: `ids("sheet")` = `["work-main"]`, `panel` and `panel-body` absent |
| 4 | An open pane's toggle is a lit chip, not an underline | T2 lit style | T4 render test: the chip with id `toggle-files` has the `selected` background and no bottom border when lit, neither when unlit |
| 5 | The cost chip shows pace and spend and opens the Cost pane; a placeholder until CAM-2386 | Ruled at the gate: hidden until CAM-2386 (Q2). T2 keeps an empty `cost-slot` place | T4 render test `astrolabe_tabs_hold_an_empty_place_for_the_cost_chip`: the `cost-slot` element has no children, and no `cost-chip`, "Cost", `%` or `$` is drawn; it fails if a chip is drawn |
| 6 | Tabs show the group's color squares, its name, and a still dot only while it holds a blocked agent; no +, ×, done dot | T2 tab cut and `marks.js` (Q3) | T4 render tests: a `blocked` tab holding two agents shows `tab-sq-*` ids twice, the name and `tab-blocked-tab1`, no `tab-new`, no `close-` id; a background blocked tab is marked in the blocked color, a done or working tab is not |
| 7 | A toggle whose pane is not built is hidden, not dead | T2 table holds only built toggles | T4 render test: no `toggle-doc`, `toggle-queue`, `toggle-factory`; bun: the table's keys are `web`, `diff`, `files` |
| 8 | No Music toggle | T2 table | T4 bun: the same key assertion |

## Files this change edits

- `defaults/mods/astrolabe-tabs/mod.json` (new)
- `defaults/mods/astrolabe-tabs/main.js` (new, clone of `sheet-tabs/main.js`)
- `defaults/mods/astrolabe-tabs/sidebar.js` (new, byte copy of `sheet-tabs/sidebar.js`)
- `defaults/mods/astrolabe-tabs/toggles.js` (new, fork-only)
- `defaults/mods/astrolabe-tabs/marks.js` (new, fork-only)
- `defaults/mods/files/main.js` and `defaults/mods/changes/main.js`: one `FORK(astrolabe-tabs)` seam each in `location()` (Q6)
- `scripts/files.test.ts` and `scripts/changes.test.ts`: only if the seam needs `props` in their injected globals (upstream tests; then marked seams too)
- `defaults/layouts/astrolabe.json` (the three JSON paths above)
- `scripts/fork-mods.test.ts` (pins below, `CLONED_FROM`, the copy check, toggles and marks tests, the allowlist test, the palette-entry pin)
- `src/mods/render_tests/fork_tab_row.rs` (new render tests)
- `src/mods/render_tests.rs` (one marked `mod fork_tab_row;` line, the pattern at lines 2-11)
- `docs/fork/CHANGES.md` (the ledger entry below)
- This plan (status, `## Deviations`, `## Learnings`)

Untouched on purpose: `defaults/mods/sheet-tabs/**`, `defaults/layouts/main.json`, `defaults/frame/welcome/main.js`, `defaults/mods/new-menu/**`, `defaults/AGENTS.md` (no new command).

## Pinned tests this change touches

- `scripts/fork-mods.test.ts` "astrolabe layout JSON defines spaces, its agents list, its needs-you queue, main, panel, and astrolabe-status" (line 1533): `files` and `changes` move from `toContain` to `not.toContain`, and the title drops "panel". Its sidebar assertions stay.
- `scripts/fork-mods.test.ts` "astrolabe layout names astrolabe-agents, astrolabe-needs-you and astrolabe-menu, and no upstream copy of them" (line 1563): adds `astrolabe-tabs` to the contains and `sheet-tabs` to the not-contain list.
- `scripts/fork-mods.test.ts` "astrolabe layout sits on the one-row frame" (line 1581): `ids("sheet")` (1593) → `["work-main"]`; `content("tabs")` (1611) → `{ mod: "astrolabe-tabs" }`; the panel assertions (1632-1633) become `find(doc, "panel")` and `find(doc, "panel-body")` null; its header comment drops `panel` and `panel-body`.
- `src/mods/render_tests/fork_needs_you.rs` `the_welcome_offers_the_needs_you_panel_only_in_layouts_that_have_it`: unchanged and still true (its card filter only drops `needs-you`).
- `src/mods/render_tests/fork_needs_you.rs` `the_tab_bar_offers_the_needs_you_panel_only_where_the_layout_has_it` and `scripts/fork/sheet-tabs-panel.test.ts`: unchanged (they draw upstream's `sheet-tabs` on the main layout).
- `src/mods/render_tests/fork_needs_you.rs` `the_astrolabe_plus_menu_offers_no_worktree` (line 188): unchanged and still green, but it now pins a menu the astrolabe layout no longer opens; kept, since the main layout's + still opens it and the worktree rule still holds there.
- `src/mods/render_tests.rs:635` `shipped_initial_descriptions` walks every shipped mod; T4 confirms the clone passes it (the clone drops `savePanel`, the only `checking()` reader).
- No test is deleted and no security assertion changes: the `astrolabe-ctl`, `operator.sock`, approve and deny scans in `scripts/fork-mods.test.ts` (around line 2144) walk every mod, so they cover the new folder; T4 adds an allowlist test.

## Ledger entry (`docs/fork/CHANGES.md`, after § Astrolabe layout's CAM-2354 paragraph)

Written at build: `docs/fork/CHANGES.md` § Astrolabe layout, the "Added 2026-12-06 (Linear CAM-2381)" entry. It differs from the planned text where the gate ruled: the cost chip is hidden (an empty place), the Q7 start route is corrected, a lone pane's toggle is dimmed, and the welcome cards and caption buttons are recorded.

## Loop

Loop: none. A toggle creates a pane, and the same toggle, the pane menu, Cmd-Shift-W or closing the tab closes it; nothing creates a queue item, claim, label or stored record (the clone keeps no `panels` store). The relay approval card in the sidebar block, the one closer this layout hosts, does not move.

## Workarounds

5 workarounds, 4 on platforms the operator owns. Highest: the clone, Kept maintainability 2×2 = **4**, mitigated by Task 4 (the `CLONED_FROM` alarm and the `sidebar.js` copy check); the operator confirms at the gate. Approval files no issues.

| Workaround | Limit, checked by | Owner | Kept | Fixed | Route |
|---|---|---|---|---|---|
| A whole clone of `sheet-tabs` instead of seams | a mod cannot import another mod's code, and the cuts touch most of `render()` (the brief's ruling) | upstream | maintainability 2×2 = **4**: upstream fixes need a hand port | n/a | kept, by the ruling; mitigated by Task 4 |
| Diff opens the shipped `changes` view, not the Diff and PR pane | that pane is not built (CAM-2390) | owned | correctness 1×2 = 2 | CAM-2390 swaps the toggle's mod | kept until CAM-2390 (Q1) |
| The cost chip is hidden (an empty place) | no cost feed exists (CAM-2386) | owned | 1×1 = 1 | CAM-2386 adds the chip in `cost-slot` | kept (Q2, ruled hide) |
| Files and Diff panes pinned to the folder they were opened for, via `props` and a seam in each mod | a focused mod pane has `cwd: null` and the new pane takes focus (`src/window.rs:2219`, `src/model.rs:346`) | owned (seams in upstream files) | maintainability 1×2 = 2: two marked seam lines to carry through syncs | a mod-pane `cwd` in the host, an upstream change | kept (Q6) |
| Web shows on any macOS build, read from `window().platform` | no mod-readable sign of the browser engine: `browsers()` and `commands()` are the same with or without it (`src/mods.rs:1538`, `src/commands.rs:56`); every fork macOS build carries `browser-webkit` (`.github/workflows/fork-mac-build.yml`, `scripts/fork/daily-update`), a hand-made default-feature build does not (`src/browser/off.rs:33`) | owned | correctness 1×1 = 1: a dead Web toggle on a build nobody ships | a capability flag the mods can read | kept |

## Alternatives declined

- **Seams in upstream `sheet-tabs`** — the cuts (tab marks, +, ×, panel logic) touch most of its render path; a seam per cut would be the largest seam set in the fork and would change the main layout's row unless each seam also checked the layout.
- **A new tab-row mod written from scratch** — loses upstream's tested tab drag, rename, swipe, sheet joining and sidebar sync for no gain over a clone.
- **Toggles as layout blocks** — a block cannot read `panes()` per tab or run commands on click without a mod anyway.
- **Keep `panel` and turn the toggles into panel buttons** — the design asks for panes in the tab (decision #9), and `panel` is not per tab.
- **Files and Diff follow focus but remember the last terminal's folder** — a freshly split pane has focus from its first frame and has seen no terminal, so there is nothing to remember (red-team finding).
- **Rows for Doc, Queue and Factory with a `built: false` flag** — scaffolding with a test guarding it; each pane's issue adds its row.
- **A cost number from the agents' status lines now** — that is CAM-2386's design, and a half-feed would claim numbers the chip cannot stand behind.

## Panel

Panel: plan-reviewer, red-team-reviewer, security-posture-reviewer (Opus), cameron-review ran — 38 findings, 36 folded in, 2 declined (see Panel review — findings declined)

Main corrections folded in: a toggle never closes a tab's last pane (`pane.close` escalates to `tab.close`, then `space.close`); Q6 decided now, because the split itself focuses the new pane, so Files and Diff take the target's folder in `props`; Web lights from and closes only person-profile, full-chrome browsers, so the relay session page is never closed by it; the allowlist test rebuilt per file and per argument (one dynamic `run` call site, `browser.open` keys and values, `layout.*` ids, `setShared` keys, no `profile` or `chrome`), with staged breaks for each; an Opus security review of the control's files (T7), since the `browser.open` gate has no approval on record; the approvals table gains the relay session page and a sidebar-hidden column, and names the per-tab locator the dot carried; Q7 records what the + reached; fallback A becomes a stop; the color table gets its own file; unbuilt toggles have no rows; the cargo baseline and warning count filled; cites corrected.

## Panel review — findings declined

- **Hide the cost chip until CAM-2386 (cameron-review)** — not declined outright: handed up as Q2, with both rules stated; the recommendation stays "show it as a readout" because decision #18 is specific to the chip.
- **Replace the operator's installed layout copy as part of T6 (cameron-review)** — the brief forbids touching the running app's home; the report hands the operator the step (`~/.config/herdr-app/layouts/astrolabe.json` is an older copy and still names `spaces`).

## Global constraints

- `defaults/mods/sheet-tabs/**`, `defaults/layouts/main.json`, `defaults/frame/welcome/main.js` and `defaults/mods/new-menu/**` keep their text.
- Imports, per file: `astrolabe-tabs/main.js` takes from `herdr` only what `sheet-tabs/main.js` imports today plus `browsers`; `sidebar.js` keeps `layout, layoutOptions, run, setShared, shared, window`; `toggles.js` and `marks.js` import nothing from `herdr`. None imports `herdr-native`, `exec`, `hc`, `setBadge` or `writeTextFile`.
- `run` call sites: string literals or ternaries of literals, plus exactly one dynamic site, the toggle dispatch, whose commands come only from `toggleAction`: `pane.split`, `pane.close`, `browser.open`, `browser.close`. Literal commands are only `tab.select`, `tab.move`, `tab.rename`, `tab.prev`, `tab.next`, `layout.show`, `layout.hide`, `layout.resize` and `window.minimize`, `window.maximize`, `window.close`. `layout.*` ids are only `sidebar` and `sheet-left-margin`; `layout.select` and `panel-body` never appear. `openOverlay` names only `menu`.
- `browser.open` from the clone has exactly the keys `url`, `place`, `pane`, with `url` `"about:blank"`; no `profile:` or `chrome:` key appears in `astrolabe-tabs/*.js` (`toggles.js` reads a browser's `profile` and `chrome` to filter, so the words themselves appear; see Deviations).
- `setShared` keys are only `sidebarWidthKey()`; no `astrolabe.` string appears in `astrolabe-tabs/*.js`.
- Layout edits stay inside the three JSON paths above.
- Rust builds and runs use an isolated home (`FRESH=1 scripts/browser-dev-run --background --webkit`); never stop or restart the running app or `herdr-core`.
- Staged-break copies go to the session scratchpad; restore with `cp`, never destructive git.
- Design rules: no key approves; the app never makes, tracks or removes a worktree; "pane", never "tile"; motion uses opacity, size and position only (the toggles have none).

## Live-state claims

| # | Claim the plan relies on | Probe (one read-only command) | Step that acts on it | At planning | At the acting step |
| -: | ---- | ---- | ---- | ---- | ---- |
| 1 | Only the astrolabe layout's `tabs` block changes; main names `sheet-tabs` | `git grep -n '"sheet-tabs"' -- defaults/layouts` | T3 | holds (`astrolabe.json:279`, `main.json:310`) | |
| 2 | The astrolabe `panel-body` has no `needs-you` child | `git grep -n '"needs-you"' -- defaults/layouts/astrolabe.json` (the sidebar block, line 239, only) | approvals table | holds | |
| 3 | `pane.split` accepts any mod name and focuses the new pane | `sed -n 3546,3557p src/window.rs`; `sed -n 337,347p src/model.rs` | T2, Q6 | holds | |
| 4 | `panes()` carries `mod`, `browser`, `tab`; `browsers()` carries `profile`, `chrome` | `sed -n 236,300p defaults/herdr.d.ts` | T2 | holds | |
| 5 | No palette entry or hotkey opens Files, the changes view or a blank browser | `git grep -n -i -e files -e changes -e browser -- defaults/keys*.json defaults/mods/*/mod.json` (only browser zoom keys and an agent URL command) | toggle table | holds | |
| 6 | A focused mod pane reports `cwd: null` | `sed -n 2218,2222p src/window.rs` | Q6 | holds | |
| 7 | Files and Diff panes show the space's folder on their first frame without `props.folder` | T1's spike on the dev build | Q6, T2 | predicted from claims 3 and 6 | |
| 8 | `sheet-tabs/main.js` sha256 is `c4c2f9932a8237dab321c437243e2114d2dd73857bf75f15613625821c4378f4` | `shasum -a 256 defaults/mods/sheet-tabs/main.js` | T2 `CLONED_FROM` | holds | |
| 9 | Option `set` entries for a missing id are skipped | `sed -n 282,287p src/layout/option_sets.rs` | T3 | holds | |
| 10 | `pane.close` on a tab's last pane closes the tab, and a space's last tab closes the space | `grep -n -A16 '"pane.close" =>' src/window.rs`; `sed -n 3480,3490p src/window.rs` | T2 lone-pane rule | holds | |
| 11 | The + is the only opener of `new-menu` | `git grep -n 'new-menu' -- defaults` | Q7 | holds | |
| 12 | Free disk over 40 GB | `df -h /` | T1, T6 | 278 GiB | |

## Verification

Commands, with what they give at `2ab216d` before the change:

| Command | Before (`2ab216d`) | After (expected) |
|---|---|---|
| `bun test scripts/fork-mods.test.ts` | 141 pass, 0 fail | 141 + T4's new tests |
| `bun run test:scripts` | 248 pass, 0 fail (13 files) | 248 pass (plus any seam case T4 adds to `files.test.ts` or `changes.test.ts`) |
| `bun test scripts/fork/` | 217 pass, 0 fail (9 files) | 217 pass |
| `cargo test --locked --no-fail-fast -p herdr-app -p herdr-shell --features browser-webkit` | herdr-app: 1032 passed, 0 failed, 2 ignored (unit), its integration targets green; herdr-shell: 737 passed, 6 failed at the base, not this change (five `dependencies` tests stop at `git tag v1` with "fatal: no tag message?", from this machine's git config, and `a_readonly_script_editor_remains_selectable`); 8 `warning` lines, 3 of them from `herdr-app` | herdr-app 1032 + T4's render tests; herdr-shell the same 6; `herdr-app` warnings not above 3 |
| `scripts/fork/seams upstream/master` | 1378 added / 130 removed in 46 upstream files, 159 fork-only files, 248 markers | about +4 lines in 2 more upstream files (the `files` and `changes` seams), 165 fork-only files, markers + 3 |

Staged breaks (each alone, run the named suite, restore with `cp` from the scratchpad, confirm green):

- (a) layout `tabs` back to `sheet-tabs` → the frame test fails.
- (b) a `doc` row added to the toggle table → the key test and the hidden-toggle render test fail.
- (c) the lit style swapped for a `border_b` → the lit-chip test fails.
- (d) a `cost-chip` child reading `"Cost 0%"` put in `cost-slot` → the cost-place test fails.
- (e) the status-dot line put back in the tab → the tab test fails.
- (f) `exec` added to the clone's `herdr` import → the allowlist test fails.
- (g) Files' command in the toggle table changed to `app.quit` → the `toggleAction` output test fails.
- (h) one byte changed in `astrolabe-tabs/sidebar.js` → the copy check fails.
- (i) `profile: "agent"` added to the Web action → the `browser.open` argument test and the string scan fail.
- (j) `run("layout.hide", { id: "needs-you" })` added to `main.js` → the layout-id test fails.
- (k) `setShared("astrolabe.state", {})` added to `main.js` → the `setShared` key test fails.
- (l) `const c = "app.quit"; run(c)` added to `main.js` → the one-dynamic-site test fails.
- (m) the lone-pane guard removed → the `toggleAction` lone-pane case fails.
- (n) the person-profile filter removed from `litToggles` → the agent-profile case fails.
- (o) `astrolabe-needs-you.open` removed from `astrolabe-needs-you/mod.json` → the palette-entry pin fails.

## Orchestrator

**Driver:** opus. The work is mostly a mod clone and tests, but it moves where approval signals show and sits on the security list.

**Estimate:** about 5 hours of build after the plan gate: T1 spike 30 minutes, T2 clone 90, T3-T5 tests 90, T6 screen check 30, T7 review 30, T8 docs 20.

## Tasks

### T1 — Spike on the dev build (no commit)

`FRESH=1 scripts/browser-dev-run --background --webkit`, record the scratch root. In a tab with a terminal in a non-space folder, run `pane.split {direction: "right", mod: "files", props: {bare: true}}` and the same for `changes` through that root's CLI. Note what folder each shows (claim 7), how the `sheet-pane` header and the `bare` header stack, and whether `changes` works as a pane at all (Q1: if not, stop and report). Shot with the root's `herdr-app shot`; quit with `app.quit` through that root's CLI.

### T2 — The clone, the seams

Copy `sheet-tabs/main.js` and `sidebar.js` to `astrolabe-tabs/`, add `mod.json`, `toggles.js` and `marks.js`, then make the cuts and additions in § Design and § Toggle behavior. Add the `props.folder` seam to `files` and `changes` `location()`, marked `FORK(astrolabe-tabs)`.

### T3 — The layout

The three JSON path edits.

### T4 — Tests

- bun (`scripts/fork-mods.test.ts`): `CLONED_FROM["astrolabe-tabs/main.js"]` with its note; the `sidebar.js` copy check; `toggles.js`: table keys, `shownToggles` per platform, `litToggles` (person vs agent browser), `toggleAction` for open, close, lone pane, no shown tab, a focused layout block, and that every command it can return is one of the four; `marks.js` colors per program key; the allowlist (§ Global constraints, each rule its own assertion); the `astrolabe-needs-you.open` palette entry.
- bun (`files.test.ts`, `changes.test.ts`): a case that `props.folder` wins over the focused pane, if the suites can reach `props`.
- Rust (`src/mods/render_tests/fork_tab_row.rs`, on the astrolabe layout, each case naming its fixture platform; Web cases set `platform: "macos"`): a tab with two agents and `blocked` status; the toggles shown, with one lit; a lone lit pane drawn as not closable; the empty cost place; the strip absent with no tab. Assertions match ids (`tab-sq-*`, `toggle-*`, `cost-slot`, `cost-chip`, `tab-new`, `close-*`), not bare digits.

### T5 — Pinned layout tests

The three edits in § Pinned tests.

### T6 — Checks and the screen check

Every command in § Verification and the staged breaks. Dev build with `FRESH=1`: shots of the row with no pane open, with Files and Web open (lit), narrow (labels give way), and a relay-style agent-profile browser pane open (Web unlit); quit it.

### T7 — Security review of the control (before the PR leaves draft)

An Opus security review, handed the files directly, of the files that make up the control, not only the diff: `defaults/mods/astrolabe-tabs/*.js`, `defaults/layouts/astrolabe.json`, `src/window/fork_browser.rs` (`open_browser`, `validate_open_chrome`, lines 670-770), `src/browser/block.rs:100-135`, `defaults/mods/astrolabe-needs-you/main.js:270-310`, `defaults/mods/astrolabe-status/main.js`, `defaults/mods/sheet-pane/main.js:89`, and the T4 allowlist test. Findings fixed or reported; the orchestrator's own diff review still runs before merge.

### T8 — Ledger and docs

The `CHANGES.md` entry with the measured footprint; this plan's status, `## Deviations`, `## Learnings`.

## Deviations

- **Gate rulings (orchestrator, 2026-12-06).** Q1 B; Q2 **hide** the cost chip (deviates from the issue's "a placeholder is fine": one rule for everything unbuilt), with an empty `cost-slot` place so CAM-2386 adds only the chip; Q3, Q4, Q5, Q6 as recommended; Q7 accepted with the premise rechecked (CAM-2384 adds hand-off, move and arrange rows, not starts). Done-when 5, the T4 cost test, break (d), the sketch and the ledger follow the hide ruling.
- **Plan-gate corrections folded in.** Three more approval places added to the before-and-after table, each verified in code and untouched by this diff (agents list chip and section, the spaces list's per-space mark, the Needs you pane), with what CAM-2380 changes; a lone pane's toggle drawn as not closable (dimmed, no click, says why) and tested; `space_marks` named among the kept options; the caption buttons recorded as the accepted exception; the welcome page 3 cards left as they are, with the reason.
- **Close takes one pane per click** (the focused one of that kind, else the last), not every pane of that kind: `toggleAction` returns one command. The toggle stays lit while another remains. `toggleAction` reads the focused pane from `panes()`' `focused` flag instead of a `focused()` argument.
- **The `profile` and `chrome` word ban narrowed to object keys.** `toggles.js` must read a browser's `profile` and `chrome` to light and close only a person's full-chrome browser, so the allowlist test forbids a `profile:` or `chrome:` key (what would pass one to `browser.open`) instead of the words; break (i) still goes red. The command-string scan also allows `sidebar.width` in `sidebar.js` (the old shared width it reads).
- **Icons.** Web uses `mods/workspace-chrome/monitor.svg`: no globe icon ships.
- **Seam test.** `scripts/files.test.ts` needed no change; `scripts/changes.test.ts` (upstream's) gains a `props` stand-in, marked, because its harness strips imports and the seam reads `props()`. The seam's own test lives in `scripts/fork-mods.test.ts` (loads each mod's `location()` with stand-ins).
- **Polish fixes.** A Files or Diff toggle pins the folder of the tab's terminal (the focused one, else the first), not the split target's: the first toggle's new pane takes focus and a mod pane has no folder, so a second toggle used to fall back to the space's folder. An unknown terminal folder (`""`) falls back to the space's. The seam's `props()` check moved to the top of `location()` so a pinned pane does not read `focused()` or `panes()`. A lit toggle's accessibility label says "open"; the lone-pane tip points at the tab's right-click menu (this row has no close button); the toggles lost their uncounted 2 px gap. Tests now also pin that every close names a pane of the toggle's own kind, and that only `sidebar.js` may write a shared key spelled `key`. The welcome page 3 cards stay as recorded above.
- **Fix round 1 (review at `4bd220d`).** Ruling: nothing showing a pending approval leaves, so a tab holding a blocked agent keeps a still dot in the blocked color (`tab-blocked-<tab>`, never squeezed out); the done dot stays dropped, since done asks nothing. The four toggle commands may now be written only in `toggles.js` (a bare `pane.close` in `main.js` takes the focused pane, maybe an agent's terminal), and a scene test runs `render()` with recording stand-ins, fires every handler the row wires in three scenes (all off, all on beside an agent's terminal and browser, a lone pane) and checks what `run()` received. A command the host refuses posts an error toast; a failure after it accepts shows nothing. One lone-pane rule (`lonePane`) for the dimming and the guard. The CHANGES entry no longer says CAM-2380 shares `marks.js` (its branch has no such file; planned), and says what an installed layout does on upgrade. Left as a known limit, in the ledger: in a tab with two terminals, a second toggle pins the focused (else first) terminal's folder, which may differ from the first toggle's. This round's polish: a pinned Files pane's location key drops the active space, so a space switch no longer reloads it; the `props` stand-in line in `scripts/changes.test.ts` carries its own marker; the allowlist rejects `run` bound to another name, and a second scene covers a hidden sidebar, Windows, Linux at a narrow width and a double click. Left for a follow-up: in a window too narrow for icon chips the toggles leave the row, and with the panel gone nothing else opens Files or Diff on astrolabe (a palette row per toggle would cover it); the welcome page 3 cards (above).
- **Cargo builds use a per-worktree build folder** (`CARGO_BUILD_BUILD_DIR=$PWD/target/build`): this machine's shared `build-dir` let a sibling worktree's binaries run as fresh (orchestrator's warning).

## Learnings

None yet.
