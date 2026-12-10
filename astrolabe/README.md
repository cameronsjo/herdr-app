# Astrolabe

Bespoke single-pane-of-glass cockpit for **Pi** and **Claude Code** running inside [`cameronsjo/herdr-app`](https://github.com/cameronsjo/herdr-app). This folder is the relay side: its own Cargo workspace inside the app repo, built and tested by `.github/workflows/fork-astrolabe.yml`.

## Layout
- `crates/astrolabe-protocol` — Shared wire contracts (`RelayEvent`, `ClientCommand`, `OperatorRequest`, `EgressRequest`, `StateSnapshot`, `ChannelConfig`).
- `crates/astrolabe-relay` — Persistent `launchd` daemon (`127.0.0.1`, `operator.sock` with macOS `LOCAL_PEERPID` ancestry verification, `egress.sock`, warm process pool, session leases, awake-clock approval queue, JSONL `probe()` tailer).
- `crates/astrolabe-ctl` — Fast (~2 ms) CLI invoked by `herdr-app` GPUI mods (`herdr.exec`) over `operator.sock`.
- `web/` — Local WebKit SPAs (Rich Session & Diff View, CodeMirror 6 + `textfold` Markdown Editor) — Phase 3–4.

## Development
```sh
just test
just build
```

The relay serves the web pages from `web/dist` beside the source it was built from (build it with `bun run build` in `web/`). Set `ASTROLABE_WEB_DIR` to serve them from elsewhere.
