// FORK(astrolabe): the tab bar's Needs you panel button (Linear CAM-2019 follow-up).
// The panel is the `needs-you` child of the layout's panel-body stack; its count comes from
// shared "astrolabe.state", which the needs-you background copy publishes. The button draws only
// when the person picked the panel (workspace.panels) and this layout has the child, so a layout
// without it (an edited copy of main) never selects a missing child.
import { div } from "gpui-kit";
import { findNode } from "./sidebar.js";

export const NEEDS_YOU = "needs-you";
export const NEEDS_YOU_ICON = "mods/workspace-chrome/circle-check.svg";

// Fixed room so the 2 s recount never flips the bar between labels and icons:
// label mode is 9 + 14 icon + 6 + the "Needs you" label + 6 + a 22 px count slot + 9;
// icon mode is the 32 px icon button, the count a dot drawn over it.
const LABEL_WIDTH = 124;
const ICON_WIDTH = 32;
const COUNT_SLOT = 22;
const DOT = 6;
const GAP = 6; // panelButton's gap between its children

// True when the tab bar should offer the panel.
export function needsYouShown(root, enabled) {
  return enabled.includes(NEEDS_YOU) && Boolean(findNode(findNode(root, "panel-body"), NEEDS_YOU));
}

// The button's width in "label" or "icon" mode, or 0 when it is not drawn (shown: needsYouShown).
export function needsYouWidth(shown, mode) {
  if (!shown) return 0;
  return mode === "label" ? LABEL_WIDTH : ICON_WIDTH;
}

// How many items wait, from what the background copy published.
export function needsYouCount(state) {
  const n = state?.pendingCount;
  return Number.isFinite(n) && n > 0 ? Math.floor(n) : 0;
}

// The tab bar's panelButton for the panel, plus its count: a chip in a fixed slot beside the
// label, or a dot over the icon. Clicking only selects and shows the panel (panelButton's own
// click); nothing here acts on an approval.
export function needsYouButton(panelButton, labels, count, t) {
  const button = panelButton(NEEDS_YOU, "Needs you", NEEDS_YOU_ICON);
  // With nothing waiting, the slot's room (and panelButton's 6 px gap) sits outside the button, so the
  // selected highlight hugs the label and the bar's width still doesn't change.
  if (labels && count === 0) return button.mr(COUNT_SLOT + GAP);
  if (labels) {
    return button.child(
      div()
        .id("panel-needs-you-count")
        .w(COUNT_SLOT)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .child(
          div()
            .px(5)
            .h(16)
            .rounded(5)
            .bg(t.blocked + "26")
            .text_size(10.5)
            .font_semibold()
            .text_color(t.blocked)
            .flex()
            .items_center()
            .child(count > 99 ? "99+" : String(count)),
        ),
    );
  }
  return button
    .relative()
    .when(count > 0, (el) =>
      el.child(div().id("panel-needs-you-dot").absolute().top(5).right(5).size(DOT).rounded(DOT / 2).bg(t.blocked)),
    );
}
