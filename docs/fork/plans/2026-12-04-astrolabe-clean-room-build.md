---
status: in-flight
next: "CAM-2393's header swap in review (PR #135); CAM-2380 (the sidebar tree) in review (PR #177), its relay ask on rows waiting on CAM-2395 (CAM-2541); CAM-2393's pill, relay chip and status-row removal wait on the relay change (CAM-2395)"
branch: master
updated: 2026-12-04
date: 2026-12-04
model: claude-fable-5-2
harness: claude.ai cloud session
---

# Astrolabe build: the clean-room design (handoff stub)

This stub is an index, not a build plan. Each Linear issue below gets its own branch, its own plan file in `docs/fork/plans/`, and its own PR.

## Continuation

Build the Astrolabe design in the order epic CAM-1581 lists, one issue per PR, starting with CAM-2354.

- Decisions: [One app decisions](https://claude.ai/artifact/9XD9aQzuoD3ZKo8WaAtjy4). 33 decisions, behavior rules, feasibility, build order.
- Screens: [canvas](https://claude.ai/artifact/8pQ6MuoikmmJmKRfbb3Lnn). 22 screens. Issue bodies name screens by number.
- Tracker: Linear epic CAM-1581. Its newest comment is the index.

Both artifacts are private to Cameron. A session must run as Cameron to open them.

### What happened

On 2026-12-04 a clean-room design pass replaced most of the Dec 3 "Astrolabe decisions" plan. Where the two disagree, the new one wins (decision 28). The Linear backlog was rewritten the same day to match: 5 issues rewritten in place, 14 filed, 2 canceled, 7 parked.

### Active threads

| What | Status | Next |
|---|---|---|
| Phase 1, frame: CAM-2354, CAM-2393, CAM-2380, CAM-2381, CAM-2382, CAM-2352, CAM-2384, CAM-2383 | CAM-2354 merged (PR #134); CAM-2393's header swap in review (PR #135), its pill and relay chip waiting on the relay (CAM-2395); CAM-2380 in review (PR #177): the sidebar is one tree and the spaces block is gone; a relay ask on its agent's row waits on CAM-2395 (CAM-2541) | CAM-2354 first. It is a frame swap only: nothing visible today leaves in it, and its body carries four rulings. CAM-2393, CAM-2380 and CAM-2381 are blocked by it. CAM-2384 is blocked by CAM-2352. |
| CAM-2350, CAM-2351 in `cameronsjo/astrolabe` | in review, built to the Dec 3 spec | Before merge: take the worktree option and star names out of astrolabe#18. Each issue has a comment saying so. |
| Phase 2, saying yes: CAM-2385 | not started | Two PRs: relay contract, then the review window. |
| Phase 3, asks and the Factory: CAM-2359, CAM-2360, CAM-2361, CAM-2362, CAM-2363, CAM-2364 | not started | CAM-2360, CAM-2362 and CAM-2363 are backend work and can run beside phase 1. |
| Phase 4, the other panes: CAM-2386 to CAM-2392 | not started | CAM-2392 (states and motion) goes last. |
| Chat view: CAM-1900, CAM-2355 to CAM-2358, CAM-2365, CAM-2366 | parked, labeled `block:ruling` | Do not start. It waits on a design pass with Cameron. |

### Dead ends

- The Dec 3 screens are not the spec. Do not build from the old screens artifact or from decisions 2, 3, 4, 6 or 8 of the Dec 3 doc.
- Screen 20 on the canvas is the stock upstream app, for reference only. Its split Spaces and Agents lists are not the target. Ours is one tree.
- Jump keys were dropped. `defaults/keys.macos.json` already binds `cmd-1` to `cmd-9` to tabs, `cmd-shift-enter` to zoom, and `cmd-]` / `cmd-[` to next and previous agent.

### Open questions

No decision blocks the build. Four issues name something to check before writing code:

- CAM-2386: what each harness can report for usage. Pi and Codex are untested.
- CAM-2387: dictation into an app input is untested in GPUI.
- CAM-2385: whether each harness accepts a denial message.
- CAM-2364: where the scheduled-agents list comes from. No single feed lists cloud, home-server and local agents.

### Out

- Canceled: CAM-2353 (top bar), CAM-2367 (new theme).
- Dropped from the design: star names, Open buttons, the Music pane, a status row, a Start an order button, a pin mark on agent rows.
- Kept from today's window after an inventory on 2026-12-04 (decisions 30 to 33): the network pill (on the status row today; on pane headers after the relay change), the task line, the prompt-cache timer, Elsewhere, a Parked row, a Files toggle, and the stock sidebar top and footer.

### State

- Written against the fork at `633354e`, rechecked at `24b036c`.
- What leaves the layout, and when: the `sheet-side` spaces block in CAM-2380, the right-edge Files and Changes panel in CAM-2381, the `astrolabe-status` row in CAM-2393's follow-up after the relay change (CAM-2395), the `astrolabe-needs-you` sidebar block in CAM-2359. Not earlier.
- `defaults/layouts/astrolabe.json` is on the one-row frame (CAM-2354) with the stock `sheet-pane` header, which carries the browser bar and move button (CAM-2393); `astrolabe-status` (28 px) and the sidebar's `astrolabe-needs-you` block stay.
- Already built, do not redo: the Approve fill (CAM-2033), approve choices from the harness (CAM-2032), needs-you as a pane (CAM-2019), moving a pane to its own tab (the `move-pane` mod).
- Rules that are easy to break: no key approves (Approve, Go and Run need the pointer to rest, then a click); the app never makes, tracks or removes a worktree; a control with a hotkey or palette entry gets no button; say "pane", never "tile"; motion uses opacity, size and position only.
- Who builds what: herdr-app issues need a Claude session on the Mac or the `slipway-macos` runner. The Factory cannot build herdr-app and refuses to build itself.
