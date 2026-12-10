# FORK(ui-smoke): writes the relay state.json that astrolabe-needs-you reads.
#
#   python3 state.py <out-file> <shared-fixture>
#
# The fixture is scripts/fixtures/astrolabe-state.json, a copy of the relay's own test
# fixture. Only its time fields move: every `...AtMs` value shifts by one amount so the
# newest lands five minutes ago. The shape stays the relay's.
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


with open(sys.argv[2]) as f:
    state = json.load(f)
found = []
times(state, found)
if found:
    state = shift(state, now - 300000 - max(found))

with open(sys.argv[1], "w") as f:
    json.dump(state, f, indent=1)
