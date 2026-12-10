# FORK(ui-smoke): writes a relay state.json (what astrolabe-needs-you reads) with
# timestamps from now. Usage: python3 state.py <out-file>
import json, sys, time

now = int(time.time() * 1000)
state = {
    "version": 3,
    "relayPid": 0,
    "pendingCount": 2,
    "shownVersions": [2, 3],
    "needsYou": [
        {"id": "apr_smoke1", "sessionId": "cc-smoke1", "spaceId": "default", "kind": "tool",
         "title": "Bash", "detail": "npm run build", "options": [], "remainingAwakeMs": 540000},
    ],
    "forms": [
        {"id": "frm_smoke1", "sessionId": "cc-smoke2", "spaceId": "default",
         "title": "Pick a deploy target", "inputKind": "text"},
    ],
    "sessions": {
        "cc-smoke1": {"harness": "claude-code", "space": None, "mode": "ui", "live": True,
                      "pane": {"kind": "session_page", "path": "/session/cc-smoke1"}, "network": {},
                      "topic": "Fix the login redirect", "state": "working", "createdAtMs": now - 600000},
        "cc-smoke2": {"harness": "claude-code", "space": None, "mode": "ui", "live": True,
                      "pane": {"kind": "session_page", "path": "/session/cc-smoke2"}, "network": {},
                      "topic": "Write release notes", "state": "waiting", "createdAtMs": now - 120000},
        "pi-smoke3": {"harness": "pi", "space": None, "mode": "terminal", "live": False, "pane": None,
                      "network": {}, "topic": "Old chat", "state": "exited", "createdAtMs": now - 86400000},
    },
}
with open(sys.argv[1], "w") as f:
    json.dump(state, f, indent=1)
