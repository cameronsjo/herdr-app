// FORK(astrolabe-tabs): one small square per agent in a tab (CAM-2381). Pure: no herdr import.
// The sidebar tree (CAM-2380) draws the same marks: it keeps a byte-for-byte copy of this file.
//
// Colors come from the theme, so they follow it; an agent not listed here takes ansi3.
const MARK_COLORS = { claude: "ansi5", codex: "ansi6", pi: "ansi4" };
const OTHER_AGENT = "ansi3";

export const markColor = (key, theme) => theme[MARK_COLORS[key] ?? OTHER_AGENT];

export const agentMarks = (panes, tab, theme) =>
  panes.filter((p) => p.tab === tab && p.program?.agent).map((p) => ({ pane: p.pane, color: markColor(p.program.key, theme) }));
