//! FORK(astrolabe-session): Tool call rows and their diff and output previews.

use super::*;

impl SessionView {
    pub(super) fn render_tool_call_block(&self, ix: usize, row_key: &str, block_index: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(block) = self.store.blocks.get(block_index) else {
            return div().into_any_element();
        };
        let BlockKind::ToolCall(node) = &block.kind else {
            return div().into_any_element();
        };
        self.render_tool_node(ix, row_key, node, cx)
    }

    pub(super) fn render_tool_node(&self, ix: usize, row_key: &str, node: &ToolCallNode, cx: &mut Context<Self>) -> AnyElement {
        let fg = crate::settings::color("foreground");
        let dim = crate::settings::color("dim");
        let surface = crate::settings::color("surface");
        let border = crate::settings::color("border");
        let blocked = crate::settings::color("blocked");
        let done = crate::settings::color("done");

        let default_open = node.is_error || node.approval_id.is_some() || node.diff.is_some();
        let has_active_nested = node.has_active_nested();
        let open = self.store.is_row_open(row_key, default_open, has_active_nested);
        let key_owned = row_key.to_owned();

        let status_color = if node.is_error {
            blocked
        } else if node.complete {
            done
        } else {
            dim
        };
        let status_mark = if node.is_error {
            "✗"
        } else if node.complete {
            "✓"
        } else {
            "…"
        };
        let target = node.target_summary().unwrap_or_default();

        let mut card = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(6.))
            .px(px(10.))
            .py(px(8.))
            .rounded(px(8.))
            .bg(surface)
            .border_1()
            .border_color(if node.is_error { blocked } else { border })
            .child(
                div()
                    .id(ElementId::Name(format!("as-tool-{row_key}").into()))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.store.toggle_row(&key_owned, default_open, has_active_nested);
                        if ix < this.rendered_row_count {
                            this.list_state.splice(ix..ix + 1, 1);
                        }
                        cx.notify();
                    }))
                    .child(div().text_size(px(11.5)).text_color(status_color).child(status_mark))
                    .child(div().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(fg).child(SharedString::from(vis(&node.name))))
                    .child(div().flex_1().min_w(px(0.)).truncate().text_size(px(11.5)).text_color(dim).child(SharedString::from(vis(&target))))
                    .when_some(node.diff.as_ref(), |d, diff| {
                        d.child(
                            div()
                                .flex_none()
                                .text_size(px(10.5))
                                .text_color(dim)
                                .child(SharedString::from(format!("+{} / -{}", diff.added, diff.removed))),
                        )
                    })
                    .when_some(node.duration_ms, |d, ms| {
                        d.child(div().flex_none().text_size(px(10.5)).text_color(dim).child(SharedString::from(format!("{ms}ms"))))
                    })
                    .child(div().flex_none().text_size(px(11.)).text_color(dim).child(if open { "▾" } else { "▸" })),
            );

        // Single approval path: embed `astrolabe_card::render_card(id)` directly.
        // NEVER draw a second Allow button here!
        if let Some(approval_id) = &node.approval_id {
            if node.approval_status.is_none() {
                card = card.child(crate::fork::astrolabe_card::render_card(approval_id));
            } else if let Some(status) = &node.approval_status {
                card = card.child(
                    div()
                        .text_size(px(11.))
                        .text_color(dim)
                        .child(SharedString::from(format!("Approval: {status}"))),
                );
            }
        }

        if open {
            if let Some(diff) = &node.diff {
                card = card.child(render_diff_preview(diff, true));
            }
            if !node.progress.is_empty() && !node.complete {
                card = card.child(render_output_box(&node.progress, false));
            }
            if !node.output.is_empty() {
                card = card.child(render_output_box(&node.output, node.is_error));
            }
            if !node.child_blocks.is_empty() {
                let mut sub = div()
                    .w_full()
                    .pl(px(10.))
                    .border_l_2()
                    .border_color(border)
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(div().text_size(px(10.5)).font_weight(FontWeight::SEMIBOLD).text_color(dim).child("Subagent"));
                for child in &node.child_blocks {
                    match &child.kind {
                        BlockKind::AssistantText { text, .. } => {
                            sub = sub.child(div().text_size(px(11.5)).text_color(fg).child(SharedString::from(text.clone())));
                        }
                        BlockKind::ToolCall(ct) => {
                            let ctarget = ct.target_summary().unwrap_or_default();
                            sub = sub.child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(6.))
                                    .text_size(px(11.))
                                    .text_color(dim)
                                    .child(SharedString::from(vis(&ct.name)))
                                    .child(SharedString::from(vis(&ctarget))),
                            );
                        }
                        _ => {}
                    }
                }
                card = card.child(sub);
            }
        }

        card.into_any_element()
    }

}

pub(super) fn render_diff_preview(diff: &DiffSummary, inline_cap: bool) -> gpui::Div {
    let fg = crate::settings::color("foreground");
    let dim = crate::settings::color("dim");
    let bg = crate::settings::color("background");
    let done = crate::settings::color("done");
    let blocked = crate::settings::color("blocked");

    let lines = if inline_cap { diff.inline_lines() } else { diff.lines.as_slice() };
    let mut box_el = div()
        .w_full()
        .p(px(6.))
        .rounded(px(5.))
        .bg(bg)
        .flex()
        .flex_col()
        .gap(px(1.))
        .text_size(px(11.));

    for line in lines {
        let (prefix, color) = match line.kind {
            DiffLineKind::Added => ("+ ", done),
            DiffLineKind::Removed => ("- ", blocked),
            DiffLineKind::Context => ("  ", fg),
        };
        box_el = box_el.child(div().text_color(color).child(SharedString::from(format!("{prefix}{}", line.text))));
    }
    if inline_cap && diff.truncated_inline > 0 {
        box_el = box_el.child(
            div()
                .pt(px(2.))
                .text_color(dim)
                .child(SharedString::from(format!("… +{} more lines (see Files tab)", diff.truncated_inline))),
        );
    }
    box_el
}

pub(super) fn render_output_box(text: &str, is_error: bool) -> gpui::Div {
    let dim = crate::settings::color("dim");
    let blocked = crate::settings::color("blocked");
    let bg = crate::settings::color("background");
    // Cap inline preview length so 50KB bash output never creates a giant layout box.
    let preview: String = if text.len() > 4096 {
        let mut s: String = text.chars().take(2048).collect();
        s.push_str("\n… (truncated)");
        s
    } else {
        text.to_owned()
    };
    div()
        .w_full()
        .p(px(6.))
        .rounded(px(5.))
        .bg(bg)
        .text_size(px(11.))
        .text_color(if is_error { blocked } else { dim })
        .child(SharedString::from(preview))
}
