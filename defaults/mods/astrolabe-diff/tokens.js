// FORK(astrolabe-tokens): the Astrolabe design tokens (Linear CAM-2798). Every astrolabe-* mod
// that draws keeps a byte-for-byte copy of this file (mods can't import across folders);
// scripts/fork/astrolabe-tokens.test.ts holds the copies equal and fails on a text size or a
// corner radius in a migrated mod that isn't one of these. Colors come from theme(): `dim` and
// `muted` for secondary text, `accent` for needs you and actions, the status colors for status.

// Text sizes (px). Four sizes, held strictly; 12 is the floor.
//   title 18, weight 600: a panel or pane heading.
//   body 13, weight 400 or 500 (labels and row titles 500).
//   meta 12: secondary lines, counts, chips, buttons, key hints.
//   mono 12: code, paths, hashes (with the terminal font).
// Two display sizes, for brand art only: the first-open wordmark and big numbers.
export const TEXT = Object.freeze({ title: 18, body: 13, meta: 12, mono: 12, display: 32, wordmark: 64 });

// Corner radii (px): marks (the small colored squares for projects and agents, so they stay
// squares), controls (buttons, inputs, badges), cards (rows, panels, popups), and pills (chips,
// counts, dots).
export const RADIUS = Object.freeze({ mark: 2, control: 6, card: 9, pill: 999 });
