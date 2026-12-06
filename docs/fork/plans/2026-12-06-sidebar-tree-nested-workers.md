---
status: in-progress
next: "the operator's UX review, then polish and the orchestrator's review at head"
branch: cam-2577-fixherdr-app-sidebar-tree-shows-worker-sessions-nested
pr: "#181"
updated: 2026-12-06
approved_session_id: — (no plan gate: the orchestrator's ruling for this regression fix)
date: 2026-12-06
session_id: 67e01757-4db7-4b50-911f-5a550be6676a
model: claude-opus-5-5
harness: claude-code
machine: cf6e768835c7
---

# Worker sessions nest under their parent again (CAM-2577)

## Context

The one-tree sidebar (#177, merge `59f4fd2`) folds every agent with a `parent` into its parent's helper count unless the count is unfolded or the helper is blocked (`defaults/mods/astrolabe-agents/main.js:274`), and drops every sub-agent from its own tab's group (`main.js:253-254`). A worker started in its own tab therefore hides behind `7 ›`, and its tab, now with no members, draws a bare name row (`tree.js:69-75`, "the group row alone for a tab with none"). Source: Linear CAM-2577 (private; cited by id only).

## What "has its own pane" means, from the host's data

`agents()` lists only terminals shown in a pane: the host builds it by walking each tab's panes (`src/window.rs:2176-2205`), so every entry has `pane` and `tab`. `terminals()` carries `parent`. A sub-agent is "with its own pane" exactly when its address is in `agents()`; main.js already reads it that way (`kidStatus`, `main.js:85-92`, "A kept sub-agent (one with a pane) is in agents() too"). A helper with no pane (parked, or never placed) is not in `agents()`. The data tells them apart; no host change.

## What already does part of this

- `main.js:170-179` `tree()` walks live sub-agents from `terminals()`'s `parent`; `kidStatus` already gives a paned helper its own status; `subRow` (`main.js:181-205`) already focuses a paned helper's pane on click (`pane.focus`) and draws its Needs you chip with that pane.
- `main.js:274` already keeps a blocked helper's row in every state; the count already folds the rest.
- The rail already gives a paned helper its own numbered row (`main.js:252`).
- Nothing in forgectl or upstream: upstream's `agents` mod nests sub-agents the same way (it is where `tree`/`subRow` came from) and has no tab groups.

## Design

1. `main.js`: a paned helper draws under its parent with no click (`helpers()` takes blocked helpers and paned ones); the count holds only pane-less, unblocked helpers, and the chevron still unfolds them.
2. A paned helper nests only when it shares its parent's project and is not pinned. A pinned one stays at the top of its own tab (what pinning promises), and one in another project stays in its own tab, so a fold elsewhere never hides a working agent in the open project.
3. `tree.js`: `buildTree` takes `away`, the tab ids whose agents all draw under a parent elsewhere; `projectRows` draws no group row for a tab with no members that is in `away`. A tab that is simply empty keeps its row (pinned by the existing `grp-tE` assertion).

## Done when → change → check

| # | Done when | Change | Check (`scripts/fork-mods.test.ts`) |
|-:|---|---|---|
| 1 | A helper with its own pane draws under its parent, no click | design 1, 2 | new scene test: `sub-w1`, `sub-w2` follow `ag-d1` |
| 2 | Only pane-less helpers fold into the count; the chevron unfolds them | design 1 | the same test: `fold-d1` reads `1` (h2 only); firing its click shows `sub-h2` |
| 3 | A tab whose agents all draw elsewhere draws no name row | design 3 | the same test: no `grp-tW1`/`grp-tW2`, `grp-tE` stays; a `tree.js` unit test on `away` |
| 4 | A blocked helper keeps its row in every state | unchanged | existing `sub-h1`/`sub-h3` assertions; the new test adds a blocked worker in another project kept in its folded project |

Staged break per line (scratch copy, restored with `cp`): (1) `helpers()` back to blocked-only; (2) `helpers()` returns every sub-agent; (3) `projectRows` ignores `away`; (4) `helpers()` drops blocked ones. Each must turn a named test red.

## Files

`defaults/mods/astrolabe-agents/main.js`, `defaults/mods/astrolabe-agents/tree.js`, `scripts/fork-mods.test.ts`, `docs/fork/CHANGES.md`, this plan. No Rust: `src/mods/render_tests/fork_sidebar_tree.rs` pins only pane-less helpers (`fold-d1`, no `sub-h2`), which this keeps; it is rerun, not edited. No pinned test is changed or deleted; the click-allowlist and import tests from #177 are untouched, and no command, import or click handler is added.

## Loop

Loop: none — no queue, flag, claim or lease.

## Workarounds

Workarounds: none.

## CHANGES line (§ Astrolabe layout)

> - A sub-agent with its own pane draws under its parent again, with no click, when both are in one project and it is not pinned; only pane-less helpers fold into the count, and a tab whose agents all draw under a parent elsewhere draws no name row (Linear CAM-2577, 2026-12). A blocked helper keeps its row as before.

## Pending relay approvals

This change moves nothing that shows an approval. A blocked paned worker's Needs you chip draws on its row under the parent, before and after; only its bare tab-name row goes. A relay ask is not on any tree row before or after (CAM-2541); it shows where it did.

## Questions handed up

- **Q1. The keyboard walk.** The tree's order leaves nested sub-agents out on the wide sidebar, so the host appends them at the end (`src/mods.rs` `agent_order`): `agent.next` reaches them last, not right after their parent. Recommendation: leave it in this fix; a follow-up can put each nested worker after its parent.
- **Q2. Screen check.** It needs two agent terminals with a `parent` in a scratch home; the build brief forbids starting agents through `hc`/herdr. Recommendation: skip, rely on the scene test that drives the real `main.js`; the operator's next build is the live check.

## Panel

Panel: not run — orchestrator's ruling (regression fix, fast pass).

## Build results

| Command | Before (`59f4fd2`) | After (merged with `origin/master` at `48d4b1a`) |
|---|---|---|
| `bun test scripts/fork-mods.test.ts` | 149 pass | 152 pass at `9efe501`; with `scripts/changes.test.ts` on the merge, 177 pass |
| `bun test` | — | 603 pass, 1 fail, 1 error at `fa9c289` (`scripts/api-lock.ts` cannot find `typescript`; no `bun install` here) |
| `cargo test --locked fork_sidebar_tree` | not run (submodule missing) | 3 pass, before and after the merge |

Staged breaks, each restored with `cp` and the suite green after: (1) paneled helpers not drawn → 1 red; (2) the count unfolds everything → 2 red; (3) `away` ignored → 3 red; (4) the blocked helper dropped → 5 red; (5) a tab named after the program still wins → 1 red; (6) "alone" counted after nesting → 1 red.

## Deviations

- **Two label fixes added after the operator's live look.** In the live sidebar a second session left in a worker's tab read the worker's tab name (it looked like a duplicate), and a session titled `chief-of-staff` read "Claude Code" (its tab's name, which is the program's). `paneLabel` now ignores a tab name equal to the program's, and "alone in its tab" counts nested workers too. Tests and breaks (5), (6).
- **Screen check not run** (Q2). The operator looked at the live app instead: the fixed files were copied into `~/.config/herdr-app/mods/astrolabe-agents/` at the operator's ask; the app reloads a mod without a restart. Its frame: `.claude/runs/astrolabe-design/reports/shots/cam-2577/live-now.png` in the cadence-ecosystem checkout.
- **Fix round 1 (reviews at `d4fec23`: pr 0/1/4, security 0/1/0).** Added the missing test (a blocked worker with a pane under an unblocked parent in a folded project) with staged break (7) `blockedKids` skipping paned workers → 1 red; a parent-loop guard (`tree.js` `looped`, a looped terminal draws as a top-level row) with break (8) guard removed → stack overflow, 1 red; a folded project's kept parent draws only its blocked workers, break (9) → 1 red. `bun test scripts/fork-mods.test.ts`: 168 pass. Q1 corrected: the keyboard walk does not skip nested workers; the host appends them last (`src/mods.rs` `agent_order`).
- **Left as is (review nits):** a tab a person named exactly like the program (say "Claude Code") reads as unnamed and the row shows the session's title; the host does not mark a person-set name, and the session title says more. In a chain A(project 1) → B(project 2) → C(project 1), C nests under A with its tree lines through B, which draws in project 2; `under()` compares each descendant with the root agent only. No case seen live; a test can fix the intended shape if one appears.
- **Out of scope, handed up:** the Needs you card at the sidebar's foot (the operator dislikes it) and two spaces both named "Projects" (space data: one on `/Users/cameron`, one on `~/Projects`).
