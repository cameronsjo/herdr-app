// FORK(app-update): scripts/fork/stamp-version and scripts/fork/app-latest,
// the CI half of fork builds going through the app's built-in updater.
// app-latest runs against a gh stand-in that serves fixture API answers and
// release files from a temp folder.
import { test, expect, beforeEach, afterEach } from "bun:test";
import { mkdtempSync, writeFileSync, readFileSync, rmSync, chmodSync, mkdirSync, existsSync, copyFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { spawnSync } from "node:child_process";

const ROOT = join(import.meta.dir, "../..");
const skip = process.platform === "win32" || spawnSync("jq", ["--version"]).status !== 0;
const REPO = "o/r";
const SHA = "a".repeat(40);
let dir = "";

// ---- stamp-version ----

function stampIn(toml: string, lock: string, n: string) {
  const d = mkdtempSync(join(tmpdir(), "stamp-version-"));
  mkdirSync(join(d, "scripts/fork"), { recursive: true });
  copyFileSync(join(ROOT, "scripts/fork/stamp-version"), join(d, "scripts/fork/stamp-version"));
  chmodSync(join(d, "scripts/fork/stamp-version"), 0o755);
  writeFileSync(join(d, "Cargo.toml"), toml);
  writeFileSync(join(d, "Cargo.lock"), lock);
  const r = spawnSync("bash", [join(d, "scripts/fork/stamp-version"), n], { encoding: "utf8" });
  const out = { code: r.status, stdout: r.stdout.trim(), stderr: r.stderr, toml: readFileSync(join(d, "Cargo.toml"), "utf8"), lock: readFileSync(join(d, "Cargo.lock"), "utf8") };
  rmSync(d, { recursive: true, force: true });
  return out;
}
const TOML = '[workspace]\nmembers = []\n\n[workspace.package]\nversion = "9.9.9"\n\n[package]\nname = "herdr-app"\nversion = "0.1.21"\n\n[dependencies]\nx = { version = "0.1.21" }\n';
const LOCK = '[[package]]\nname = "herdr-app"\nversion = "0.1.21"\n\n[[package]]\nname = "herdr-helper"\nversion = "0.1.21"\n';

test.skipIf(skip)("stamp-version pads the build number and edits [package] and the lock's herdr-app only", () => {
  const r = stampIn(TOML, LOCK, "412");
  expect(r.code).toBe(0);
  expect(r.stdout).toBe("0.1.21-fork.000412");
  expect(r.toml).toContain('[package]\nname = "herdr-app"\nversion = "0.1.21-fork.000412"');
  expect(r.toml).toContain('[workspace.package]\nversion = "9.9.9"');
  expect(r.toml).toContain('x = { version = "0.1.21" }');
  expect(r.lock).toContain('name = "herdr-app"\nversion = "0.1.21-fork.000412"');
  expect(r.lock).toContain('name = "herdr-helper"\nversion = "0.1.21"');
});

test.skipIf(skip)("stamp-version refuses a bad number or a file it does not know", () => {
  for (const n of ["", "x", "1234567", "-1"]) expect(stampIn(TOML, LOCK, n).code).toBe(2);
  expect(stampIn(TOML.replace('"0.1.21"\n\n[dep', '"0.1.21-rc.1"\n\n[dep'), LOCK, "1").code).toBe(2);
  const noLock = stampIn(TOML, '[[package]]\nname = "other"\nversion = "0.1.21"\n', "1");
  expect(noLock.code).toBe(2);
});

test.skipIf(skip)("the real Cargo.toml and Cargo.lock stamp cleanly", () => {
  const r = stampIn(readFileSync(join(ROOT, "Cargo.toml"), "utf8"), readFileSync(join(ROOT, "Cargo.lock"), "utf8"), "7");
  expect(r.code).toBe(0);
  expect(r.stdout).toMatch(/^\d+\.\d+\.\d+-fork\.000007$/);
});

// ---- app-latest ----

const GH = `#!/bin/bash
# A stand-in for gh: api answers from $FIX/api/<path with / as _>.json,
# release files from $FIX/rel/<tag>/. Logs every call to $FIX/calls.
printf '%s\\n' "$*" >> "$FIX/calls"
if [ "$1" = api ]; then
  path=\${2%%\\?*}; f="$FIX/api/\${path//\\//_}.json"
  [ -f "$f" ] || exit 1
  if [ "$3" = --jq ]; then jq -r "$4" "$f"; else cat "$f"; fi
  exit
fi
[ "$1" = release ] || exit 3
case $2 in
  download) tag=$3; shift 3; pat='' out=''
    while [ $# -gt 0 ]; do case $1 in -p) pat=$2; shift 2 ;; -D) out=$2; shift 2 ;; *) shift ;; esac; done
    [ -f "$FIX/rel/$tag/$pat" ] || exit 1
    mkdir -p "$out" && cp "$FIX/rel/$tag/$pat" "$out/" ;;
  create) mkdir -p "$FIX/rel/$3" "$FIX/api"
    printf '{"id": 1, "draft": false}' > "$FIX/api/repos_${REPO.replace("/", "_")}_releases_tags_$3.json" ;;
  upload) mkdir -p "$FIX/rel/$3" && cp "$4" "$FIX/rel/$3/" ;;
  *) exit 3 ;;
esac
`;

const api = (path: string, body: unknown) => writeFileSync(join(dir, "api", path.replaceAll("/", "_") + ".json"), JSON.stringify(body));
const rel = (tag: string, name: string, body: unknown) => {
  mkdirSync(join(dir, "rel", tag), { recursive: true });
  writeFileSync(join(dir, "rel", tag, name), JSON.stringify(body));
};
const manifest = (version: string, sha = SHA, over: Record<string, string> = {}) => ({
  version,
  targets: { "macos-aarch64": { url: `https://github.com/${REPO}/releases/download/browser-${sha}/herdr-browser-webkit.tar.gz`, sha256: "b".repeat(64), ...over } },
});
const WFS = [".github/workflows/ci.yml", ".github/workflows/fork-browser.yml", ".github/workflows/fork-mac-build.yml"];
function ready(over: { runs?: unknown[]; prs?: unknown[]; draft?: boolean; version?: string } = {}) {
  api(`repos/${REPO}/commits/${SHA}/pulls`, over.prs ?? [{ number: 5, merged_at: "x", base: { ref: "master" }, merge_commit_sha: SHA }]);
  api(`repos/${REPO}/actions/runs`, { workflow_runs: over.runs ?? WFS.map((path) => ({ path, status: "completed", conclusion: "success" })) });
  api(`repos/${REPO}/releases/tags/browser-${SHA}`, { id: 2, draft: over.draft ?? false });
  rel(`browser-${SHA}`, "app-latest.json", manifest(over.version ?? "0.1.21-fork.000412"));
}
function run(sha = SHA) {
  const r = spawnSync("bash", [join(ROOT, "scripts/fork/app-latest"), sha], {
    encoding: "utf8",
    env: { ...process.env, PATH: `${join(dir, "bin")}:${process.env.PATH}`, FIX: dir, REPO },
  });
  const latest = join(dir, "rel/app-latest/latest.json");
  return { code: r.status, out: r.stdout + r.stderr, latest: existsSync(latest) ? JSON.parse(readFileSync(latest, "utf8")) : null };
}

beforeEach(() => {
  if (skip) return;
  dir = mkdtempSync(join(tmpdir(), "app-latest-"));
  mkdirSync(join(dir, "bin"));
  mkdirSync(join(dir, "api"));
  writeFileSync(join(dir, "bin/gh"), GH);
  chmodSync(join(dir, "bin/gh"), 0o755);
});
afterEach(() => { if (dir) rmSync(dir, { recursive: true, force: true }); });

test.skipIf(skip)("a merged, green, signed build becomes app-latest (created on first use)", () => {
  ready();
  const r = run();
  expect(r.code).toBe(0);
  expect(r.out).toContain("now 0.1.21-fork.000412");
  expect(r.latest).toEqual(manifest("0.1.21-fork.000412"));
  expect(readFileSync(join(dir, "calls"), "utf8")).toContain("release create app-latest");
});

test.skipIf(skip)("it waits while a required workflow is running, and moves nothing", () => {
  ready({ runs: [{ path: WFS[0], status: "completed", conclusion: "success" }, { path: WFS[1], status: "in_progress", conclusion: null }, { path: WFS[2], status: "completed", conclusion: "success" }] });
  const r = run();
  expect(r.code).toBe(0);
  expect(r.out).toContain("fork-browser.yml has not succeeded");
  expect(r.latest).toBeNull();
});

test.skipIf(skip)("a failed run of any required workflow holds it back, even beside a success", () => {
  ready({ runs: [...WFS.map((path) => ({ path, status: "completed", conclusion: "success" })), { path: WFS[0], status: "completed", conclusion: "failure" }] });
  const r = run();
  expect(r.out).toContain("a run of .github/workflows/ci.yml failed");
  expect(r.latest).toBeNull();
});

test.skipIf(skip)("a commit that is not a PR merge, a draft, or a build without a manifest never moves it", () => {
  ready({ prs: [] });
  expect(run().latest).toBeNull();
  ready({ draft: true });
  expect(run().out).toContain("still a draft");
  ready();
  rmSync(join(dir, "rel", `browser-${SHA}`, "app-latest.json"));
  expect(run().out).toContain("has no app-latest.json");
  expect(run().latest).toBeNull();
});

test.skipIf(skip)("it never moves backwards or sideways", () => {
  ready({ version: "0.1.21-fork.000099" });
  rel("app-latest", "latest.json", manifest("0.1.21-fork.000100", "c".repeat(40)));
  api(`repos/${REPO}/releases/tags/app-latest`, { id: 1, draft: false });
  let r = run();
  expect(r.out).toContain("left as is");
  expect(r.latest.version).toBe("0.1.21-fork.000100");
  ready({ version: "0.1.21-fork.000100" });
  expect(run().out).toContain("already at");
  ready({ version: "0.1.22-fork.000101" });
  r = run();
  expect(r.latest.version).toBe("0.1.22-fork.000101");
  expect(readFileSync(join(dir, "calls"), "utf8")).not.toContain("release create");
});

test.skipIf(skip)("a manifest pointing anywhere but its own tarball, or without a sha256, fails", () => {
  ready();
  rel(`browser-${SHA}`, "app-latest.json", manifest("0.1.21-fork.000412", SHA, { url: "https://example.com/x.tar.gz" }));
  let r = run();
  expect(r.code).toBe(1);
  expect(r.latest).toBeNull();
  rel(`browser-${SHA}`, "app-latest.json", manifest("0.1.21-fork.000412", SHA, { sha256: "" }));
  r = run();
  expect(r.code).toBe(1);
  rel(`browser-${SHA}`, "app-latest.json", manifest("0.1.21"));
  expect(run().code).toBe(1);
});

test.skipIf(skip)("a bad sha is refused before any call", () => {
  expect(run("main").code).toBe(1);
  expect(existsSync(join(dir, "calls"))).toBe(false);
});
