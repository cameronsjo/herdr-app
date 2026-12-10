# astrolabe-hook

`astrolabe-hook claude` is a Claude Code `PermissionRequest` hook, and `astrolabe-hook codex` is the same hook for Codex CLI (see [Codex CLI](#codex-cli)). When Claude is about to show its permission prompt for a gated tool, the hook asks the Astrolabe relay over `hook.sock`, and the operator answers from herdr-app's approval card. Claude shows its own prompt at the same time; whichever is answered first wins (CAM-2611).

## What it does

- Gated tools: `Bash`, `Edit`, `Write`, `MultiEdit`, `NotebookEdit`, `WebFetch`. For any other tool it prints nothing.
- It sends the tool input, the folder, the agent's session id, `$HC_TERMINAL_ID`, and up to 3 lines of the main agent's last assistant text in the current turn (from the last 256 KiB of the transcript). A subagent's call shows the main agent's words, not the subagent's.
- It prints an allow, or a deny with the operator's reason, only when the answer names its own request and the SHA-256 of the exact input it sent.
- On anything else (relay off or unreachable, no answer within 590 s, a malformed answer) it prints nothing and exits 0, so Claude's own prompt decides. It never prints a permission update, a changed input, a mode change or an interrupt.

## Install

```bash
cargo build --release -p astrolabe-hook
install -m 0755 target/release/astrolabe-hook ~/.local/bin/astrolabe-hook
```

The relay serves `hook.sock` only when started with `ASTROLABE_HOOK_SOCK=1`. Leave it off until herdr-app shows hook items with their terminal (CAM-2611 H2).

## Claude Code settings

Add to `~/.claude/settings.json` (the app never writes this file):

```json
{
  "hooks": {
    "PermissionRequest": [
      {
        "matcher": "Bash|Edit|Write|MultiEdit|NotebookEdit|WebFetch",
        "hooks": [
          { "type": "command", "command": "$HOME/.local/bin/astrolabe-hook claude", "timeout": 600 }
        ]
      }
    ]
  }
}
```

The `timeout` must stay above the hook's own 590 s deadline, which stays above the relay's 580 s item life.

## Codex CLI

`astrolabe-hook codex` reads Codex's `PermissionRequest` payload (Codex CLI 0.169 to 0.174 in the CAM-2611 P0 probe) and prints the same output shape; Codex passes a deny's message to the model. The request names `harness: "codex"`, and the card shows the item with harness `codex`. Differences from the Claude hook:

- Gated tools: `Bash` only, the one tool the probe saw reach the hook. For any other tool it prints nothing.
- An Allow lets the command run **outside Codex's sandbox**: with `--ask-for-approval on-request`, a Codex permission request is a request to escalate. The card's title says so ("Allow Bash outside the sandbox?"). Under `--ask-for-approval untrusted`, Codex may also ask before a command it would run inside the sandbox, so there the title can overstate what Allow does.
- No transcript lines: the card shows no "Last from" for Codex. Codex's rollout file (`$CODEX_HOME/sessions/.../rollout-*.jsonl`) is not known well enough to pick the agent's last words from it. The model's own justification is in the tool input's `description`, which the card's detail shows.
- `agentSessionId` is the payload's `session_id`, and `terminalClaim` is `$HC_TERMINAL_ID`, as for Claude. The probe found the hook's parent is Codex's shared `app-server` daemon, not the `codex` process in the pane, so the `hook` object's `parentPid` and `parentExe` do not lead to a terminal, and `terminalClaim` is whatever terminal started the daemon, not necessarily this session's pane. herdr-app shows Codex items as unverified.

Add to `~/.codex/hooks.json` (the app never writes this file):

```json
{
  "hooks": {
    "PermissionRequest": [
      {
        "matcher": "Bash",
        "hooks": [
          { "type": "command", "command": "$HOME/.local/bin/astrolabe-hook codex", "timeout": 600 }
        ]
      }
    ]
  }
}
```

Codex also needs, in `~/.codex/config.toml`:

```toml
hooks = true
```

- **Trust it once.** Codex does not run a new or changed hook. On the next start it says "1 hook needs review before it can run"; review and trust it there, and Codex records a `trusted_hash` in `config.toml`. Editing the hook entry asks again.
- **Run with `--ask-for-approval on-request`** (the default). With `never`, Codex asks nothing, so nothing reaches the hook.
- If `~/.codex/hooks.json` already has a `PermissionRequest` hook, the first to decide wins, as for Claude.

## Limits

- Claude runs the hook only when it would show a prompt. Allow rules, `acceptEdits` for edits, `auto` and bypass modes never reach it.
- When several `PermissionRequest` hooks are set (user, project or local settings), the first to decide wins. A repo's own hook can answer before the card.
- `ASTROLABE_STATE_DIR` moves the socket, as for the relay. With neither it nor `HOME` set, the hook prints nothing. `ASTROLABE_HOOK_DEADLINE_MS` can shorten the deadline (tests), never lengthen it.
