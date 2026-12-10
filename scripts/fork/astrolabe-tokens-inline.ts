// FORK(astrolabe-tokens): tests evaluate a mod's main.js after stripping its imports, which
// would leave the design tokens (Linear CAM-2798) unbound. This puts their values in place of
// the tokens import line, so a stripped source still draws with the real tokens.
import { TEXT, RADIUS } from "../../defaults/mods/astrolabe-asks/tokens.js";

const IMPORT = /^import \{ TEXT, RADIUS \} from "\.\/tokens\.js";[^\n]*\n/m;

export function inlineTokens(source: string): string {
  return source.replace(IMPORT, `const TEXT = ${JSON.stringify(TEXT)}, RADIUS = ${JSON.stringify(RADIUS)};\n`);
}
