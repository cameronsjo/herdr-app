// FORK(ci): tests for the path-filter jobs in fork-browser.yml and fork-mods.yml
// and the job-level concurrency groups in fork-mac-build.yml. Each filter test
// extracts the step script directly from the workflow file and runs it against
// a gh stand-in.
import { test, expect, beforeAll, afterAll } from "bun:test";
import { mkdtempSync, writeFileSync, readFileSync, rmSync, chmodSync, mkdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { spawnSync } from "node:child_process";

const ROOT = join(import.meta.dir, "../..");
const MAC_BUILD_YML = readFileSync(join(ROOT, ".github/workflows/fork-mac-build.yml"), "utf8").replace(/\r\n/g, "\n");
const BROWSER_YML = readFileSync(join(ROOT, ".github/workflows/fork-browser.yml"), "utf8").replace(/\r\n/g, "\n");
const MODS_YML = readFileSync(join(ROOT, ".github/workflows/fork-mods.yml"), "utf8").replace(/\r\n/g, "\n");
const skip = process.platform === "win32";
let dir = "";

// First `run: |` block indented by 8 spaces (the `changes` job's filter step).
function firstRunBlock(yml: string) {
  const parts = yml.split("        run: |\n");
  expect(parts.length).toBeGreaterThan(1);
  const lines = parts[1].split("\n");
  const end = lines.findIndex((l) => l.trim() !== "" && !l.startsWith("          "));
  return lines.slice(0, end < 0 ? undefined : end).map((l) => l.slice(10)).join("\n") + "\n";
}

beforeAll(() => {
  if (skip) return;
  dir = mkdtempSync(join(tmpdir(), "fork-workflow-filters-test-"));
  writeFileSync(join(dir, "browser.sh"), firstRunBlock(BROWSER_YML));
  writeFileSync(join(dir, "mods.sh"), firstRunBlock(MODS_YML));
  mkdirSync(join(dir, "bin"));
  writeFileSync(
    join(dir, "bin/gh"),
    `#!/bin/bash\nprintf '%s\\n' "$*" > "${dir}/gh.args"\n[ -n "$STUB_FAIL" ] && exit 1\nprintf '%s' "$STUB_FILES"\n`,
  );
  chmodSync(join(dir, "bin/gh"), 0o755);
});

afterAll(() => {
  if (dir) rmSync(dir, { recursive: true, force: true });
});

function runFilter(scriptName: "browser.sh" | "mods.sh", files: string[], opts?: { fail?: boolean }) {
  const outPath = join(dir, "github-output.txt");
  writeFileSync(outPath, "");
  const r = spawnSync("bash", [join(dir, scriptName)], {
    encoding: "utf8",
    env: {
      PATH: `${join(dir, "bin")}:${process.env.PATH ?? "/usr/bin:/bin"}`,
      GITHUB_OUTPUT: outPath,
      GH_TOKEN: "test-token",
      REPO: "cameronsjo/herdr-app",
      PR: "7",
      STUB_FAIL: opts?.fail ? "1" : "",
      STUB_FILES: files.length > 0 ? files.join("\n") + "\n" : "",
    },
  });
  const output = readFileSync(outPath, "utf8").trim();
  const ghArgs = readFileSync(join(dir, "gh.args"), "utf8").trim();
  return { code: r.status, out: (r.stdout ?? "") + (r.stderr ?? ""), output, ghArgs };
}

test("fork-mac-build.yml moves concurrency to build, sign, and publish jobs", () => {
  const beforeJobs = MAC_BUILD_YML.split("\njobs:\n")[0];
  expect(beforeJobs).not.toContain("concurrency:");
  expect(MAC_BUILD_YML).toContain("group: fork-mac-build-compile-${{ github.ref }}\n      cancel-in-progress: true");
  expect(MAC_BUILD_YML).toContain("group: fork-mac-build-sign-${{ github.ref }}\n      cancel-in-progress: false");
  expect(MAC_BUILD_YML).toContain("group: fork-mac-build-publish-${{ github.ref }}\n      cancel-in-progress: false");
});

test("fork-browser.yml wires changes output to browser-webkit without renaming the check", () => {
  expect(BROWSER_YML).toContain("  changes:\n");
  expect(BROWSER_YML).toContain("  browser-webkit:\n    needs: [changes]\n    if: ${{ !cancelled() && (github.event_name == 'push' || needs.changes.outputs.run != 'false') }}\n");
});

test("fork-mods.yml wires changes output to the full fork-mods matrix", () => {
  expect(MODS_YML).toContain("  changes:\n");
  expect(MODS_YML).toContain("  fork-mods:\n    needs: [changes]\n    if: ${{ !cancelled() && (github.event_name == 'push' || needs.changes.outputs.run != 'false') }}\n");
  expect(MODS_YML).toContain("os: [ubuntu-latest, windows-latest, macos-latest]");
});

test.skipIf(skip)("fork-browser changes queries PR files with pagination", () => {
  const r = runFilter("browser.sh", ["docs/README.md"]);
  expect(r.code).toBe(0);
  expect(r.ghArgs).toBe("api repos/cameronsjo/herdr-app/pulls/7/files?per_page=100 --paginate --jq .[].filename");
});

for (const files of [
  ["docs/README.md"],
  ["docs/fork/CHANGES.md"],
  [".claude/settings.json"],
  [".claude/skills/note/SKILL.md"],
  ["scripts/fork/daily-update"],
  ["README.md"],
  ["AGENTS.md"],
  ["CLAUDE.md"],
  ["docs/README.md", ".claude/settings.json", "scripts/fork/daily-update", "README.md"],
  Array.from({ length: 298 }, (_, i) => `docs/file-${i}.md`),
]) {
  test.skipIf(skip)(`fork-browser skips for ${files.length === 298 ? "298 docs files" : files.join(", ")}`, () => {
    const r = runFilter("browser.sh", files);
    expect(r.code).toBe(0);
    expect(r.output).toBe("run=false");
  });
}

for (const [label, files, fail] of [
  ["src/main.rs", ["src/main.rs"], false],
  ["src/SKILL.md", ["src/SKILL.md"], false],
  ["CHANGELOG.md", ["CHANGELOG.md"], false],
  ["build.rs", ["build.rs"], false],
  ["tests/fork_native_view.rs", ["tests/fork_native_view.rs"], false],
  ["defaults/mods/decisions/main.js", ["defaults/mods/decisions/main.js"], false],
  ["defaults/AGENTS.md", ["defaults/AGENTS.md"], false],
  ["assets/icon.png", ["assets/icon.png"], false],
  ["vendor/crate/lib.rs", ["vendor/crate/lib.rs"], false],
  ["crates/x/src/lib.rs", ["crates/x/src/lib.rs"], false],
  ["Cargo.toml", ["Cargo.toml"], false],
  ["Cargo.lock", ["Cargo.lock"], false],
  ["rust-toolchain.toml", ["rust-toolchain.toml"], false],
  [".cargo/config.toml", [".cargo/config.toml"], false],
  [".gitmodules", [".gitmodules"], false],
  ["THIRD-PARTY-NOTICES", ["THIRD-PARTY-NOTICES"], false],
  ["licenses/MIT", ["licenses/MIT"], false],
  ["scripts/fixtures/a", ["scripts/fixtures/a"], false],
  ["scripts/ci-sources", ["scripts/ci-sources"], false],
  [".github/workflows/fork-browser.yml", [".github/workflows/fork-browser.yml"], false],
  ["mixed docs + src/main.rs", ["docs/README.md", "src/main.rs"], false],
  ["mixed docs + CHANGELOG.md", ["docs/README.md", "CHANGELOG.md"], false],
  ["empty file list", [], false],
  ["299 docs files", Array.from({ length: 299 }, (_, i) => `docs/file-${i}.md`), false],
  ["gh api failure", ["docs/README.md"], true],
] as const) {
  test.skipIf(skip)(`fork-browser runs for ${label}`, () => {
    const r = runFilter("browser.sh", [...files], { fail });
    expect(r.code).toBe(0);
    expect(r.output).toBe("run=true");
  });
}

for (const files of [
  ["docs/README.md"],
  ["src/main.rs"],
  ["CHANGELOG.md"],
  ["README.md"],
  [".claude/settings.json"],
  [".github/workflows/fork-browser.yml"],
  Array.from({ length: 298 }, (_, i) => `src/file-${i}.rs`),
]) {
  test.skipIf(skip)(`fork-mods skips for ${files.length === 298 ? "298 src files" : files.join(", ")}`, () => {
    const r = runFilter("mods.sh", files);
    expect(r.code).toBe(0);
    expect(r.output).toBe("run=false");
  });
}

for (const [label, files, fail] of [
  ["defaults/mods/decisions/main.js", ["defaults/mods/decisions/main.js"], false],
  ["defaults/AGENTS.md", ["defaults/AGENTS.md"], false],
  ["scripts/fork/daily-update", ["scripts/fork/daily-update"], false],
  ["scripts/fork-mods.test.ts", ["scripts/fork-mods.test.ts"], false],
  ["scripts/agents.test.ts", ["scripts/agents.test.ts"], false],
  [".github/workflows/fork-mods.yml", [".github/workflows/fork-mods.yml"], false],
  [".github/workflows/fork-sync-paths.yml", [".github/workflows/fork-sync-paths.yml"], false],
  ["mixed src + defaults", ["src/main.rs", "defaults/mods/decisions/main.js"], false],
  ["empty file list", [], false],
  ["299 src files", Array.from({ length: 299 }, (_, i) => `src/file-${i}.rs`), false],
  ["gh api failure", ["docs/README.md"], true],
] as const) {
  test.skipIf(skip)(`fork-mods runs for ${label}`, () => {
    const r = runFilter("mods.sh", [...files], { fail });
    expect(r.code).toBe(0);
    expect(r.output).toBe("run=true");
  });
}
