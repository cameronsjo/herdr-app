#!/usr/bin/env bash
# Fake harness child for the relay integration tests. Arguments are ignored.
#
#   FAKE_FRAMES       file whose lines are printed to stdout
#   FAKE_STDIN_LOG    every stdin line read is appended here
#   FAKE_READ_BEFORE  stdin lines to read (and log) before printing frames (default 0)
#   FAKE_MODE         serve:       print frames, then log stdin until EOF (default)
#                     exit:        print frames, then exit (the child dies with work pending)
#                     close-stdin: close stdin, print frames, then sleep, so the relay's
#                                  next stdin write fails with EPIPE
#                     stall:       print frames, read nothing for FAKE_STALL_SECS, then serve
#                     egress:      exec tests/fixtures/fake-egress-child.pl (same pid), which asks
#                                  the relay for egress itself; see that file for its variables
#   FAKE_STALL_SECS   seconds the stall mode waits before reading stdin (default 3)
#
# Warm Pi pool (FAKE_MODE=warm): started with no `--session` argument, the child first reads
# one stdin line (the relay's `switch_session`), logs it, and answers it with a `response`
# frame carrying that id: `success: true`, or `success: false` and exit when
# FAKE_SWITCH_FAIL=1. It then behaves as FAKE_AFTER names (default serve). Started with
# `--session` (a cold spawn) it skips the handshake and behaves as FAKE_AFTER too.
#   FAKE_AFTER        the mode to run after the warm handshake: serve | exit | ...
set -u
log=${FAKE_STDIN_LOG:?FAKE_STDIN_LOG is required}
frames=${FAKE_FRAMES:?FAKE_FRAMES is required}
read_before=${FAKE_READ_BEFORE:-0}

mode=${FAKE_MODE:-serve}
if [ "$mode" = egress ]; then
  exec /usr/bin/perl "$(dirname "$0")/fake-egress-child.pl"
fi
if [ "$mode" = warm ]; then
  mode=${FAKE_AFTER:-serve}
  case " $* " in
    *" --session "*) ;;
    *)
      IFS= read -r line || exit 0
      printf '%s\n' "$line" >>"$log"
      id=$(printf '%s' "$line" | sed -n 's/.*"id":"\([^"]*\)".*/\1/p')
      if [ "${FAKE_SWITCH_FAIL:-0}" = 1 ]; then
        printf '{"type":"response","id":"%s","command":"switch_session","success":false,"error":"fake refusal"}\n' "$id"
        exit 0
      fi
      printf '{"type":"response","id":"%s","command":"switch_session","success":true,"data":{"cancelled":false}}\n' "$id"
      ;;
  esac
fi

i=0
while [ "$i" -lt "$read_before" ]; do
  IFS= read -r line || exit 0
  printf '%s\n' "$line" >>"$log"
  i=$((i + 1))
done

case "$mode" in
  exit)
    cat "$frames"
    exit 0
    ;;
  close-stdin)
    exec 0<&-
    cat "$frames"
    sleep 30
    ;;
  stall)
    cat "$frames"
    sleep "${FAKE_STALL_SECS:-3}"
    while IFS= read -r line; do
      printf '%s\n' "$line" >>"$log"
    done
    ;;
  *)
    cat "$frames"
    while IFS= read -r line; do
      printf '%s\n' "$line" >>"$log"
    done
    ;;
esac
