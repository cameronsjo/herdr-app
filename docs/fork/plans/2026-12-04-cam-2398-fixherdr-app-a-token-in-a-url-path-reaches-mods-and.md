---
status: built
next: "Orchestrator: fresh Opus security review of the diff at the PR head -> merge by the operator"
branch: cam-2398-fixherdr-app-a-token-in-a-url-path-reaches-mods-and
pr: "#175"
updated: 2026-12-05
approved_session_id: 461c228d-f3d8-4655-913c-85e50bf349e8 (plan gate passed at a3ddc58)
date: 2026-12-04
session_id: 461c228d-f3d8-4655-913c-85e50bf349e8
model: claude-opus-5-5
harness: claude-code
machine: 7eca6a4b1269
---

# A browser page's address leaves the browser module as scheme and host only (CAM-2398)

## Context

`public_url` (`src/browser/mod.rs:340`) removes a url's userinfo, query and fragment and keeps its path. A token carried in the path (a magic link such as `/login/<token>`, a signed download link) therefore reaches every surface that function feeds: mods' `browsers()` and `panes()`, `herdr-app ls` and `herdr-app status`, the logs, and the browser bar's address field (a mod). Its doc comment says magic links stay out of reach. While agent access is on, `browsers()` and `herdr-app ls` give the whole url, query included (`src/browser/registry.rs:91-96`).

The bar (`defaults/mods/sheet-pane/browser.js`, `address()`) sends anything that is not a scheme url, a dotted host or `localhost`/`127.0.0.1` to DuckDuckGo, so a pasted token or a dotless `host:port` goes out as a search query; and any string with a `.` in its first segment, a pasted JWT included, is opened as `https://<it>`, which sends it to the DNS resolver.

The plan panel found a third route this issue did not name: the saved tab tree, whole url included, is mirrored to herdr-core and readable there (§ Residuals, Q1).

Sources: Linear CAM-2398 and the orchestrator's rulings of 2026-12-04 (host only; the bar holds back what is not clearly a url or plain words, and says so). The issue is private; this plan cites it by id only. Found by the security review of the bar's code during CAM-2393 (`docs/fork/plans/2026-12-04-cam-2393-new-pane-header-browser-bar-move.md` § Deviations).

Base: `origin/master` at `e9c246d`.

## Goal

Every url the browser module hands to a mod, the CLI or a log is `scheme://host[:port]` (or a bare `scheme:`), whatever agent access says; a title that is a url goes out as its authority, and the url's path, path segments and query values of 8 or more characters are cut from any title; the browser bar opens only strings that are clearly urls, searches only plain words, and holds back the rest with a note and a `Search` button. What persisted state still carries (the mirrored tab tree, layout files) is named as a residual, not claimed closed.

## Prior art: what already does part of this

- `src/browser/agent.rs:68` `origin()`: `scheme://host[:port]`, lowercased, userinfo dropped. The consent dialog already names only this (`agent::site`, `src/browser/native.rs:297`). It ends the authority at `/ ? #` but not `\`. Q5 covers whether it and `public_url` share one parser.
- `src/browser/translate.rs:369` `origin()`: the same, for CDP frames sent to an agent (returns `://` for a url with no authority, a CDP contract). Not a mod surface; unchanged.
- `src/browser/block.rs:66-79` `mod_props`: a browser block's `url` never reaches mod instance props. Unchanged.
- `src/browser/mod.rs:352-427` `public_title` (`url_title_cut` + `without_url_secrets`): the title rule this plan extends.
- `src/browser/agent.rs:55` `loggable`: every url in a log line goes through `public_url`, then `log_safe`. It inherits host-only.
- `defaults/mods/browser-prototype/main.js` `shownUrl`: a JS copy of the old rule over `panes()`' already-cut url. Left as is; comments corrected.
- The estate's other CLI readers of `herdr-app ls` (forgectl and a decisions tool) read pane ids, not browser urls.

## The rule

`public_url(url)`:

- The scheme is the text before the first `:`, and must match `^[A-Za-z][A-Za-z0-9+.-]*$`; otherwise the result is the empty string.
- When the rest starts with `//`: `scheme://host[:port]`. The authority ends at the first `/`, `\`, `?` or `#`; userinfo up to the authority's last `@` goes. Case kept. No trailing slash.
- `about:blank` → `about:blank`.
- Anything else → `scheme:` (`mailto:x@a.test` → `mailto:`, `data:text/plain,MADEUPPATHTOKEN0001 x://y` → `data:`, `blob:https://a.test/MADEUP` → `blob:`).

`public_title(title, url)`:

- `url_title_cut` takes the page's path from the raw url (after the authority, before `?`/`#`), not from `public_url`, so its `has_path` detector keeps working.
- A title judged url-shaped by the three shape detectors (starts with the host, ends its head with the path, reads as a url) goes out as its authority: the text up to the first `/`, `\`, `?`, `#` or whitespace, a leading `scheme://` kept, `userinfo@` dropped. `127.0.0.1:18766/notitle.html?code=…` → `127.0.0.1:18766`.
- New detector, any url: a title with no whitespace whose text before its first `/` is a strict hostname (§ The bar's host test) with an optional port is cut to that authority. It catches an untitled page's stale title after a redirect to another host, which the three detectors miss because they compare with the current url.
- The `carries_query` detector keeps today's behavior (the query comes out; the rest of the title stays).
- `without_url_secrets` also takes out, wherever they appear, matched as they are and unescaped: the url's path when it is 8 or more characters, each path segment of 8 or more characters, and each query value of 8 or more characters. These are the url's own pieces, not a guess at what a token looks like; the length floor keeps short segments (`/a`, `/en`, `docs`) out of ordinary titles. Two limits follow from it: an 8-or-more-character lowercase segment (`/settings`, `/dashboard`) is cut from a title that contains it in the same case, which damages the title but leaks nothing; a path code of 6 or 7 characters stays in a title.
- Other titles pass as they are.

## What each surface gets

| Surface | Reader | Gets today | Gets after |
|---|---|---|---|
| `browsers()` url, title (`Entry::json`, `registry.rs:91`) | every mod | path kept; whole url and raw title while agent access is on | host only, always |
| `panes()` url, title of a browser pane (`fork_pane_json`, `fork_browser.rs:857`) | every mod | an open page's from `browsers()`; a closed one's saved url via `public_url` | host only |
| `herdr-app ls`, `herdr-app status` (`Entry::json`, `browser_status`, `fork_browser.rs:169`) | anything with the socket | as `browsers()`; an open page's url passed through | host only; `browser_status` also runs `public_url` over an open page's url |
| Log lines (`agent::loggable`) | the log file | path kept | host only |
| Browser bar address field (`sheet-pane/browser.js`, a mod) | the person; the mod | `browsers()`' url | host only |
| `browser-prototype` placeholder (a mod) | the person; the mod | `browsers()`/`panes()`' | host only |
| Fallback placeholders drawn in Rust (`native.rs:350-355`, `off.rs:110`) | the person; `herdr-app shot` renders them for any control-socket client | whole url, raw title | `native.rs`: host and `public_title_after` (T0 N5); `off.rs`: host (polish security I1) |
| Consent dialog (`agent::site`) | the person | origin | unchanged |
| Mod instance props (`mod_props`) | mods | no url | unchanged |
| `browser.navigate`/`open` replies | the caller | the url the caller sent | unchanged |
| CDP to an attached agent (`translate.rs`) | an agent with access on | whole url | unchanged |
| The mirrored tab tree in herdr-core | anything that can already read the person's files or the core socket; it travels to remote machines' cores | whole url, query included, as saved by `save_browser_url` | unchanged: residual R1, Q1 |
| `layout()` for a browser block in a layout file | every mod | the url the file was written with (never rewritten, `fork_browser.rs:658`) | unchanged: residual R2 |
| Files on disk (the mirrored tab tree's local copy, layouts, browser history) | mods via `readTextFile` and `exec`, any process as the person | whole url | unchanged: residual R1 |

What the host API gives a mod after this change: no browser url or title other than host only. What it does not stop: a deliberate read of persisted state (R1, R2). Under ADR-0046 (guards stop accidents, not adversaries) this change stops the accident (an agent, script or mod echoing a token it was handed by `ls`, `browsers()` or a log); Q1 asks whether the mirrored copy, which also travels to other machines' cores, needs closing too.

What each consumer loses:

- The person's bar shows `https://example.test` where it showed `https://example.test/docs/page`. Select-all and copy in the bar gives the host, not a shareable link; the page's own context menu ("Copy link") and `browser.open_external` still reach the whole url. Enter on the unchanged field does nothing (T3), so it never jumps to the host's root.
- A mod or script that keyed on a page's path sees the host only (none shipped: `git grep -n -P '\.url\b' -- defaults/mods tests scripts` finds only the bar, the placeholder, `astrolabe-channel`'s own opens and win98's terminal links; `tests/fixtures/kitchen-sink/main.js:441` only calls `browsers()`).
- `scripts/browser-daily pages` lists hosts.
- An agent with access on reading `herdr-app ls` sees the host and tells two pages on one host apart by title and pane; it reads the whole url over CDP (`Page.getNavigationHistory`, `Page.getFrameTree`; `Target.getTargets` is refused, `src/browser/agent.rs:1675`).
- A log line names the host only.

## The bar: open, search or hold

Where it decides today: `address(text)` in `defaults/mods/sheet-pane/browser.js:20-30`, called from `go()` (line 72) on Enter. Order: whitespace → search; a `scheme:` (not `host:port`) → as is; `localhost`/`127.0.0.1` host → `http://`; a dotted host → `https://`; else search.

After (T2), a pure exported `decide(text, shown)` returns `{ leave }`, `{ open, url }`, `{ search, url }` or `{ held, url }` (the search url the `Search` button would open):

1. Empty, or equal to `shown` (the host the field shows) → `leave`.
2. Whitespace anywhere → plain-words test on the whole text (below): `search` or `held`.
3. A `scheme:` that matches the scheme rule, not followed by digits → `open` as typed (the engines still refuse all but http, https and `about:blank`, `agent::allowed_url`).
4. A strict host, then optional `:port` and `/…` → `open`: `http://` for `localhost`, an IPv4 address or a `[…]` literal; `https://` otherwise. Strict host: 253 characters at most; labels `[a-z0-9-]{1,63}` (any case), no label starting or ending with `-`; the last label letters only, at least 2 characters; or `localhost`, an IPv4 address, a bracketed IPv6 literal.
5. A dotless `name:port` (`^[a-z0-9-]+:\d{1,5}(/.*)?$`, any case) → `open` as `http://` (the port marks an address: `nas:5000`, `m5:8080`).
6. Anything else is one word → plain-words test.

Plain words (`plainWords`), an allowlist of what counts as a query:

- Each word is letters, digits, `'`, `’`, `-`, with `.`, `+` and `#` inside it and `?`, `!`, `.`, `,` at its end allowed.
- No word of 20 or more characters other than all-lowercase letters.
- A single-word input of 8 or more characters must not mix letters and digits.
- No run of 6 or more digits in a word, and no 6 or more digits across adjacent number words (digits joined by `-` or `.` inside a word, or by spaces between words): `482 913`, `482-913`, `1234 5678 9012 3456` and `Your code is 482 913` hold. Ordinary queries that now hold too: two number words side by side totalling 6 digits (`iphone 15 2023`, `covid 19 2020`, `2023 2024`, a date typed `12 05 2024`), a phone number, and a word with a 6-digit run (`abc123456`). Numbers apart or under 6 digits together still search: `top 10 films 2024`, `python 3.12`, `best films of 2024`.
- A port past 65535 is not an address (`a.test:99999` is held).
- Passes: `rust borrow checker`, `what is rust?`, `node.js tutorial`, `c++ vs rust`, `hello, world`, `rust 1.75 release`, `E0502`, `internationalization`.
- Held: `unwrap_or_default`, `madeupKey0000000000000000Q`, `Bearer MADEUPKEY0000000000000001`, `a+b/c`, `iPhone15x` (one click), a 6-digit code, `eyJMADEUP.eyJMADEUP.MADEUPSIG0001` (fails the strict host: last label not letters), `MADEUP.Value_x`.
- Accepted limits (written into CHANGES): a short mixed word inside a multi-word query passes (`rust 1a2b3c`); a run-together lowercase passphrase passes; a single letters-only word of 8-19 characters in mixed case passes (`Kubernetes`, or a password shaped like it); a token carried in a hostname (per-session preview hosts) is a host.

Held, in the bar (T3): the field keeps the typed text; a note `pb-held-<pane>` says `Not searched`, with a `Search` button `pb-held-search-<pane>` that runs the existing `browser.navigate` with the held search url. In a narrow bar the note shortens to `Held` beside the button. No key confirms (Enter on the same text stays held). The button stops `mouse_down` the way the address field does (`browser.js:186`), so the press does not blur the field first. While text is held, `follow()` does not overwrite the field. The note clears when the person types (the input's change event, not `set_value`), on Esc (which puts the host back), when `Search` runs, or when the page's url changes from the one recorded at hold time (`heldAt`). Pane close drops the bar and its state.

## Residuals

- **R1. Persisted state keeps the whole url.** `save_browser_url` (`fork_browser.rs:657-666`) writes the page's whole url into the browser block's props; the tab tree is mirrored to herdr-core and restore reads it, so it is readable by anything that can already read the person's files or the core socket, and a browser pane in a remote machine's space puts it on that machine's core. `src/mirror.rs` and `src/mirror_sync.rs` are upstream files with no fork seam today. Tracked as Linear CAM-2530. Q1.
- **R2. `layout()` carries a layout-file block's url** as its author wrote it (`mods.rs:773-783`, fixture `fork_browser.rs:1132-1134`). Never rewritten by a navigation.
- **R3. A token in the host** (a per-session subdomain) is not removed by a host-only rule.

## Pending relay approvals: where they show, before and after

This change moves and changes nothing that shows an approval. Before and after: a pending relay approval shows in the astrolabe needs-you surfaces and `astrolabe-status` (`docs/fork/CHANGES.md` § Astrolabe approvals); the agent-access consent dialog names `agent::site` (origin). The bar's held note shows only for the person's own typed text and reads no approval state.

## Done when → change → check

| # | Done when (issue, plus rulings) | Change | Check |
|-:|---|---|---|
| 1 | A decision is recorded | Host only (ruling); this plan; `docs/fork/CHANGES.md` § Browser pane | T6 diff |
| 2 | A test with a token in the path pins the rule for `public_url` | T1 | `browser::tests::public_urls_go_out_as_scheme_and_host` |
| 3 | …and for the title rule beside it | T1 | `browser::tests::a_title_that_is_the_url_goes_out_as_its_host`, `browser::tests::a_path_token_never_reaches_a_title` |
| 4 | The host API gives no mod or CLI reader the whole url (ruling) | T1, T4 | `registry::tests::ls_and_mods_see_only_the_host_access_off_or_on` (`Entry::json`, which `browsers()`, `ls` and an open page in `panes()` use); `window::fork_browser::tests::browser_status_gives_only_the_host` (a closed page in `panes()` and `status` use `public_url`, pinned in Done-when 2). `fork_pane_json` needs an `AppWindow` and is covered through those two. Persisted state: R1-R3, Q1 |
| 5 | The bar sends no token-shaped string out (search or DNS) unconfirmed, and says what it held | T2, T3 | `bun test scripts/fork-mods.test.ts -t "browser bar"` (`decide` table, the bar wiring tests: submit, Search, Esc, typing, `follow()`); render test `a_held_back_query_shows_its_note` (Enter through `go()`, no navigate queued, the note drawn) |
| 6 | `docs/fork/CHANGES.md` records the change | T6 | diff; `bun test scripts/changes.test.ts` |
| 7 | No security assertion deleted | T1, T4 | § Pinned tests; staged breaks |

## Files this change edits

Fork-only files:

- `src/browser/mod.rs` — `public_url`, `url_title_cut`, `without_url_secrets`, their doc comments, tests.
- `src/browser/registry.rs` — `Entry::json` drops the access-on branch; doc comment; test.
- `src/browser/agent.rs` — `loggable`'s doc comment; its tests renamed and re-homed.
- `src/window/fork_browser.rs` — `browser_status` runs `public_url` over an open page's url; doc comments of `browser_status` and `fork_pane_json`; its test.
- `src/browser/block.rs` — `mod_props` doc comment.
- `defaults/mods/sheet-pane/browser.js` — `decide`, `plainWords`, the strict host test, `go`, `follow`, the held note, header comment.
- `defaults/mods/browser-prototype/main.js` — comments.
- `src/mods/render_tests/fork_pane_header.rs` — `browser_values()` fixture urls to host only (lines 27, 30); the held-note test; doc comment.
- `scripts/fork-mods.test.ts` — the `decide`/`plainWords` table; the comment at line 779.
- `docs/browser-transition.md` (line 24), `scripts/browser-daily` (comment, line 200), `docs/browser-prototype.md` (§ Residuals, line 244: R1-R3).
- `docs/fork/CHANGES.md` — § Browser pane entry.
- This plan.

Upstream files (marked lines only):

- `defaults/herdr.d.ts` — line 276 (`BrowserInfo.url` doc, inside the existing `// FORK(browser)` block) reworded; line 244 (`PaneInfo.url`, trailing `// FORK(browser)`) edited in place. No new line.
- `api/herdr.d.ts` — regenerated with `just api-update` (listed in `docs/fork/CHANGES.md` § Unmarked seams).
- `defaults/AGENTS.md` — only if its `FORK(browser)` block describes `ls`' url; then the line says host only and to pick a browser by title or pane. Checked at T6.

Nothing in `src/fork/`. No new seam. If Q1 is ruled into this PR, `src/mirror.rs` gains one marked seam and the list grows (§ If Q1 is ruled in).

## Pinned tests this change touches

Changed assertions (each tightens: the same input, less output, except the one flip named):

- `src/browser/mod.rs` `public_urls_have_no_userinfo_query_or_fragment` → `public_urls_go_out_as_scheme_and_host`: the five assertions expect the host (`https://example.test`, `http://127.0.0.1:8765`, `http://127.0.0.1:8765`, `https://a.test`); `about:blank` unchanged. Added: `https://a.test/login/MADEUPPATHTOKEN0001`, `https://a.test\@b.test/x` → `https://a.test`; `https://b.test#@a.test` → `https://b.test`; `mailto:x@a.test` → `mailto:`; `data:text/plain,MADEUPPATHTOKEN0001 x://y` → `data:`; `blob:https://a.test/MADEUP` → `blob:`; `1nvalid://a.test/x` → empty.
- `src/browser/mod.rs` `a_title_that_is_the_url_goes_out_as_the_url_does` → `a_title_that_is_the_url_goes_out_as_its_host`: every url-shaped title expects its authority (`127.0.0.1:18766`, `http://127.0.0.1:18766`, `example.test`, `EXAMPLE.test`, `bücher.localhost:18791`, `bücher.localhost:18795`), including the control at lines 617-618, which flips from the whole url to `bücher.localhost:18795`. The query-removal asserts and the "page's own title passes" asserts are unchanged.
- `src/browser/registry.rs` `ls_shows_an_access_off_page_with_no_title_without_its_query` → `ls_and_mods_see_only_the_host_access_off_or_on`: the fixture url gains a path token (`http://me:pw@127.0.0.1:18766/login/MADEUPPATHTOKEN0001?code=SECRETQ2#fragSECRET`, title its url form); access off expects `http://127.0.0.1:18766` and `127.0.0.1:18766`. The access-on assertion that the whole url comes back is **reversed** to expect the same host-only pair, by the ruling. The `SECRET`/`pw@` absence assert stays and gains `MADEUPPATHTOKEN0001`.
- `src/browser/agent.rs` `logged_urls_keep_scheme_host_and_path_only` → `logged_urls_keep_scheme_and_host_only`: host-only expectations; the escaping asserts (a `\n` forged line, `\u{202e}`, the 80-character cut) put their payload in the host (`http://a\nFORGED-LINE…/`), and each gains a guard assert that `public_url(payload)` still contains the control character, so a later stricter parse cannot hollow them out. `public_url` asserts at lines 1348-1349 → host.
- `src/window/fork_browser.rs` `a_browser_block_that_isnt_open_shows_its_url_without_query` → `browser_status_gives_only_the_host`: both closed-page asserts expect `https://example.test`; a `/login/MADEUPPATHTOKEN0001` case added; the open-page assert flips from passing `?step=2` through to `https://example.test` (T1's belt-and-braces `public_url`).
- `src/mods/render_tests/fork_pane_header.rs` `browser_values()` fixture: `https://example.test/docs` → `https://example.test` (input the host can now produce); the tests' assertions unchanged.
- `scripts/fork-mods.test.ts` `browser-prototype's placeholder…`: assertions unchanged; the line-779 comment corrected.

Added: `a_path_token_never_reaches_a_title` (mod.rs: an untitled page at `https://a.test/login/MADEUPPATHTOKEN0001`; a page titled `Download /dl/MADEUPPATHTOKEN0001` at `https://a.test/dl/MADEUPPATHTOKEN0001`; an image title `MADEUPPATHTOKEN0001 (800×600)`; a stale title `login.a.test/magic/MADEUPPATHTOKEN0001` against `https://app.b.test/`; a query value `MADEUPQUERYVALUE01` alone in a title; controls `Data/analytics` at `https://docs.test/a` and `Learn Rust` at `https://docs.test/en` pass unchanged), a `url_title_cut` assert for `has_path`, the `decide`/`plainWords` table (fork-mods.test.ts), `a_held_back_query_shows_its_note` (render test).

Deleted: none.

## Loop

The held note is the one state this work creates in use. Each row is a way it ends:

| Closer | What happens | Pinned by |
|---|---|---|
| The person types | note clears; the next Enter decides afresh | `fork-mods.test.ts` "Enter holds a token, only Search sends it, Esc and typing clear the hold" (a change event with other text clears; the held text again keeps) |
| Esc | field shows the host again; note clears | same test (the field's `on_key_down` with Escape) |
| `Search` clicked | search url opens; note clears | same test (the button's `on_click`: exactly one `browser.navigate`, to the held search url); render test `a_held_back_query_shows_its_note` (Enter's `go()` holds with no navigate; the note and button draw) |
| The page's url changes from `heldAt` | note clears | `stillHeld` test; "follow() leaves a held field alone until the page moves" |
| The field blurs (a click elsewhere) | note and held text stay; `follow()` skips while held | "follow() leaves a held field alone until the page moves" (after blur, a draw keeps the held text); the press-then-click order in a live window is not observed |
| The pane closes | the bar and its state go | none needed |

## Workarounds

| Workaround | Impact | Risk | Kept until | Disposition |
|---|---|---|---|---|
| The bar shows the host, not the whole address; copy gives the host | daily: no path shown or copied | low | Q2's follow-up | ship as is; operator confirms at the plan gate |
| Persisted state keeps the whole url (R1) | a deliberate reader gets it; it travels to remote cores | medium | Q1 | operator rules Q1 |
| `layout()` gives a layout block's written url (R2) | author-written only | low | none planned | ship as is |
| Log lines lose the path | debugging a load error names only the host | low | permanent (ruling) | ship as is |

## Alternatives declined

- **Host plus first path segment** — declined by ruling; a first segment can be the token.
- **Cut only token-looking segments** — declined by ruling; a denylist.
- **Keep the path and correct the doc comment** — declined by ruling.
- **A list of key prefixes (`sk-`, `ghp_`, `AKIA`) for the bar** — a denylist; the plain-words allowlist holds those and formats not yet invented.
- **Enter twice to search a held string** — no key approves; a button is the confirmation.
- **A url crate for `public_url`** — the hand parse matches Chromium's `\` handling and is pinned by tests.
- **Keep the path in logs** — ruled host only for logs.

## Panel

Panel: plan-reviewer, red-team-reviewer, security-posture-reviewer (Opus), cameron-review ran — 52 findings, 46 folded in, 6 declined (see Panel review — findings declined)

Main corrections folded in: the mirrored tab tree in herdr-core named as residual R1 and handed up as Q1 instead of a claimed proof; `readTextFile` and `layout()` added to the surface table; the scheme parse tightened (`data:`, `blob:`, invalid schemes); `url_title_cut` takes its path from the raw url so `has_path` stays alive; a cross-host stale-title detector; title cuts limited to the url's own pieces of 8 or more characters with controls for short paths; the bar's dotted-host branch gated by a strict host test (a pasted JWT is held, not resolved), dotless `name:port` opened, `plainWords` widened for real queries and tightened for short mixed secrets; a pure `decide()` so the unchanged-Enter break can turn a test red; the held note's blur and `follow()` behavior specified, with a Loop row per closer; the missed pinned tests (`fork_browser.rs:982`, the render fixture, the line 617-618 control) listed; `browser_status` runs `public_url` over an open page's url; full-gate rows and corrected after-counts; T0, a security review of the whole control before T1.

## Panel review — findings declined

- **Share one origin parser between `public_url`, `agent::origin` and `translate::origin` (cameron-review)** — `agent::origin` backs `popup_allowed`'s same-origin check; changing it is a change to a second control. Handed up as Q5 with a follow-up recommendation.
- **Drop `head.len() < shown.len()` from `reads_as_url` for all titles (security)** — would cut real titles such as `Node.js/Deno comparison`; the new whitespace-free strict-host detector catches the stale-title case without it.
- **Fix the unescaped load-error `{text}` at `src/browser/runtime.rs:1004` here (security, advisory)** — a log-escaping defect outside this issue's url rule; handed up as Q4 for its own issue.
- **Factor `fork_pane_json` into a free function for a unit test (plan-reviewer, red-team)** — its url and title come only from `Entry::json` and `public_url`, both pinned; Done-when 4 says so.
- **Drop Q2/Q4 as already ruled (cameron-review)** — logs folded into Alternatives declined; the access-on note kept as a sentence in § What each surface gets, not a question.
- **A `browser.copy_url` command in this PR (cameron-review)** — new command surface beyond the gap; Q2's follow-up.

## Global constraints

- Fork-only code except the two in-place `defaults/herdr.d.ts` doc lines under existing `FORK(browser)` markers, the regenerated `api/herdr.d.ts`, and (only if needed) a line inside `defaults/AGENTS.md`'s `FORK(browser)` block. Never widen an upstream signature.
- Tests use made-up tokens (`MADEUPPATHTOKEN0001`, `madeupKey0000000000000000Q`, `eyJMADEUP.…`) that match no real key format; no real signed link is opened anywhere.
- Scratch builds clear `HC_SOCKET HC_TERMINAL_ID HC_TERMINAL_SOCKET HC_SCOPE HC_SESSION` and use `FRESH=1 scripts/browser-dev-run --background --webkit`; never stop or restart the running app or `herdr-core`; no `doc.get` against the live core.
- The bar keeps CAM-2393's import and command allowlist (`scripts/fork-mods.test.ts:1643`): the held note runs only `run("browser.navigate", …)` with a double-quoted literal.
- Staged-break copies go to `.cos-notes/`; restore with `cp`, never destructive git.
- Design rules: no key approves; a control with a hotkey or palette entry gets no button (`Search` has neither); "pane", never "tile"; motion uses opacity, size and position only.
- T0 (whole-control security review) before T1; an Opus security review of the diff before merge (orchestrator).

## Live-state claims

| # | Claim | Probe | Step | At pickup | At the acting step |
|-:|---|---|---|---|---|
| 1 | `public_url` callers: `Entry::json`, `agent::loggable`, `browser_status`, `fork_pane_json`, `url_title_cut` | `git grep -n 'public_url(' -- src` | T1 | holds (agent.rs:56, mod.rs:369, registry.rs:95, fork_browser.rs:173, :864) | |
| 2 | `public_title`'s only caller is `Entry::json` | `git grep -n 'public_title(' -- src` | T1 | holds | |
| 3 | `Entry::json` gives the whole url and raw title while agent access is on | `sed -n 88,96p src/browser/registry.rs` | T1 | holds | |
| 4 | The bar's open-or-search decision is `address()` alone | `git grep -n -i duckduckgo -- defaults src` (two hits: `sheet-pane/browser.js:23` and a `src/links.rs:887` test string) | T2 | holds | |
| 5 | No `bun` test loads `sheet-pane/browser.js` | `git grep -n 'sheet-pane/browser' -- scripts` (only the allowlist test reads its text) | T2 | holds | |
| 6 | The tab tree, block props included, is mirrored to herdr-core | `sed -n 27,40p src/mirror.rs` | R1, Q1 | holds | |
| 7 | A navigation never rewrites a layout file's browser block | `sed -n 657,666p src/window/fork_browser.rs` | R2 | holds | |
| 8 | Mods have `hc()`, `exec` and `readTextFile` | `grep -n 'export function \(hc\|exec\|readTextFile\)' defaults/herdr.d.ts` | R1 | holds | |
| 9 | A button that stops `mouse_down` keeps the field from blurring, and `set_value` does not fire the input's change event | T3 spike | T3 | unknown | |
| 10 | Free disk over 40 GB | `df -h /` | T5 | 294 GiB | |

## Verification

Commands, with what they give at `e9c246d` before the change (env: the five `HC_*` variables unset, `ZIG` set to Zig 0.16, `PATH` with `$HOME/.cargo/bin`):

| Command | Before (`e9c246d`) | After (expected) |
|---|---|---|
| `cargo test --locked -p herdr-app --features browser-webkit browser::` | 163 passed, 0 failed | 164 (`a_path_token_never_reaches_a_title`; the filter also matches `window::fork_browser`, whose test is renamed, not added) |
| `cargo test --locked -p herdr-app --features browser-webkit window::fork_browser` | 11 passed, 0 failed | 11 |
| `cargo test --locked -p herdr-app --features browser-webkit fork_pane_header` | 6 passed, 0 failed | 7 (held note) |
| `cargo test --locked -p herdr-app --features browser-webkit --no-fail-fast` | 1036 passed, 0 failed; 8 `warning` lines | + 2; warnings not above the before count |
| `cargo test --locked -p herdr-app -p herdr-shell --no-fail-fast` (`just test`'s cargo line) | 1770 passed, 6 failed, none this change's: five `herdr-shell` `dependencies` tests stop at `git tag v1 failed: fatal: no tag message?` (this machine's git config) and upstream's `tests::render::a_readonly_script_editor_remains_selectable` | the same 6 failures; passed rises by the added tests this build compiles without `browser-webkit` (T5 records which) |
| `bun test scripts/fork-mods.test.ts` | 137 pass, 0 fail | 139 (`decide` table; held-note clear rule) |
| `bun test` | 566 pass, 1 fail, 1 error: `scripts/api-lock.ts` cannot find package `typescript` (no `bun install` in this worktree) | + 2 |
| `scripts/fork/seams upstream/master` | 1378 added / 130 removed in 46 upstream files, 158 fork-only files, 248 markers | same file count and markers; added lines unchanged (in-place edits) |

Staged breaks (each alone; copy to `.cos-notes/`, run the named suite, restore with `cp`, confirm green):

- (a) `public_url` back to keeping the path → `public_urls_go_out_as_scheme_and_host`, `ls_and_mods_see_only_the_host_access_off_or_on`, `browser_status_gives_only_the_host` fail.
- (b) the access-on branch restored in `Entry::json` → `ls_and_mods_see_only_the_host_access_off_or_on` fails.
- (c) `without_url_secrets` without the path and segment entries → `a_path_token_never_reaches_a_title` fails (the `Download /dl/…` and image-title cases).
- (d) `log_safe` dropped from `loggable` → the re-homed escaping asserts fail.
- (e) `plainWords` returning true always, and separately the strict host test returning true always → the `decide` table's held rows fail (the JWT row for the second).
- (f) `decide` without the `shown` check → the unchanged-Enter row fails.
- (g) the held note removed from `render` → `a_held_back_query_shows_its_note` fails.
- (h) `has_path` forced false → the `url_title_cut` `has_path` assert fails.
- (i) the scheme check dropped → the `data:` and `1nvalid://` asserts fail.

## Orchestrator

**Driver:** opus — the same cos worker carries out the build after the plan gate; security-listed browser code.

## Tasks

### T0 — Security review of the whole control (before T1)

The control merged through cameronsjo/herdr-app#7 with no review object. Dispatch an Opus security reviewer over the files, not the diff: `src/browser/mod.rs` (`public_url`, `public_title`, `url_title_cut`, `without_url_secrets`, `unescape`, `log_safe`), `src/browser/registry.rs` (`Entry::json`, `Registry::page`), `src/browser/agent.rs` (`loggable`, `origin`, `allowed_url`), `src/window/fork_browser.rs` (`browser_status`, `fork_pane_json`, `save_browser_url`, the navigate handler), `src/browser/block.rs` (`set_url`, `mod_props`), `src/mirror.rs`, `src/mirror_sync.rs`, `src/mods.rs` (`hc`, `exec`, `readTextFile`), `defaults/mods/sheet-pane/browser.js`. Its findings fold into T1-T3 or go to the report; one that changes Q1's answer stops the build for a ruling.

### T1 — Host-only `public_url`, title rule, `Entry::json`, `browser_status`

`src/browser/mod.rs` per § The rule. `src/browser/registry.rs`: `Entry::json` always uses `public_url`/`public_title`. `src/window/fork_browser.rs`: `browser_status` runs `public_url` over `info["url"]`. Doc comments say host only. Tests per § Pinned tests.

### T2 — `decide`, `plainWords` and the strict host test

`defaults/mods/sheet-pane/browser.js` per § The bar; `address()` is replaced by `decide()` (no other caller: `git grep -n 'address(' -- defaults/mods`). `scripts/fork-mods.test.ts`: a loader for `sheet-pane/browser.js` (the `load` helper reads `main.js`; give it a file argument) and one table test of `decide` covering every row in § The bar, plus the clear rule (`heldAt`).

### T3 — `go()`, `follow()` and the held note

Spike first (claim 9): a button stopping `mouse_down` keeps the field focused and the click lands; `set_value` fires no change event. If either fails: the note clears only on Esc, `Search` and a url change, and the person's edits are detected by comparing the field's value with the held text at render. Then `go()` acts on `decide`; `follow()` returns early while `this.held` is set; the note per § The bar.

### T4 — Render and status tests

`src/mods/render_tests/fork_pane_header.rs`: fixture to host only; `a_held_back_query_shows_its_note` (`Staged::wrapper` sets the field and calls `go()`, the submit handler's body; asserts no `browser.navigate` among the recorded host calls, with a clear url as the control that does navigate, then `pb-held-p1` with `Held` and `pb-held-search-p1`; wide, `Not searched`). `src/window/fork_browser.rs`: the renamed status test.

### T5 — Checks and one dev-build screen check

Run § Verification and the staged breaks. `FRESH=1 scripts/browser-dev-run --background --webkit`; open a browser pane on a local fixture page at a made-up `/login/MADEUPPATHTOKEN0001` path; shoot the bar; run that root's `herdr-app ls`; type `madeupKey0000000000000000Q` into the bar and press Enter; shoot the note; click elsewhere and shoot that the held text stays; `app.quit` through that root's CLI and confirm no process from it remains.

### T6 — Docs and ledger

`defaults/herdr.d.ts` (two in-place doc lines) and `just api-update`; `defaults/AGENTS.md` if its browser block describes `ls`' url; `docs/browser-transition.md`; `scripts/browser-daily` comment; `docs/browser-prototype.md` § Residuals (R1-R3); `browser-prototype/main.js` and `block.rs` comments; `docs/fork/CHANGES.md` § Browser pane gets (the R1 sentence is reworded if Q1 is ruled in):

> - Addresses leave the browser module as scheme and host only (Linear CAM-2398, 2026-12). `public_url` gives `scheme://host[:port]` (a url with no authority: its scheme, or `about:blank`), so a token in a path (a magic link, a signed download) no longer reaches `browsers()`, `panes()`, `herdr-app ls`, `herdr-app status` or the logs, and agent access no longer widens what `browsers()` and `ls` give (an agent reads the page's url over CDP). A title that is a url goes out as its host, and the url's path, path segments and query values of 8 or more characters are cut from any title. The browser bar, a mod, shows the host; Enter on the unchanged field does nothing. The bar opens only a scheme url, a well-formed host or a dotless `name:port`, searches only plain words, and holds the rest with `Not searched` and a `Search` button; a short mixed word inside a multi-word query and a lowercase passphrase still search. Not closed: the mirrored tab tree in herdr-core, files on disk, and a layout file's browser block keep the whole url (`docs/browser-prototype.md` § Residuals). No new seams: two in-place doc lines in `defaults/herdr.d.ts`.

### If Q1 is ruled in

One marked seam in `src/mirror.rs` where `SharedTab` is built (line 113) calls a fork function in `src/browser/block.rs` that replaces each browser block's `url` with what Q1 picks; restore then opens that. `src/mirror.rs` joins the file list and `docs/fork/CHANGES.md` records the seam. About 2-3 more hours with tests, plus a check of how a second client and a remote machine restore.

## Open questions (handed up, each with a recommendation)

- **Q1. The mirrored tab tree keeps the whole url (R1).** Anything that can already read the person's files or the core socket can read it, and it travels to remote machines' cores; restore reads it. Options: (A) mirror the saved url as `public_url` (host only): restore lands on the host's root, nothing in core carries a path; (B) mirror it without query and fragment, keeping the path (today's old rule, applied to the mirror): restore keeps the page, an OAuth code or a query token stops travelling, a path token still does; (C) accept as a residual. A local-only store does not help: mods can read any file with `readTextFile`. Recommendation: B as its own issue right after this one (it touches upstream `src/mirror.rs`, restore and multi-client behavior, and the query is where most codes ride), with this PR's CHANGES line naming R1 as open. Orchestrator files; this session files nothing.
- **Q2. The person's bar shows the host only, and copy gives the host.** The bar is a mod, so a whole address there is readable by every mod. Recommendation: accept in this PR; file a follow-up in two steps: a `browser.copy_url` command (Rust writes the whole url to the clipboard; the mod only triggers it; about 1 hour), then a Rust-drawn address element a mod places but cannot read (a second `herdr-native` kind beside `nativeView`, `src/browser/element.rs`; about 3 hours plus a security review).
- **Q3. `plainWords` accepted limits.** A short mixed word inside a multi-word query a run-together lowercase passphrase, and a dotted string whose last label is letters only (opened as a host, so looked up in DNS; polish security N1) still leave unconfirmed. Recommendation: accept and record in CHANGES; tightening further holds common queries (`rust 1a2b`, `iphone15 review`).
- **Q4. Unescaped load-error text in a log line** (`src/browser/runtime.rs:1004`, CEF `{text}` without `log_safe`; the WebKit path escapes, `webkit.rs:1294`). Recommendation: its own small issue (one call and a test); not in this PR.
- **Q5. One origin parser.** `public_url`, `agent::origin` (popup same-origin check; misses `\`) and `translate::origin` (CDP) each parse an authority. Recommendation: a follow-up that gives `agent::origin` the `\` stop with a popup test and shares the parse with `public_url`; not here, since it changes the popup control.

## Deviations

- T0 (the whole-control security review, Opus) reported 1 Important and 5 Nits at `a3ddc58`; folded in during the build:
  - I1, a title left from the previous page: `Entry` keeps `prev_url` (set in `Registry::page` when the url moves), and `public_title_after` cuts the old url's pieces as well as the new one's. The any-url detector reads the title's first word (it may be followed by whitespace) and accepts a Unicode host (`title_host`). Tests: `a_path_token_never_reaches_a_title` (scheme, Unicode host, space in path, old title with new url) and the moved-page assert in `ls_and_mods_see_only_the_host_access_off_or_on`.
  - N1: query and fragment values are also matched with `+` read as a space, and fragment `k=v` values are cut like query values.
  - N3: `decide` opens only `http://`, `https://` and `about:blank`; any other scheme is held (pasted `name:value` text never reaches the navigate error). `loggable` pins that such text logs as `name:` only.
  - N4: the 6-or-more-digit rule applies to every word (`Your code is 482913` is held); a single letters-only word under 20 characters is named as an accepted limit.
  - N5: the Rust placeholder (`native.rs`) shows `public_url` and `public_title_after`, since `herdr-app shot` renders it for any control client. The surface table row is corrected.
  - N2: the 8-character floor's two limits are written into § The rule.
  - Not folded: page titles can carry C1 control and bidi characters to `herdr-app ls` output (`serde_json` escapes only U+0000-001F); unconfirmed whether the terminal acts on them. Left for the orchestrator.
- `defaults/AGENTS.md` unchanged: its browser block does not describe `ls`' url (T6's condition not met).
- T3 spike (claim 9) not run as a separate step: the held-note behavior is pinned by the render test and the `decide` and clear-rule tests; the blur and `set_value` behavior in a live window was not observed (no screen check, see the build report).
- Staged break (h) stayed green on the first run: after I1's fold, the any-url detector accepts a Unicode host, so it cut the `bücher.localhost:18795/no title.html` title by itself and the `has_path` test no longer reached `has_path`. The test now uses a one-label Unicode host (`bücher:18795/no title.html` for `http://xn--bcher-kva:18795/no%20title.html`), which only `has_path` sees; (h) then went red.
- Staged break (q), a query kept by `public_url`, added to the plan's list to cover the brief's "query reaches a mod-readable surface"; (j), `prev_url` never set, added for I1.
- Polish (security arm, Opus) at `4c1ea42`: I1, the browserless build's placeholder (`off.rs`) drew the saved url whole; it now shows `public_url` (`placeholder`, test `the_placeholder_shows_only_the_host`, which runs only in a build without `browser-pane`, i.e. `just test`'s cargo line), and the surface table row is corrected. N1, a letters-only dotted string opens as a host: recorded as an accepted limit (Q3, the bar comment, CHANGES, a `decide` row). Perf nit: `without_url_secrets` unescapes the title once. Lead not acted on: `webkit.rs:1294` logs `localizedDescription` (escaped, unchanged line), which carries a path only if WebKit puts the url in the text.
- Polish (review arm, a PR-review agent at Opus) at `4c1ea42`: I1, the T0 I1 fold made the any-url detector cut `Node.js/Deno comparison` to `Node.js` (the title § Panel review protected); it now fires only when the first word is the whole title or a second `/`, a `?` or a `#` follows, with two control asserts. I2, a hash route's segment (`#/reset/<token>`) is now cut like a path segment (assert added). Not changed, recorded as limits: I3, `prev_url` holds one previous url, so a title kept across two url moves keeps the first url's pieces; N2, a held query stays across a same-host move (the bar sees host only; nothing is sent); N3, a path segment is matched whole (`;params`, a file extension); N4, the any-url detector has no bracketed-IPv6 case. N1 is the security arm's N1; N5, the bar's host comment now says `strict_host` has no IPv6 case.

- Fix round 1 (the orchestrator's review at `2e4c5d8`): (1) `plainWords` also holds 6 or more digits across adjacent number words and any 6-digit run in a word (§ The bar lists what ordinary queries now hold), and a port past 65535 is no address; (2) `fork-mods.test.ts` drives the bar itself, with stubbed `run`, input and elements: submit, the Search button, Esc, typing and `follow()`; (3) the render test drives Enter through `go()` and reads the recorded host calls, with a navigating control (a mod cannot post GPUI's submit event, so the submit handler's wiring is pinned by the JS test); the Loop table's "Pinned by" cells now name what each test exercises; (4) `native.rs`'s placeholder text is two pure functions (`page_text`, `opening`) with a unit test; (5) sibling-repo paths and the ADR path are gone from this plan, and R1 no longer spells out how to read the mirrored url (ruling: one sentence on who can already read persisted state). `docs/browser-dev.md`'s log rule corrected. Recorded as limits, unchanged: an IDN host typed in Unicode (`bücher.de`) goes to search, since the strict host is ASCII only; a bare public IPv4 address opens over `http://`; `prev_url` holds one previous url; a host-prefixed title such as `example.test - Docs` on that host goes out as `example.test`.

## Learnings
