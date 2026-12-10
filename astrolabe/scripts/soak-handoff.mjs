#!/usr/bin/env node
// Live Phase 1 Outside-Judge Soak Benchmark:
// 1. Measures the Terminal -> Rich UI handoff of a Pi session, 5 runs, reporting p50 and max
//    against the <500 ms target:
//      warm: `switch_session` on an already-booted `pi --mode rpc` process (the relay's
//            warm pool path), timed from the frame write to Pi's response.
//      cold: a fresh `pi --mode rpc --session <file>` spawn (the fallback path), timed from
//            spawn to its first `get_state` response.
//    This drives `pi` directly, not through a running relay: the relay's own overhead
//    (session lookup, lock, event emit) is not in these numbers.
// 2. Measures `claude -p --output-format stream-json --input-format stream-json --permission-prompt-tool=stdio`
//    `initialize` latency (target: <500 ms).
// Zero LLM API tokens spent.

import { spawn } from "node:child_process";
import fs from "node:fs";
import { performance } from "node:perf_hooks";

async function benchmarkPiWarmSwitch() {
  const sessionPath = `/tmp/astrolabe-soak-pi-${Date.now()}.jsonl`;
  // Minimal valid Pi v3 session header line so `switch_session` loads a real file
  const header = JSON.stringify({
    type: "session",
    version: 3,
    id: "soak-test-session",
    timestamp: new Date().toISOString(),
    cwd: process.cwd(),
  });
  fs.writeFileSync(sessionPath, `${header}\n`, "utf8");

  return new Promise((resolve, reject) => {
    const tBoot = performance.now();
    const p = spawn("pi", ["--mode", "rpc"], { stdio: ["pipe", "pipe", "pipe"] });
    let buf = "";
    let tSwitch = 0;
    let bootMs = 0;
    let settled = false;

    const timer = setTimeout(() => {
      if (!settled) {
        settled = true;
        p.kill("SIGTERM");
        reject(new Error("pi warm switch_session timed out"));
      }
    }, 15_000);

    p.stdout.on("data", (chunk) => {
      buf += chunk.toString();
      const lines = buf.split("\n");
      buf = lines.pop() ?? "";
      for (const line of lines) {
        if (!line.trim()) continue;
        let msg;
        try {
          msg = JSON.parse(line);
        } catch {
          continue;
        }
        if (msg.type === "response" && msg.id === "warm_ready") {
          bootMs = Math.round(performance.now() - tBoot);
          tSwitch = performance.now();
          p.stdin.write(
            `${JSON.stringify({ id: "sw1", type: "switch_session", sessionPath })}\n`
          );
        } else if (msg.type === "response" && msg.id === "sw1") {
          const switchMs = Math.round(performance.now() - tSwitch);
          settled = true;
          clearTimeout(timer);
          p.stdin.end();
          p.on("exit", () => {
            try {
              fs.unlinkSync(sessionPath);
            } catch {}
            resolve({ bootMs, switchMs, success: msg.success, cancelled: msg.data?.cancelled });
          });
        }
      }
    });

    p.stdin.write(`${JSON.stringify({ id: "warm_ready", type: "get_state" })}\n`);
  });
}

const HANDOFF_RUNS = 5;
const TARGET_MS = 500;

function writeSessionFile(tag) {
  const sessionPath = `/tmp/astrolabe-soak-${tag}-${Date.now()}.jsonl`;
  const header = JSON.stringify({
    type: "session",
    version: 3,
    id: `soak-${tag}`,
    timestamp: new Date().toISOString(),
    cwd: process.cwd(),
  });
  fs.writeFileSync(sessionPath, `${header}\n`, "utf8");
  return sessionPath;
}

// Cold handoff: spawn `pi --mode rpc --session <file>` and wait for it to answer get_state.
async function benchmarkPiColdHandoff() {
  const sessionPath = writeSessionFile("cold");
  return new Promise((resolve, reject) => {
    const t0 = performance.now();
    const p = spawn("pi", ["--mode", "rpc", "--session", sessionPath], {
      stdio: ["pipe", "pipe", "pipe"],
    });
    let buf = "";
    let settled = false;
    const finish = (fn) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      try {
        fs.unlinkSync(sessionPath);
      } catch {}
      fn();
    };
    const timer = setTimeout(() => {
      p.kill("SIGTERM");
      finish(() => reject(new Error("pi cold handoff timed out")));
    }, 15_000);
    p.on("error", (e) => finish(() => reject(e)));
    p.stdout.on("data", (chunk) => {
      buf += chunk.toString();
      const lines = buf.split("\n");
      buf = lines.pop() ?? "";
      for (const line of lines) {
        let msg;
        try {
          msg = JSON.parse(line);
        } catch {
          continue;
        }
        if (msg.type === "response" && msg.id === "cold_ready") {
          const coldMs = Math.round(performance.now() - t0);
          p.stdin.end();
          p.kill("SIGTERM");
          finish(() => resolve({ coldMs, success: msg.success }));
        }
      }
    });
    p.stdin.write(`${JSON.stringify({ id: "cold_ready", type: "get_state" })}\n`);
  });
}

function percentile(values, q) {
  const sorted = [...values].sort((a, b) => a - b);
  const idx = Math.min(sorted.length - 1, Math.ceil(q * sorted.length) - 1);
  return sorted[Math.max(0, idx)];
}

function summarize(values) {
  return { runs: values.length, p50: percentile(values, 0.5), max: Math.max(...values), all: values };
}

async function benchmarkClaudeInit() {
  return new Promise((resolve, reject) => {
    const t0 = performance.now();
    const p = spawn(
      "claude",
      [
        "-p",
        "--output-format",
        "stream-json",
        "--input-format",
        "stream-json",
        "--verbose",
        "--permission-prompt-tool=stdio",
        "--setting-sources",
        "",
      ],
      {
        stdio: ["pipe", "pipe", "pipe"],
        env: {
          ...process.env,
          CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC: "1",
          DISABLE_TELEMETRY: "1",
        },
      }
    );
    let buf = "";
    let settled = false;
    const timer = setTimeout(() => {
      if (!settled) {
        settled = true;
        p.kill("SIGTERM");
        reject(new Error("claude initialize timed out"));
      }
    }, 8_000);

    p.stdout.on("data", (chunk) => {
      buf += chunk.toString();
      const lines = buf.split("\n");
      buf = lines.pop() ?? "";
      for (const line of lines) {
        if (!line.trim()) continue;
        let msg;
        try {
          msg = JSON.parse(line);
        } catch {
          continue;
        }
        if (msg.type === "control_response" && msg.response?.request_id === "init1") {
          const initMs = Math.round(performance.now() - t0);
          settled = true;
          clearTimeout(timer);
          p.stdin.end();
          p.on("exit", () =>
            resolve({ initMs, subtype: msg.response.subtype, version: msg.response.response?.claude_code_version })
          );
        }
      }
    });

    p.stdin.write(
      `${JSON.stringify({ type: "control_request", request_id: "init1", request: { subtype: "initialize" } })}\n`
    );
  });
}

const warmRuns = [];
const coldRuns = [];
for (let i = 0; i < HANDOFF_RUNS; i++) {
  const warm = await benchmarkPiWarmSwitch();
  if (!warm.success) {
    console.error(`FAIL: Pi warm switch_session was refused on run ${i + 1}`);
    process.exit(1);
  }
  warmRuns.push(warm.switchMs);
  const cold = await benchmarkPiColdHandoff();
  if (!cold.success) {
    console.error(`FAIL: Pi cold handoff get_state failed on run ${i + 1}`);
    process.exit(1);
  }
  coldRuns.push(cold.coldMs);
}
const handoff = { targetMs: TARGET_MS, warm: summarize(warmRuns), cold: summarize(coldRuns) };
const claudeRes = await benchmarkClaudeInit();
console.log(JSON.stringify({ handoff, claude: claudeRes }, null, 2));
console.log(
  `HANDOFF Terminal->UI over ${HANDOFF_RUNS} runs: warm p50=${handoff.warm.p50}ms max=${handoff.warm.max}ms, cold p50=${handoff.cold.p50}ms max=${handoff.cold.max}ms (target <${TARGET_MS}ms)`
);

if (handoff.warm.max >= TARGET_MS) {
  console.error(`FAIL: Pi warm handoff max ${handoff.warm.max}ms (target <${TARGET_MS}ms)`);
  process.exit(1);
}
if (claudeRes.subtype !== "success" || claudeRes.initMs >= 500) {
  console.error(`FAIL: Claude initialize took ${claudeRes.initMs}ms (target <500ms)`);
  process.exit(1);
}
console.log("SOAK_HANDOFF: PASS");
