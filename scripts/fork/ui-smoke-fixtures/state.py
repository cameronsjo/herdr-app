# FORK(ui-smoke): writes the relay state.json that astrolabe-needs-you reads.
#
#   python3 state.py <out-file> [shared-fixture]
#
# With the shared fixture (scripts/fixtures/astrolabe-state.json, a copy of the relay's own
# test fixture), only its time fields move: every `...AtMs` value shifts by one amount so the
# newest lands five minutes ago. The shape stays the relay's. Without it, a small stand-in.
import json, sys, time

now = int(time.time() * 1000)


def times(node, out):
    if isinstance(node, dict):
        for k, v in node.items():
            if k.endswith("AtMs") and isinstance(v, int) and not isinstance(v, bool):
                out.append(v)
            else:
                times(v, out)
    elif isinstance(node, list):
        for v in node:
            times(v, out)


def shift(node, by):
    if isinstance(node, dict):
        return {k: (v + by if k.endswith("AtMs") and isinstance(v, int) and not isinstance(v, bool) else shift(v, by)) for k, v in node.items()}
    if isinstance(node, list):
        return [shift(v, by) for v in node]
    return node


if len(sys.argv) > 2:
    with open(sys.argv[2]) as f:
        state = json.load(f)
    found = []
    times(state, found)
    if found:
        state = shift(state, now - 300000 - max(found))
else:
    state = {
        "version": 3,
        "relayPid": 0,
        "pendingCount": 1,
        "needsYou": [
            {"id": "apr_smoke1", "sessionId": "cc-smoke1", "spaceId": "default", "kind": "tool",
             "title": "Bash", "detail": "npm run build", "options": [], "remainingAwakeMs": 540000},
        ],
        "forms": [],
        "sessions": {
            "cc-smoke1": {"harness": "claude-code", "space": None, "mode": "ui", "live": True,
                          "pane": {"kind": "session_page", "path": "/session/cc-smoke1"}, "network": {},
                          "topic": "Fix the login redirect", "state": "working", "createdAtMs": now - 600000},
            "pi-smoke2": {"harness": "pi", "space": None, "mode": "terminal", "live": False, "pane": None,
                          "network": {}, "topic": "Old chat", "state": "exited", "createdAtMs": now - 86400000},
        },
    }

with open(sys.argv[1], "w") as f:
    json.dump(state, f, indent=1)
