#!/usr/bin/env bash
# Regression test for scripts/install.sh: .prev is kept as a pair, so rollback never restores
# a relay and ctl that never ran together. Runs in a temp dir with stub cargo/pgrep and fake
# binaries; it never touches the installed relay. Usage: install-pair.test.sh [install.sh]
set -uo pipefail
SRC="${1:-$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/install.sh}"
T=$(mktemp -d "${TMPDIR:-/tmp}/astinst.XXXXXX"); trap 'rm -rf "$T"' EXIT
mkdir -p "$T/root/scripts" "$T/root/distribution" "$T/root/target/release" "$T/bin" "$T/state" "$T/stubs" "$T/home"
cp "$SRC" "$T/root/scripts/install.sh"; : > "$T/root/Cargo.toml"
cp "$(dirname "$SRC")/../distribution/"*.plist.in "$T/root/distribution/"
printf '#!/bin/sh\nexit 0\n' > "$T/stubs/cargo"; printf '#!/bin/sh\nexit 1\n' > "$T/stubs/pgrep"
printf '#!/bin/sh\nexit 0\n' > "$T/stubs/launchctl"; chmod +x "$T/stubs/"*
# HOME and the stub launchctl keep the default launchd path off the real LaunchAgents.
export PATH="$T/stubs:/usr/bin:/bin:/usr/sbin" HOME="$T/home" ASTROLABE_BIN_DIR="$T/bin" ASTROLABE_STATE_DIR="$T/state"
unset ASTROLABE_LAUNCH_AGENTS_DIR
mk() { # $1=relay tag $2=ctl tag
  printf '#!/bin/sh\n# relay %s\nexit 0\n' "$1" > "$T/root/target/release/astrolabe-relay"
  printf '#!/bin/sh\n# ctl %s\necho ok\n' "$2" > "$T/root/target/release/astrolabe-ctl"
  chmod +x "$T/root/target/release/"*
}
tag() { sed -n 's/^# //p' "$1"; }
run() { bash "$T/root/scripts/install.sh" "$@" >/dev/null 2>"$T/err" || { echo "FAIL: install.sh $* exited non-zero"; cat "$T/err"; exit 1; }; }
mk r1 c1; run install
mk r2 c2; run install
mk r2 c3; run install
pair="$(tag "$T/bin/astrolabe-relay.prev")+$(tag "$T/bin/astrolabe-ctl.prev")"
echo "prev after C: $pair (want relay r2+ctl c2)"
run rollback
got="$(tag "$T/bin/astrolabe-relay")+$(tag "$T/bin/astrolabe-ctl")"
echo "after rollback: $got"
mk r2 c3; run install; run install   # same build twice keeps .prev
pair2="$(tag "$T/bin/astrolabe-relay.prev")+$(tag "$T/bin/astrolabe-ctl.prev")"
echo "prev after same-build reinstall: $pair2"
left="$(find "$T/bin" -name '.astrolabe-*.new.*' -o -name '.astrolabe-*.old.*' | wc -l | tr -d ' ')"
if [ "$left" != 0 ]; then echo "FAIL: $left staging files left in the bin dir"; exit 1; fi
if [ "$got" != "relay r2+ctl c2" ]; then echo "FAIL: rollback gave a never-run pair"; exit 1; fi
echo PASS
