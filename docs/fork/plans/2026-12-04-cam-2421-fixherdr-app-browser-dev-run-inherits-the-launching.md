---
status: in-progress
next: "review at head and the ready flip by the orchestrator -> merge by the operator; later: T5 live scratch check not run (build brief forbade it)"
branch: cam-2421-fixherdr-app-browser-dev-run-inherits-the-launching
pr: "#176"
updated: 2026-12-06
approved_session_id: — (plan gate passed at 65a7137, by the orchestrating session)
date: 2026-12-06
session_id: 26776686-9eac-4ae5-b2cf-23b6c2dd532f
model: claude-sonnet-5-5
harness: claude-code
machine: cf6e768835c7
---

# A scratch dev build never reaches the launching terminal's core (CAM-2421)

## Context

`scripts/browser-dev-run` sets `HC_SESSION` and `XDG_STATE_HOME` for its scratch core and leaves every other `HC_*` variable the launching terminal had. A terminal inside Herdr carries `HC_TERMINAL_ID`, `HC_TERMINAL_SOCKET` and `HC_SCOPE`, and may carry `HC_SOCKET`, all naming the real core. The script's exit step runs `hc server stop`, and `--stop` runs it too. Nothing is known to have gone wrong; a scratch build's worker has so far cleared the variables by hand. The same issue records that `hc server status` once restarted a stopped scratch core, so it is not an "is it gone" check.

Source: Linear CAM-2421 (private; cited by id only). Base: `origin/master` at `2ab216d`.

## Goal

A scratch run's `hc` and app start from a clean `HC_*` environment, so the stop step can name only the scratch session; a stubbed dry run shows it; the docs say how to confirm a scratch core is gone without `hc server status`.

## What already does part of this

- `scripts/test-terminal-lifetime:8` unsets `HC_SOCKET HC_TERMINAL_ID HC_TERMINAL_SOCKET HC_SCOPE` before `sandbox up`; `scripts/bench.py:97` pops the same four from the environment it gives every `hc` and the app. These are the pattern; they leave `HC_SESSION` to the script that sets it.
- `scripts/browser-dev-run:30` already overwrites `HC_SESSION` with `hbd-<suffix>` before anything runs, so an inherited `HC_SESSION` never reaches `hc` today. The other four do.
- `tests/commands.rs:33` (upstream's) removes three of the four (not `HC_SOCKET`) for `herdr-app check`; that starts no core and is not in scope.
- Nothing in forgectl or upstream does this: upstream's `scripts/sandbox` is the same shape as `browser-dev-run` and has the same gap (below). `hc server stop` takes no `--session` or socket flag (`hc server stop --help` lists only `--json`), so the target is decided by the environment alone.

## Every core start and stop under `scripts/` (settled from code at `2ab216d`)

Variables `hc` reads, from its binary's strings: `HC_SOCKET`, `HC_SESSION`, `HC_SCOPE`, `HC_TERMINAL_ID`, `HC_TERMINAL_SOCKET` (precedence between `HC_SOCKET` and `HC_SESSION` is not measured; the fix does not depend on it).

`scripts/browser-dev-run`:

| Line | What | Reads | Inherited today |
|-:|---|---|---|
| 30-31 | exports `HERDR_APP_HOME`, `XDG_STATE_HOME`, `HC_SESSION=hbd-<suffix>` | sets them | `HC_SESSION` overwritten |
| 67 | `--stop`: `hc server stop` | `HC_SESSION`, `XDG_STATE_HOME`, and the other four | the four reach it |
| 129-130 | exit trap of a `FRESH=1` run: `hc server stop`, run by a `bash -c` child | same | the four reach it |
| 133, 136 | starts the app, which starts or finds its core | same | the four reach it |
| 55, 59 | `$cli status`, `$cli do app.quit` (the app's own control socket, by `HERDR_APP_HOME`) | `HERDR_APP_HOME` | none matters |

A non-`FRESH` run installs no exit stop (`stop_core=:`); only `--stop` stops the kept `hbd-dev` core.

Other scripts, by what they do:

| Script | Starts/stops a core | `HC_*` clearing | Verdict |
|---|---|---|---|
| `scripts/sandbox` (upstream's) | line 98 `hc server stop` in `down`; line 113 `hc` passthrough; starts the app at 82 | none; sets `HC_SESSION` at 27 | same flaw; **fixed here**, one marked line (Q2) |
| `scripts/test-terminal-lifetime`, `scripts/test-peek-paste` | through `sandbox` (`trap 'sandbox down'`) | lifetime clears four at 8; peek-paste none | covered once `sandbox` clears |
| `scripts/bench.py` | `hc server start` 363, `stop` 438, `status` 237 | pops four at 97, sets `HC_SESSION` | clean, no change |
| `scripts/default-layout-upgrade.ts` (upstream's) | `offlineHc` (line 25) spreads `process.env` through `env` (line 13) plus `HC_SESSION`; line 299 `offlineHc("server", "stop")` stops a core; lines 114 and the `machine add/rm` calls run `hc` directly; its `sandbox(...)` calls also pass `env` | none | same flaw; **fixed here**, one marked line that deletes the four from `env` (Q2). Linux-only: syntax-checked here, not run |
| `scripts/browser-daily`, `scripts/fork/daily-update` | quit the everyday app via its `app.quit`; no `hc server` | unset `HC_SESSION` and homes on purpose (they target the real app) | not applicable |
| `scripts/browser-live-checks`, `scripts/install-macos`, the `*.test.ts` | no core start or stop (they use `hc` only as a mod API or a discoverable binary) | n/a | not applicable |

Dry run of the current script, to show the flaw (a copy with `/tmp` swapped for a scratch folder, `hc` a recording stub, the bundle step a stub, the app a program that exits at once; the four variables set to made-up values): the stub's one `server stop` call, from the exit trap, recorded `HC_SOCKET=/made-up/core.sock`, `HC_TERMINAL_ID=t99`, `HC_TERMINAL_SOCKET=/made-up/terminal.sock`, `HC_SCOPE=made-up-scope`, and `HC_SESSION=hbd-<scratch suffix>`. `--stop` did the same with `HC_SESSION=hbd-dev`. The real `hc` was not on that run's `PATH`.

## Design

1. `scripts/browser-dev-run`, right after `cd`: `unset HC_SOCKET HC_TERMINAL_ID HC_TERMINAL_SOCKET HC_SCOPE HC_SESSION` with a comment saying why (the exit step stops a core). `HC_SESSION` is set again at line 30, so it is only for explicitness. The list is the issue's, not "every `HC_*`": `HC_*_MS`, `HC_INSTALL_DIR` and similar are timing and install knobs a person may set on purpose, and only these name a core or terminal.
2. `scripts/sandbox`, after its `HC_SESSION` export: the same unset of the four, on one line marked `# FORK(dev-scratch):` (upstream-owned file). `scripts/default-layout-upgrade.ts`, after `env` is built (line 13): one marked line, `for (const name of ["HC_SOCKET", "HC_TERMINAL_ID", "HC_TERMINAL_SOCKET", "HC_SCOPE"]) delete env[name]; // FORK(dev-scratch): …`; `offlineHc` and `sandbox()` both spread `env`.
3. `FRESH` roots honour `HBD_TMPDIR` (default `/tmp`): `mktemp -d "${HBD_TMPDIR:-/tmp}/hbd.XXXXXX"`. Not `TMPDIR`: macOS gives every terminal a 49-byte `TMPDIR`, which would turn every `FRESH` root into 59 bytes. The socket path inside a root is the root plus 60 bytes (`/state/herdr-core/hbd-XXXXXX/hbd-XXXXXX.holder.<8 hex>.sock`; measured: `/tmp/hbd.xXtzPd/…` is 75 bytes), so a root over 43 bytes (parent over 32, a trailing slash costs one more) breaks the 103-byte limit the script's comment names. After `mktemp`, a root over 43 bytes prints a warning naming the limit and `HBD_TMPDIR`, and the run goes on (the limit is not measured here, so it does not refuse). The kept `/tmp/hbd.dev` stays fixed: `scripts/browser-live-checks` and the docs name it.
4. Stopping a named scratch root: `HBD_ROOT=<root> scripts/browser-dev-run --stop` takes an existing root (a `FRESH` one) in place of `/tmp/hbd.dev` and stops its app and core from the cleaned environment; today `FRESH=1 --stop` makes a new empty root and stops a session that never existed, so a person falls back to a hand-typed `hc server stop`, which is the flaw. `HBD_ROOT` must be an existing directory named `hbd.*` (else exit 2), and the script's session is `hbd-` plus its suffix as before. The exit trap no longer sends the stop's output to `/dev/null`: it goes to the run's log, so a stop that fails leaves a line (the trap's silence is why a scratch core from 2026-12-04, `/tmp/hbd.xXtzPd`, still runs with its app gone; the cause is not established, the issue's `hc server status` restart fits its start time but is not proven; the operator's to stop).
5. `docs/browser-dev.md` § Try it, and the script's header: stopping and confirming a scratch run. Quit with `<root>/herdr-app do app.quit` (its exit trap stops the core), or `HBD_ROOT=<root> scripts/browser-dev-run --stop`; never a hand-typed `hc server stop`. Confirm with the process list, in three steps that tell "gone" from "wrong root": (a) `<root>/state/herdr-core/hbd-<suffix>/core.lock` must exist, else the root is wrong; it holds the core's socket path; (b) `lsof -t "$(cat <that core.lock>)"` prints the core's pid while it runs and nothing after it stops (a stopped core deletes its socket, so `lsof` errors on the missing file: that error is "gone", in zsh and bash alike when the path is quoted); (c) `pgrep -f -- "<root>/"` prints any process whose command line names the root, the app and a core's terminal holder (`herdr-core hold --socket <root>/…`) among them, and leaves its own `pgrep` out; ignore your own shell. WebKit's helpers and the test-page server (port 8765) carry no root: `lsof -iTCP:8765 -sTCP:LISTEN` shows the server. Terminals' holders outlive `server stop`: `hc kill` the terminals first, as `scripts/bench.py` does. Never `hc server status` for any of this: it restarts a stopped core. The `HBD_TMPDIR` note goes beside it.

## Done when → change → check

| # | Done when (issue, plus rulings) | Change | Check |
|-:|---|---|---|
| 1 | The script unsets the four (and `HC_SESSION`) before it starts or stops anything | T1 design 1 | `scripts/fork/browser-dev-run.test.ts`: the `FRESH=1` run and the `--stop` run each record exactly one `server stop`, and the stub saw none of the five made-up values |
| 2 | A test or dry run shows the stop step names only the scratch session | T2 | same tests: the recorded `HC_SESSION` is `hbd-` plus the root's suffix and `XDG_STATE_HOME` is `<root>/state`; no other `HC_*` name is set; a positive control proves the stub records argv and environment |
| 3 | The docs say to check the process list, not `hc server status` | T4 | `git grep -n 'server status' -- docs/browser-dev.md scripts/browser-dev-run` shows the warning; T5 runs the process-list check against a live scratch core (it must print the app, its helpers and the core's holder) and again after the quit (it must print nothing), so a check that cannot come back empty, or cannot see the core, fails there |
| 4 | The sweep's scripts are listed, and fixed when the change is the same | T1, T3, Q2 | table above; case 7 (`scripts/sandbox down`); case 8 (every `HC_*` name the sources mention is in the unset list or a reviewed list); `bun build --no-bundle scripts/default-layout-upgrade.ts` parses |
| 5 | `TMPDIR` question answered | T1 design 3, Q1 | tests: root under `HBD_TMPDIR`; warning on a long parent, none on a short one |
| 6 | `docs/fork/CHANGES.md` records it | T4 | diff; `bun test scripts/changes.test.ts` |

## Files this change edits

Fork-only: `scripts/browser-dev-run` (the unset, `HBD_TMPDIR` and its warning, header comment); `scripts/fork/browser-dev-run.test.ts` (new; `scripts/fork/` is what `fork-mods.yml` already runs on macOS, Linux and Windows, so no workflow edit, and the test skips on win32; `ci.yml` runs only `scripts/docs.test.ts`); `docs/browser-dev.md` (§ Try it); `docs/fork/CHANGES.md` (§ Updates and automation); this plan. The `fork-sync-paths` check gates `scripts/fork/**` only for a PR that would merge without a person (auto-merge on, or a `sync/*` or `claude/*` branch); this PR is neither, so it merges by hand as usual.

Upstream-owned, marked lines only: `scripts/sandbox` and `scripts/default-layout-upgrade.ts`, one `FORK(dev-scratch)` line each.

Not edited: `scripts/test-terminal-lifetime`, `scripts/bench.py` (already clear), the `justfile` (its comment names the fixed `/tmp/hbd.dev`, unchanged), any Rust, mod or layout.

CHANGES entry, to add under § Updates and automation:

> - `scripts/browser-dev-run` clears the launching terminal's `HC_SOCKET`, `HC_TERMINAL_ID`, `HC_TERMINAL_SOCKET`, `HC_SCOPE` and `HC_SESSION` before it builds, starts or stops anything, so a scratch run's exit step (`hc server stop`) can name only its own session (Linear CAM-2421, 2026-12). `scripts/sandbox` and `scripts/default-layout-upgrade.ts` (which stops a core at its end) clear the first four, one `FORK(dev-scratch)` line each in upstream files; the second is Linux-only and was syntax-checked, not run. A `FRESH=1` root is made under `HBD_TMPDIR` (default `/tmp`); a root over 43 bytes warns, since hc's socket path inside it gets 60 bytes more against a 103-byte limit. `HBD_ROOT=<root> --stop` stops a named scratch root from the cleaned environment (`FRESH=1 --stop` made a new empty one), and the exit trap's stop output now goes to the run's log. To confirm a scratch core is gone, read the core's socket and the process list (`docs/browser-dev.md`); `hc server status` restarts a stopped core. Test: `scripts/fork/browser-dev-run.test.ts`.

## Pinned tests this change touches

None changed; none deleted; no security assertion exists to lose. Added: `scripts/fork/browser-dev-run.test.ts` (macOS and Linux; skipped on win32). Each run uses `Bun.spawnSync` with an explicit environment: `PATH` of the stub folder plus `/usr/bin:/bin`, and `HOME` in a temporary folder, so the real `hc` cannot be reached and no `~/.cargo` is found. A copy of the script sits in a temporary tree beside a stub `scripts/browser-dev-bundle` and a `Cargo.toml` (the script `cd`s to its parent's parent). The bundle stub writes `$BROWSER_DEV_APP/Contents/MacOS/Herdr` (for a `FRESH` run `$root/Herdr Dev.app`), a program that exits 0 for every argument, so the seed's `status` loop ends at once instead of looping 30 s; `lsof` is a stub that reports the test-page port taken, so nothing is served. Runs are foreground (never `--background`, which records the stop after the script exits), each with a 20 s timeout. The `hc` stub appends argv and the seven `HC_*` / state variables to a log. Cases:

1. Positive control: the stub records argv and environment when called directly.
2. A `FRESH=1` run with the five variables set to made-up values: exactly one `server stop`; none of the five made-up values; `HC_SESSION=hbd-<suffix of the root>`; `XDG_STATE_HOME=<root>/state`.
3. `HBD_ROOT=<a made root> --stop`, the same, with `HC_SESSION` taken from that root's suffix; and `HBD_ROOT` naming a missing folder, or one not named `hbd.*`, exits 2 with no `hc` call. The kept `/tmp/hbd.dev` is never run: the test's copy of the script has that string replaced by a temporary path, and the test asserts the copy no longer contains it (a bare run's `app.quit` would reach a real app). Every other case sets `FRESH=1` or `HBD_ROOT`. The child environment is built from scratch, not from `process.env`.
4. The root is under `HBD_TMPDIR`.
5. A parent that makes the root over 43 bytes (the test's own temporary folder is that long on macOS, so cases 2-4 print the warning too and must not assert silence) prints the warning and the run still goes on.
6. A short parent (`/var/tmp/…`, skipped if unwritable; the test removes the root it makes) prints none; the only case that may assert no warning.
7. `scripts/sandbox down` under a sandbox name the test makes unique and asserts is set before it runs (`down` removes `/var/tmp/herdr-app-<name>`, absent here): one `server stop`, `HC_SESSION=herdr-app-<name>`, none of the four.
8. Tripwire: every `HC_` name that `git grep -ohE 'HC_[A-Z_]+' -- src scripts tests defaults` finds is in the script's unset list or in a short reviewed list in the test of names that pick no core or terminal (`HC_BUNDLE_ONLY`, `HC_INSTALL_DIR`, `HC_IS_THE_CORE`, `HC_VERSION`); a new `hc` variable then fails the test until someone classifies it.

## Loop

Loop: none — the change adds no queue, flag, claim or lease. A `FRESH` root already outlives its run and `--stop` never removes it (eight sit in `/tmp` on this machine); that is unchanged and not this issue's.

## Workarounds

2 workarounds, 0 on a platform this PR can change. Highest: the environment-only target, Kept 3.

| Workaround | Limit, checked by | Owner | Kept | Fixed | Route |
|---|---|---|---|---|---|
| Clear the variables in each script that starts or stops a core | `hc server stop` has no session or socket flag (`hc server stop --help`) and picks its target from the environment; a variable `hc` adds later is not on the list; a `socket` key in `$XDG_CONFIG_HOME/herdr-core/config.toml` (the binary names it; absent on this machine today) also picks a core, and the script leaves `XDG_CONFIG_HOME` alone because the app's own settings live under it (Q3) | upstream (`herdr-core`'s `hc`) | reliability 1×3 = 3 | n/a (no flag can be added from this repo) | kept — mitigated by Task 2: case 8 fails when a new `HC_` name appears in the sources unclassified (it sees names the repo mentions, not names only `hc` reads) |

Minor: a 43-byte root budget with a warning, not a refusal (the OS's 103-byte socket-path limit, 1×1 = 1).

## Alternatives declined

- **Clear every `HC_*`** — also drops `HC_*_MS` timing knobs and `HC_INSTALL_DIR` a person may set on purpose; the five named are the ones that pick a core or terminal.
- **Refuse to stop unless `HC_SESSION` starts `hbd-`** — a check on a value the script itself just set; friction with no case it catches.
- **Honour `TMPDIR`** — measured to break every `FRESH` run on macOS (Q1).
- **Refuse a long root** — the 103-byte limit is the script's own comment, not measured here; a warning keeps a wrong number from blocking work.
- **A `--session` flag on `hc server stop`** — a change to the operator's core, not this repo.

## Live-state claims

| # | Claim | Probe | Step | At pickup | At the acting step |
|-:|---|---|---|---|---|
| 1 | Only `browser-dev-run` (67, 129), `sandbox` (98), `bench.py` (237, 363, 438) and `default-layout-upgrade.ts` (299, `offlineHc("server", "stop")`) start or stop a core | `git grep -n 'hc server\|"server"' -- scripts` | T3 | holds (the reviewer found the fourth; the first draft missed it) | |
| 2 | `bench.py:97` and `test-terminal-lifetime:8` clear the four | `sed -n 97p scripts/bench.py; sed -n 8p scripts/test-terminal-lifetime` | T1 | holds | |
| 3 | `hc server stop` has no session or socket flag | `hc server stop --help` | T1 | holds | |
| 4 | The current script sends the four to `hc server stop` (the flaw) | the stubbed dry run above | T2 | reproduced | red before the fix, green after |
| 5 | A root is 60 bytes short of its socket path, and macOS `TMPDIR` is 49 bytes | `echo ${#TMPDIR}`; `find /tmp/hbd.*/state -name '*.sock'` | T1 | holds (49; 75 = 15 + 60) | |
| 6 | The 103-byte socket limit | the script's comment (line 28); `hc`'s error text names `HC_SESSION` | T1 | unmeasured | warn only |
| 7 | `lsof -t <socket path from core.lock>` lists a live core's pid, and a stopped core leaves `core.lock` but no socket file | read-only `lsof -t` on `/tmp/hbd.xXtzPd`'s sockets and `cat` of `core.lock` in two trees; T5 repeats it live | T5 | holds (red-team reviewer: `98707 98959` on the live tree; 8 of 9 trees stopped, lock kept, no socket) | |
| 8a | A scratch core from 2026-12-04 still runs: core 98707 and holder 98959 for `/tmp/hbd.xXtzPd`, its app gone since 13:40 | `ps -o pid=,lstart=,command= -p 98707,98959` | report | holds; not touched, the operator's to stop | |
| 8 | `/tmp/hbd.dev`'s dev app may be running | the tests never use it; `ps` | T2 | not touched | |
| 9 | Free disk over 40 GB | `df -h /` | T5 | 278 GiB | |

## Verification

Run from the worktree with the `HC_*` variables unset (`env -u HC_SOCKET -u HC_TERMINAL_ID -u HC_TERMINAL_SOCKET -u HC_SCOPE -u HC_SESSION`). Before = `2ab216d`, 2026-12-06, macOS. No Rust changes, so the cargo suites are not rerun.

| Command | Before | After (expected) |
|---|---|---|
| `bash -n scripts/browser-dev-run scripts/sandbox` | rc 0 | rc 0 |
| `shellcheck scripts/browser-dev-run` | 1 finding (SC2015, info, line 50) | the same one |
| `shellcheck scripts/sandbox` | 2 findings | the same 2 |
| `bun test scripts/fork/browser-daily-running.test.ts scripts/changes.test.ts scripts/docs.test.ts` | 19 pass, 0 fail | 19 pass |
| `bun build --no-bundle scripts/default-layout-upgrade.ts` | parses (rc 0) | parses |
| `bun test scripts/fork/browser-dev-run.test.ts` | no such file | 8 pass |
| `bun test` | 570 pass, 1 fail, 1 error (`scripts/api-lock.ts` cannot find `typescript`; no `bun install` here) | 578 pass, same 1 fail, 1 error |
| `scripts/fork/seams upstream/master` | 1378 added, 130 removed, 46 files; 159 fork-only; 248 markers | 1380 added (one line in each of `sandbox` and `default-layout-upgrade.ts`), 130 removed, 48 files; 161 fork-only (the test and this plan); 250 markers |

Staged breaks (copy to the scratch folder, break, run `bun test scripts/fork/browser-dev-run.test.ts`, restore with `cp`, confirm green): (a) remove the unset from `browser-dev-run` → cases 2 and 3 red, naming the leaked variables; (b) unset only `HC_SOCKET` → cases 2 and 3 red for the other three; (c) remove the `sandbox` line → case 7 red; (d) remove the warning → case 5 red; make it unconditional → case 6 red; (e) make the `hc` stub record nothing → case 1 red and cases 2, 3, 7 red (each asserts exactly one recorded call, so a stub that never runs cannot pass); (f) add an unclassified `HC_FUTURE` mention under `src/` → case 8 red; (g) the process-list recipe in the docs run once against a root with nothing left must print nothing (T5 does this; a recipe that matches itself fails here). Case 8 leaves out its own file and the docs.

## Tasks

- [x] **T1** `scripts/browser-dev-run`: the unset, `HBD_TMPDIR`, the warning, `HBD_ROOT` for `--stop`, the exit trap's output left in the log, the header comment. `scripts/sandbox` and `scripts/default-layout-upgrade.ts`: the marked lines.
- [x] **T2** `scripts/fork/browser-dev-run.test.ts` per § Pinned tests; staged breaks (a)-(f).
- [x] **T3** Sweep recheck: `git grep -n 'hc server\|"server"' -- scripts` lists only the scripts in the table.
- [x] **T4** `docs/browser-dev.md`, `docs/fork/CHANGES.md`; `bun test scripts/changes.test.ts`.
- [ ] **T5 (not run: the build brief forbade a scratch app and any real `hc`; see Deviations)** One scratch check: `df -h /`; `FRESH=1 HBD_TMPDIR=<a folder of 32 bytes or fewer, writable by this shell> scripts/browser-dev-run --background --webkit` with the five variables cleared; take the root from the `home:` line; with the app up, the docs' three steps show the core's pid and the processes naming the root (positive control); `<root>/herdr-app do app.quit` (the exit trap stops the core, with no hand-typed stop); the same steps show no core pid and no process (staged break (g)), and the log holds the stop's output. If the core remains, that is a finding: stop it with `HBD_ROOT=<root> scripts/browser-dev-run --stop` and report that the trap alone was not enough. Never `hc server status`. The scratch home does not isolate the relay: click no approval.
- [ ] Pre-PR review and polish pass over the diff, commit with explicit paths, push, assert the remote head, refresh the PR body.

**Driver:** sonnet — a small shell and docs change with a stubbed test; the same cos worker builds it after the gate.

## Pending relay approvals: where they show, before and after

This change moves and changes nothing that shows an approval. Before and after: a pending relay approval shows in the astrolabe needs-you surfaces and `astrolabe-status` (`docs/fork/CHANGES.md` § Astrolabe approvals). A scratch app still shares the relay with the real one; T5 clicks nothing.

## Questions handed up

- **Q1. `TMPDIR`.** Recommendation: add `HBD_TMPDIR` (default `/tmp`) and not `TMPDIR`: `TMPDIR` is 49 bytes on this Mac and would push every `FRESH` root over the socket-path budget. The test needs it to stay out of `/tmp`; a worker whose shell forbids `/tmp` still needs a folder of 32 bytes or fewer to avoid the warning (`/var/tmp` fits; a worktree path does not). On a no, the script keeps `/tmp` and the test removes the roots it makes there.
- **Q2. `scripts/sandbox` and `scripts/default-layout-upgrade.ts` are upstream's.** Both share the flaw (the second stops a core at line 299). Recommendation: fix both with one marked line each, as the ruling says (each adds a sync seam, recorded in the ledger). The second is Linux-only and is only syntax-checked here. On a no, each becomes a follow-up the orchestrator files, and the CHANGES entry drops its sentence.
- **Q3. `socket` in `$XDG_CONFIG_HOME/herdr-core/config.toml`.** `hc` can take its socket from there; no such file exists on this machine, and the script inherits `XDG_CONFIG_HOME` because the app's own settings live under it. Recommendation: record it as the known gap (Workarounds), do not point `XDG_CONFIG_HOME` at the scratch root (the dev app would lose the operator's settings); revisit if that file ever appears.

## Panel

Panel: plan-reviewer, red-team-reviewer ran — 22 findings, 20 folded in, 2 not (see below)

Main corrections folded in: the "is it gone" recipe matched its own `grep` and read a wrong root as gone (now `core.lock`, `lsof` on its socket path, `pgrep`, three outcomes); the hand-typed `hc server stop` in T5 and the docs, which reintroduced the flaw, became `HBD_ROOT=<root> scripts/browser-dev-run --stop` and a trap that logs its stop; `scripts/default-layout-upgrade.ts` stops a core at line 299 and is fixed here; the test moved to `scripts/fork/` so `fork-mods.yml` runs it, skips on win32, runs foreground with an app stub that exits 0 and a hermetic environment, and never reaches `/tmp/hbd.dev`; case 8 pins new `HC_` names; the seam arithmetic and the 32-byte parent limit were corrected; the length warning and the config-file gap were scored.

## Panel review — findings declined

- **Ship the "is it gone" check as a script mode (red-team I1)** — more script than this issue needs; the three steps are prose with a live positive and negative control in T5, and the one hazard that mattered (stopping a root) now has `HBD_ROOT`.
- **Point `XDG_CONFIG_HOME` at the scratch root (red-team N6)** — the dev app's own settings live under it; recorded as a known gap and Q3.

## Plan gate rulings

By the orchestrating session, under the operator's standing word, at `65a7137`: Q1 accepted as recommended (`HBD_TMPDIR`, the non-blocking warning, `HBD_ROOT=<root> --stop`, the 43-byte arithmetic in `docs/browser-dev.md`); Q2 yes, one marked line in each upstream script, each in the CHANGES entry, the second said plainly to be syntax-checked only; Q3 recorded as a known gap, no change. The scratch core from 2026-12-04 (98707, 98959) is left alone: not stopped, signalled or queried. Every run of the script in the build phase is the stubbed dry run.

## Build results

Measured at the build head, macOS, with the five `HC_*` variables unset:

| Command | Before (`2ab216d`) | After |
|---|---|---|
| `bash -n scripts/browser-dev-run scripts/sandbox` | rc 0 | rc 0 |
| `shellcheck scripts/browser-dev-run` | 1 finding (SC2015, info) | the same 1 (line 69) |
| `shellcheck scripts/sandbox` | 2 findings | the same 2 |
| `bun build --no-bundle scripts/default-layout-upgrade.ts` | rc 0 | rc 0 |
| `bun test scripts/fork/browser-daily-running.test.ts scripts/changes.test.ts scripts/docs.test.ts` | 19 pass | 19 pass |
| `bun test scripts/fork/browser-dev-run.test.ts` | no such file | 12 pass |
| `bun test` | 570 pass, 1 fail, 1 error (`typescript` not found) | 582 pass, the same 1 fail, 1 error |

Staged breaks, each restored with `cp` and the file's hash checked, then the suite green (12 pass). Counts below are from the final run, after the polish round:

| Break | Red |
|---|---|
| (a) the unset removed from `browser-dev-run` | 4 fail: the `FRESH` exit step, the named-root `--stop`, the trailing-slash `--stop`, the `HC_` tripwire |
| (b) only `HC_SOCKET` unset | the same 4 |
| (g) the stop step names `hbd-other` | 3 fail: the `FRESH` exit step, the named-root `--stop`, the trailing-slash `--stop` |
| (c) the `sandbox` line removed | 1 fail: `sandbox down` |
| (d1) the warning removed / (d2) unconditional | 1 fail each: the long-root warning / the short-root silence |
| (e) the `hc` stub records nothing | 6 fail: the positive control, the `FRESH` exit step, the named-root and trailing-slash `--stop`, the long-root case, `sandbox down` |
| (f) an unclassified `HC_FUTURE_SOCKET` mention under `scripts/` | 1 fail: the tripwire |
| (h) the `HBD_ROOT` name check removed | 1 fail: the refusals |
| (i) the trailing slash not stripped | 1 fail: the trailing-slash `--stop` |
| (j) a failed `hc server stop` still prints the success line | 1 fail: the failed-stop case |
| (k) the exit trap's stop output sent to `/dev/null` again | 1 fail: the `FRESH` exit step (the log must hold the stop's output) |

The docs' three-step recipe was run against a stand-in (a `python3` holder on a socket in a throwaway `/var/tmp` root, its argv naming the root): empty before it started, the holder's pid from both `lsof` and `pgrep` while it ran, empty after it stopped, and step (a) said "wrong root" for a root with no `core.lock`.

## Deviations

- **T5 not run.** The build brief forbids running the real `hc` against anything or starting a scratch app: every run of the script was the stubbed dry run. So the live positive and negative control of the docs recipe against a real scratch core, and the question of whether the exit trap alone stops a scratch core, are unchecked (the recipe was checked against a stand-in holder, above). Staged break (g) of the plan (the recipe against a live root) is therefore not run; the plan's letters (g) and (h) map to "the stop names another session" and "the `HBD_ROOT` name check" here.
- **Twelve tests, not eight:** the plan's case 3 became several (the named-root `--stop`, the trailing-slash `--stop`, the failed-stop case, the `HBD_ROOT` refusals, absolute-path-only for `HBD_ROOT` and `HBD_TMPDIR`), and case 4 (root under `HBD_TMPDIR`) is its own. `bun test` is 582 pass, not 578.
- **`--stop` shows hc's output and reports a failed stop.** `--stop` mode drops its `>/dev/null 2>&1`; a failed `hc server stop` prints and exits 1 instead of printing the success line (review finding). The exit trap appends the stop's output to the log file, not down the pipe to `tee`: a Ctrl-C that kills `tee` first could otherwise SIGPIPE the stop (security review nit).
- **Polish round (review, security and performance arms, three fresh reviewers):** no Critical. Folded in: the trailing-slash `HBD_ROOT` was refused (the strip ran after the name check); `HBD_ROOT` and `HBD_TMPDIR` must be absolute (the script `cd`s to the repo root first); the 43-byte length counts bytes, not characters; the `hc kill` docs line now gives the cleaned-environment form; the docs name `~/.config` for an unset `XDG_CONFIG_HOME` and soften the claims no live scratch core has checked; the tripwire test says it covers this repo's sources only. Not applied: an owner check on `HBD_ROOT` (`[ -O ]`; a single-user machine, the kept `/tmp/hbd.dev` has the same exposure before this change), refusing `FRESH=1 --stop` without `HBD_ROOT` (the plan declined it), `hbd.a.b` taking the suffix after the last dot (the state folder is per root), a check that `default-layout-upgrade.ts` covers a new variable (syntax-checked only). Performance arm: clean.
- **`bun build --no-bundle` parse is all that was run on `scripts/default-layout-upgrade.ts`**: it is Linux-only (`process.platform` is asserted) and was not executed.
- **Seam arithmetic** is measured after the commit and reported in the PR body and the build report (the script counts committed files only).

## Learnings

- A shell variable holding a command (`E="env -u …"`) does not word-split in zsh, so the verification command exited 127 without running `bun test`, and the exit code had to be read before the count. Write the `env -u` words out.
- `pgrep -f` leaves itself out where `ps | grep` does not, and `lsof -t <socket>` is empty for a stopped core and for a wrong root alike; only `core.lock` tells them apart.
