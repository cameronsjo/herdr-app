---
status: in-progress
next: "T5 checks, T6 docs, polish -> Opus security review of the diff (orchestrator) -> merge by the operator"
branch: cam-2393-featherdr-app-new-pane-header-browser-bar-move
pr: cameronsjo/herdr-app#135
updated: 2026-12-04
approved_session_id: plan gate passed at 8b4c8f3 (orchestrator, 2026-12-04)
date: 2026-12-04
session_id: 5bf404e8-2b3f-41e5-bffa-683644b3e59a
model: claude-opus-5-5
harness: claude-code
machine: cf6e768835c7
---

# Astrolabe pane header: the one-row frame's look, keeping the browser bar and move button (CAM-2393, narrowed)

## Context

Since CAM-2354 (`be61bec`, PR #134) the astrolabe layout sits on upstream 0.1.19's one-row frame, but its pane header is still the fork's old `pane` mod at 32 px (that plan's D1, ruled A). Stock `sheet-pane` draws the frame's header (program mark, name, `folder · branch`, the Zoomed chip, the program's background color) but has neither of the two features the fork added to `pane`: the browser bar on a browser pane and the move button on a terminal pane.

This change gives the astrolabe layout a header with `sheet-pane`'s look that keeps both. Sources: Linear CAM-2393 and the operator's ruling of 2026-12-04, relayed by the orchestrator; decisions doc numbers 4, 30 and 33, screen 1 of the screens canvas. Those sources are private; this plan cites them by number only.

Base: `origin/master` at `be61bec`; `upstream/master` at `5878172`.

### Scope, narrowed by the operator's ruling (2026-12-04)

The issue also asks for a network pill per agent pane, a Needs you chip for a relay ask, and the removal of the 28 px `astrolabe-status` row. Those three wait on a relay change and are **not in this PR**:

- The relay publishes no network posture at all, per session or per space (live-state claims 1 and 2).
- herdr-app has no join between a pane and a relay session (claim 3).

The operator ruled "relay first, header swap meanwhile" (relayed by the orchestrator, 2026-12-04): the relay change (per-session posture, allow list and a pane handle in the relay's state) is its own issue on another lane, and CAM-2393's pill, relay-ask chip and status-row removal follow it. Here the status row and the sidebar's needs-you block stay exactly as they are, and the header's Needs you chip stays what `sheet-pane` shows today (an agent reporting `blocked`).

## Goal

The astrolabe layout's pane header is stock `sheet-pane` with the browser bar on a browser pane and the move button on a hovered terminal pane, reached through a fork-only helper file and a handful of marked seams, with the `pane` mod returned to upstream's text.

## Prior art: what already does part of this

- `defaults/mods/sheet-pane/main.js` (upstream, 94 lines, identical to `upstream/master`): the whole look (icon, name with the `t\d+` title filter, Zoomed chip, `folder · branch`, status marks, hover split/zoom/close, `program_background` ink).
- `defaults/mods/pane/main.js` and `defaults/mods/pane/browser.js`: the browser bar (198-line fork-only file) and the move button, today 8 `FORK(` markers and 42 added / 13 removed lines in an upstream file (`scripts/fork/seams upstream/master`). This change moves them.
- `defaults/mods/sheet-tabs/main.js:5-6` and `sheet-tabs/fork-needs-you.js`: the fork's thin-seam pattern for a `sheet-*` mod (a fork-only helper file, a marked import, a few marked call lines). D1 B reuses it.
- `scripts/fork-mods.test.ts` `CLONED_FROM` (line 866): the drift-hash pattern D1 A would need.
- `src/mods/render_tests.rs` `Staged::wrapper` (lines 121-128): draws a shipped mod with setup code run after its `init` (`this.hovered = true`), so a render test can see hover-only controls. `src/mods/render_tests/fork_agents.rs` is the pattern for a fork-only render test module.

## Decision D1: where the browser bar and move button live (recommend: B, thin seams in `sheet-pane`)

The record points two ways. CAM-2354's plan (`2026-12-04-astrolabe-one-row-frame.md`, D1 ruling and `next:`) and `docs/fork/CHANGES.md:286` say the follow-up "moves the browser bar and move button onto `sheet-pane`". That plan also notes decision 33 ruled out a clone for the sidebar ends and left open whether it reaches the header. This session's brief and the issue's notes start from a clone. A mod cannot import another mod's code (`scripts/fork-mods.test.ts:863`), so the bar's 198 lines must sit inside the mod that draws it; icons are asset paths any mod may load (`sheet-pane/main.js` already loads `mods/pane/*.svg`).

- **A. Clone `defaults/mods/astrolabe-pane/`** (`sheet-pane/main.js` plus the two features, a byte copy of `pane/browser.js`, a `CLONED_FROM` hash). No conflict surface. Costs:
  - The drift alarm is not a merge gate. `fork-mods.test.ts` runs only in `.github/workflows/fork-mods.yml`, which is not among `master`'s required checks (`test`, `browser-webkit`, `sync-paths`), and the weekly sync auto-merges on required checks (`docs/fork/weekly-sync.md`). An upstream fix to `sheet-pane` would merge with the hash red and never reach the clone.
  - Two shipped copies of the browser bar, security-relevant code; a byte check keeps them equal only while someone runs it.
  - `pane` keeps its 42/13 seam lines with no shipped layout naming it (claim 4), so the fork carries the feature twice and the `main` layout's browser panes still have no bar.
- **B. Thin seams in `sheet-pane`, `pane` back to upstream** (the CAM-2354 direction, built the `sheet-tabs` way). `browser.js` moves to `sheet-pane/`; a new fork-only `sheet-pane/fork.js` draws the browser pane's header and the move button; `sheet-pane/main.js` gets 4 marked lines (the import, a line in `init`, an early return for a browser pane, the move button inside the existing hover group), none on the `folder · branch` line upstream's `256acfa` rewrote; `pane/main.js` returns to upstream's text. Costs:
  - An upstream change to the 4 touched lines is a hand-resolved conflict; git surfaces it at the sync, so it cannot merge silently. Upstream has changed `sheet-pane` once since adding it.
  - The `main` layout's browser panes gain the bar and terminal panes the move button (a gain: the browser pane is the fork's headline feature and has no bar in the default layout today).
  - Personal layouts that name `pane` lose the bar and move button (no shipped layout does; an edited old astrolabe copy would).
  - Footprint: about 50 fewer lines in upstream files (`pane`'s 55 out, about 5 in).
  - The follow-up's Astrolabe-only pill and relay chip go in `sheet-pane/fork.js`, switched on by header `props` from `astrolabe.json` (whether header content takes `props` is unverified: the follow-up checks it first).
- **C. Inline seams in `sheet-pane`** (the CAM-2354 plan's option C, about 45 lines inside `render`'s chain): declined, B does the same with a tenth of the lines.

**Recommendation: B.** It is the direction already recorded, it has no silent-drift path, it keeps one copy of the bar, it shrinks the fork's footprint, and it fixes the default layout's missing bar. A becomes right only if the operator wants no upstream mod touched; then `fork-mods` must become a required check first (Q2). The operator rules D1 (Q1); the tasks below are written for B, and § If A is ruled lists the changes for A.

## The old header's features, each ticked off

Everything `pane` draws today (`defaults/mods/pane/main.js` at `be61bec`), and where it goes under B:

| # | `pane` today | Origin | Under B | Check |
|-: | --- | --- | --- | --- |
| 1 | Browser bar on a browser pane, built in `init` when the pane has no terminal (L42-46), drawn instead of icon, name and folder (L85) | `FORK(browser)` | `sheet-pane/fork.js` `browserBar(p)` from the `init` seam; the early-return seam draws `browserHead` | T4 browser-pane test |
| 2 | The bar gets the header's hover state | `FORK(browser)` | `browserHead` passes `view.hovered` | T4: viewport button absent unhovered, present hovered; staged break (h) |
| 3 | Move button on hover for a terminal pane (L87, `move()` L95-107): `move-pane` as a 520 × 420 dialog with `{target: {pane, terminal}}` | `FORK(move)` | `moveButton` from `fork.js`, the first child of the hover group, only when `p.terminal` is set | T4 hovered terminal pane; hovered browser pane has none; staged breaks (d), (i) |
| 4 | Icon, name (pane name, agent's program name, title, program name, else `shell`), folder | upstream + fork's `p.name` first | `sheet-pane`'s: same order, plus the `t\d+` title filter, fallback `terminal`, and the branch after the folder | T4 terminal-pane and title-filter tests |
| 5 | Status marks: spinner, Needs you (`blocked`), done dot, in `t.blocked` color | upstream | `sheet-pane`'s; on a program-colored header the chip takes the program's ink, not `t.blocked` (upstream's design, kept) | T4 `blocked` test; T5 screen check |
| 6 | Hover split right, split down, zoom/unzoom, close | upstream | `sheet-pane`'s on a terminal pane; `browserHead` draws the same four on a browser pane | T4 hover ids |
| 7 | Click focuses the pane | upstream | `sheet-pane`'s; `browserHead` the same | draw-only (`shipped_initial_descriptions`); upstream code, no new check |
| 8 | Border follows `header.position` | upstream (`bf346c0`) | dropped for this layout: `sheet-pane` draws no border, the sheet's 1 px pane gap is the line, the header is on top | T2 keeps `position` unset; T5 |
| 9 | Theme background always, ignoring `program_background` | upstream | `sheet-pane`'s program-color ink | T5 |

Look changes for a person on this layout, all `sheet-pane`'s own: unfocused icon and name dimmed; the Zoomed chip on a zoomed terminal pane; the branch after the folder. On a browser pane, as with `pane` today, the bar replaces icon, name, folder and the Zoomed chip. The bar's code, its icons (still `mods/pane/*.svg`) and its URL source (`browsers()`, from which the host strips userinfo, query and fragment unless agent access is on, `src/browser/mod.rs` `public_url`) are unchanged.

## Pending relay approvals: where they show, before and after

Nothing that shows an approval moves in this PR, so a pending relay approval is visible at every commit:

| Surface | Before | After |
|---|---|---|
| Sidebar `astrolabe-needs-you` block (native `approvalCard`; Review opens the Rust review window) | shows it | unchanged |
| Rail count (sidebar folded) | shows the count | unchanged |
| `astrolabe-status` row ("N need you") | shows the count | unchanged |
| Dock badge (background copy) | shows the count | unchanged |
| Pane header | Needs you only for a `blocked` agent, never a relay ask, in `t.blocked` | same chip; on a program-colored header it takes the program's ink |

The header code reads no relay state and draws no approve control; T3's allowlist pins that.

## Done when → change → check

| # | Done when (narrowed) | Change | Check |
|-: | --- | --- | --- |
| 1 | Header has the one-row frame's look: mark, name, `folder · branch`, as `sheet-pane` draws it | T2 layout names `sheet-pane` | T2 frame test; T4 terminal-pane test; T5 |
| 2 | Browser pane keeps the browser bar | T1 `fork.js` `browserHead`, `init` and early-return seams | T4 browser-pane tests |
| 3 | Terminal pane keeps the move button | T1 `moveButton`, hover-group seam | T4 hovered terminal pane |
| 4 | Nothing the `pane` header does is lost | the features table above | each row's check |
| 5 | Needs you chip as `sheet-pane` shows it (a blocked agent) | none (upstream's) | T4 `blocked` test |
| 6 | Network pill, relay-ask chip, status-row removal: not in this PR, said in the plan and `CHANGES.md` | T6 entry; § Scope | T2 leaves the frame test's `status` assertions unchanged |
| 7 | Handoff stub: stale frame line fixed, `next:` and phase 1 row moved on | T6 stub edits | `git grep -c 'old frame:' -- docs/fork/plans/2026-12-04-astrolabe-clean-room-build.md` prints nothing |

## Files this change edits

Build phase, under D1 B:

- Add `defaults/mods/sheet-pane/fork.js` (fork-only)
- Move `defaults/mods/pane/browser.js` to `defaults/mods/sheet-pane/browser.js` (`git mv`, content unchanged)
- Modify `defaults/mods/sheet-pane/main.js` (4 marked lines)
- Modify `defaults/mods/pane/main.js` (back to `upstream/master`'s text)
- Modify `defaults/layouts/astrolabe.json` (header `content.mod` only)
- Modify `scripts/fork-mods.test.ts`
- Add `src/mods/render_tests/fork_pane_header.rs`
- Modify `src/mods/render_tests.rs` (a `// FORK(browser)` line and a `mod fork_pane_header;` line, as at lines 2-7)
- Modify `defaults/AGENTS.md` (the `FORK(browser)` note moves from the `pane` entry to `sheet-pane`)
- Modify `docs/browser-prototype.md` (the bar's path)
- Modify `docs/fork/CHANGES.md`
- Modify `docs/fork/plans/2026-12-04-astrolabe-clean-room-build.md` (the handoff stub)
- Modify this plan file (ticks, live-state cells, deviations)

Not touched: `defaults/mods/pane/*.svg` (they stay where every caller loads them), `defaults/mods/astrolabe-status/`, `defaults/mods/astrolabe-needs-you/`, every Rust file outside `src/mods/render_tests*`.

## Pinned tests this change touches

- `scripts/fork-mods.test.ts` "astrolabe layout sits on the one-row frame" (line 810): one assertion changes, `main.content.pane.header.content` from `{ mod: "pane" }` to `{ mod: "sheet-pane" }`, and its comment. Every other assertion stays, including `status` 28 px as `work`'s last child.
- `scripts/fork-mods.test.ts` "astrolabe layout names astrolabe-agents, …" (line 794): its walk also reads `content.pane.header.content.mod`, and `pane` joins its not-contain list.
- `src/mods/render_tests.rs` line 1239 (`mods/pane`'s border follows the header position) is upstream's test of upstream's code and keeps passing on upstream's text.
- No test is deleted and no security assertion changes: the `astrolabe-ctl`, `operator.sock`, approve and deny scans in `scripts/fork-mods.test.ts` (lines 951-966) and the Rust review-window tests read files this change does not edit. T3 adds an allowlist test.

## Loop

Loop: none. A header creates no queue item, message, claim or flag. The one closer this layout hosts, the relay approval card in the sidebar's `astrolabe-needs-you` block (an unanswered approval times out as a deny), does not move.

## Workarounds

2 workarounds, 0 on platforms the operator owns. Highest: the status row's pill, Kept 2×3 = **6**, kept by the operator's ruling and handed up (Q3). Approval files 0 issues from this session; Q3 asks the orchestrator to file one.

| Workaround | Limit, checked by | Owner | Kept | Fixed | Route |
|---|---|---|---|---|---|
| The browser bar's code sits in `sheet-pane/` as a fork file, reached by 4 marked seams in an upstream mod | a mod cannot import another mod's code, and `sheet-pane` has no extension point (`defaults/mods/sheet-pane/main.js`) | upstream | reliability 1×2 = 2: a hand-resolved conflict when upstream edits a touched line, caught by git at the sync | n/a | kept |
| The `astrolabe-status` pill shows "Net: Off" while the relay publishes no posture: an unknown state drawn as the safest one | the relay writes an empty `spaces` map (claim 1); `astrolabe-status/main.js` `activeSpacePosture` falls back to `off` | relay (`cameronsjo/astrolabe`) and `astrolabe-status` | security indicator 2×3 = **6**: the layout's only egress indicator reassures with no data; pre-existing; no enforcement reads it | relay change; or a two-line "Net: unknown" fallback (Q3) | kept by the operator's ruling (the row stays exactly as is); handed up as Q3 |

## Alternatives declined

- **D1 A, a clone** — silent drift past a non-required check, two copies of the bar, `pane`'s seams kept with no shipped consumer (D1).
- **D1 C, inline seams** — ten times the seam lines of B for the same result.
- **Show the space's posture on the header for now** — there is no space posture either (claim 1).
- **Copy the bar's icons** — asset paths work across mod folders.

## Panel

Panel: plan-reviewer, red-team-reviewer, security-posture-reviewer (Opus), cameron-review ran — 42 findings, 41 folded in, 1 declined (see Panel review — findings declined)

Main corrections folded in: D1 rewritten around the recorded CAM-2354 direction and decision 33, a thin-seam option B added and recommended, and A's drift alarm shown to be advisory (`fork-mods` is not a required check); T0 added, a security review of the bar's code itself (its merge, PR #7, has no review object); T3 turned from a word denylist into an import and command allowlist over every fork file; the pill reclassified as a misleading security indicator and handed up with a fix; T4's fixture expectations corrected (the header names `Pi`, not `Build`; the bar's narrow state hides `pb-ext`, so the hover check uses the viewport button), a spike added first because no render test has drawn the bar; the program-ink Needs you chip recorded; Done-when 7's grep scoped so it can pass; the Verification after-counts corrected.

## Panel review — findings declined

- **T5 runs a non-fresh upgrade from a `be61bec`-era home (red-team, advisory)** — the red-team's own read of `sync_layouts` and `layout_sync.rs` found no hazard (an unedited copy is replaced; saved clicks key on header height, which stays 32); a seeded home costs a second dev build for no open question.

## Global constraints

- `astrolabe-status` and `astrolabe-needs-you` are used as shipped; no mod folder is deleted.
- Every seam line in `sheet-pane/main.js` carries `FORK(browser)` or `FORK(move)`, on the line or above it (above for the import, so upstream tests that strip import lines still match, as `sheet-tabs/main.js:5` does).
- The header code may import from `herdr` only `panes`, `props`, `run`, `theme`, `home` (upstream's `main.js` set), plus `openOverlay` and `browsers` in the fork files; never `herdr-native`. `run` names only `pane.*` and `browser.*` commands; `openOverlay` names only `move-pane`. T3 pins this. Any other security-control change: stop and report.
- T0 (a security review of the bar's code) runs before T2 switches the astrolabe layout; an Opus security review of the final diff runs before merge.
- Rust builds and runs use an isolated home (`FRESH=1 scripts/browser-dev-run --background --webkit`); never stop or restart the running app or `herdr-core`.
- Staged-break copies go to the session scratchpad; restore with `cp`, never destructive git.
- Design rules: no key approves; the app never makes or tracks a worktree; a control with a hotkey or palette entry gets no button (the move button predates the rule and the issue requires it); "pane", never "tile".

## Live-state claims

| # | Claim the plan relies on | Probe (one read-only command) | Step that acts on it | At pickup | At the acting step |
| -: | ---- | ---- | ---- | ---- | ---- |
| 1 | The relay writes `state.json` with an empty `spaces` map: no posture per space or per session | `git -C <relay checkout> grep -n 'spaces: BTreeMap::new()' -- crates/astrolabe-relay/src/approvals.rs` (line 401 at `dc0af8a`, the relay's `main`) | Scope | holds | |
| 2 | Nothing in the relay fills `SpaceStateSummary` or handles `SetSpaceNetwork` | `git -C <relay checkout> grep -n -e SpaceStateSummary -e SetSpaceNetwork -- crates web` (definitions in `astrolabe-protocol/src/lib.rs` only) | Scope | holds | |
| 3 | herdr-app's panes and agents carry no relay session id | `git grep -n 'sessionId' -- defaults/mods/astrolabe-needs-you src/mods.rs` (the needs-you fallback to `agent.address` only; `src/browser/agent.rs` hits are CDP sessions) | Scope | holds | |
| 4 | Only the astrolabe layout names the `pane` header | `git grep -n '"mod": "pane"' -- defaults/layouts` | D1, T1 | holds | |
| 5 | `sheet-pane/main.js` equals upstream's | `git diff --stat upstream/master -- defaults/mods/sheet-pane` (empty) | T1 | holds | |
| 6 | Mods load assets from other mod folders | `git grep -n 'mods/pane/' -- defaults/mods/sheet-pane` | T1 (icons stay) | holds | |
| 7 | `Staged::wrapper` runs setup after the mod's `init` | `sed -n 121,128p src/mods/render_tests.rs` | T4 | holds | |
| 8 | `fork-mods` is not a required check on `master` | `gh api --method GET repos/cameronsjo/herdr-app/rules/branches/master` | D1, Q2 | holds | |
| 9 | Free disk over 40 GB | `df -h /` | T5 | 327 GiB | |
| 10 | The bar draws under the render tests' description session (an `InputState` in `init`, `cx.timer` in `render`) | T4's spike | T4 | unknown | |

## Verification

Commands, with what they give at `be61bec` before the change:

| Command | Before (`be61bec`) | After (expected) |
|---|---|---|
| `bun test scripts/fork-mods.test.ts` | 78 pass, 0 fail | 79 pass (T3's test) |
| `bun test` | 436 pass, 1 fail: `scripts/api-lock.test.ts` cannot find package `typescript` (no `bun install` in this worktree; not this change's) | 437 pass, 1 fail (438 pass after `bun install`) |
| `cargo test --locked --features browser-webkit render_tests` | 62 passed, 0 failed | 62 + T4's tests |
| `cargo test --locked --features browser-webkit shipped_layouts` | 3 passed | 3 passed |
| `scripts/fork/seams upstream/master` | 1339 added / 135 removed in 44 upstream files, 141 fork-only files, 233 markers | about 1292 / 122 in 44 files (`pane/main.js` out, `sheet-pane/main.js` in), 143 fork-only files (`fork.js`, this plan; `browser.js` moves), markers 233 − 8 + 6; T5 records the measured row |

Staged breaks (each alone, run the named suite, restore with `cp` from the scratchpad, confirm green):

- (a) layout header back to `"pane"` → the frame test fails.
- (d) the move seam removed from the hover group → the T4 hovered-terminal test fails.
- (e) the early-return seam removed → the T4 browser-pane test fails.
- (f) `exec` added to `sheet-pane/fork.js`'s `herdr` import → the T3 allowlist test fails.
- (g) `run("app.quit")` added to `sheet-pane/browser.js` → the T3 allowlist test fails.
- (h) `view.hovered` replaced by `false` in `browserHead`'s bar call → the T4 hovered-browser test fails.
- (i) the `p.terminal` guard dropped from the move seam → the T4 hovered-browser test (no `ph-m-p1`) fails.
- (j) `import { approvalCard } from "herdr-native"` added to `fork.js` → the T3 allowlist test fails.

## Orchestrator

**Driver:** opus — continues in this cos worker session; the edit is small but touches an upstream mod's seams, the bar's code path and a security-listed review.

**Estimate:** about 3 hours of build after the D1 ruling, plus T0's review.

## Tasks

### T0 — Security review of the bar's code (before T2)

**Dispatch:** a fresh, unnamed Opus security reviewer given the files, not a diff.

- [x] Files: `defaults/mods/pane/browser.js` (its merge, PR #7, has no review object), `defaults/mods/pane/main.js` (the move seam), `defaults/mods/sheet-pane/main.js`, `defaults/mods/move-pane/` (what the dialog does with `{target: {pane, terminal}}`), `src/browser/mod.rs` `public_url`, `src/browser/block.rs` `mod_props`. Findings fixed or handed up before T2.

### T1 — Move the features onto `sheet-pane`, `pane` back to upstream

**Files:** Add `defaults/mods/sheet-pane/fork.js`; `git mv defaults/mods/pane/browser.js defaults/mods/sheet-pane/browser.js`; modify `defaults/mods/sheet-pane/main.js`, `defaults/mods/pane/main.js`.
**Dispatch:** In-context. **Report:** —

- [x] `fork.js` exports `browserBar(p)` (a `BrowserBar` when `(props() ?? p)?.terminal == null`, else null), `browserHead(view, t, p, cx)` (the header row for a browser pane: `pane-head-<pane>`, `px(14)`, theme background, `on_hover`, click focuses, `this.bar.render(t, p, cx, view.hovered)`, and on hover `view.button` split right, split down, zoom, close), and `moveButton(t, pane, terminal)` (`pane`'s `move()`, icon `mods/pane/move.svg`).
- [x] `sheet-pane/main.js`, minimal diff, upstream's lines in their order: `// FORK(browser): …` above `import { browserBar, browserHead, moveButton } from "./fork.js";`; `init(p) { this.hovered = false; this.bar = browserBar(p); } // FORK(browser)`; after `if (!p) return div();`, `if (p.browser && this.bar) return browserHead(this, base, p, cx); // FORK(browser)` (with `render(_props, cx)`'s `cx` taken from upstream's signature if it has none: one more marked line); first inside `.when(this.hovered, el => el`, `.when(Boolean(p.terminal), el => el.child(moveButton(t, pane, p.terminal))) // FORK(move)`.
- [x] `git show upstream/master:defaults/mods/pane/main.js > defaults/mods/pane/main.js`; `git diff upstream/master -- defaults/mods/pane/main.js` is empty.

### T2 — The layout names `sheet-pane`

**Files:** Modify `defaults/layouts/astrolabe.json`, `scripts/fork-mods.test.ts`.
**Dispatch:** In-context. **Report:** —

- [x] `main.content.pane.header.content` → `{ "mod": "sheet-pane" }`; `program_background: true` and `height: 32` stay; no `position`.
- [x] The frame test and the line-794 test as in § Pinned tests. Staged break (a).

### T3 — Allowlist test

**Files:** Modify `scripts/fork-mods.test.ts`.
**Dispatch:** In-context. **Report:** —

- [x] New test, `FORK(browser)`, over `sheet-pane/fork.js`, `sheet-pane/browser.js` and `sheet-pane/main.js`, comments stripped first: each file's `herdr` import names are a subset of `{panes, props, run, theme, home, openOverlay, browsers}` (`main.js`: exactly upstream's set); no file imports `herdr-native`; every `run("…")` literal is in `{pane.focus, pane.split, pane.zoom, pane.close, browser.navigate, browser.back, browser.forward, browser.reload, browser.zoom, browser.viewport, browser.open_external, browser.devtools}` (read the list from the code at T3 and record it), and every non-literal `run(` argument is a `button()` parameter whose call sites pass literals from that set; `openOverlay` appears only with `mod: "move-pane"`.
- [x] Staged breaks (f), (g), (j).

### T4 — Render tests: `src/mods/render_tests/fork_pane_header.rs`

**Files:** Add `src/mods/render_tests/fork_pane_header.rs`; modify `src/mods/render_tests.rs` (comment line plus `mod fork_pane_header;`, as at lines 2-7).
**Dispatch:** In-context. **Report:** —

- [x] Spike first (claim 10): describe `mods/sheet-pane` for a browser pane (below). If `InputState` or `follow()`'s `cx.timer` throws in the description session, the fallback is `this.bar.follow = () => {}` in the wrapper's setup; record it as a Deviation.
- [x] Terminal pane (populated fixture, `p1`): the header names `Pi` (the fixture's agent program; `p1` has no `name`) and shows `~/project · main`; with `p1` `status: "blocked"`, `Needs you`.
- [x] Title filter: `p1` with `program.agent` and `program.shell` false and `title: "t1"` → named `Pi`, never `t1`.
- [x] Hovered terminal pane (`staged.wrapper("mods/sheet-pane", "this.hovered = true")`): ids `ph-m-p1`, `ph-r-p1`, `ph-d-p1`, `ph-z-p1`, `ph-x-p1`, and `mods/pane/move.svg`.
- [x] Browser pane: `let mut p = props(); p["terminal"] = Value::Null;` (keeps `pane: "p1"`), `p1` with `browser` set and no `terminal`, one `browsers()` entry for it with a url that has no query, `viewport: null`, zoom 100. Unhovered: the tree has `mods/pane/back.svg` and the entry's url, no `~/project`, no `mods/pane/viewport.svg`. Hovered: `mods/pane/viewport.svg` present, `ph-m-p1` absent. A comment says the address shown is whatever `browsers()` gives; stripping it is the host's job (`public_url`).
- [x] Staged breaks (d), (e), (h), (i); `cargo test --locked --features browser-webkit fork_pane_header` red for each, green restored.

### T5 — Checks and the dev-build screen check

**Dispatch:** In-context. **Report:** —

- [x] Every Verification command; compiler warnings no higher than `be61bec`'s; the measured seams row recorded in Deviations.
- [x] `df -h /` over 40 GB; `FRESH=1 scripts/browser-dev-run --background --webkit`, `herdr-app shot` through the printed scratch root, in the astrolabe layout and the `main` layout: a terminal pane's header (mark, name, `folder · branch`), hovered (move button first), a browser pane's bar hovered and not, a full-screen program's color under the header with a blocked agent's chip if one can be staged; then `app.quit` through that root's CLI. No approval is created or answered.

### T6 — Ledger, docs and handoff stub

**Files:** Modify `docs/fork/CHANGES.md`, `defaults/AGENTS.md`, `docs/browser-prototype.md`, `docs/fork/plans/2026-12-04-astrolabe-clean-room-build.md`.
**Dispatch:** In-context. **Report:** —

- [x] `docs/fork/CHANGES.md` § Astrolabe layout: replace the paragraph that says the header stays `pane` (line 286) with:

  > Since 2026-12-04 (Linear CAM-2393) the header is stock `sheet-pane`, which now carries the browser bar and the move button (§ Browser pane). Not yet: the network pill per agent pane, the Needs you chip for a relay ask, and the removal of the `astrolabe-status` row wait on the relay publishing each session's posture and allow list and a pane handle. Until then the relay writes an empty `spaces` map, so the status row's pill shows Net: Off because it has no data, not because egress is off.

- [x] § Browser pane: a new bullet: the bar moved from `pane` to `sheet-pane` (`sheet-pane/browser.js`, drawn by `sheet-pane/fork.js` through 4 marked seams in `sheet-pane/main.js`, the `sheet-tabs` pattern); `pane/main.js` is upstream's text again, so a personal layout naming `pane` has no bar; the `main` layout's browser panes now have it; icons stay in `mods/pane/`; `scripts/fork-mods.test.ts` pins the header code's imports and commands.
- [x] § Move a pane (line 418): the seams line now names `sheet-pane/main.js` (one `FORK(move)` line) and `sheet-pane/fork.js`; `pane/main.js` no longer has one.
- [x] `defaults/AGENTS.md`: the `FORK(browser)` note on the `pane` entry moves to the `sheet-pane` sentence above it.
- [x] `docs/browser-prototype.md`: the bar's path is `defaults/mods/sheet-pane/browser.js`.
- [x] Handoff stub: the State line saying the layout still uses the old frame becomes "`defaults/layouts/astrolabe.json` is on the one-row frame (CAM-2354) with the stock `sheet-pane` header, which carries the browser bar and move button (CAM-2393); `astrolabe-status` (28 px) and the sidebar's `astrolabe-needs-you` block stay"; in "What leaves the layout, and when", the `astrolabe-status` row leaves in CAM-2393's follow-up after the relay change; the Out line "the network pill (now on pane headers)" gains "after the relay change"; `next:` → "CAM-2393's header swap in review (PR #N); CAM-2380 next; CAM-2393's pill, relay chip and status-row removal wait on the relay change (issue id from the orchestrator)"; phase 1 row: CAM-2354 merged, CAM-2393's header swap in review, its pill and chip waiting on the relay.

### If A is ruled

T1 becomes: add `defaults/mods/astrolabe-pane/` (`main.js` from `sheet-pane/main.js` with the same seams, `browser.js` a byte copy of `pane/browser.js`, `mod.json`); `pane` and `sheet-pane` untouched. T2 names `astrolabe-pane`. T3 adds a `CLONED_FROM` entry (`sheet-pane/main.js`, sha256 `3f4fc6b041338fd9511d61dee305f0a7e5e01e1ac0f8b7b68c533f8bde7e64ae`) and a byte check of the copy; Q2's required check is then a precondition. T6 drops the `pane`, AGENTS.md and browser-prototype edits.

## Open questions (handed up, each with a recommendation)

- **Q1. D1: thin seams in `sheet-pane` (B) or a clone (A)?** Recommendation: B. It follows CAM-2354's recorded direction and makes the default layout's browser panes whole; it also means personal layouts naming `pane` lose the bar (none shipped). Decision 33's reach to the header is the operator's call; this session cannot read the decisions doc.
- **Q2. Make `fork-mods` a required check on `master`.** Recommendation: yes, whatever D1 rules: today the fork's own pins (this plan's allowlist, the approve and `astrolabe-ctl` scans, the existing clone hashes) do not hold a sync PR. It is a Settings change only the operator makes.
- **Q3. The status pill shows "Net: Off" with no data.** Recommendation: file a small `astrolabe-status` issue now (outside this PR, by the ruling) to show "Net: unknown" when `spaces[activeSpaceId]` is missing, and name the pill on the relay issue as a consumer. The orchestrator files both; this session files nothing.
- **Q4. The relay issue's id**, for T6's stub line and the CHANGES entry. The orchestrator has it.

## Deviations

- **2026-12-04 — Plan gate passed at `8b4c8f3`; answers.** D1 ruled B (the orchestrator took the recommendation; the operator can overrule before merge). Q2 stays with the operator. Q3 filed as CAM-2397 (not in this PR). Q4: the relay change is CAM-2395; approval-path hardening is CAM-2396.
- **2026-12-04 — `render()` took `cx`: one more marked line.** Upstream's `sheet-pane` declares `render()` with no argument; mods' `render` receives `cx` first (`api/gpui-kit.d.ts:575`, as `pane` uses it), so the seam is `render(cx) { // FORK(browser)`. `sheet-pane/main.js` carries 5 marked seams (import with its comment, `init`, `render(cx)`, the early return, the move button), not 4.
- **2026-12-04 — T3's allowlist is the exact command list, not `pane.*`/`browser.*`.** Every command-shaped string literal in the three files must be one of the 12 commands the code uses today (read from the code: `pane.focus`, `pane.split`, `pane.zoom`, `pane.close`, `browser.navigate`, `browser.back`, `browser.forward`, `browser.reload`, `browser.zoom`, `browser.viewport`, `browser.open_external`, `browser.devtools`), as T0's N3 asked; import sources are pinned too (`gpui-kit`, `gpui-base`, `herdr`, `./fork.js`, `./browser.js`). Staged breaks (a), (f), (g), (j) each turned only the intended test red (a: the frame test and the line-794 test) and the restored file green.
- **2026-12-04 — T4 spike: the bar draws in the description session with no fallback.** `InputState` in `init` and `follow()`'s `cx.timer` in `render` ran clean; `cargo test --locked --features browser-webkit fork_pane_header` 5 passed. The browser-pane test asserts the bar's id and icons, not the address text: the field's value is set on a timer after render (`follow`), so a description never shows it.
- **2026-12-04 — T0 found an Important defect in existing code; build stopped after T4, then resumed on a ruling.** The address rule's known gap is tracked in CAM-2398, not fixed in this PR. This change puts the browser bar on the default `main` layout's browser panes, which had none. T0 ran alongside T1-T4 rather than before T2 (a read-only review of `be61bec`'s code, which T1-T4 move unchanged). Held, per T0: dangerous schemes are refused host-side (`agent::allowed_url`), `open_external` opens only the app's own http(s) record, mods cannot turn agent access on, and no header file reads approval state.
- **2026-12-04 — Staged break (i) stayed green against the planned test; a mod-pane test added.** A browser pane returns through `browserHead` before the hover group, so dropping the `p.terminal` guard never showed on it. The pane that reaches the guard is a mod pane (no terminal, no browser), so `fork_pane_header.rs` gains `a_hovered_mod_pane_has_no_move_button_and_no_bar`; break (i) then turned it red and the restore green. Breaks (d), (e), (h) each turned their planned tests red ((e): both browser-pane tests) and the restore green. `fork_pane_header`: 6 passed.
- **2026-12-04 — T5 measured.** `bun test`: 437 pass, 1 fail (`api-lock`, no `bun install`, as at baseline). `fork-mods`: 79 pass. `render_tests`: 68 passed. `shipped_layouts`: 3 passed. Compiler warnings: 13, as at `be61bec`, none in a file this change touches. `scripts/fork/seams upstream/master`: 1305 added / 124 removed in 44 upstream files, 144 fork-only files, 231 markers (before: 1339 / 135, 141, 233); the unmarked list is unchanged.
- **2026-12-04 — T5 screen check covered the unhovered headers only.** `FRESH=1 scripts/browser-dev-run --background --webkit` (scratch root `/tmp/hbd.Cf5gre`), a browser pane opened beside the terminal, shots in `main` and `astrolabe`: the terminal pane's header is `sheet-pane`'s (mark, `zsh`, `~`) and each browser pane draws the bar, in both layouts; then `app.quit`, and no process from that root remained. Not shot: hover states (the app takes no pointer command, and moving the operator's pointer was not done), a full-screen program's color under the header, and a blocked agent's chip; the render tests cover hover and the chip. Just after the switch to `astrolabe` one bar showed its placeholder rather than the address: the address fills on a timer after the header mod starts.
- **2026-12-04 — Polish.** Code review: 0 Critical, 0 Important, 10 Nits. Applied: the allowlist test now sees commands in any quotes, refuses `import *`, dynamic `import()`, re-exports and any import line outside the plain shape, and strips only block and whole-line comments (a trailing `//` stripper could eat code after a `//` inside a string); breaks for each, plus (f), (g), (j) again, turned it red and the restores green. Stale comments fixed in `sheet-pane/fork.js` (five lines), `sheet-pane/browser.js` and `browser-prototype/main.js`, and the stub's network-pill line. Not applied: a lazy `BrowserBar` for mod panes (no measurement; the old header did the same), a zoomed pill on browser headers (the old header had none). Performance: clean. Docs: the tasks above still say 4 seams; this section records 5. Security: not run here; the orchestrator dispatches the diff review. Conformance: no configured tools; `rustfmt` would rewrap `fork_pane_header.rs`'s asserts, as it would its sibling fork test files, and the repo's gate runs no fmt.

## Learnings
