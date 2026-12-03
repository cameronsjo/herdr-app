// FORK(test-harness): upstream's script tests evaluate a shipped mod's main.js
// with `new Function` after stripping its import lines up to `;`. The fork's
// mods also import their own fork files (`import * as fork from "./fork.js"`,
// `import { fontRows } from "./fork-font-list.js"`), which `new Function`
// cannot parse and which stripping would leave unbound. This puts each such
// file in place of its import line, scoped in its own function, so the names
// main.js uses are bound. The inlined file's own package imports (gpui-kit,
// herdr, ...) are stripped like main.js's and resolve to the same parameters.
import { readFile } from "node:fs/promises";

const RELATIVE_IMPORT = /^import (?:\* as (\w+)|\{([^}]*)\}|(\w+)) from "\.\/([\w./-]+\.js)";[^\n]*\n/gm;
const NAMED_EXPORT = /^export (?:async )?(?:const|let|function\*?|class) (\w+)/gm;

async function moduleExpression(file: URL): Promise<string> {
  const raw = await readFile(file, "utf8");
  if (/^import .* from "\.\//m.test(raw)) throw new Error(`${file.pathname} imports another local file; scripts/fork/inline-fork-imports.ts inlines one level only`);
  const names = [...raw.matchAll(NAMED_EXPORT)].map((m) => m[1]);
  const hasDefault = /^export default /m.test(raw);
  const exportLines = raw.match(/^export /gm)?.length ?? 0;
  if (names.length + (hasDefault ? 1 : 0) !== exportLines) {
    throw new Error(`${file.pathname} has an export form scripts/fork/inline-fork-imports.ts cannot carry (only export const|let|function|class and export default)`);
  }
  const body = raw
    .replace(/^import .*;[^\n]*\n/gm, "")
    .replace(/^export default /m, "const __default = ")
    .replace(/^export /gm, "");
  const fields = [...names, ...(hasDefault ? ["default: __default"] : [])].join(", ");
  return `(() => {\n${body}\nreturn { ${fields} };\n})()`;
}

/** main.js's source with each `./x.js` import replaced by that file, scoped. `dir` is main.js's folder URL. */
export async function inlineForkImports(main: string, dir: URL): Promise<string> {
  const lines = [...main.matchAll(RELATIVE_IMPORT)];
  const replaced = new Map<string, string>();
  for (const [line, ns, named, def, path] of lines) {
    const mod = await moduleExpression(new URL(path, dir));
    const binding = ns
      ? `const ${ns} = ${mod};\n`
      : named !== undefined
        ? `const { ${named.split(",").map((s) => s.trim()).filter(Boolean).map((s) => s.replace(/^(\w+) as (\w+)$/, "$1: $2")).join(", ")} } = ${mod};\n`
        : `const ${def} = (${mod}).default;\n`;
    replaced.set(line, binding);
  }
  return main.replace(RELATIVE_IMPORT, (line) => replaced.get(line)!);
}
