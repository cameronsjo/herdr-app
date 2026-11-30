// FORK(signing): runs the Gatekeeper block of fork-mac-build.yml's sign job
// (the step that checks spctl after stapling) against stand-in spctl outputs,
// so the CI copy of genuine_devid's spctl conditions cannot weaken unnoticed.
// The step itself runs only on a push to master (herdr-app#85).
import { test, expect } from "bun:test";
import { mkdtempSync, writeFileSync, readFileSync, chmodSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { spawnSync } from "node:child_process";

const skip = process.platform === "win32";
const WORKFLOW = join(import.meta.dir, "../../.github/workflows/fork-mac-build.yml");

// From "gk_rc=0" to the step's closing "fi", dedented out of the YAML block.
function block(): string {
  const lines = readFileSync(WORKFLOW, "utf8").split("\n");
  const start = lines.findIndex((l) => l.trim() === "gk_rc=0");
  expect(start).toBeGreaterThan(-1);
  const end = lines.findIndex((l, i) => i > start && l === "          fi");
  expect(end).toBeGreaterThan(start);
  return lines.slice(start, end + 1).map((l) => l.slice(10)).join("\n");
}

function runWith(out: string, exit: number) {
  const dir = mkdtempSync(join(tmpdir(), "spctl-ci-"));
  try {
    const stub = join(dir, "spctl");
    writeFileSync(stub, `#!/bin/sh\nprintf '%s\\n' ${JSON.stringify(out)}\nexit ${exit}\n`);
    chmodSync(stub, 0o755);
    const r = spawnSync("bash", ["-c", `set -euo pipefail\n${block()}\necho STEP-PASSED`], {
      encoding: "utf8",
      env: { PATH: `${dir}:${process.env.PATH ?? "/usr/bin:/bin"}`, APP: "/w/_temp/app/Herdr Dev.app" },
    });
    return { code: r.status, out: (r.stdout ?? "") + (r.stderr ?? "") };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

const APP = "/w/_temp/app/Herdr Dev.app";
const NOTARIZED = "source=Notarized Developer ID";

test.skipIf(skip)("a notarized app spctl accepts passes (the hosted runner's real output)", () => {
  const r = runWith(`${APP}: accepted\n${NOTARIZED}\norigin=Developer ID Application: X (TEAM)`, 0);
  expect(r.code).toBe(0);
  expect(r.out).toContain("STEP-PASSED");
});

for (const [why, out, exit] of [
  ["rejected with exit 3", `${APP}: rejected\n${NOTARIZED}`, 3],
  ["rejected with exit 0", `${APP}: rejected\n${NOTARIZED}`, 0],
  ["accepted with exit 3", `${APP}: accepted\n${NOTARIZED}`, 3],
  ["accepted from another source", `${APP}: accepted\nsource=Developer ID`, 0],
  ["rejected with a 'security disabled' line", `${APP}: rejected\noverride=security disabled`, 3],
] as const) {
  test.skipIf(skip)(`spctl ${why} fails the step`, () => {
    const r = runWith(out, exit);
    expect(r.code).toBe(1);
    expect(r.out).toContain("::error::Gatekeeper does not accept a notarized Developer ID app");
    expect(r.out).not.toContain("STEP-PASSED");
  });
}

test.skipIf(skip)("Gatekeeper disabled on the runner warns and passes", () => {
  const r = runWith(`${APP}: accepted\noverride=security disabled`, 0);
  expect(r.code).toBe(0);
  expect(r.out).toContain("::warning::Gatekeeper is disabled on this runner");
});
