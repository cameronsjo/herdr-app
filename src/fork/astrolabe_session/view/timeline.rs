//! FORK(astrolabe-session): Chat timeline rows: user and agent text, thinking, activity groups, approvals, notices.

use super::*;

impl SessionView {
    // --- Chat timeline row renderer ---

    pub(super) fn render_timeline_row(&mut self, ix: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(row) = self.store.timeline_row(ix).cloned() else {
            return div().into_any_element();
        };

        let inner: AnyElement = match row {
            TimelineRow::User { block_index, .. } => self.render_user_block(block_index),
            TimelineRow::AssistantText { block_index, .. } => self.render_assistant_text(block_index, cx),
            TimelineRow::Thinking { row_key, block_index } => self.render_thinking_block(ix, &row_key, block_index, cx),
            TimelineRow::ActivityGroup { row_key, preceding_thinking, tool_indices } => {
                self.render_activity_group(ix, &row_key, preceding_thinking, &tool_indices, cx)
            }
            TimelineRow::ToolCall { row_key, block_index } => self.render_tool_call_block(ix, &row_key, block_index, cx),
            TimelineRow::Approval { block_index, .. } => self.render_approval_block(block_index),
            TimelineRow::SystemNotice { block_index, .. } => self.render_system_notice(block_index),
        };

        div().w_full().px(px(12.)).py(px(4.)).child(inner).into_any_element()
    }

    pub(super) fn render_user_block(&self, block_index: usize) -> AnyElement {
        let Some(block) = self.store.blocks.get(block_index) else {
            return div().into_any_element();
        };
        let BlockKind::User { text, optimistic, .. } = &block.kind else {
            return div().into_any_element();
        };
        let fg = crate::settings::color("foreground");
        let dim = crate::settings::color("dim");
        let raised = crate::settings::color("raised");
        let border = crate::settings::color("border");

        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(2.))
            .px(px(10.))
            .py(px(8.))
            .rounded(px(8.))
            .bg(raised)
            .border_1()
            .border_color(border)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.))
                    .child(div().text_size(px(10.5)).font_weight(FontWeight::SEMIBOLD).text_color(dim).child("You"))
                    .when(*optimistic, |d| d.child(div().text_size(px(10.)).text_color(dim).child("sending…"))),
            )
            .child(div().w_full().text_size(px(13.)).text_color(fg).child(SharedString::from(text.clone())))
            .into_any_element()
    }

    pub(super) fn render_assistant_text(&mut self, block_index: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(block) = self.store.blocks.get(block_index) else {
            return div().into_any_element();
        };
        let block_id = block.id;
        let BlockKind::AssistantText { chunks, .. } = &block.kind else {
            return div().into_any_element();
        };
        let completed = chunks.completed.clone();
        let streaming = chunks.streaming.clone();
        let style = TextViewStyle::from_theme(&Theme::global(cx));

        let mut container = div().w_full().flex().flex_col().gap(px(4.));
        for chunk in completed {
            let state = self.cached_markdown_entity(block_id, chunk.index, chunk.hash, &chunk.text, cx);
            container = container.child(
                TextView::new(&state)
                    .style(style.clone())
                    .shared_code_block_highlighter(CODE_BLOCK_HIGHLIGHTER.clone())
                    .scrollable(false)
                    .selectable(true)
                    .markdown_raw_html(false)
                    .on_link_click(open_link),
            );
        }
        if !streaming.trim().is_empty() {
            container = container.child(
                TextView::markdown(ElementId::Name(format!("as-stream-{block_id}").into()), strip_invisible(&streaming))
                    .style(style)
                    .scrollable(false)
                    .selectable(true)
                    .markdown_raw_html(false)
                    .on_link_click(open_link),
            );
        }
        container.into_any_element()
    }

    pub(super) fn render_thinking_block(&self, ix: usize, row_key: &str, block_index: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(block) = self.store.blocks.get(block_index) else {
            return div().into_any_element();
        };
        let BlockKind::Thinking { text, duration_ms, complete, .. } = &block.kind else {
            return div().into_any_element();
        };
        let dim = crate::settings::color("dim");
        let surface = crate::settings::color("surface");
        let border = crate::settings::color("border");

        let open = self.store.is_row_open(row_key, false, false);
        let label = match (complete, duration_ms) {
            (true, Some(ms)) => format!("Thought for {:.1}s", *ms as f64 / 1000.0),
            (true, None) => "Thought".into(),
            (false, _) => "Thinking…".into(),
        };
        let key_owned = row_key.to_owned();

        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .id(ElementId::Name(format!("as-think-{row_key}").into()))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.))
                    .cursor_pointer()
                    .text_size(px(11.5))
                    .text_color(dim)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.store.toggle_row(&key_owned, false, false);
                        if ix < this.rendered_row_count {
                            this.list_state.splice(ix..ix + 1, 1);
                        }
                        cx.notify();
                    }))
                    .child(if open { "▾" } else { "▸" })
                    .child(SharedString::from(label)),
            )
            .when(open && !text.is_empty(), |d| {
                d.child(
                    div()
                        .w_full()
                        .px(px(10.))
                        .py(px(6.))
                        .rounded(px(6.))
                        .bg(surface)
                        .border_1()
                        .border_color(border)
                        .text_size(px(11.5))
                        .text_color(dim)
                        .child(SharedString::from(text.clone())),
                )
            })
            .into_any_element()
    }

    pub(super) fn render_activity_group(
        &self,
        ix: usize,
        row_key: &str,
        preceding_thinking: Option<usize>,
        tool_indices: &[usize],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let dim = crate::settings::color("dim");
        let fg = crate::settings::color("foreground");
        let surface = crate::settings::color("surface");
        let border = crate::settings::color("border");

        let open = self.store.is_row_open(row_key, false, false);
        let count = tool_indices.len();
        let active = tool_indices.iter().any(|&idx| {
            self.store
                .blocks
                .get(idx)
                .is_some_and(|b| matches!(&b.kind, BlockKind::ToolCall(t) if !t.complete))
        });
        let summary_label = if active {
            format!("Exploring ({count} {})…", if count == 1 { "step" } else { "steps" })
        } else {
            format!("Explored {count} {}", if count == 1 { "step" } else { "steps" })
        };
        let key_owned = row_key.to_owned();

        let mut card = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(4.))
            .px(px(10.))
            .py(px(6.))
            .rounded(px(7.))
            .bg(surface)
            .border_1()
            .border_color(border)
            .child(
                div()
                    .id(ElementId::Name(format!("as-grp-{row_key}").into()))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.))
                    .cursor_pointer()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(dim)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.store.toggle_row(&key_owned, false, false);
                        if ix < this.rendered_row_count {
                            this.list_state.splice(ix..ix + 1, 1);
                        }
                        cx.notify();
                    }))
                    .child(if open { "▾" } else { "▸" })
                    .child(SharedString::from(summary_label)),
            );

        if open {
            if let Some(tidx) = preceding_thinking {
                if let Some(BlockKind::Thinking { text, .. }) = self.store.blocks.get(tidx).map(|b| &b.kind) {
                    if !text.is_empty() {
                        card = card.child(
                            div()
                                .pl(px(14.))
                                .text_size(px(11.))
                                .text_color(dim)
                                .child(SharedString::from(text.clone())),
                        );
                    }
                }
            }
            for &idx in tool_indices {
                if let Some(BlockKind::ToolCall(node)) = self.store.blocks.get(idx).map(|b| &b.kind) {
                    let target = node.target_summary().unwrap_or_default();
                    let status = if node.complete { "✓" } else { "…" };
                    card = card.child(
                        div()
                            .pl(px(14.))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.))
                            .text_size(px(11.5))
                            .child(div().text_color(dim).child(status))
                            .child(div().font_weight(FontWeight::MEDIUM).text_color(fg).child(SharedString::from(vis(&node.name))))
                            .child(div().flex_1().min_w(px(0.)).truncate().text_color(dim).child(SharedString::from(vis(&target)))),
                    );
                }
            }
        }

        card.into_any_element()
    }


    pub(super) fn render_approval_block(&self, block_index: usize) -> AnyElement {
        let Some(block) = self.store.blocks.get(block_index) else {
            return div().into_any_element();
        };
        let BlockKind::Approval { id, resolved, refused, .. } = &block.kind else {
            return div().into_any_element();
        };
        if resolved.is_none() && refused.is_none() {
            // Single approval path: embed `astrolabe_card::render_card(id)` directly.
            return crate::fork::astrolabe_card::render_card(id);
        }
        let dim = crate::settings::color("dim");
        let blocked = crate::settings::color("blocked");
        let (msg, color) = if let Some(r) = refused {
            (format!("Approval refused: {r}"), blocked)
        } else {
            (format!("Approval resolved: {}", resolved.as_deref().unwrap_or("done")), dim)
        };
        div().w_full().text_size(px(11.5)).text_color(color).child(SharedString::from(msg)).into_any_element()
    }

    pub(super) fn render_system_notice(&self, block_index: usize) -> AnyElement {
        let Some(block) = self.store.blocks.get(block_index) else {
            return div().into_any_element();
        };
        let BlockKind::SystemNotice { subtype, message, detail } = &block.kind else {
            return div().into_any_element();
        };
        let dim = crate::settings::color("dim");
        let blocked = crate::settings::color("blocked");
        let border = crate::settings::color("border");
        let is_err = subtype.contains("error") || subtype.contains("rate_limit");
        let text = if let Some(d) = detail {
            format!("[{subtype}] {message} — {d}")
        } else if !subtype.is_empty() {
            format!("[{subtype}] {message}")
        } else {
            message.clone()
        };
        div()
            .w_full()
            .px(px(8.))
            .py(px(4.))
            .rounded(px(5.))
            .border_1()
            .border_color(if is_err { blocked } else { border })
            .text_size(px(11.))
            .text_color(if is_err { blocked } else { dim })
            .child(SharedString::from(text))
            .into_any_element()
    }

}
