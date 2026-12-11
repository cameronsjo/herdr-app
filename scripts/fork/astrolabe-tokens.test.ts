// FORK(astrolabe-tokens): the Astrolabe design tokens (Linear CAM-2798). Each astrolabe-* mod
// that draws carries a byte-for-byte copy of tokens.js, and a migrated mod names a text size or
// a corner radius only through it.
import { test, expect } from "bun:test";
import { readFile, readdir } from "node:fs/promises";
import { TEXT, RADIUS } from "../../defaults/mods/astrolabe-asks/tokens.js";

const mods = new URL("../../defaults/mods/", import.meta.url);

// The mods moved onto the tokens so far. Every astrolabe-* mod joins as it moves.
const MIGRATED = ["astrolabe-asks", "astrolabe-capture", "astrolabe-doc", "astrolabe-menu", "astrolabe-needs-you", "astrolabe-projects", "astrolabe-status", "astrolabe-toast", "astrolabe-trouble", "astrolabe-agents", "astrolabe-tabs", "astrolabe-cost", "astrolabe-queue", "astrolabe-diff", "astrolabe-timeline"];

// Files that are byte-for-byte copies of another mod's file, checked by that file's own test.
// astrolabe-agents/fork.js is agents/fork.js byte for byte, and the main layout draws that one.
const COPIES = new Set(["cost.js", "tokens.js", "astrolabe-agents/fork.js"]);

test("tokens: the set is the design's, and every copy is the same bytes", async () => {
  expect(TEXT).toEqual({ title: 18, body: 13, meta: 12, mono: 12, display: 32, wordmark: 64 });
  expect(RADIUS).toEqual({ mark: 2, control: 6, card: 9, pill: 999 });
  const canonical = await readFile(new URL("astrolabe-asks/tokens.js", mods), "utf8");
  const astro = (await readdir(mods)).filter((d) => d.startsWith("astrolabe-"));
  for (const m of astro) {
    const copy = await readFile(new URL(`${m}/tokens.js`, mods), "utf8").catch(() => null);
    if (copy !== null) expect(copy, `${m}/tokens.js`).toBe(canonical);
  }
});

test("tokens: a migrated mod draws text sizes and radii only from the tokens", async () => {
  const bad: string[] = [];
  for (const m of MIGRATED) {
    const files = (await readdir(new URL(`${m}/`, mods))).filter((f) => f.endsWith(".js") && !COPIES.has(f) && !COPIES.has(`${m}/${f}`));
    let uses = false;
    for (const f of files) {
      const src = await readFile(new URL(`${m}/${f}`, mods), "utf8");
      if (/\b(TEXT|RADIUS)\./.test(src)) {
        uses = true;
        // Every file that names a token imports them, in the one form test loaders can inline.
        expect(src, `${m}/${f} uses tokens without importing them`).toContain('import { TEXT, RADIUS } from "./tokens.js";');
      }
      src.split("\n").forEach((line, i) => {
        // A number literal, or a bare size variable defaulted to one, in a size or a radius.
        for (const hit of line.matchAll(/\b(text_size|rounded)\(\s*([0-9][0-9.]*)\s*\)/g)) bad.push(`${m}/${f}:${i + 1} ${hit[0]}`);
        for (const hit of line.matchAll(/\bsize = [0-9]/g)) bad.push(`${m}/${f}:${i + 1} ${hit[0]}`);
      });
    }
    if (uses) expect(await readFile(new URL(`${m}/tokens.js`, mods), "utf8").catch(() => null), `${m} uses tokens but has no tokens.js`).not.toBeNull();
  }
  expect(bad).toEqual([]);
});
