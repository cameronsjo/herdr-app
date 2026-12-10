#!/usr/bin/env bash
# Build and install astrolabe-relay + astrolabe-ctl into ~/.local/bin, or roll back to the
# previous pair.
#
#   scripts/install.sh install [--force] [--no-launchd]
#       build --release, back up the installed pair to <bin>.prev, install the pair, render
#       distribution/com.cameronsjo.astrolabe-relay.plist.in with $HOME into
#       ~/Library/LaunchAgents/, and (re)start the relay through launchd
#   scripts/install.sh rollback [--force] [--no-launchd]
#       put the .prev pair back and restart the relay (through launchd when its plist exists)
#
# Both refuse while the relay has live sessions (restarting it kills them) unless --force
# is given. --no-launchd leaves the LaunchAgent alone (nothing rendered, nothing bootstrapped);
# the relay then runs only when astrolabe-ctl autostarts it. The agent is also left alone when
# ASTROLABE_BIN_DIR or ASTROLABE_STATE_DIR is overridden without ASTROLABE_LAUNCH_AGENTS_DIR, so a
# trial install into a scratch dir never repoints the real agent, and when a path holds a character
# the plist cannot carry (the rest of the install still runs). The pair is replaced together: both
# are staged first, and if the second rename fails the first is restored, so a mixed pair is
# never left installed. Every install and rollback is recorded in
# ~/.local/state/astrolabe/installed (SHA-256s, git revision, time).
set -euo pipefail

BINS=(astrolabe-relay astrolabe-ctl)

usage() {
  sed -n '2,/^[^#]/{/^#/s/^# \{0,1\}//p;}' "${BASH_SOURCE[0]}"
}

repo_root() {
  local src="${BASH_SOURCE[0]}"
  while [ -L "$src" ]; do src="$(readlink "$src")"; done
  cd "$(dirname "$src")/.." && pwd
}

LABEL=com.cameronsjo.astrolabe-relay

bin_dir() { printf '%s\n' "${ASTROLABE_BIN_DIR:-$HOME/.local/bin}"; }
state_dir() { printf '%s\n' "${ASTROLABE_STATE_DIR:-$HOME/.local/state/astrolabe}"; }
agents_dir() { printf '%s\n' "${ASTROLABE_LAUNCH_AGENTS_DIR:-$HOME/Library/LaunchAgents}"; }
plist_path() { printf '%s/%s.plist\n' "$(agents_dir)" "$LABEL"; }

log() { printf '[astrolabe-install] %s\n' "$*" >&2; }
die() { log "$*"; exit 1; }

require_tools() {
  local t
  for t in "$@"; do
    command -v "$t" >/dev/null || die "required tool not found on PATH: $t"
  done
}

# Prints the relay's live session list, or nothing when no relay is running. Never starts
# a relay: astrolabe-ctl ps would autostart one, so check for the process first.
live_sessions() {
  local ctl="$1" out rc=0
  pgrep -x astrolabe-relay >/dev/null || rc=$?
  case "$rc" in
    0) ;;
    1) return 0 ;;
    *) die "pgrep failed (rc=$rc); cannot tell whether a relay is running" ;;
  esac
  out="$("$ctl" ps)" || die "astrolabe-ctl ps failed; refusing to restart a relay whose state is unknown"
  case "$out" in
    *'"sessions":[]'*) return 0 ;;
    *) printf '%s\n' "$out" ;;
  esac
}

# Refuses (unless --force) when restarting the relay would kill live sessions.
guard_live_sessions() {
  local force="$1" ctl sessions
  ctl="$(bin_dir)/astrolabe-ctl"
  [ -x "$ctl" ] || return 0
  sessions="$(live_sessions "$ctl")"
  if [ -n "$sessions" ] && [ "$force" != "--force" ]; then
    log "live sessions would be killed by the restart:"
    printf '%s\n' "$sessions" >&2
    die "refusing; finish them or pass --force"
  fi
}

sha() { shasum -a 256 "$1" | cut -c1-64; }

record() {
  local action="$1" extra="${2:-}" dir rev line b
  dir="$(state_dir)"
  mkdir -p "$dir"
  rev="$(git -C "$(repo_root)" rev-parse HEAD 2>/dev/null || printf 'unknown')"
  line="$(date -u +%Y-%m-%dT%H:%M:%SZ) $action rev=$rev"
  for b in "${BINS[@]}"; do
    line="$line $b=$(sha "$(bin_dir)/$b")"
  done
  if [ -n "$extra" ]; then line="$line $extra"; fi
  (umask 077 && printf '%s\n' "$line" >>"$dir/installed")
  log "recorded: $line"
}

# Prints 1 when this run manages the LaunchAgent, else 0 (and why, on stderr). It is off under
# --no-launchd, without launchctl, when a path cannot be written into the plist, and when
# ASTROLABE_BIN_DIR or ASTROLABE_STATE_DIR is overridden without ASTROLABE_LAUNCH_AGENTS_DIR: a trial
# install into a scratch dir must not repoint the real login agent at it.
launchd_mode() {
  if [ "$1" != 1 ]; then echo 0; return 0; fi
  if ! command -v launchctl >/dev/null; then
    log "launchctl not found; leaving the LaunchAgent alone"
    echo 0; return 0
  fi
  if [ -z "${ASTROLABE_LAUNCH_AGENTS_DIR:-}" ] && { [ -n "${ASTROLABE_BIN_DIR:-}" ] || [ -n "${ASTROLABE_STATE_DIR:-}" ]; }; then
    log "ASTROLABE_BIN_DIR/ASTROLABE_STATE_DIR is overridden; leaving the real LaunchAgent alone (set ASTROLABE_LAUNCH_AGENTS_DIR to manage one)"
    echo 0; return 0
  fi
  if ! plist_paths_ok; then echo 0; return 0; fi
  echo 1
}

# Succeeds when HOME, the bin dir and the state dir can be written into the plist: absolute, and
# free of the characters XML or the substitution would treat specially (refused, not escaped).
# On a refusal it logs why and fails, so only the launchd step is skipped, never the install.
plist_paths_ok() {
  local v
  for v in "$HOME" "$(bin_dir)" "$(state_dir)"; do
    case "$v" in
      /*) ;;
      *) log "launchd step skipped: path is not absolute: $v"; return 1 ;;
    esac
    case "$v" in
      *[\&\<\>\"\'\\]* | *$'\n'*)
        log "launchd step skipped: a path has a character the plist cannot hold (& < > quote backslash newline): $v"
        return 1
        ;;
    esac
  done
}

# Renders the plist template with this machine's paths; plist_paths_ok has already vetted them.
render_plist() {
  local root="$1" out="$2" tpl text tmp
  tpl="$root/distribution/$LABEL.plist.in"
  [ -f "$tpl" ] || die "plist template not found: $tpl"
  # Bash 5.2 reads & in a replacement as the matched text; plist_paths_ok refused any, but keep it off.
  shopt -u patsub_replacement 2>/dev/null || true
  text="$(cat "$tpl")"
  text="${text//@HOME@/$HOME}"
  text="${text//@BIN_DIR@/$(bin_dir)}"
  text="${text//@STATE_DIR@/$(state_dir)}"
  case "$text" in
    *@HOME@* | *@BIN_DIR@* | *@STATE_DIR@*) die "unrendered placeholder left in $tpl" ;;
  esac
  mkdir -p "$(dirname "$out")" "$(state_dir)"
  tmp="$(mktemp "$out.XXXXXX")" || die "cannot create a temp file beside $out"
  printf '%s\n' "$text" >"$tmp" || { rm -f "$tmp"; die "writing $out failed"; }
  if command -v plutil >/dev/null && ! plutil -lint "$tmp" >/dev/null; then
    rm -f "$tmp"
    die "rendered plist failed plutil -lint; nothing installed"
  fi
  mv -f "$tmp" "$out" || { rm -f "$tmp"; die "installing $out failed"; }
  log "rendered $out"
}

# Reloads the LaunchAgent: bootout (not-loaded is fine), then bootstrap. A bootstrap right after
# a bootout can fail while the old job is still tearing down, so it is retried briefly. Returns
# non-zero when it never took, so the caller can still bring the relay up before failing.
bootstrap_launchd() {
  local plist domain n
  plist="$(plist_path)"
  domain="gui/$(id -u)"
  launchctl bootout "$domain/$LABEL" >/dev/null 2>&1 || true
  for n in 1 2 3 4 5; do
    if launchctl bootstrap "$domain" "$plist"; then
      log "bootstrapped $domain/$LABEL"
      return 0
    fi
    sleep 1
  done
  log "launchctl bootstrap $domain $plist failed; the relay is not under launchd"
  return 1
}

# Waits for the relay launchd just started to accept on operator.sock. astrolabe-ctl autostarts a
# second relay when it cannot connect, so asking it for status before the socket is up would race
# launchd's. The relay removes its sockets on shutdown, so a socket that connects is the new one.
wait_for_relay_socket() {
  local sock tries="${ASTROLABE_SOCKET_WAIT_SECS:-5}" n=0
  sock="$(state_dir)/operator.sock"
  while [ "$n" -lt $((tries * 10)) ]; do
    if [ -S "$sock" ] && { ! command -v nc >/dev/null || nc -U -w 1 "$sock" </dev/null >/dev/null 2>&1; }; then
      return 0
    fi
    sleep 0.1
    n=$((n + 1))
  done
  log "operator.sock did not come up within ${tries}s; astrolabe-ctl will start the relay itself"
}

restart_relay() {
  local agent="$1" ctl rc=0
  ctl="$(bin_dir)/astrolabe-ctl"
  "$ctl" stop >/dev/null
  if [ "$agent" = 1 ] && [ -f "$(plist_path)" ]; then
    if bootstrap_launchd; then wait_for_relay_socket; else rc=1; fi
  fi
  "$ctl" status
  return "$rc"
}

# Replaces both binaries as a pair: $1 and $2 are the new relay and ctl, staged beside the targets first. Each rename is atomic; if the second fails, the first target is put back as it was, so the pair never mixes versions.
place_pair() {
  local dir src_relay="$1" src_ctl="$2" b
  dir="$(bin_dir)"
  local new_relay="$dir/.astrolabe-relay.new.$$" new_ctl="$dir/.astrolabe-ctl.new.$$"
  local old_relay="$dir/.astrolabe-relay.old.$$"
  if ! { cp "$src_relay" "$new_relay" && chmod 755 "$new_relay"; }; then
    rm -f "$new_relay"
    die "staging astrolabe-relay failed"
  fi
  if ! { cp "$src_ctl" "$new_ctl" && chmod 755 "$new_ctl"; }; then
    rm -f "$new_relay" "$new_ctl"
    die "staging astrolabe-ctl failed"
  fi
  if [ -e "$dir/astrolabe-relay" ]; then
    cp -p "$dir/astrolabe-relay" "$old_relay" || { rm -f "$new_relay" "$new_ctl"; die "snapshotting astrolabe-relay failed"; }
  fi
  mv -f "$new_relay" "$dir/astrolabe-relay" || { rm -f "$new_relay" "$new_ctl" "$old_relay"; die "installing astrolabe-relay failed; nothing changed"; }
  if ! mv -f "$new_ctl" "$dir/astrolabe-ctl"; then
    rm -f "$new_ctl"
    if [ -e "$old_relay" ]; then
      mv -f "$old_relay" "$dir/astrolabe-relay" || die "installing astrolabe-ctl failed AND restoring astrolabe-relay failed; restore it from $old_relay"
    else
      rm -f "$dir/astrolabe-relay"
    fi
    die "installing astrolabe-ctl failed; astrolabe-relay restored, nothing changed"
  fi
  rm -f "$old_relay"
  for b in "${BINS[@]}"; do log "installed $dir/$b"; done
}

do_install() {
  local force="$1" agent root dir b changed=0 extra=""
  require_tools cargo pgrep shasum
  root="$(repo_root)"
  dir="$(bin_dir)"
  agent="$(launchd_mode "$2")"
  mkdir -p "$dir"

  log "building release binaries in $root"
  cargo build --release --workspace --manifest-path "$root/Cargo.toml"

  guard_live_sessions "$force"
  # Render before the pair is placed, so a refused path or a failed lint leaves the install untouched.
  if [ "$agent" = 1 ]; then
    render_plist "$root" "$(plist_path)"
    extra="launchd=1 plist=$(sha "$(plist_path)")"
  fi

  for b in "${BINS[@]}"; do
    [ -x "$root/target/release/$b" ] || die "build produced no $root/target/release/$b"
    if [ ! -e "$dir/$b" ] || [ "$(sha "$dir/$b")" != "$(sha "$root/target/release/$b")" ]; then
      changed=1
    fi
  done
  # .prev is a pair: when either binary changes, back up both, so rollback restores a pair that
  # ran together. Re-installing the same build keeps the existing pair as the real previous version.
  if [ "$changed" -eq 0 ]; then
    log "build unchanged; keeping the existing .prev pair"
  else
    for b in "${BINS[@]}"; do
      if [ -e "$dir/$b" ]; then
        cp -p "$dir/$b" "$dir/$b.prev"
      fi
    done
  fi
  place_pair "$root/target/release/astrolabe-relay" "$root/target/release/astrolabe-ctl"
  record install "$extra"
  restart_relay "$agent"
}

do_rollback() {
  local force="$1" agent dir b
  require_tools pgrep shasum
  dir="$(bin_dir)"
  agent="$(launchd_mode "$2")"
  for b in "${BINS[@]}"; do
    [ -e "$dir/$b.prev" ] || die "no $dir/$b.prev to roll back to"
  done
  guard_live_sessions "$force"
  # An installed agent is re-rendered, so one copied from an old template picks up this machine's paths.
  if [ "$agent" = 1 ] && [ -f "$(plist_path)" ]; then
    render_plist "$(repo_root)" "$(plist_path)"
  fi
  place_pair "$dir/astrolabe-relay.prev" "$dir/astrolabe-ctl.prev"
  record rollback
  restart_relay "$agent"
}

# Parses "[--force] [--no-launchd]" (either order) into FORCE and USE_LAUNCHD.
parse_flags() {
  FORCE="" USE_LAUNCHD=1
  local a
  for a in "$@"; do
    case "$a" in
      --force) FORCE=--force ;;
      --no-launchd) USE_LAUNCHD=0 ;;
      *) usage >&2; exit 2 ;;
    esac
  done
}

main() {
  case "${1:-}" in
    install)
      shift
      parse_flags "$@"
      do_install "$FORCE" "$USE_LAUNCHD"
      ;;
    rollback)
      shift
      parse_flags "$@"
      do_rollback "$FORCE" "$USE_LAUNCHD"
      ;;
    -h | --help | help) usage ;;
    *) usage >&2; exit 2 ;;
  esac
}

main "$@"
