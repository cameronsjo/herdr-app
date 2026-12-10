//! FORK(astrolabe-session): Session pane header: view switch, run numbers, terminal hand-off.

use super::*;

impl SessionView {
    // --- Header bar ---

    pub(super) fn render_header(&self, cx: &mut Context<Self>) -> gpui::Div {
        let fg = crate::settings::color("foreground");
        let dim = crate::settings::color("dim");
        let surface = crate::settings::color("surface");
        let raised = crate::settings::color("raised");
        let border = crate::settings::color("border");
        let accent = crate::settings::color("accent");
        let bg = crate::settings::color("background");

        let title = self
            .store
            .plan
            .label
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.store.session_id);

        let harness = self.store.plan.harness.as_deref().unwrap_or("session");
        let model = self.store.plan.model.as_deref().unwrap_or("");
        let badge_text = if model.is_empty() {
            harness.to_owned()
        } else {
            format!("{harness} · {model}")
        };

        let mut metrics = Vec::new();
        if let Some(pct) = self.store.plan.context_pct {
            metrics.push(format!("{pct:.0}% ctx"));
        }
        if let Some(cost) = self.store.plan.cost_usd {
            metrics.push(format!("${cost:.3}"));
        }
        let metrics_text = metrics.join(" · ");

        let tab_btn = |tab: SessionTab, label: &'static str, cx: &mut Context<Self>| {
            let active = self.store.active_tab == tab;
            div()
                .id(ElementId::Name(format!("as-tab-{label}").into()))
                .px(px(8.))
                .h(px(22.))
                .flex()
                .items_center()
                .rounded(px(5.))
                .cursor_pointer()
                .text_size(px(11.5))
                .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                .when(active, |d| d.bg(accent).text_color(bg))
                .when(!active, |d| d.text_color(dim).hover(|h| h.bg(raised).text_color(fg)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.store.active_tab = tab;
                    cx.notify();
                }))
                .child(label)
        };

        let files_count = self.store.files.entries.len();
        let files_label: &'static str = if files_count > 0 { "Files*" } else { "Files" };

        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .w_full()
            .h(px(34.))
            .px(px(10.))
            .gap(px(8.))
            .bg(surface)
            .border_b_1()
            .border_color(border)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.))
                    .min_w(px(0.))
                    .flex_1()
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(fg)
                            .truncate()
                            .child(SharedString::from(vis(title))),
                    )
                    .child(
                        div()
                            .flex_none()
                            .px(px(6.))
                            .py(px(2.))
                            .rounded(px(4.))
                            .bg(raised)
                            .text_size(px(10.5))
                            .text_color(dim)
                            .child(SharedString::from(badge_text)),
                    )
                    .when(!metrics_text.is_empty(), |d| {
                        d.child(div().flex_none().text_size(px(10.5)).text_color(dim).child(SharedString::from(metrics_text)))
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(4.))
                    .flex_none()
                    .child(tab_btn(SessionTab::Chat, "Chat", cx))
                    .child(tab_btn(SessionTab::Plan, "Plan", cx))
                    .child(tab_btn(SessionTab::Files, files_label, cx))
                    .child(
                        div()
                            .id("as-flip-terminal")
                            .ml(px(4.))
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
                            .text_color(fg)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.request_terminal_handoff(cx);
                            }))
                            .child("Handoff to terminal"),
                    ),
            )
    }

}
