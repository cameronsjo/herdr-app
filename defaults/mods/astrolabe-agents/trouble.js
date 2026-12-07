// FORK(astrolabe-trouble): the sidebar's part of the trouble states (Linear CAM-2391). Pure: no
// herdr import, so scripts/fork-mods.test.ts runs it on fixtures. Reads shared "astrolabe.trouble",
// which the astrolabe-trouble background copy publishes (defaults/mods/astrolabe-trouble/trouble.js).

// A crashed agent is gone from agents(), so the tree gets a stand-in row for it, with status
// "crashed", in its tab. Only while its pane still shows the same terminal; never twice.
// `trouble`: shared("astrolabe.trouble"); `panes`: panes(); `listed`: addresses already in the list.
export function crashedAgents(trouble, panes, listed) {
  const crashed = trouble?.crashed;
  if (!crashed || typeof crashed !== "object") return [];
  const byPane = new Map((Array.isArray(panes) ? panes : []).map((p) => [p.pane, p]));
  const out = [];
  for (const c of Object.values(crashed)) {
    const p = byPane.get(c?.pane);
    if (!p || p.terminal !== c.terminal || listed.has(c.terminal)) continue;
    out.push({
      address: c.terminal,
      pane: c.pane,
      space: c.space,
      tab: p.tab ?? c.tab,
      status: "crashed",
      app: c.app,
      program: p.program ?? { key: "agent", name: c.program ?? "agent", icon: null },
      title: c.name ?? "",
      pane_name: c.name ?? null,
      pinned: false,
      focused: p.focused === true,
      since: c.at ?? null,
      seq: 0,
      crashed: true,
    });
  }
  return out;
}

// The note under the tree while a machine is offline, or null.
export function offlineNote(trouble) {
  const names = Array.isArray(trouble?.offline) ? trouble.offline.filter((n) => typeof n === "string") : [];
  if (!names.length) return null;
  return `${names.length === 1 ? names[0] : names.join(", ")} unreachable. Its sessions are paused until it answers.`;
}
