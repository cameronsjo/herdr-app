// FORK(astrolabe): a space switch restores a saved panel only when the layout's
// panel body has that child, so an edited layout without `needs-you` never
// selects a missing child. A body that lists no children (upstream's own test
// fixture) keeps upstream's behavior.
import { expect, test } from "bun:test";
import { readFile } from "node:fs/promises";
import { inlineForkImports } from "./inline-fork-imports";

async function tabs(saved: Record<string, string>) {
  const url = new URL("../../defaults/mods/sheet-tabs/main.js", import.meta.url);
  const source = (await inlineForkImports(await readFile(url, "utf8"), new URL(".", url)))
    .replace(/^import .*;\n/gm, "").replace(/^export (default )?/gm, "");
  const data = new Map<string, string>(Object.entries(saved));
  const actions: unknown[][] = [];
  const globals = {
    View: class {}, checking: () => false, ScrollHandle: { new: () => ({}) }, props: () => ({}),
    localStorage: { getItem: (key: string) => data.get(key), setItem: (key: string, value: string) => data.set(key, value) },
    run: (...args: unknown[]) => actions.push(args),
  };
  const Tabs = new Function(...Object.keys(globals), `${source}\nreturn Tabs`)(...Object.values(globals));
  const view = new Tabs();
  view.init();
  const cx = { notify() {}, spawn() {}, timer: { every() {}, after() {} } };
  return { view, actions, cx };
}

const withChildren = (...ids: string[]) => ({ id: "panel-body", children: ids.map((id) => ({ id })) });

test("a space switch never restores a saved panel the layout's body has no child for", async () => {
  const { view, actions, cx } = await tabs({ panels: '{"s2":"needs-you"}' });
  view.syncPanel({ id: "s1" }, { hidden: true }, withChildren("files"), ["files", "needs-you"], cx);
  view.syncPanel({ id: "s2" }, { hidden: true }, withChildren("files"), ["files", "needs-you"], cx);
  expect(actions.some(([cmd]) => cmd === "layout.show")).toBe(false);
});

test("a layout with no panel body restores nothing", async () => {
  const { view, actions, cx } = await tabs({ panels: '{"s2":"needs-you"}' });
  view.syncPanel({ id: "s1" }, { hidden: true }, null, ["files", "needs-you"], cx);
  view.syncPanel({ id: "s2" }, { hidden: true }, null, ["files", "needs-you"], cx);
  expect(actions.some(([cmd]) => cmd === "layout.show")).toBe(false);
});

test("a space switch restores a saved panel the layout's body has", async () => {
  const { view, actions, cx } = await tabs({ panels: '{"s2":"needs-you"}' });
  view.syncPanel({ id: "s1" }, { hidden: true }, withChildren("files", "needs-you"), ["files", "needs-you"], cx);
  view.syncPanel({ id: "s2" }, { hidden: true }, withChildren("files", "needs-you"), ["files", "needs-you"], cx);
  expect(actions.at(-1)).toEqual(["layout.show", { id: "panel" }]);
});
