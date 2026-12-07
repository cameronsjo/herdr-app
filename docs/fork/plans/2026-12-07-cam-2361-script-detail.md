# CAM-2361: script detail in the Asks panel (view and Skip)

Screen 21 of the Astrolabe design. This PR draws the script and its hash and offers Skip. Run is not in it: see "Run waits for Rust". Builds on the Asks panel (CAM-2359, PR #189).

## Shape

- A script row's Open closes the Asks popup and opens a wider one (1040 by 780, same corner), `props: { part: "script", name }`.
- Left, 380 px: the Scripts rows from shared `astrolabe.asks`. J/K or the arrows move, a click selects, Esc closes.
- Right: the selected script, from `forgectl desk status NAME --json --script` (10 s timeout; again on each select and after Skip). The name drawn is the status read's `item.name`, never the shared row's.
  - "Staged from DIR · runs in your home folder" (forgectl items start in `$HOME`; DIR is the stager's own report, labelled so).
  - Note: the item's `why`, else `what`.
  - The script, numbered, at most 400 lines, then "N more lines". Long lines wrap.
  - Hash line: "Hash matches the one recorded when it was queued" and the full sha256, or "This script changed after it was staged. It can't be run. Ask for it to be staged again." Hidden characters (`script_hidden_runes` > 0 or `script_utf8` false) get their own warning line.
  - A note where Run will go: "Run it from the desk dashboard (forgectl desk) for now."
- Text: script, `what`, `why`, `staged.*` and output go through a new `visible()` that keeps newlines and tabs and draws every other control, bidi or invisible character as a `\u{…}` escape. Nothing becomes a link.

## Skip and Ask

- Skip (click only): `forgectl desk skip NAME --reason "Skipped from the Asks panel" --json`. The dashboard's u brings an item back.
- Ask about it: focuses the stager's agent only when `staged.terminal` names a live agent in `agents()` that is not blocked (focus on a blocked agent hands it the next Enter). Otherwise disabled with a tooltip. It types nothing.

## Run waits for Rust

forgectl ADR-0016 (desk run from a non-terminal caller) bars any scripting path to `desk run` and asks the app to strip refused keys from forgectl's environment. Mod `exec` is a scripting path open to every mod and has no environment option, so Run must be a Rust control (as Allow is, `src/fork/astrolabe_modal.rs`) plus a forgectl marker that refuses mod `exec` children. That needs a session that can build and picture the app.

## Checks

- `bun test --timeout 20000 scripts/fork-mods.test.ts scripts/fork/`: pure rules in `rows.js` (`visible`, `scriptView`, `skipArgv`), and a repo-wide source check that no file under `defaults/mods/` passes `desk` then `run` to `exec`.
- Rust render test in `src/mods/render_tests/fork_asks.rs`: the detail with a matching hash and with a changed script.
- The look is unchecked against screen 21: cloud sessions can't build herdr-app.
