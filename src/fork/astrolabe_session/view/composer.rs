//! FORK(astrolabe-session): Docked composer: notices, queue, popups, draft, and controls.

use super::*;

impl SessionView {
    // --- Docked composer ---

    pub(super) fn render_composer(&mut self, cx: &mut Context<Self>) -> gpui::Div {
        let fg = crate::settings::color("foreground");
        let dim = crate::settings::color("dim");
        let surface = crate::settings::color("surface");
        let raised = crate::settings::color("raised");
        let border = crate::settings::color("border");
        let accent = crate::settings::color("accent");
        let blocked = crate::settings::color("blocked");
        let bg = crate::settings::color("background");

        let mut box_el = div()
            .w_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(6.))
            .p(px(10.))
            .bg(surface)
            .border_t_1()
            .border_color(border);

        // Connection / error banner when not Live.
        match &self.store.connection {
            ConnectionState::Reconnecting { attempt, error } => {
                let msg = error.as_deref().unwrap_or("reconnecting to astrolabe-relay");
                box_el = box_el.child(
                    div()
                        .text_size(px(11.))
                        .text_color(dim)
                        .child(SharedString::from(format!("Reconnecting (attempt {attempt}): {msg}"))),
                );
            }
            ConnectionState::Error(e) => {
                box_el = box_el.child(div().text_size(px(11.)).text_color(blocked).child(SharedString::from(e.clone())));
            }
            _ => {}
        }
        if let Some(err) = &self.store.last_error {
            box_el = box_el.child(div().text_size(px(11.)).text_color(blocked).child(SharedString::from(err.clone())));
        }

        // Queued / steering tray with Cancel queued.
        if !self.store.queued_messages.is_empty() {
            let mut tray = div().w_full().flex().flex_col().gap(px(4.));
            for q in &self.store.queued_messages {
                let cid = q.client_id.clone();
                tray = tray.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(6.))
                        .px(px(8.))
                        .py(px(4.))
                        .rounded(px(5.))
                        .bg(raised)
                        .border_1()
                        .border_color(border)
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .truncate()
                                .text_size(px(11.))
                                .text_color(dim)
                                .child(SharedString::from(format!("[{}] {}", q.behavior, q.text))),
                        )
                        .child(
                            div()
                                .id(ElementId::Name(format!("as-withdraw-{}", q.client_id).into()))
                                .cursor_pointer()
                                .text_size(px(10.5))
                                .text_color(blocked)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.store.withdraw_queued(&cid);
                                    this.send_interrupt(true, cx);
                                }))
                                .child("Cancel queued"),
                        ),
                );
            }
            box_el = box_el.child(tray);
        }

        // Slash command popup when draft starts with `/`.
        if let Some(prefix) = self.store.composer_draft.strip_prefix('/') {
            let needle = prefix.split_whitespace().next().unwrap_or("").to_lowercase();
            let matches: Vec<_> = self
                .store
                .capabilities
                .slash_commands
                .iter()
                .filter(|c| c.name.to_lowercase().starts_with(&needle))
                .take(6)
                .collect();
            if !matches.is_empty() {
                let mut popup = div()
                    .w_full()
                    .p(px(6.))
                    .rounded(px(6.))
                    .bg(raised)
                    .border_1()
                    .border_color(border)
                    .flex()
                    .flex_col()
                    .gap(px(2.));
                for cmd in matches {
                    let insert = format!("/{} ", cmd.name);
                    let desc = cmd.description.clone().unwrap_or_default();
                    popup = popup.child(
                        div()
                            .id(ElementId::Name(format!("as-slash-{}", cmd.name).into()))
                            .px(px(6.))
                            .py(px(3.))
                            .rounded(px(4.))
                            .cursor_pointer()
                            .hover(|h| h.bg(surface))
                            .flex()
                            .flex_row()
                            .gap(px(8.))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.composer.update(cx, |input, cx| {
                                    input.set_value(&insert, window, cx);
                                });
                                this.store.composer_draft = insert.clone();
                                cx.notify();
                            }))
                            .child(div().text_size(px(11.5)).font_weight(FontWeight::MEDIUM).text_color(fg).child(SharedString::from(format!("/{}", cmd.name))))
                            .child(div().flex_1().truncate().text_size(px(11.)).text_color(dim).child(SharedString::from(desc))),
                    );
                }
                box_el = box_el.child(popup);
            }
        }

        // `@` file mention popup when draft ends with `@<query>`.
        if let (Some(mention), Some(cwd)) = (
            active_mention_token(&self.store.composer_draft),
            self.store.plan.cwd.as_deref(),
        ) {
            let matches = self.mention_cache.matches(Path::new(cwd), &mention.query);
            if !matches.is_empty() {
                let mut popup = div()
                    .w_full()
                    .p(px(6.))
                    .rounded(px(6.))
                    .bg(raised)
                    .border_1()
                    .border_color(border)
                    .flex()
                    .flex_col()
                    .gap(px(2.));
                for (i, path) in matches.into_iter().enumerate() {
                    let chosen = path.clone();
                    popup = popup.child(
                        div()
                            .id(ElementId::Name(format!("as-mention-{i}").into()))
                            .px(px(6.))
                            .py(px(3.))
                            .rounded(px(4.))
                            .cursor_pointer()
                            .hover(|h| h.bg(surface))
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                let updated = replace_active_mention(&this.store.composer_draft, &chosen);
                                this.composer.update(cx, |input, cx| {
                                    input.set_value(&updated, window, cx);
                                });
                                this.store.composer_draft = updated;
                                cx.notify();
                            }))
                            .child(div().text_size(px(11.)).font_weight(FontWeight::MEDIUM).text_color(accent).child("@"))
                            .child(div().flex_1().truncate().text_size(px(11.5)).text_color(fg).child(SharedString::from(path))),
                    );
                }
                box_el = box_el.child(popup);
            }
        }

        // Staged paste/file attachment strip above the composer.
        if !self.attachments.is_empty() {
            let mut strip = div().w_full().flex().flex_row().flex_wrap().gap(px(4.));
            for att in &self.attachments {
                let att_id = att.id;
                let kind_badge = if att.is_image { "IMG" } else { "FILE" };
                let caption = att.chip_caption();
                strip = strip.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(5.))
                        .px(px(7.))
                        .py(px(3.))
                        .rounded(px(5.))
                        .bg(raised)
                        .border_1()
                        .border_color(border)
                        .child(
                            div()
                                .text_size(px(9.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(accent)
                                .child(kind_badge),
                        )
                        .child(
                            div()
                                .max_w(px(220.))
                                .truncate()
                                .text_size(px(11.))
                                .text_color(fg)
                                .child(SharedString::from(caption)),
                        )
                        .child(
                            div()
                                .id(ElementId::Name(format!("as-att-rm-{att_id}").into()))
                                .cursor_pointer()
                                .px(px(2.))
                                .text_size(px(11.))
                                .text_color(dim)
                                .hover(|h| h.text_color(blocked))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if remove_attachment(&mut this.attachments, att_id) {
                                        cx.notify();
                                    }
                                }))
                                .child("×"),
                        ),
                );
            }
            box_el = box_el.child(strip);
        }

        // Prompt suggestion chips.
        if !self.store.prompt_suggestions.is_empty() {
            let mut chips = div().w_full().flex().flex_row().flex_wrap().gap(px(4.));
            for (i, suggestion) in self.store.prompt_suggestions.iter().take(4).enumerate() {
                let s = suggestion.clone();
                chips = chips.child(
                    div()
                        .id(ElementId::Name(format!("as-suggest-{i}").into()))
                        .px(px(8.))
                        .py(px(3.))
                        .rounded(px(10.))
                        .bg(raised)
                        .border_1()
                        .border_color(border)
                        .cursor_pointer()
                        .text_size(px(11.))
                        .text_color(fg)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.composer.update(cx, |input, cx| {
                                input.set_value(&s, window, cx);
                            });
                            this.submit_composer(None, window, cx);
                        }))
                        .child(SharedString::from(vis(suggestion))),
                );
            }
            box_el = box_el.child(chips);
        }

        // Multi-line Textarea with Esc interrupt handler.
        box_el = box_el.child(
            div()
                .w_full()
                .px(px(8.))
                .py(px(6.))
                .rounded(px(7.))
                .bg(bg)
                .border_1()
                .border_color(border)
                .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                    if ev.keystroke.key == "escape" && this.store.is_busy() {
                        this.send_interrupt(false, cx);
                    }
                }))
                .child(Textarea::new(&self.composer)),
        );

        // Controls row: Model / Effort / Safe Permission Mode pills + Send / Stop.
        let model_label = self.store.plan.model.as_deref().unwrap_or("model").to_owned();
        let effort_label = format!("effort: {}", self.store.plan.effort.as_deref().unwrap_or("medium"));
        let actual_perm = self.store.plan.permission_mode.as_deref().unwrap_or("manual");
        let perm_label = match self.pending_permission_mode.as_deref() {
            Some(p) if p != actual_perm => format!("mode: {actual_perm} → {p}…"),
            _ => format!("mode: {actual_perm}"),
        };
        let busy = self.store.is_busy();

        let pill = |id: &'static str, text: String| {
            div()
                .id(id)
                .px(px(7.))
                .h(px(22.))
                .flex()
                .items_center()
                .rounded(px(5.))
                .bg(raised)
                .border_1()
                .border_color(border)
                .cursor_pointer()
                .text_size(px(11.))
                .text_color(dim)
                .child(SharedString::from(text))
        };

        box_el.child(
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(6.))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap(px(4.))
                        .child(pill("as-pill-model", model_label).on_click(cx.listener(|this, _, _, cx| this.cycle_model(cx))))
                        .child(pill("as-pill-effort", effort_label).on_click(cx.listener(|this, _, _, cx| this.cycle_effort(cx))))
                        .child(pill("as-pill-perm", perm_label).on_click(cx.listener(|this, _, _, cx| this.cycle_permission_mode(cx)))),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(4.))
                        .when(busy, |d| {
                            d.child(
                                div()
                                    .id("as-stop-btn")
                                    .px(px(10.))
                                    .h(px(24.))
                                    .flex()
                                    .items_center()
                                    .rounded(px(6.))
                                    .bg(blocked)
                                    .text_color(bg)
                                    .cursor_pointer()
                                    .text_size(px(11.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .on_click(cx.listener(|this, _, _, cx| this.send_stop(cx)))
                                    .child("Stop"),
                            )
                        })
                        .child(
                            div()
                                .id("as-send-btn")
                                .px(px(10.))
                                .h(px(24.))
                                .flex()
                                .items_center()
                                .rounded(px(6.))
                                .bg(accent)
                                .text_color(bg)
                                .cursor_pointer()
                                .text_size(px(11.5))
                                .font_weight(FontWeight::MEDIUM)
                                .on_click(cx.listener(|this, _, window, cx| this.submit_composer(None, window, cx)))
                                .child(if busy { "Steer" } else { "Send" }),
                        ),
                ),
        )
    }
}
