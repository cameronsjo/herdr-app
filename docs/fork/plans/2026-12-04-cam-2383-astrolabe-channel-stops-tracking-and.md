---
status: in-flight
next: "the screen check, review at head and the ready flip by the orchestrator -> merge by the operator"
branch: cam-2383-choreherdr-app-astrolabe-channel-stops-tracking-and
pr: cameronsjo/herdr-app#136
updated: 2026-12-04
approved_session_id: 5407b8c1-652a-4670-be27-ad09a32302f7
date: 2026-12-04
session_id: 5407b8c1-652a-4670-be27-ad09a32302f7
model: claude-sonnet-5-5
harness: claude-code
machine: cf6e768835c7
---

# Astrolabe stops tracking and offering worktrees (CAM-2383)

## Context

The operator ruled that the app never makes, tracks or removes a worktree; agents manage their own (Linear CAM-2383; decisions doc number 12; both private, cited by number only). The fork still does two things against that rule:

- `defaults/mods/astrolabe-channel/main.js` keeps worktree state: `defaultChannel` writes `ownedTreePaths` and `keptDirtyWorktrees`, `createThreadRecord` takes a `worktreePath`, and `evaluateWorktreeCleanup` decides whether a worktree is kept or discarded.
- The astrolabe layout offers upstream's worktree actions in two menus.

Base: `origin/master` at `be61bec`. No layout file, `pane`, `sheet-pane` or Rust product code changes.

## What already does part of this

- **In the fork, the state being removed is read by nothing.** `evaluateWorktreeCleanup` and `createThreadRecord` are called only by `scripts/fork-mods.test.ts`. Nothing reads `ownedTreePaths` or `keptDirtyWorktrees`. The channel mod's comment says `astrolabe-needs-you` prompts for a kept dirty worktree, but `astrolabe-needs-you` never reads the channel file and has no such row.
- **forgectl already decides keep or remove for the worktrees of its own workers.** `cameronsjo/forgectl` at `7cf45846`, `internal/surface/worker/removal.go`: `RemovalBlockers` keeps a worktree with uncommitted, untracked or ignored files, unpushed commits, stashes, submodules or a detached HEAD, and `RemoveWorktree` runs `git worktree remove` without `--force`. Nothing removed here needs a replacement in the app.
- **Upstream offers worktrees with no way to turn the entries off.** Its `worktree` mod is opened from `menu`, `new-menu` and `sheet-side/menus.js`, and no layout key or setting turns those entries off: `menu` and `sheet-side/menus.js` show them when the space's folder is a git checkout, and `new-menu` always lists them. This change leaves the `worktree` mod and `menu` as upstream's.

## Where the astrolabe layout offers a worktree

| Surface | Code | Offers today |
| ---- | ---- | ---- |
| The tab bar's + menu | `defaults/mods/new-menu/main.js` | New worktree, Open worktree |
| The sidebar's space menu | `defaults/mods/sheet-side/menus.js`, `spaceItems()` | New worktree, Open worktree; Remove worktree on a linked checkout |
| `astrolabe-menu`, space entries | `defaults/mods/astrolabe-menu/main.js` | the same three; this layout never opens them (it opens its terminal menu for panes only) |
| An edited copy of the layout's frame from before 2026-12-04 (CAM-2354) | that frame's `spaces` list, which opens upstream's `menu` | the same three; **not covered by this change** |

Nothing else the layout draws offers one: the tab menu is upstream's `menu` tab case, which has no worktree entry; the `worktree` mod declares no palette entry; no key is bound; the app has no worktree command. The `worktree` mod itself can still be opened by name (`mod.open --name worktree` shows its New worktree dialog) or by another mod with props, on every layout; neither is an entry this layout offers. The destination for new checkouts is the `worktrees.directory` key in `settings.json` and is not part of the layout.

## Decision D1: Open and Remove worktree on this layout (ruled: C)

Ruled C by the orchestrator at the plan gate on 2026-12-04; the operator may overrule before merge.

The issue fixes New worktree. Remove is the app removing a worktree, with a `--force` delete of a dirty one. Open looks harmless and is not:

**Open worktree can create a worktree.** In `defaults/mods/worktree/main.js` (identical to upstream) the filter input's `submit` handler calls `go()` in every mode, and `work()` has no check for open mode, so it calls `create()`. A stubbed run of the shipped mod on 2026-12-04, with a filter matching no checkout and Enter pressed, ran `git worktree add -b no-such-checkout undefined/repo/no-such-checkout HEAD` and then `space.new` on that path (the path starts with `undefined` because open mode never reads the destination). Enter on a single-line input emits that `submit` event (`vendor/gpui-kit/crates/base/src/input/base/state.rs`, `crates/herdr-shell/src/entities.rs`). Not reproduced in a running app. Whether it also creates when a row matches, while the dialog is closing, is not established.

- **C. Hide all three on this layout.** Meets the ruling and leaves the `worktree` mod alone. Cost: no one-step way from this layout's menus into an existing checkout. Open folder (in the palette) opens its folder as a space, and `git worktree list` shows the paths. **Recommended.**
- **A. Hide New and Remove, keep Open, and guard the dialog** so open mode never calls `create()`. Keeps the one-step open and its list of checkouts. It needs the operator to lift "upstream's `worktree` mod is left alone", and adds a marked seam in `defaults/mods/worktree/main.js` and a test.
- **Not offered:** hiding New only, or keeping Open without the guard. Both leave a menu entry on this layout that can create a worktree.

Under C a person removes a checkout by closing its space (which keeps the folder) and running `git worktree remove <path>` from the repository's main checkout, without `--force`, or lets the agent that made it do it.

The tasks below are written for C. Under A: the Remove and New conditions stay and Open is not gated; the + menu loses 31 px instead of 62 (198 px with no agents listed); `astrolabe-menu` keeps Open and the code behind it, so the source scan can no longer cover that mod and is narrowed to the other Astrolabe mods; T2 gains the guard on the dialog's `submit` handler (`if (!this.opening) this.go(cx)`), a test that fires `submit` in open mode with a non-matching filter and sees no `worktree add`, and a staged break for it; `defaults/mods/worktree/` leaves the not-edited list and verification row 8; and the menu test names and expectations, the ledger entry, the agent note, the files list and the expected counts change to match.

## Goal

`astrolabe-channel` holds no worktree state, and on the astrolabe layout no menu offers a worktree action.

## Scope of "the astrolabe layout"

`layout()` gives mods the shown layout's tree but not its file name, and the + menu and space menu are upstream mods every layout shares. The check is `layout()?.terminal_menu === "astrolabe-menu"`: true for the shipped `astrolabe.json` and a copy of its current frame, false for `main` and every other shipped layout. The third "done when" line is therefore met without editing a layout file.

## Done when → change → check

| Done when (in this plan's words) | Change | Check |
| ---- | ---- | ---- |
| 1. The channel mod records no worktree path and makes no cleanup decision | T1 | `astrolabe-channel enforces Coordinator read-only policy and records no worktree state`; `no Astrolabe mod has worktree code` |
| 2. Needs you shows no kept-dirty-worktree prompt | None to remove: it was never drawn (see Approvals) | `no Astrolabe mod has worktree code` covers `astrolabe-needs-you` |
| 3. Nothing in the astrolabe layout offers New worktree | T2 | `the_astrolabe_plus_menu_offers_no_worktree` and `the_astrolabe_space_menu_offers_no_worktree`, both with `main.json` as the control; `astrolabe-menu: a space's menu has no worktree entry`; the T4 screen check |
| 4. The fork ledger says so | T3 | `git grep -n CAM-2383 -- docs/fork/CHANGES.md` |

## Approvals

**Removing the kept-dirty-worktree prompt removes no approval kind.** There is no such prompt in `astrolabe-needs-you`, and no relay kind for it. The relay (`cameronsjo/astrolabe` at `dc0af8a`) defines seven approval kinds, the seven the native card names in `kind_label` (`src/fork/astrolabe_card.rs`); the eighth label in `astrolabe-needs-you`'s `KIND_LABELS`, `form`, is for forms. None is about worktrees, so a relay cannot send one. If an item with an unknown kind did arrive, the native card (unchanged) would still draw it, labeled "Approval", with Review and Deny.

Where a pending relay approval is visible, before and after:

| Surface | Before | After |
| ---- | ---- | ---- |
| Sidebar needs-you block: the card, Review, Deny | shown | unchanged |
| Folded sidebar: the count | shown | unchanged |
| Dock badge (the background copy) | counts it | unchanged |
| Needs you pane | shows the card | unchanged |
| Review window (the only Approve) | opens from Review | unchanged |
| + menu, "Needs you" row | below Open worktree | the same row, directly below New space, 62 px higher on this layout |

No file that draws or answers an approval changes. `new-menu` is edited; its Needs you row only opens the pane.

## Loop

Loop: none — the change removes two stored keys, one function and menu entries, and creates nothing that outlives an action. What it leaves behind has a closer outside it: a channel file written earlier keeps two keys that nothing reads, and a checkout made earlier through these menus stays on disk until `git worktree remove`, or another layout's Remove worktree, removes it.

## Workarounds

4 workarounds, 4 on platforms the operator owns. Highest owned: scoping menu entries by the layout's terminal menu name, Kept reliability 1×1 = **1**, kept. Approval files no issues.

Minor: scoping by `terminal_menu` (1×1; no layout key turns a mod's menu entries off, checked by reading `Node` in `src/layout.rs` and `publish_layout` in `src/mods.rs`; a layout that renames its terminal menu gets upstream's entries, one that borrows `astrolabe-menu` loses them, and an edited copy of the old frame keeps upstream's space menu); the same one-line check in two menus (1×1; a mod cannot import another mod's code, per `docs/fork/CHANGES.md` § Astrolabe layout; each has its own Rust test); hiding Open along with New and Remove because upstream's dialog can create on Enter (1×1 on this layout; the stubbed run in D1; the `worktree` mod is not edited here); checking only the + menu's rows on screen, as a dialog (1×1; `mod.open` takes only a name, per `src/commands.rs`, so the space menu cannot be opened without a click; the Rust tests pin both menus and the operator checks the space menu).

## Alternatives declined

- **A layout key or block option that turns the entries off** — needs a layout edit, which this change may not make, and a key the app reads widens an upstream struct.
- **Fork clones of `new-menu` and `sheet-side`** — the layout would have to name a `sheet-side` clone, `sheet-tabs` names `new-menu` (another upstream seam), and `sheet-side` is a large mod to keep re-porting.
- **Scoping by the layout's name (`shared("layout")`)** — a copy of the astrolabe layout would get the entries back.
- **Hiding the entries on every layout** — the issue scopes this to the astrolabe layout.
- **A `typeof layout` guard in `new-menu`** — it would hide a lost import; one stand-in in upstream's `scripts/agents.test.ts` is smaller and fails loudly.
- **Deleting the two keys from channel files already on disk** — nothing reads them, and rewriting a file in the operator's folder is more than the change needs.

## Panel

Panel: plan-reviewer (conflicts and drift), plan-reviewer (task defects), red-team-reviewer, user-experience-reviewer (agent-doc sentences folded into its brief), owner-lens reviewer ran — 35 findings, 32 folded in, 3 declined (see Panel review — findings declined)

No security-posture seat: the change introduces, weakens and removes no security control. The channel mod's URL safety gate, its Coordinator read-only policy and the approval path are unchanged.

The panel's main finding, that Open worktree can create a worktree, changed D1's recommendation from "keep Open" to C. The rewritten tasks for C have not been through a second panel round.

## Panel review — findings declined

- **Cut the source-scan test as more than needed** — it is the only named check for the second "done when" line; kept, with a control and a simpler pattern.
- **Add a follow-up here for a design document in another repository that still describes the removed lifecycle** — outside this repository; handed to the orchestrator in the session report instead.
- **Track the space menu's keyboard selection by label, so a worktree row that arrives late cannot take the selected slot** — inherited upstream behaviour; under C this layout gets no late rows.

## Global constraints

- This change adds no path that makes, tracks or removes a worktree, and on a layout whose terminal menu is `astrolabe-menu` no menu offers to make or remove one. Other layouts stay as upstream's.
- Not edited: `defaults/layouts/`, `defaults/mods/pane/`, `defaults/mods/sheet-pane/`, `docs/fork/plans/2026-12-04-astrolabe-clean-room-build.md`, `defaults/mods/worktree/`, `defaults/mods/menu/`.
- Every fork line in an upstream-owned file is marked `FORK(astrolabe)` on or above it. A new import goes on its own line with the marker above it, so upstream's import lists stay untouched and upstream's tests still strip it.
- No approval or relay code changes. No security assertion in any test is removed or loosened.
- Rust runs and dev builds use an isolated home; never stop or restart the running app or `herdr-core`.
- Design rules: no key approves; a control with a hotkey or palette entry gets no button; "pane", never "tile".
- A later astrolabe layout tree (CAM-2380) keeps `terminal_menu: "astrolabe-menu"`, or this scoping stops applying to it, and adds no worktree entry of its own.

## Files to edit

| File | Owner | Change |
| ---- | ---- | ---- |
| `defaults/mods/astrolabe-channel/main.js` | fork | remove the worktree keys, parameter and function; fix the header comment |
| `defaults/mods/new-menu/main.js` | upstream | marked seam: import `layout`, hide the two worktree rows, shrink the menu 62 px |
| `defaults/mods/sheet-side/menus.js` | upstream (first fork lines) | marked seam: import `layout`, hide the three worktree entries |
| `defaults/mods/astrolabe-menu/main.js` | fork | drop the three space entries and the code only they used |
| `scripts/agents.test.ts` | upstream (has fork lines) | one marked `layout: () => null` stand-in |
| `defaults/AGENTS.md` | upstream | one inline note in the `worktree` mod's sentence |
| `docs/fork/CHANGES.md` | fork | the ledger entry below; the `astrolabe-menu` bullet |
| `scripts/fork-mods.test.ts` | fork | one test changed, two added |
| `src/mods/render_tests/fork_needs_you.rs` | fork, tests only | two tests added; no new seam in `render_tests.rs` |
| this plan | fork | checkboxes, probes, deviations |

## Pinned tests

- **Changed:** `astrolabe-channel enforces Coordinator read-only policy and dirty-worktree protection` becomes `... and records no worktree state`. It keeps every Coordinator assertion (read-only forced on over a tampered file, read-only sandbox, the four disabled tools) and the child thread's `threadChild` and 15-minute TTL. It drops the `ownedTreePaths` push and the three `evaluateWorktreeCleanup` expectations, which describe the removed function: one said a dirty worktree is not discarded, and after this change no Astrolabe mod has code that discards one. It adds `not.toHaveProperty` for the channel's `ownedTreePaths` and `keptDirtyWorktrees` and for the thread record's `worktreePath`, with a `worktreePath` passed in.
- **Changed, upstream's:** `a failed agent check keeps cached launchable agents ...` in `scripts/agents.test.ts` gains `layout: () => null` in its globals. No assertion changes.
- **No security assertion is removed.** The URL safety gate test and the "no shipped mod execs `astrolabe-ctl` to approve or deny" tripwire are untouched.
- **Added:** `no Astrolabe mod has worktree code`, `astrolabe-menu: a space's menu has no worktree entry`, `the_astrolabe_plus_menu_offers_no_worktree`, `the_astrolabe_space_menu_offers_no_worktree`.

## Ledger entry (`docs/fork/CHANGES.md`, § Astrolabe layout)

> Removed 2026-12-04 (Linear CAM-2383): worktree handling in Astrolabe. `astrolabe-channel` no longer records worktree paths or decides cleanup: `ownedTreePaths`, `keptDirtyWorktrees`, a thread record's `worktreePath` and `evaluateWorktreeCleanup` are gone. Nothing read them, so Needs you loses no row and no approval kind; a channel file written earlier keeps its two keys, which nothing reads. On a layout whose `terminal_menu` is `astrolabe-menu`, the + menu and the sidebar's space menu offer no New, Open or Remove worktree, and `astrolabe-menu` has none either. Open went with the other two because upstream's Open dialog can run `git worktree add` when Enter is pressed on a filter that matches nothing; other layouts keep all three, that behavior included. Upstream's `worktree` mod is unchanged. To open an existing checkout here, use Open folder; to remove one, close its space and run `git worktree remove <path>` without `--force`, or let the agent that made it do it. Keep on every sync and layout change: the astrolabe layout (and a tree that replaces it) keeps `terminal_menu: "astrolabe-menu"` and adds no worktree entry; a layout that renames its terminal menu gets upstream's entries, and one that borrows `astrolabe-menu` loses them; an edited copy of the frame from before CAM-2354 still opens upstream's space menu from its `spaces` list; re-porting `menu` into `astrolabe-menu` must not restore the entries. `new-menu`'s fixed height is upstream's 167 plus 31 for Needs you, minus 62 when the two worktree rows are hidden. Seams: `defaults/mods/new-menu/main.js` (upstream's), an added `layout` import line, the check, the two rows and the height; `defaults/mods/sheet-side/menus.js` (upstream's), the same import line, the check and the entries; `scripts/agents.test.ts` (upstream's), one `layout` stand-in; `defaults/AGENTS.md`, one inline note. `src/mods/render_tests/fork_needs_you.rs` pins the + menu and the space menu; `scripts/fork-mods.test.ts` pins `astrolabe-menu` and that no Astrolabe mod has worktree code.

## Agent note (`defaults/AGENTS.md`)

Inserted in the `worktree` mod's sentence, right after "to make one at once with that first tab" (the phrase wraps over two lines in the file):

```markdown
 (on a layout whose `terminal_menu` is `astrolabe-menu`, neither the space menu nor the + menu has a worktree entry; there, don't open this dialog: make and remove checkouts with `git worktree add` and `git worktree remove`, without `--force`, and show one as a space with `space.new {folder}`) <!-- FORK(astrolabe) -->
```

## Verification

Run from the worktree. Rust commands need `ZIG` set to a Zig 0.16 binary and the `vendor/ghostty` submodule (`git submodule update --init --depth 1 vendor/ghostty`). "Before" is `be61bec` on 2026-12-04, on macOS. If `master` has moved at pickup (an open PR adds tests to `scripts/fork-mods.test.ts`), merge it and take the "before" counts again. Rows 7 and 8 read commits, so they run after the build is committed.

| # | Command | Before | Expected after |
| -: | ---- | ---- | ---- |
| 1 | `bun install --frozen-lockfile` | installs | installs |
| 2 | `bun test scripts/fork-mods.test.ts` | 78 pass, 0 fail | 80 pass, 0 fail |
| 3 | `bun test --timeout 20000 scripts/fork-mods.test.ts scripts/fork/ scripts/agents.test.ts scripts/mod-storage.test.ts scripts/changes.test.ts scripts/files.test.ts scripts/palette.test.ts scripts/settings.test.ts scripts/default-layout-storage.test.ts` (the fork CI job) | 330 pass, 0 fail | 332 pass, 0 fail |
| 4 | `bun run test:scripts` | 248 pass, 0 fail | 248 pass, 0 fail |
| 5 | `cargo test --locked --features browser-webkit -p herdr-app mods::render_tests` | 62 passed, 0 failed | 64 passed, 0 failed |
| 6 | `GIT_CONFIG_GLOBAL=/dev/null cargo test --locked --no-fail-fast --features browser-webkit -p herdr-app -p herdr-shell` | `herdr-app` 1005 passed, 0 failed; `herdr-shell` 747 passed, 4 failed; 13 lines starting `warning` | `herdr-app` 1007 passed, 0 failed; no `herdr-shell` failure outside the 4; no more warnings |
| 7 | `scripts/fork/seams upstream/master` | 1339 added, 135 removed, 44 files, 233 markers | 45 files (`sheet-side/menus.js` is new to the list), more lines and markers |
| 8 | `git diff --exit-code origin/master...HEAD -- defaults/layouts defaults/mods/pane defaults/mods/sheet-pane defaults/mods/worktree defaults/mods/menu docs/fork/plans/2026-12-04-astrolabe-clean-room-build.md` | exit 0 | exit 0 |

Row 6's four local failures at the base are `dependencies::tests::package_dependencies_read_package_main_or_default_to_index_js`, `dependencies::tests::package_main_must_name_a_file_confined_to_the_checkout`, `engine::quickjs::module_lifecycle_tests::loading_an_application_fetches_its_manifest_git_dependencies` and `tests::render::a_readonly_script_editor_remains_selectable`. Without `GIT_CONFIG_GLOBAL=/dev/null` two more git-dependency fixtures fail (745 passed, 6 failed) on this machine. This change touches nothing under `crates/`, and the fork's `ci` workflow passed on `master` at `be61bec`.

## Live-state claims

| # | Claim the plan relies on | Probe (one read-only command) | Step that acts on it | At pickup | At the acting step |
| -: | ---- | ---- | ---- | ---- | ---- |
| 1 | The only shipped layout with a `terminal_menu` is astrolabe, set to `astrolabe-menu` | `git grep -n terminal_menu -- defaults/layouts` | T2 | not run | as claimed |
| 2 | `layout()` gives mods the shown layout's node, `terminal_menu` included | `git grep -nE -e 'pub fn publish_layout' -e 'pub terminal_menu' -- src` | T2, T4 screen check | not run | both symbols present |
| 3 | Only the channel mod and its test use the worktree names | `git grep -n -e keptDirtyWorktrees -e ownedTreePaths -e evaluateWorktreeCleanup -e createThreadRecord -- defaults scripts src` | T1 | not run | as claimed |
| 4 | `astrolabe-needs-you` mentions no worktree (control: `astrolabe-menu` does) | `git grep -c -i worktree -- defaults/mods/astrolabe-needs-you defaults/mods/astrolabe-menu` | Done-when 2 | not run | as claimed |
| 5 | New worktree is named by `new-menu`, `sheet-side/menus.js`, `astrolabe-menu`, `menu` and the dialog's own title, nowhere else in mods or frames | `git grep -n 'New worktree' -- defaults/mods defaults/frame` | T2 | not run | as claimed |
| 6 | The relay has no worktree approval kind | `git -C <astrolabe checkout> grep -n -A9 'enum ApprovalKind' origin/main -- crates/astrolabe-protocol/src/lib.rs` | Approvals | not run | as claimed |
| 7 | Upstream's three menus list the entries with no layout or settings condition | `git grep -n -B1 'New worktree' upstream/master -- defaults/mods/new-menu defaults/mods/sheet-side defaults/mods/menu` | T2 | not run | as claimed |
| 8 | The dialog's `submit` handler and `work()` have no open-mode check | `git grep -n -A6 -e 'on("submit"' -e 'async work(cx)' -- defaults/mods/worktree/main.js` | D1 | not run | as claimed |
| 9 | The `agents.test.ts` test that evaluates `new-menu` lists no `layout` among its globals (`tabs.test.ts`, which also evaluates it, has one) | `git grep -n -A15 'a failed agent check keeps cached' -- scripts/agents.test.ts` | T2 | not run | as claimed |
| 10 | `mod.open` can show the + menu in a dev build, as a dialog (the probe changes only the scratch app's view) | `<scratch root>/herdr-app do mod.open --name new-menu` | T4 screen check | not run | not run |

Probes 1 to 9 returned as claimed while planning. Probe 10 needs a running dev build and has not been run.

## Orchestrator

**Driver:** sonnet — no escalation triggers; small, specified edits in one serial run, and no security control changes.

**Estimate:** about 1.5 hours after D1 is ruled, most of it Rust build time.

## Tasks

### T1 — The channel mod holds no worktree state

**Files:** Modify `defaults/mods/astrolabe-channel/main.js`, `scripts/fork-mods.test.ts`.

**Dispatch:** In-context. **Report:** —

- [x] Change the channel test as § Pinned tests says. Add `no Astrolabe mod has worktree code`: read every `.js` file under `defaults/mods/astrolabe-*/` (assert more than four were read), drop whole-line `//` comments, and expect no match for `/worktree|ownedTree|keptDirty/i`; as the control, expect the same pattern to match `defaults/mods/worktree/main.js`. Run: both red.
- [x] Remove `ownedTreePaths` and `keptDirtyWorktrees` from `defaultChannel`, `worktreePath` from `createThreadRecord`, and `evaluateWorktreeCleanup` with its comment. Drop "+ lazy worktree lifecycle" from the header. The channel `version` stays 1: no shipped code reads the file's contents (`astrolabe.init_channel` only checks that it exists).
- [x] Run: the channel test green; the scan test stays red on `astrolabe-menu` until T2.

### T2 — The astrolabe layout offers no worktree action

**Files:** Modify `defaults/mods/new-menu/main.js`, `defaults/mods/sheet-side/menus.js`, `defaults/mods/astrolabe-menu/main.js`, `scripts/agents.test.ts`, `src/mods/render_tests/fork_needs_you.rs`, `scripts/fork-mods.test.ts`.

**Dispatch:** In-context. **Report:** —

- [x] Add to `fork_needs_you.rs`, using its `draw` and `draw_with` and `include_str!` of `astrolabe.json`, and name the menus in the file's doc comment:
  - `the_astrolabe_plus_menu_offers_no_worktree`: `mods/new-menu` on `main.json` shows New worktree and Open worktree with `.h[Number(229.0)]`; on the astrolabe layout it shows New space and Needs you, neither worktree row, with `.h[Number(167.0)]`.
  - `the_astrolabe_space_menu_offers_no_worktree`: `mods/sheet-side` with props `{"menu":"space","space":"s1"}` and setup `this.menu.git = 'linked';` shows New, Open and Remove worktree on `main.json`; on the astrolabe layout it shows Rename, Color and Close and none of the three.
- [x] Add to `fork-mods.test.ts` `astrolabe-menu: a space's menu has no worktree entry`: `items({ tab: "space", target: { id: "w1" } }, "linked")` has the labels Rename and Close; upstream's `menu` with the same input keeps New worktree and Remove worktree.
- [x] Run all three: red.
- [x] `new-menu/main.js`: add `import { layout } from "herdr";` on its own line under a marker. In `render`, under a marker, `const offersWorktrees = layout()?.terminal_menu !== "astrolabe-menu";`; add the two worktree rows only when it is true (marked); make the height's fixed part `offersWorktrees ? 198 : 136` and rewrite the comment above it: upstream's 167, plus 31 for Needs you, minus 62 without the worktree rows.
- [x] `sheet-side/menus.js`: the same import line and constant (in `spaceItems`), each marked; gate the New and Open entry and the Remove entry on it, marked.
- [x] `scripts/agents.test.ts`: add `layout: () => null,` to the globals of the test that evaluates `new-menu`, marked.
- [x] `astrolabe-menu/main.js`: the `space` case keeps Rename and Close. Remove what only the worktree entries used: `checkout`, `place`, the `git` state and its lookup, the `git` argument of `items`, the `worktree` branch in `choose`, its icon case, and the imports left unused. In the header comment, replace the line saying a command "worktree" opens the worktree dialog with one saying upstream's checkout entries are left out on purpose, pointing to the ledger.
- [x] Run: green, and verification rows 3 and 4.
- [x] Staged breaks, each alone from a copy kept inside the worktree and restored with `cp`: (a) put `keptDirtyWorktrees: []` back → the channel test and the scan test red; (b) `offersWorktrees = true` in `new-menu` → the + menu test red; (c) remove `new-menu`'s `layout` import line → the + menu test red; (d) `offersWorktrees = true` in `menus.js` → the space menu test red; (e) put a space worktree entry back in `astrolabe-menu` → its test and the scan test red. All green on the restored files.

### T3 — Docs

**Files:** Modify `docs/fork/CHANGES.md`, `defaults/AGENTS.md`.

**Dispatch:** In-context. **Report:** —

- [x] Add § Ledger entry above as the latest entry of § Astrolabe layout, and extend the `astrolabe-menu` bullet in that section: since CAM-2383 it has no worktree entries.
- [x] Insert § Agent note into `defaults/AGENTS.md`.

### T4 — Checks, screen check, polish, push

**Dispatch:** In-context. **Report:** —

- [x] Verification rows 1 to 6; fill the live-state cells.
- [x] Commit with explicit paths; verification rows 7 and 8.
- [ ] Screen check of the + menu's rows in a scratch home: `FRESH=1 scripts/browser-dev-run --background --webkit`, then through that root's `herdr-app`: `do layout.switch --name astrolabe`, `do mod.open --name new-menu`, `shot`. It shows Terminal, the agents list, New space and Needs you, and no worktree row. It opens as a dialog, so it shows the rows and that the running window gives mods the terminal menu name, not the popup's size. The scratch home does not isolate the relay, so the window may show real pending approvals: click nothing, keep the image out of the repo and the PR, delete it after reading, and quit with `do app.quit`. If `mod.open` or `shot` refuses, record it.
- [ ] Left to the operator, recorded as not run until done: right-click a space in a repository and one on a linked checkout; each shows Rename, Color and Close, with no blank area.
- [x] run the pre-PR polish pass over the branch; fold findings
- [x] Tick tasks, add Deviations, commit, push the branch, assert the remote head equals the local one, refresh the PR body with the results and the seam footprint.

## Follow-ups this change does not carry

- The Open worktree dialog's create on Enter affects every layout that offers it. Filed as CAM-2404; nothing goes to `herdrdev`.
- Whether other layouts, `main` included, should also stop offering worktrees is the operator's call. Recommended: not in this change.
- The astrolabe pane header shows the folder without the branch, so it does not show which worktree a session is in. The header follow-up from CAM-2354 is where that arrives.

## Deviations

- T4's screen check was not run on this branch. At the plan gate the orchestrator took it over, since a dev build shows real pending approvals, so no dev app was started and claim 10 stays unprobed. The right-click check stays with the operator.
- The live-state probes were not run at build pickup. Claims 1 to 9 ran after T2, against `origin/master` (the tree before this change; the branch was 0 commits behind).
- T1 and T2 went into one commit, `62236bf`, made before verification row 6 and the staged breaks. The docs followed in their own commit.
- The ledger entry cites Linear CAM-2404 for the Open dialog's create on Enter, which the planned text did not.
- Code review changed the planned doc text. The agent note passes `machine` to `space.new` (a script that omits it gets this computer), says where a new checkout goes, and names the three menus the check covers; the ledger says Open folder works on this computer only. D1's advice to use Open folder has the same limit.
- The docs pass added a second note to `defaults/AGENTS.md`: the `terminal_menu` bullet said other menus are unchanged, which is no longer so for `astrolabe-menu`.
- Declined from review: skipping the unread git probe in `sheet-side`'s space menu on the astrolabe layout (inherited, one probe per click, and it would add a line to an upstream file), and narrowing the no-worktree-code scan, whose broad match the plan pinned.

## Learnings

- Staged breaks: (a) and (e) each reddened their two `fork-mods.test.ts` tests; (b) and (d) each reddened their one render test; (c), the missing `layout` import, also reddened upstream's `shipped_initial_descriptions`.
- The render tests hand mods the layout file directly. That the running window publishes `terminal_menu` to mods is shown only by the screen check.
