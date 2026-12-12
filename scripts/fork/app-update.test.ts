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

test.skipIf(skip)("stamp-version pads the build number (fork.bNNNNNN) and edits [package] and the lock's herdr-app only", () => {
  const r = stampIn(TOML, LOCK, "412");
  expect(r.code).toBe(0);
  expect(r.stdout).toBe("0.1.21-fork.b000412");
  expect(r.toml).toContain('[package]\nname = "herdr-app"\nversion = "0.1.21-fork.b000412"');
  expect(r.toml).toContain('[workspace.package]\nversion = "9.9.9"');
  expect(r.toml).toContain('x = { version = "0.1.21" }');
  expect(r.lock).toContain('name = "herdr-app"\nversion = "0.1.21-fork.b000412"');
  expect(r.lock).toContain('name = "herdr-helper"\nversion = "0.1.21"');
});

// The semver.org 2.0.0 grammar: a numeric pre-release identifier has no leading zero
// ("000412" is invalid; cargo refuses a Cargo.toml version that has one).
const SEMVER = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-((?:0|[1-9]\d*|\d*[a-zA-Z-][0-9a-zA-Z-]*)(?:\.(?:0|[1-9]\d*|\d*[a-zA-Z-][0-9a-zA-Z-]*))*))?(?:\+[0-9a-zA-Z-]+(?:\.[0-9a-zA-Z-]+)*)?$/;
const cargoBin = join(process.env.HOME ?? "", ".cargo/bin");
const cargoEnv = { ...process.env, PATH: `${cargoBin}:${process.env.PATH}` };
const noCargo = spawnSync("cargo", ["--version"], { env: cargoEnv }).status !== 0;

test.skipIf(skip)("stamp-version prints valid semver for every build number, and sorts in build order as text", () => {
  const versions = ["1", "7", "99", "278", "412", "9999", "100000", "999999"].map((n) => stampIn(TOML, LOCK, n).stdout);
  for (const v of versions) expect(SEMVER.test(v)).toBe(true);
  // The app's updater compares the prerelease tag as text, so text order must be build order.
  expect([...versions].sort()).toEqual(versions);
});

test.skipIf(skip || noCargo)("cargo accepts the stamped version in a Cargo.toml", () => {
  const v = stampIn(TOML, LOCK, "278").stdout;
  const d = mkdtempSync(join(tmpdir(), "stamp-cargo-"));
  mkdirSync(join(d, "src"));
  writeFileSync(join(d, "src/lib.rs"), "");
  writeFileSync(join(d, "Cargo.toml"), `[package]\nname = "herdr-app"\nversion = "${v}"\nedition = "2021"\n`);
  const r = spawnSync("cargo", ["metadata", "--no-deps", "--offline", "--format-version", "1"], { cwd: d, encoding: "utf8", env: cargoEnv });
  rmSync(d, { recursive: true, force: true });
  expect(r.stderr).not.toContain("leading zero");
  expect(r.status).toBe(0);
});

test.skipIf(skip)("stamp-version refuses a bad number or a file it does not know", () => {
  for (const n of ["", "x", "1234567", "-1"]) expect(stampIn(TOML, LOCK, n).code).toBe(2);
  expect(stampIn(TOML.replace('"0.1.21"\n\n[dep', '"0.1.21-rc.1"\n\n[dep'), LOCK, "1").code).toBe(2);
  const noLock = stampIn(TOML, '[[package]]\nname = "other"\nversion = "0.1.21"\n', "1");
  expect(noLock.code).toBe(2);
});

test("fork-mac-build.yml's publish check reads a Cargo.toml that exists and builds the stamp's version", () => {
  const wf = readFileSync(join(ROOT, ".github/workflows/fork-mac-build.yml"), "utf8");
  const file = wf.match(/exit \}' (\S*Cargo\.toml)\)/)?.[1];
  expect(file).toBeDefined();
  expect(existsSync(join(ROOT, file!))).toBe(true);
  const stamp = readFileSync(join(ROOT, "scripts/fork/stamp-version"), "utf8");
  expect(wf).toContain('want="$base-fork.b$(printf %06d "$GITHUB_RUN_NUMBER")"');
  expect(stamp).toContain("'%s-fork.b%06d'");
});

test.skipIf(skip)("the real Cargo.toml and Cargo.lock stamp cleanly", () => {
  const r = stampIn(readFileSync(join(ROOT, "Cargo.toml"), "utf8"), readFileSync(join(ROOT, "Cargo.lock"), "utf8"), "7");
  expect(r.code).toBe(0);
  expect(r.stdout).toMatch(/^\d+\.\d+\.\d+-fork\.b000007$/);
});

// ---- app-latest ----

const GH = `#!/bin/bash
# A stand-in for gh: api answers from $FIX/api/<path, / as _>[_<head_sha>].json,
# release files from $FIX/rel/<tag>/. Logs every call to $FIX/calls.
printf '%s\\n' "$*" >> "$FIX/calls"
if [ "$1" = api ]; then
  path=\${2%%\\?*}; key=\${path//\\//_}
  case $2 in *head_sha=*) h=\${2#*head_sha=}; key="\${key}_\${h%%&*}" ;; esac
  f="$FIX/api/$key.json"
  [ -f "$f" ] || { [ -n "$API_DOWN" ] && echo "HTTP 502" >&2 || echo "HTTP 404: Not Found" >&2; exit 1; }
  if [ "$3" = --jq ]; then jq -r "$4" "$f"; else cat "$f"; fi
  exit
fi
if [ "$1" = attestation ]; then [ -z "$ATTEST_FAIL" ]; exit; fi
[ "$1" = release ] || exit 3
case $2 in
  download) tag=$3; shift 3; pat='' out=''
    while [ $# -gt 0 ]; do case $1 in -p) pat=$2; shift 2 ;; -D) out=$2; shift 2 ;; *) shift ;; esac; done
    [ -f "$FIX/rel/$tag/$pat" ] || exit 1
    mkdir -p "$out" && cp "$FIX/rel/$tag/$pat" "$out/" ;;
  create) mkdir -p "$FIX/rel/$3" "$FIX/api"
    printf '{"id": 1, "draft": false, "assets": [{"name": "latest.json"}]}' > "$FIX/api/repos_${REPO.replace("/", "_")}_releases_tags_$3.json" ;;
  upload) mkdir -p "$FIX/rel/$3" && cp "$4" "$FIX/rel/$3/" ;;
  *) exit 3 ;;
esac
`;

const TARBALL = "a stand-in tarball\n";
const TAR_SHA = new Bun.CryptoHasher("sha256").update(TARBALL).digest("hex");
const B = "b".repeat(40), C = "c".repeat(40);

const api = (path: string, body: unknown) => writeFileSync(join(dir, "api", path.replaceAll("/", "_") + ".json"), JSON.stringify(body));
const rel = (tag: string, name: string, body: unknown) => {
  mkdirSync(join(dir, "rel", tag), { recursive: true });
  writeFileSync(join(dir, "rel", tag, name), typeof body === "string" ? body : JSON.stringify(body));
};
const manifest = (version: string, sha = SHA, over: Record<string, string> = {}) => ({
  version,
  targets: { "macos-aarch64": { url: `https://github.com/${REPO}/releases/download/browser-${sha}/herdr-browser-webkit.tar.gz`, sha256: TAR_SHA, ...over } },
});
const WFS = [".github/workflows/ci.yml", ".github/workflows/fork-browser.yml", ".github/workflows/fork-mac-build.yml"];
const green = (n: number) => WFS.map((path) => ({ path, status: "completed", conclusion: "success", run_number: n }));
// master's newest commits, newest first.
const master = (...shas: string[]) => api(`repos/${REPO}/commits`, shas.map((sha) => ({ sha })));
function ready(sha = SHA, n = 412, over: { runs?: unknown[]; prs?: unknown[]; draft?: boolean; version?: string } = {}) {
  api(`repos/${REPO}/commits/${sha}/pulls`, over.prs ?? [{ number: 5, merged_at: "x", base: { ref: "master" }, merge_commit_sha: sha }]);
  api(`repos/${REPO}/actions/runs_${sha}`, { workflow_runs: over.runs ?? green(n) });
  api(`repos/${REPO}/releases/tags/browser-${sha}`, { id: 2, draft: over.draft ?? false });
  rel(`browser-${sha}`, "app-latest.json", manifest(over.version ?? `0.1.21-fork.b${String(n).padStart(6, "0")}`, sha));
  rel(`browser-${sha}`, "herdr-browser-webkit.tar.gz", TARBALL);
}
function holds(version: string, sha = C) {
  rel("app-latest", "latest.json", manifest(version, sha));
  api(`repos/${REPO}/releases/tags/app-latest`, { id: 1, draft: false, assets: [{ name: "latest.json" }] });
}
function run(env: Record<string, string> = {}) {
  const r = spawnSync("bash", [join(ROOT, "scripts/fork/app-latest")], {
    encoding: "utf8",
    env: { ...process.env, PATH: `${join(dir, "bin")}:${process.env.PATH}`, FIX: dir, REPO, ...env },
  });
  const latest = join(dir, "rel/app-latest/latest.json");
  return { code: r.status, out: r.stdout + r.stderr, latest: existsSync(latest) ? JSON.parse(readFileSync(latest, "utf8")) : null };
}
const calls = () => (existsSync(join(dir, "calls")) ? readFileSync(join(dir, "calls"), "utf8") : "");

beforeEach(() => {
  if (skip) return;
  dir = mkdtempSync(join(tmpdir(), "app-latest-"));
  mkdirSync(join(dir, "bin"));
  mkdirSync(join(dir, "api"));
  writeFileSync(join(dir, "bin/gh"), GH);
  chmodSync(join(dir, "bin/gh"), 0o755);
});
afterEach(() => { if (dir) rmSync(dir, { recursive: true, force: true }); });

test.skipIf(skip)("a merged, green, attested build becomes app-latest (created on first use)", () => {
  master(SHA);
  ready();
  const r = run();
  expect(r.code).toBe(0);
  expect(r.out).toContain("now 0.1.21-fork.b000412");
  expect(r.latest).toEqual(manifest("0.1.21-fork.b000412"));
  expect(calls()).toContain("release create app-latest");
  expect(calls()).toContain(`--source-digest ${SHA}`);
  expect(calls()).toContain(`--cert-identity https://github.com/${REPO}/.github/workflows/fork-mac-build.yml@refs/heads/master`);
});

test.skipIf(skip)("the newest commit not ready yet: it takes the newest older one that is", () => {
  master(B, SHA);
  ready(B, 413, { runs: [...green(413).slice(0, 2), { path: WFS[2], status: "in_progress", conclusion: null, run_number: 413 }] });
  ready(SHA, 412);
  const r = run();
  expect(r.out).toContain("fork-mac-build.yml has not succeeded");
  expect(r.latest.version).toBe("0.1.21-fork.b000412");
});

test.skipIf(skip)("a failed run of any required workflow holds that commit back, even beside a success", () => {
  master(SHA);
  ready(SHA, 412, { runs: [...green(412), { path: WFS[0], status: "completed", conclusion: "failure", run_number: 1 }] });
  const r = run();
  expect(r.out).toContain("a run of .github/workflows/ci.yml failed");
  expect(r.latest).toBeNull();
});

test.skipIf(skip)("a commit that is not a PR merge, a draft, or a build without a manifest never moves it", () => {
  master(SHA);
  ready(SHA, 412, { prs: [] });
  expect(run().latest).toBeNull();
  ready(SHA, 412, { draft: true });
  expect(run().out).toContain("still a draft");
  ready();
  rmSync(join(dir, "rel", `browser-${SHA}`, "app-latest.json"));
  const r = run();
  expect(r.out).toContain("has no app-latest.json");
  expect(r.code).toBe(0);
  expect(r.latest).toBeNull();
});

test.skipIf(skip)("it never moves backwards or sideways, and stops scanning at what it holds", () => {
  master(SHA, B);
  ready(SHA, 99);
  ready(B, 98);
  holds("0.1.21-fork.b000100");
  let r = run();
  expect(r.out).toContain("is not newer than");
  expect(r.latest.version).toBe("0.1.21-fork.b000100");
  expect(calls()).not.toContain(`commits/${B}/pulls`);
  holds("0.1.21-fork.b000412", SHA);
  ready(SHA, 412);
  expect(run().out).toContain("already at");
  ready(SHA, 101, { version: "0.1.22-fork.b000101" });
  r = run();
  expect(r.latest.version).toBe("0.1.22-fork.b000101");
  expect(calls()).not.toContain("release create");
});

test.skipIf(skip)("the same version with another sha256 is an error", () => {
  master(SHA);
  ready();
  rel("app-latest", "latest.json", manifest("0.1.21-fork.b000412", SHA, { sha256: "d".repeat(64) }));
  api(`repos/${REPO}/releases/tags/app-latest`, { id: 1, draft: false, assets: [{ name: "latest.json" }] });
  expect(run().code).toBe(1);
});

test.skipIf(skip)("a bad manifest, tarball or attestation fails and moves nothing", () => {
  master(SHA);
  const cases: [string, () => void, Record<string, string>?][] = [
    ["foreign url", () => rel(`browser-${SHA}`, "app-latest.json", manifest("0.1.21-fork.b000412", SHA, { url: "https://example.com/x.tar.gz" }))],
    ["no sha256", () => rel(`browser-${SHA}`, "app-latest.json", manifest("0.1.21-fork.b000412", SHA, { sha256: "" }))],
    ["plain version", () => rel(`browser-${SHA}`, "app-latest.json", manifest("0.1.21", SHA))],
    ["version not the run number", () => rel(`browser-${SHA}`, "app-latest.json", manifest("999.0.0-fork.b999999", SHA))],
    ["tarball differs", () => rel(`browser-${SHA}`, "herdr-browser-webkit.tar.gz", "something else\n")],
    ["no attestation", () => {}, { ATTEST_FAIL: "1" }],
  ];
  for (const [name, spoil, env] of cases) {
    ready();
    spoil();
    const r = run(env);
    expect({ name, code: r.code }).toEqual({ name, code: 1 });
    expect(r.latest).toBeNull();
  }
});

test.skipIf(skip)("a latest.json it cannot read is an error, never 'holds nothing'", () => {
  master(SHA);
  ready();
  api(`repos/${REPO}/releases/tags/app-latest`, { id: 1, draft: false, assets: [{ name: "latest.json" }] });
  const r = run();
  expect(r.code).toBe(1);
  expect(r.out).toContain("could not read app-latest's latest.json");
  expect(calls()).not.toContain("release upload");
  rmSync(join(dir, "api", `repos_${REPO.replace("/", "_")}_releases_tags_app-latest.json`));
  expect(run({ API_DOWN: "1" }).out).toContain("did not answer");
  api(`repos/${REPO}/releases/tags/app-latest`, { id: 1, draft: false, assets: [] });
  expect(run().out).toContain("could not read app-latest's latest.json");
});

test.skipIf(skip)("a newest build that fails a check is skipped, an older one moves it, and the run still fails", () => {
  master(B, SHA);
  ready(B, 413);
  rel(`browser-${B}`, "herdr-browser-webkit.tar.gz", "tampered\n");
  ready(SHA, 412);
  const r = run();
  expect(r.code).toBe(1);
  expect(r.latest.version).toBe("0.1.21-fork.b000412");
});

test.skipIf(skip)("it looks at HERDR_APP_LATEST_SCAN commits, 1 to 99", () => {
  master(SHA);
  ready();
  expect(run({ HERDR_APP_LATEST_SCAN: "0" }).code).toBe(1);
  expect(run({ HERDR_APP_LATEST_SCAN: "3" }).code).toBe(0);
  expect(calls()).toContain("per_page=3");
});
