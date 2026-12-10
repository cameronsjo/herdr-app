// FORK(update-line): "Updated to 0.1.21 · What's new", a quiet line at the foot of the sidebar
// after an app update, in place of the frame's floating pill (Linear CAM-2800). The window
// publishes the version as shared "fork.updated"; the line shows while the layout option
// `update_line` is on.
// "What's new" opens the release notes and clears the line.

import { div } from "gpui-kit";
import { h_flex } from "gpui-base";
import { TEXT, RADIUS } from "./tokens.js";

// The version to announce, or null: only while the layout asks for the line.
export function updatedVersion(value, options) {
  if (options?.update_line !== true) return null;
  const v = value?.version;
  return typeof v === "string" && v.trim() ? v.trim() : null;
}

// The line, drawn under the tree. `open` shows the notes and clears the line.
export function updateLine(t, version, open) {
  return h_flex().id("update-line").mx(8).mb(4).px(8).h(28).flex_none().rounded(RADIUS.card).items_center().gap(6)
    .text_size(TEXT.meta).text_color(t.dim)
    .child(div().min_w(0).truncate().child(`Updated to ${version}`))
    .child(div().child("·"))
    .child(div().id("update-line-notes").flex_none().text_color(t.accent).cursor_pointer()
      .hover((s) => s.opacity(0.85)).active((s) => s.opacity(0.7))
      .on_click(open)
      .child("What's new"));
}
