// FORK(astrolabe-tokens): tests evaluate a mod's main.js after stripping its imports, which
// would leave the design tokens (Linear CAM-2798) and their motion helpers unbound. This puts
// tokens.js itself in place of the tokens import line, so a stripped source still draws with the
// real tokens and moves with the real helpers.
import { readFileSync } from "node:fs";

const TOKENS = readFileSync(new URL("../../defaults/mods/astrolabe-asks/tokens.js", import.meta.url), "utf8");
const EXPORTED = [...TOKENS.matchAll(/^export (?:const|function) (\w+)/gm)].map((m) => m[1]);
const BODY = TOKENS.replace(/^export /gm, "");
const IMPORT = /^import \{ ([\w, ]+) \} from "\.\/tokens\.js";[^\n]*\n/m;

export function inlineTokens(source: string): string {
  // Only the names the mod imports are bound, so a token it doesn't use can't shadow its own.
  return source.replace(IMPORT, (_line, names: string) => {
    const unknown = names.split(",").map((n) => n.trim()).filter((n) => n && !EXPORTED.includes(n));
    if (unknown.length) throw new Error(`tokens.js exports no ${unknown.join(", ")}`);
    return `const { ${names} } = (() => {\n${BODY}\nreturn { ${EXPORTED.join(", ")} };\n})();\n`;
  });
}
