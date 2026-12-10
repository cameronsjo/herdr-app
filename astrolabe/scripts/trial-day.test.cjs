// Tests for scripts/trial-day. Run: node --test scripts/trial-day.test.cjs
"use strict";

const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { execFileSync, spawnSync } = require("node:child_process");
const { summarize } = require("./trial-day");

const SCRIPT = path.join(__dirname, "trial-day");
const EVENTS = path.join(__dirname, "..", "tests", "fixtures", "trial-day-events.jsonl");
// Between the fixture's pre-trial record (seq 1) and the trial's records (seq 2+).
const TRIAL_START = new Date(1796250000000).toISOString();

function tempState() {
  return fs.mkdtempSync(path.join(os.tmpdir(), "trial-day-"));
}

function fakeCtl(dir, statusJson) {
  const ctl = path.join(dir, "fake-ctl");
  fs.writeFileSync(ctl, `#!/bin/sh\nprintf '%s\\n' '${statusJson}'\n`, { mode: 0o755 });
  return ctl;
}

function run(args, env) {
  return spawnSync(process.execPath, [SCRIPT, ...args], {
    encoding: "utf8",
    env: { ...process.env, ...env },
  });
}

test("summarize counts escapes, approval.resolved by resolvedBy, and approval.refused by reason since the start marker", () => {
  const escapes = `# trial start ${TRIAL_START}\n2026-12-03T10:00:00.000Z\topened Ghostty for git rebase\n2026-12-03T11:00:00.000Z\tClaude Desktop for a screenshot\n`;
  const s = summarize(escapes, fs.readFileSync(EVENTS, "utf8"));
  assert.equal(s.startedAt, TRIAL_START);
  assert.equal(s.escapes, 2);
  assert.deepEqual(s.escapeReasons, ["opened Ghostty for git rebase", "Claude Desktop for a screenshot"]);
  assert.deepEqual(s.resolvedBy, { operator: 2, timeout: 1, child_exit: 1, write_failed: 1 });
  assert.deepEqual(s.refused, { shown_mismatch: 1 });
  assert.equal(s.malformedEventLines, 0);
});

test("start refuses when the relay reports the event log disabled", () => {
  const dir = tempState();
  const r = run(["start"], {
    ASTROLABE_STATE_DIR: dir,
    ASTROLABE_CTL: fakeCtl(dir, '{"ok":true,"data":{"eventLog":"disabled"}}'),
  });
  assert.equal(r.status, 1, r.stderr);
  assert.match(r.stderr, /event log is "disabled"/);
  assert.equal(fs.existsSync(path.join(dir, "escapes.log")), false);
});

test("start refuses an older relay that does not report eventLog", () => {
  const dir = tempState();
  const r = run(["start"], {
    ASTROLABE_STATE_DIR: dir,
    ASTROLABE_CTL: fakeCtl(dir, '{"ok":true,"data":{"relayPid":1}}'),
  });
  assert.equal(r.status, 1, r.stderr);
  assert.match(r.stderr, /unreported/);
});

test("start creates a 0600 log, rotates an old one, and escape + --summary score it", () => {
  const dir = tempState();
  const env = {
    ASTROLABE_STATE_DIR: dir,
    ASTROLABE_CTL: fakeCtl(dir, '{"ok":true,"data":{"eventLog":"ok"}}'),
  };
  fs.writeFileSync(path.join(dir, "escapes.log"), "old trial\n");
  const started = run(["start"], env);
  assert.equal(started.status, 0, started.stderr);
  assert.match(started.stdout, /escape "<reason>"/);
  const log = path.join(dir, "escapes.log");
  assert.equal(fs.statSync(log).mode & 0o777, 0o600);
  const rotated = fs.readdirSync(dir).filter((f) => f.startsWith("escapes.log."));
  assert.equal(rotated.length, 1);
  assert.equal(fs.readFileSync(path.join(dir, rotated[0]), "utf8"), "old trial\n");

  assert.equal(run(["escape", "raw", "terminal", "for", "ssh"], env).status, 0);
  // The fixture's trial records are timestamped after the pre-trial one; rewrite the start
  // marker so the trial window matches the fixture.
  const text = fs.readFileSync(log, "utf8").replace(/^# trial start .*$/m, `# trial start ${TRIAL_START}`);
  fs.writeFileSync(log, text);
  fs.copyFileSync(EVENTS, path.join(dir, "events.jsonl"));

  const out = execFileSync(process.execPath, [SCRIPT, "--summary", "--json"], { encoding: "utf8", env: { ...process.env, ...env } });
  const s = JSON.parse(out);
  assert.equal(s.escapes, 1);
  assert.deepEqual(s.escapeReasons, ["raw terminal for ssh"]);
  assert.deepEqual(s.resolvedBy, { operator: 2, timeout: 1, child_exit: 1, write_failed: 1 });

  const human = run(["--summary"], env);
  assert.equal(human.status, 0, human.stderr);
  assert.match(human.stdout, /timeouts: 1/);
  assert.match(human.stdout, /escapes: 1/);
  assert.match(human.stdout, /approval\.refused \(card did not match the relay record\): 1/);
});

test("escape before start fails", () => {
  const dir = tempState();
  const r = run(["escape", "x"], { ASTROLABE_STATE_DIR: dir });
  assert.equal(r.status, 1);
  assert.match(r.stderr, /run "trial-day start" first/);
});
