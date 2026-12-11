#!/usr/bin/env python3
# FORK(ui-smoke): writes a small Claude Code transcript for the Timeline pane's shot:
# typed asks, one from another session, a pull request and an issue the session made,
# and a compaction. The shapes are the ones src/fork/session_timeline.rs reads.
#
#   transcript.py <out.jsonl>
import json, sys

def user(text, at):
    return {"type": "user", "timestamp": at, "cwd": "/work/alpha", "gitBranch": "login-fix",
            "message": {"role": "user", "content": text}}

def tool(id, name, input, at):
    return {"type": "assistant", "timestamp": at,
            "message": {"content": [{"type": "tool_use", "id": id, "name": name, "input": input}]}}

def result(id, out, at):
    return {"type": "user", "timestamp": at,
            "message": {"content": [{"type": "tool_result", "tool_use_id": id, "content": out}]}}

rows = [
    user("Fix the login test that fails on a slow token refresh", "2026-12-11T13:02:00Z"),
    user("Retry the refresh once, then show the sign-in screen", "2026-12-11T13:09:00Z"),
    tool("a", "Bash", {"command": "gh pr create --title \"Retry a failed token refresh\" --body x"}, "2026-12-11T13:31:00Z"),
    result("a", "https://github.com/example/alpha/pull/42\n", "2026-12-11T13:31:05Z"),
    {"type": "system", "subtype": "compact_boundary", "timestamp": "2026-12-11T13:40:00Z"},
    user("<hc from=\"t3\">review found a missing backoff</hc>", "2026-12-11T13:44:00Z"),
    user("Add the backoff and file the 401 question", "2026-12-11T13:46:00Z"),
    tool("b", "Bash", {"command": "gh issue create -t 'Should a 401 retry?' -b x"}, "2026-12-11T13:50:00Z"),
    result("b", "https://github.com/example/alpha/issues/43\n", "2026-12-11T13:50:03Z"),
    user("<command-message>timeline</command-message>\n<command-name>/timeline</command-name>\n<command-args>last hour</command-args>", "2026-12-11T13:58:00Z"),
]
with open(sys.argv[1], "w") as f:
    for r in rows:
        f.write(json.dumps(r) + "\n")
