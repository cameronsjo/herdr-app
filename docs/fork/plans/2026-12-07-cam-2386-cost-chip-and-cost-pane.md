---
status: built
next: "code review and Opus security review at the PR head -> merge"
branch: cam-2386-cost-chip-and-cost-pane
updated: 2026-12-07
date: 2026-12-07
model: claude-opus-5-5
harness: claude-code (cloud session)
---

# Cost chip, Cost pane and the pane header's context chip (CAM-2386)

Sources: Linear CAM-2386, the decisions doc (#18, #22 and the "Context and cost" rule) and the screens canvas (screens 1 and 11). Those sources are private; this plan cites them by number only.

## Goal

Cost is a daily job, so it is always on screen. The astrolabe tab row ends with a chip that shows this window's rate-limit pace (a bar and a percent) and spend today. It opens a Cost pane: spend today against a daily line, the pace with its reset time, the fullest context, and one row per session (harness, context used, spend today, helpers). A pane header shows its context only past 80%. Limits warn and never block work. A harness that reports nothing shows a dash, not a zero.

## Premise checked

- Nothing reported usage to the fork (CAM-2381's plan, § Cost). The fork already reads `cache_until`, a label a harness's status line sets.
- Claude Code's status line gets everything needed (code.claude.com/docs/en/statusline): `context_window.used_percentage`, `cost.total_cost_usd` (per session, back to $0 on `/clear`), `rate_limits.five_hour.used_percentage` and `.resets_at` (Pro and Max plans only, after the first response).
- Pi and Codex: untested. They show dashes until their status lines set the labels.
- Mods can't import each other's files (no `../` import anywhere in `defaults/mods`): shared rules travel as byte-for-byte copies pinned by a test, as `sheet-side/agents-fork.js` does.
- A background mod (`src/window/fork_mods.rs`) is never drawn and gets its commands: the right single writer for a per-day ledger.

## Design

1. **Feed: four labels.** `context_pct`, `cost_usd`, `limit_pct`, `limit_reset`, set with `hc label` by the person's status-line script, like `cache_until`. Any process can set a label, so only plain numbers in range count.
2. **`defaults/mods/astrolabe-cost/cost.js`, pure.** Parsing, the pace (fullest live window), the run-out guess, the ledger, money and percent text, the chip text, the context chip rule. Copied into `astrolabe-tabs/` and `sheet-pane/`.
3. **Spend today: a ledger in shared state.** `cost_usd` is cumulative per session and resets, so the background copy keeps a per-terminal base and last value for the day, adds a session's spend to `closed` on a reset, keeps a missing terminal's share, and rolls the day at local midnight. Shared key `astrolabe.cost.ledger`, written only by the background copy, only when it changed.
4. **Chip** in `astrolabe-tabs`' empty `cost-slot`. Its one command is `costAction` in `toggles.js` (open, or close this tab's Cost pane), run through the row's single `action.command` call, so the allowlist test keeps one non-literal `run`.
5. **Cost pane** = the `astrolabe-cost` mod with props `{"view":"pane"}`, opened by `astrolabe-cost.open` (the chip, the context chip, the palette, a warning toast).
6. **Context chip** in `sheet-pane/context.js`, one marked child in upstream's `sheet-pane/main.js`.
7. **Warnings**: one toast per window at 80% and at 95%, one per day past the daily line. Toasts only.

## Rulings taken here (no new Cameron decision needed)

- Screen 11's Close link is left out: the pane closes from its header and keys (#22).
- The hand-off link in the Fullest context tile is left out: it leads to the chat view, which is parked.
- The Factory row is left out until the Factory pane exists (CAM-2364 is blocked).
- The daily line is set in the pane (a small field), stored in shared state. Unset: no line, no bar.
- The chip is a button although the pane has a palette entry: #22 names the cost chip as one that stays visible.

## Done when

| # | Line from the issue | Proof |
|---|---|---|
| 1 | Chip: pace as a bar and a percent, plus spend today | `fork_tab_row.rs` `astrolabe_tabs_cost_chip_shows_pace_and_spend_today` |
| 2 | Cost pane: spend vs daily line, pace with reset, fullest context, a row per session | `fork_cost.rs` `the_cost_pane_shows_spend_pace_context_and_a_row_per_session` |
| 3 | Header context only past 80% | `fork_pane_header.rs` `sheet_pane_shows_context_only_past_80_percent`; bun `a pane header shows context only past 80%` |
| 4 | Limits warn, never block | bun `limits warn once per window and step…`; the chip and pane only read; no command but open and close |
| 5 | Nothing reported: a dash, not a zero | `astrolabe_tabs_show_the_cost_chip_with_dashes_when_nothing_reports`, `the_cost_pane_shows_dashes_when_no_harness_reports`, bun `what nobody reports reads as a dash` |

## Not checked here

- The look against screen 11 in a running build: this cloud session can't build the app (no Zig 0.16 for the vendored terminal), so render tests run in CI and the look is unchecked until a picture is taken from a dev build.
- Pi and Codex usage reporting.
- The status-line script that sets the labels lives outside this repo (the person's own status line).
