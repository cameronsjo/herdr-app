---
status: done
next: "review marker on cameronsjo/herdr-app#124 at head -> cos merges it (pointer-rest screenshot parked until Cameron asks) -> CAM-2033 to In Review"
branch: cam-2033-approve-dwell-fill
pr: cameronsjo/herdr-app#122, cameronsjo/herdr-app#124
updated: 2026-12-04
approved_session_id: 34b5d16f-7459-4355-9e87-a6a329d18a63
date: 2026-12-03
session_id: 34b5d16f-7459-4355-9e87-a6a329d18a63
model: claude-opus-5-5
harness: claude-code 2.1.336
machine: cf6e768835c7
---

# Review modal: only allow options approve (CAM-2032), and show the Approve dwell (CAM-2033)

## Context

Cameron's live acceptance on 2026-12-03 found two problems in the Astrolabe review modal (`src/fork/astrolabe_modal.rs`), the only place an Approve exists:

- **CAM-2032 (High).** A Pi confirm draws **Confirm** and **Cancel** both as approve buttons (accent color), plus Deny and Close. `card::buttons` (`src/fork/astrolabe_card.rs:154`) makes every option except id `deny` an `Action::Approve`. The relay treats Cancel as a deny (`allow_option_ids_for`, cameronsjo/astrolabe `crates/astrolabe-relay/src/approvals.rs:65`), so the button sends a no while looking like a yes, and has to pass the Approve guards to do it.
- **CAM-2033 (Medium).** Approve takes a click only after 500 ms of hardware-sourced pointer rest (`Aim`) and 500 ms enabled at a still position (`Arm`). Nothing shows that until a click is refused with a red error.

**Order: CAM-2032 first.** It is the higher priority, it is a correctness bug on the security surface (a no drawn as a yes), and it settles which buttons are approve choices; CAM-2033 then draws the fill on exactly those buttons. The handoff on CAM-2032 asks for the same order.

**Security sensitivity.** Both change the review modal, the only path to Approve, so both touch a security-critical control (access control on agent approvals). CAM-2032 narrows which options can be approved; CAM-2033 changes what the Approve button draws and how an early refusal reads, and must not change when Approve sends. Plan seats `cadence:security-posture-reviewer`; each PR gets an Opus security review of the control's file set.

**Live-state check done.** `state.json` items already carry `scope` on each option: `NeedsYouItem.options` is `Vec<ApprovalOption>` with `scope: Option<ApprovalScope>` serialized when present (cameronsjo/astrolabe `crates/astrolabe-protocol/src/lib.rs:50,365`). `events.jsonl` shows `[{"id":"confirm","label":"Confirm","scope":"once"},{"id":"cancel","label":"Cancel"}]` and `[{"id":"allow",...,"scope":"once"},{"id":"deny","label":"Deny"}]`; Pi select options carry no scope. **No relay change needed.**

**Every allow path checked against the relay.** Claude `tool` → `allow` (scope once); Pi `pi_confirm` → `confirm` (scope once); Pi `pi_select` → every option (no scope; `allow_option_ids_for`, `approvals.rs:65`). Egress items (`kind: egress`) take a separate path: `egress_operator_response` (`astrolabe-relay/src/egress.rs:66`, called from `relay.rs`) allows any listed option other than `deny`, using that option's own scope, and both egress options (`Allow once`/once, `Allow for this thread`/session) carry a scope. So "has a scope, or is a `pi_select`" matches the relay's real allow set for every kind that reaches the modal today.

## Goal

The modal draws an approve button only for options the relay marks as allow (or every option of a Pi select), with Deny as the one no; and the Approve button shows the dwell as a fill drawn from the same `Arm`/`Aim` state that gates it, with an early click refused quietly. When Approve sends is unchanged.

## Loop

Loop: none — both changes alter what the modal draws and how a refusal reads; neither creates a queue item, message, claim or flag. The PRs themselves are not rows.

## Workarounds

1 workaround, 1 on a platform the operator owns. Highest owned: the modal infers "allow" from `scope`, Kept reliability 1×1 = **1**, kept. Approval files 1 issue on cameronsjo/astrolabe.

| Workaround | Limit, checked by | Owner | Kept | Fixed | Route |
|---|---|---|---|---|---|
| Modal treats an option with a `scope` (or any option of `pi_select`) as allow, instead of reading the relay's allow set | `state.json` does not expose the allow set; read `astrolabe-relay/src/approvals.rs:65`, `egress.rs:66`, `astrolabe-protocol/src/lib.rs:365` | owned (cameronsjo/astrolabe) | reliability 1×1 = 1: matches every kind today (Context); a future kind or harness whose allow rule differs from "has a scope" would draw wrong until herdr learns it. Direction is safe: the relay decides, so a forged or stale `scope` can hide Approve or draw a button the relay answers with deny, never turn a no into a yes | maintainability 1×1 = 1: a protocol field plus a contract bump across two repos | kept — file cameronsjo/astrolabe issue "expose each option's allow flag in state.json" (T7) and link it from CAM-2032 |

## Approach

### PR 1 — CAM-2032: only allow options draw as approve

1. `astrolabe_card.rs`: `Choice` gains `scope: Option<String>`. `choice_from` reads it: absent or `null` → `None`; a string → `Some`; any other type → `None` (not an approve choice), so a future protocol change can hide an Approve but never removes Deny. `Choice` derives `Hash`, so `card::fingerprint` covers `scope` and a relay rewrite of `scope` closes an open modal (pinned by a test).
2. New pure fn `card::approves(card, index) -> bool`: true when the option exists and either `card.kind == "pi_select"` or its `scope` is `Some`. One predicate, used everywhere below.
3. `card::buttons`: id `deny` → `Action::Deny` (unchanged); `approves(i)` → `Action::Approve(i)` with the **original index** (so `request`, `shown` and the per-index `arms`/`aims`/`presses` are unchanged); any other option is not drawn. A native Deny is added when no `deny` option was listed (unchanged rule), so a Pi confirm gets Confirm + Deny.
4. UI consistency in the gate, not only the drawing (the relay's allow set stays the boundary; docs say so and do not list this among the "Approve sends only when" guarantees): `Modal::approve_enabled` and `Modal::may_approve` refuse an index for which `approves` is false ("that option is not an approve choice"). The panel's `blocked` reason scans only approve choices, so a hidden Cancel never shows a block reason.
5. A card with no approve choice draws Deny and Close only, with the note "Herdr can't approve this item; Deny is the only answer here." The "Scroll the detail to its end to enable Approve." line and the select help show only when an approve choice exists.
6. A Pi confirm gets a help line like a Pi select's: "Deny sends the agent's Cancel."
7. Docs: `docs/fork/CHANGES.md` § Astrolabe approvals, "What it shows": approve choices are the options the relay marks with a scope, or every option of a Pi select; other options are not drawn, and Deny is the one no. Module doc in `astrolabe_modal.rs` gains the same rule.

Tests (in `astrolabe_card.rs` / `astrolabe_modal.rs` test modules, existing `item`/`state`/`found` helpers):
- a `pi_confirm` item with `confirm`(once)/`cancel` → buttons `[Approve(0) "Confirm", Deny "Deny"]` (ticket's pin: one approve button);
- Claude `allow`(once)/`deny` → `[Approve(0), Deny]` (unchanged);
- `pi_select` with four unscoped options → four approves + Deny (unchanged);
- `may_approve(1)` on the Pi confirm (Cancel's index) is refused even with a ready press;
- new: a Pi confirm card's Approve button (from `buttons`) builds a `request` line with `option_id: "confirm"` and `option_label: "Confirm"` byte for byte;
- an egress item (`Allow once`/once, `Allow for this thread`/session, no deny) → two approves + native Deny;
- a non-string `scope` → that option is not an approve choice; Deny still drawn;
- two cards differing only in one option's `scope` have different fingerprints;
- a card with no approve choice draws no scroll line and no select help.
- Narrowing check: grep every inline `"options"` override and every `item(`/`found(`/`card()` caller under `src/fork/` (including `buttons_follow_the_relay_and_always_offer_deny`, `astrolabe_card.rs:876`, which uses unscoped `once`/`session` and gets `scope` added since it means allow options), and add `scope: "once"` wherever a test means an allow option. The shared `item()`/`found()` helpers assert `approves(&card, 0)` themselves, so no caller can hollow out silently.

### PR 2 — CAM-2033: show the dwell; quiet early refusal (stacked on PR 1)

1. **One ready rule, from the gate's own state.** `Arm::ready_at() -> Option<Instant>` and `Aim::ready_at() -> Option<Instant>` return `since + ARM_DELAY`; `check(pressed)` is rewritten to compare `pressed >= ready_at`, so the gate and the fill share one function. `Modal::approve_ready(index, now) -> bool` = `approve_enabled && arm.ready_at <= now && aim.ready_at <= now` (all `Instant` comparisons). `Modal::approve_progress(index, now) -> f32` is for drawing only: `1.0` exactly when `approve_ready`, else `min(arm, aim)` elapsed fractions clamped below `1.0`. Nothing new is tracked.
2. **Looks** (one rule: filled means ready, and ready looks like today's primary button):
   - enabled, not ready: `raised` background with an `accent` border, label in `foreground`; the fill is a full-`accent` child div from the left, width `progress × 100%`, under the label;
   - ready (`approve_ready`): today's primary button (full `accent`, label in `background`);
   - disabled (unread, blocked, busy): unchanged (opacity 0.45).
   Check label contrast on base and fill in the default theme (≥ 4.5:1) during the screenshot step.
3. Redraw while filling: `button_painted` asks for the next frame while enabled and `aim` set and not ready (as it already does while the arm waits), so frames run only during the ≤ 500 ms the pointer rests, and stop when it leaves (aim resets, one more paint).
4. **Reduced motion**: new fork-only `src/fork/a11y.rs`, `reduce_motion() -> bool`, read once at modal open. macOS (`cfg(target_os = "macos")`): untyped `msg_send` on `AnyClass::get("NSWorkspace")` → `sharedWorkspace` → `accessibilityDisplayShouldReduceMotion`, so no `Cargo.toml` feature is added; a missing class → `false`. Off macOS → `false`. Kept out of `hardware.rs` so the gate's file set does not grow. When set: same two endpoints (base look below ready, primary look at ready), no fill in between.
5. **Quiet early click.** `may_approve` returns `Result<(), Refusal>` (`approve_click` maps it to the status line; the `.and_then(card::request)` chain maps `Refusal` to `String`). Both `Arm` and `Aim` are checked before classifying, after every other check (order unchanged). `Refusal::Early` only when: `Aim` is `Some` and early, or `Aim` is ready, and `Arm` is ready or early **since its first enable**. `Arm` records whether `at` was last set by a bounds change (`moved: bool`); an `Arm` early after a move is `Blocked` (layout shift), as is `Aim` `None` (warp, button moved under a still pointer). Everything else stays `Blocked(String)`.
   - `Early` draws as a dim hint: "Too soon: keep the pointer still on {label} until it fills, then click again." (`{label}` through `card::visible`; reduced motion: "...until it turns solid, then click again."). The hint clears when the button reaches ready or on the next press.
   - Logging is unchanged in level: both kinds log at `warn` with the sub-reason (early-arm, early-aim), so the trail of refusals is kept.
   - The press is still used up either way.
6. Docs: `CHANGES.md` § Astrolabe approvals gains a sentence on the fill, the reduced-motion look and the quiet hint; the rule text is unchanged.

Tests:
- `ready_at`: `None` unset; `since + 500 ms` set; `check` agrees with it at 499/500/501 ms;
- **gate agreement:** over a grid of (arm since, arm moved, aim since, now) values, `approve_ready(now)` iff `arm.check(now).is_ok() && aim.check(now).is_ok()` (modal enabled), and `approve_progress == 1.0` iff `approve_ready` (Instant comparisons, f32 only compared at the endpoint it is set to);
- early press with aim resting → `Err(Refusal::Early)`;
- **layout shift:** `arms[0].observe(true, new_bounds, t)` with no `pointer_moved`, hardware press at `t + 100 ms` → `Err(Refusal::Blocked(_))`;
- keyboard click, posted press, covered screen, warped pointer → `Blocked` even when also early;
- every existing refusal test (`enter_and_space_never_approve`, `a_posted_or_unknown_press_never_approves`, `a_covered_screen_at_the_press_refuses_it`, `the_pointer_must_move_onto_approve_and_rest_there`, `a_press_approves_at_most_once`, `posted_moves_never_aim_approve`) keeps asserting refusal, updated to the new error type.

## Delivery (both PRs)

- Worktree `.claude/worktrees/cam-2032` from `origin/master` via `git worktree add`; branch `cam-2032-review-modal-approve-choices`. First commit: this plan at `docs/fork/plans/2026-12-03-review-modal-approve-choices.md` (after `cadence:redaction`). Push `-u`, draft PR `-R cameronsjo/herdr-app`.
- PR 2: worktree `.claude/worktrees/cam-2033`, branch `cam-2033-approve-dwell-fill` from PR 1's head; draft PR with base PR 1's branch. After PR 1 merges, retarget with `gh pr edit <n> --base master -R cameronsjo/herdr-app` (not relying on auto-retarget, which needs branch deletion on merge) and merge `master` into the branch if needed. cos is told the merge order.
- Each PR: `cadence-forge:polish`; then **security review of the full control file set at the PR's final head**, not only the diff (no earlier structured review exists): `cadence-forge:security-reviewer` at Opus when that type resolves, else a fresh unnamed Opus `general-purpose` reviewer handed the files. File set: `src/fork/astrolabe_modal.rs`, `src/fork/astrolabe_card.rs`, `src/fork/hardware.rs`, `src/fork/a11y.rs` (PR 2), the `FORK(astrolabe)` seam in `src/window.rs`, `docs/fork/CHANGES.md` § Astrolabe approvals; relay `crates/astrolabe-relay/src/approvals.rs`, `egress.rs`, `relay.rs` dispatch, `crates/astrolabe-protocol/src/lib.rs`. PR 2's review explicitly covers Early vs Blocked against a button that moved under a still pointer. Fix findings; re-run the review if a fix touches the control. Dev-build screenshot shown to Cameron; then `SendMessage` to `cos` with the PR number and full head SHA.
- Screenshot: the card reads `state.json` from the password-database home by design, so there is no fixture path, and none is added (a state-path override would weaken the control). Use a **benign throwaway item**: a Pi confirm or an egress request for a dummy domain from a throwaway session, opened in the `scripts/browser-dev-run` build, captured with `screencapture`, then answered with **Deny**. Approve is never pressed. PR 1: Review → capture (Confirm + Deny + Close) → Deny. PR 2: the fill needs hardware pointer moves (posted moves don't aim, by design), so **Cameron rests the pointer on the approve button** while a timed `screencapture` runs, then Deny.

## Verification

- `cargo test --locked --features browser-webkit` (macOS, required: the modal's hardware path compiles only with the browser features) and `just test`; warnings no higher than `origin/master`'s.
- Staged breaks (owed: regression tests on a control), each restored by `cp` from a saved copy, never destructive git: PR 1 (a) revert `buttons` to the old rule → the Pi-confirm buttons test goes red; (b) make `approves` return `true` for every index → the Cancel-index `may_approve` test goes red. PR 2 (c) add 1 ms to `Aim::ready_at` in the progress path only → gate agreement goes red; (d) drop the `moved` check from the Early classification → the layout-shift test goes red. Each break green on the clean tree.
- `scripts/fork/seams`: no growth. All code is in fork-only files (`src/fork/*`, `src/fork/mod.rs` gains `mod a11y`); no `Cargo.toml` change.
- Screenshot of the Pi confirm modal showing Confirm + Deny + Close (PR 1) and Approve mid-fill (PR 2).

## Alternatives declined

- **Mirror the relay's `allow_option_ids_for` table (harness, kind → ids) in herdr.** Exact today, but a second copy of relay logic that drifts silently; the ticket chose `scope`. The real fix is the relay exposing the allow flag (follow-up issue above).
- **Relay change first** (the handoff's conditional): not needed; `scope` is already in `state.json`.
- **One PR for both.** The task asks for a draft PR each; separate PRs keep the narrowing reviewable on its own.
- **Label the native Deny "Deny (Cancel)" on a Pi confirm** (UX seat's alternative): a help line keeps the one Deny label everywhere.
- **Mark a non-string `scope` Malformed** (first draft): it would remove Deny too.
- **A herdr reduced-motion setting.** None exists (`git grep -i reduce.\?motion` empty); the OS setting is the operator's real preference.

## Panel

Panel: plan-reviewer, security-posture-reviewer, user-experience-reviewer ran — 20 findings, 20 folded in, 0 declined (plan mode: the two file-contracted seats returned findings in their replies, report files missing — reply used)

## Panel review — findings declined

- none declined. Correction folded from the plan-reviewer's workaround finding and the side note: the draft's claim that egress options "draw as approve but the relay answers deny" was wrong; egress allows through `egress_operator_response` (Context).

## Orchestrator

**Driver:** opus
**Estimate:** 5 hours

Security-control change (U9): Opus drives, Opus reviews. Implementation stays in this session (two fork files each); the security review is a fresh unnamed Opus dispatch per PR.

## Tasks

- [x] T1 worktree, plan commit, draft PR 1
- [x] T2 CAM-2032 code + tests + staged break
- [x] T3 polish, Opus security review, fixes, screenshot, send head to cos
- [x] T4 worktree from PR 1 head, draft PR 2
- [x] T5 CAM-2033 code + tests + staged break
- [x] T6 polish, Opus security review, fixes, screenshot, send head to cos (screenshot skipped on Cameron's call, 2026-12-04; #122 and #124 merged)
- [x] T7 file the astrolabe allow-flag issue; link both Linear tickets to their PRs; move them to In Review

## Deviations

- PR 1 tests: dropped the bullet "a non-string `scope` → `Lookup::Malformed`"; it contradicted step 1 (non-string → not an approve choice, Deny kept), which the panel settled. Polish (code review) also: the Pi select rule requires harness `pi`, matching the relay's (harness, kind) key; the Pi confirm help line stays when Approve is blocked; kind and id strings are constants. Base is `origin/master` at `eaecc3d` (cameronsjo/herdr-app#120 renamed `needs-you`; it touches no modal file).

- PR 2 looks: the waiting fill is the accent at 0.35 opacity under the label (not a full-accent fill), so the label in `foreground` stays readable over it; a not-ready fill stops at 0.98 so only a ready button is full. `card::button_frame` (the button box without its label) was split out of `card::button` so the fill can sit under the label.
- PR 2, from review: the "Scroll the detail to its end" line keeps its height (drawn clear) once reading is done, so the Approve row never moves as it turns on; Approve turning on at a new place counts as a move (Blocked); the button repaints when its drawn ready state differs from the state at paint; the early hint clears once that Approve is ready; an early click leaves the status line alone; per-option block reasons are worked out once per open for drawing (the click still reads them fresh); the Pi help lines need harness `pi`.
- PR 2, second review round: the waiting look's border made the box 2 px smaller than the disabled and ready looks, so turning ready restarted its own wait (measured by a layout test); every look now has the same 1 px accent border. The reserved scroll-hint line is an empty no-break-space line, not clear text. Drawing reads the cached block reasons; an early click clears only the modal's own earlier refusal; the paint-time frame decision is `Modal::painted`, unit-tested.
- PR 2, third and fourth review rounds: the panel was centered, so the early hint and the status line coming, going or wrapping moved Approve (restarting its wait, turning the next early click Blocked). The panel now sits 72 px from the window top instead of centered, and both lines keep a reserved line while the item has an Approve; a layout test pins Approve's position across the hint, a short and a wrapped status. Pinned to the top, the panel is capped at the window height with the detail box giving way, so a short window keeps Approve and the footer on screen (layout test in a 420 px window). Fifth round: the capped panel clips what still can't fit (overflow hidden, which also clips clicks), and the screen check at a press covers the panel and the pressed Approve together (`screen_area`), so no part of Approve can lie outside what is checked.
- CAM-2032 follow-up from cos's review: `approves` allowlists the relay's scope values (`once`, `session`, `space`); any other value is not an allow mark.
- Screenshot: taken from PR 2's dev build, which carries PR 1, to need Cameron's hands once (the fill needs real pointer moves).

## Learnings
