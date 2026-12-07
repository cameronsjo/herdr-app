//! FORK(astrolabe-session): Retained GPUI `Entity<SessionView>` rendering the
//! Astrolabe native session pane (`Chat | Plan | Files`), virtualized timeline
//! (`gpui::list` + `ListState`), stable-prefix memoized Markdown, inline
//! `astrolabe_card::render_card` approvals, and docked composer.

use std::collections::HashMap;
use std::ops::Range;
use std::path::Path;
use std::sync::{Arc, LazyLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gpui::{
    AnyElement, App, ClipboardEntry, Context, ElementId, Entity, FocusHandle, Focusable,
    FontWeight, FollowMode, HighlightStyle, ImageFormat, IntoElement, KeyDownEvent, ListAlignment,
    ListState, ParentElement, Render, SharedString, Styled, Subscription, Window, div, list,
    prelude::*, px,
};
use gpui_base::{
    TextView, TextViewState, TextViewStyle, Theme,
    input::{InputEvent, Textarea, TextareaState},
    text::CodeBlock,
};

use super::client::{ClientEvent, SessionClient};
use super::diff::{DiffLineKind, DiffSummary};
use super::mentions::{
    FileMentionCache, StagedAttachment, active_mention_token, format_prompt_with_attachments,
    is_image_path, remove_attachment, replace_active_mention,
};
use super::protocol::{
    EFFORT_LEVELS, SAFE_PERMISSION_MODES, SessionSocketRequest, is_safe_permission_mode,
};
use super::store::{
    BlockKind, ConnectionState, ScrollMode, SessionTab, ThreadStore, TimelineRow, ToolCallNode,
};

/// 16 ms frame-coalescing interval for draining background socket events.
const FRAME_COALESCE_MS: u64 = 16;

/// Shared syntect code-block highlighter reused across every `TextView` render
/// so `CodeBlock`'s internal highlight cache hits via `Arc::ptr_eq`.
static CODE_BLOCK_HIGHLIGHTER: LazyLock<
    Arc<dyn Fn(&CodeBlock) -> Vec<(Range<usize>, HighlightStyle)> + Send + Sync>,
> = LazyLock::new(|| Arc::new(herdr_shell::highlight_code_block));

/// Retained GPUI view for a single Astrolabe session pane.
pub struct SessionView {
    store: ThreadStore,
    client: SessionClient,
    focus_handle: FocusHandle,
    list_state: ListState,
    rendered_row_count: usize,
    composer: Entity<TextareaState>,
    _subscriptions: Vec<Subscription>,
    /// Memoized `TextViewState` entities for completed Markdown chunks, keyed by
    /// `(block_id, chunk_index, content_hash)` so completed chunks never re-parse.
    markdown_cache: HashMap<(u64, usize, u64), Entity<TextViewState>>,
    /// Selected file path in the Files tab for inline diff preview.
    selected_file: Option<String>,
    /// Monotonic client message id counter for optimistic echo reconciliation.
    next_client_id: u64,
    /// Pending permission mode requested by the user until confirmed or rejected by the relay.
    pending_permission_mode: Option<String>,
    /// Short-lived workspace file cache for composer `@` mentions.
    mention_cache: FileMentionCache,
    /// Staged file/image attachments shown in the attachment strip above the composer.
    attachments: Vec<StagedAttachment>,
    /// Monotonic id counter for staged attachments.
    next_attachment_id: u64,
    /// Retained foreground event-drain task; cancels deterministically on drop.
    _drain_task: gpui::Task<()>,
}

impl SessionView {
    pub fn new(session_id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let store = ThreadStore::new(session_id.clone());
        let client = SessionClient::connect(session_id);
        let focus_handle = cx.focus_handle();

        let list_state = ListState::new(0, ListAlignment::Bottom, px(320.));
        list_state.set_follow_mode(FollowMode::Tail);

        let weak_for_scroll = cx.weak_entity();
        list_state.set_scroll_handler(move |ev, _window, cx| {
            let mode = if ev.is_following_tail {
                ScrollMode::PinnedBottom
            } else {
                ScrollMode::DetachedReading
            };
            let _ = weak_for_scroll.update(cx, |this, cx| {
                if this.store.scroll_mode != mode {
                    this.store.scroll_mode = mode;
                    cx.notify();
                }
            });
        });

        let composer = cx.new(|cx| {
            TextareaState::new(window, cx)
                .soft_wrap(true)
                .auto_grow(1, 6)
                .placeholder("Message agent… (Enter sends, Shift+Enter newline, Esc interrupts)")
        });

        let sub = cx.subscribe_in(&composer, window, |this, input, ev: &InputEvent, window, cx| {
            match ev {
                InputEvent::Change => {
                    this.store.composer_draft = input.read(cx).value().to_string();
                    cx.notify();
                }
                InputEvent::PressEnter { secondary: false, shift: false } => {
                    this.submit_composer(None, window, cx);
                }
                InputEvent::PasteWithoutText => {
                    this.handle_paste_without_text(cx);
                }
                _ => {}
            }
        });

        // Background 16 ms coalescing drain loop on GPUI foreground executor.
        let events_rx = client.events.clone();
        let drain_task = cx.spawn_in(window, async move |weak, cx| {
            while let Ok(first) = events_rx.recv().await {
                let mut batch = vec![first];
                // Coalesce bursts arriving within a single 16 ms frame budget.
                cx.background_executor().timer(Duration::from_millis(FRAME_COALESCE_MS)).await;
                while let Ok(more) = events_rx.try_recv() {
                    batch.push(more);
                    if batch.len() >= 256 {
                        break;
                    }
                }
                let alive = weak.update(cx, |this, cx| {
                    this.apply_client_batch(batch, cx);
                });
                if alive.is_err() {
                    break;
                }
            }
        });

        Self {
            store,
            client,
            focus_handle,
            list_state,
            rendered_row_count: 0,
            composer,
            _subscriptions: vec![sub],
            markdown_cache: HashMap::new(),
            selected_file: None,
            next_client_id: 1,
            pending_permission_mode: None,
            mention_cache: FileMentionCache::new(),
            attachments: Vec::new(),
            next_attachment_id: 1,
            _drain_task: drain_task,
        }
    }

    fn apply_client_batch(&mut self, batch: Vec<ClientEvent>, cx: &mut Context<Self>) {
        let prev_perm = self.store.plan.permission_mode.clone();
        let (saw_reseed, clear_pending_perm) =
            apply_ordered_client_events(&mut self.store, batch);
        if clear_pending_perm
            || self.store.plan.permission_mode != prev_perm
            || (self.pending_permission_mode.is_some()
                && self.store.plan.permission_mode == self.pending_permission_mode)
        {
            self.pending_permission_mode = None;
        }
        if saw_reseed {
            self.markdown_cache.clear();
            self.rendered_row_count = 0;
            let new_len = self.store.timeline_len();
            self.list_state.reset(new_len);
            self.rendered_row_count = new_len;
            if self.store.scroll_mode == ScrollMode::PinnedBottom && new_len > 0 {
                self.list_state.scroll_to_end();
            }
        } else {
            self.sync_list_state();
        }
        cx.notify();
    }

    fn sync_list_state(&mut self) {
        let new_len = self.store.timeline_len();
        if new_len != self.rendered_row_count {
            if new_len > self.rendered_row_count {
                let delta = new_len - self.rendered_row_count;
                let splice_start = self.rendered_row_count.saturating_sub(2);
                let replaced = self.rendered_row_count - splice_start;
                self.list_state.splice(splice_start..self.rendered_row_count, replaced + delta);
            } else {
                self.list_state.reset(new_len);
            }
            self.rendered_row_count = new_len;
        } else if new_len > 0 {
            // Notify list that the trailing live item may have grown in height.
            let tail = new_len - 1;
            self.list_state.splice(tail..new_len, 1);
        }
        if self.store.scroll_mode == ScrollMode::PinnedBottom && new_len > 0 {
            self.list_state.scroll_to_end();
        }
    }

    fn handle_paste_without_text(&mut self, cx: &mut Context<Self>) {
        let Some(item) = cx.read_from_clipboard() else {
            return;
        };
        let mut added = false;

        for entry in item.entries() {
            match entry {
                ClipboardEntry::ExternalPaths(ext) => {
                    for path in ext.paths() {
                        if self.attachments.iter().any(|a| a.path == *path) {
                            continue;
                        }
                        let label = path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .map(str::to_owned)
                            .unwrap_or_else(|| path.display().to_string());
                        let byte_size = std::fs::metadata(path).ok().map(|m| m.len());
                        let is_image = is_image_path(path);
                        let id = self.next_attachment_id;
                        self.next_attachment_id += 1;
                        self.attachments.push(StagedAttachment {
                            id,
                            label,
                            path: path.clone(),
                            byte_size,
                            is_image,
                        });
                        added = true;
                    }
                }
                ClipboardEntry::Image(img) => {
                    let ext = match img.format {
                        ImageFormat::Jpeg => "jpg",
                        ImageFormat::Gif => "gif",
                        ImageFormat::Webp => "webp",
                        ImageFormat::Svg => "svg",
                        _ => "png",
                    };
                    let ts = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_nanos())
                        .unwrap_or(0);
                    let id = self.next_attachment_id;
                    let pid = std::process::id();
                    let file_name = format!("astrolabe-paste-{pid}-{ts}-{id}.{ext}");
                    let path = std::env::temp_dir().join(&file_name);
                    let mut opts = std::fs::OpenOptions::new();
                    opts.write(true).create_new(true);
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::OpenOptionsExt;
                        opts.mode(0o600);
                    }
                    let written = opts
                        .open(&path)
                        .and_then(|mut f| std::io::Write::write_all(&mut f, &img.bytes));
                    if written.is_ok() {
                        self.next_attachment_id += 1;
                        self.attachments.push(StagedAttachment {
                            id,
                            label: file_name,
                            path,
                            byte_size: Some(img.bytes.len() as u64),
                            is_image: true,
                        });
                        added = true;
                    }
                }
                ClipboardEntry::String(_) => {}
            }
        }

        if added {
            cx.notify();
        }
    }

    fn submit_composer(&mut self, explicit_behavior: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let raw = self.composer.read(cx).value().to_string();
        let text = format_prompt_with_attachments(&raw, &self.attachments);
        if text.is_empty() {
            return;
        }

        let client_id = format!("cli-{}-{}", self.store.session_id, self.next_client_id);
        self.next_client_id += 1;

        let behavior = explicit_behavior
            .map(str::to_owned)
            .or_else(|| self.store.is_busy().then(|| "steer".to_owned()));

        let queued = self.client.send(SessionSocketRequest::Send {
            session_id: self.store.session_id.clone(),
            text: text.clone(),
            behavior: behavior.clone(),
            client_id: Some(client_id.clone()),
        });
        if !queued {
            // Keep the text in the composer so nothing typed is lost.
            self.store.record_not_sent();
            self.sync_list_state();
            cx.notify();
            return;
        }
        self.composer.update(cx, |input, cx| {
            input.set_value("", window, cx);
        });
        self.store.composer_draft.clear();
        self.attachments.clear();
        self.store.record_local_send(client_id, text, behavior);
        self.store.scroll_mode = ScrollMode::PinnedBottom;
        self.list_state.set_follow_mode(FollowMode::Tail);
        self.sync_list_state();
        cx.notify();
    }

    fn send_interrupt(&mut self, cancel_queued: bool, cx: &mut Context<Self>) {
        // Clear the tray either way: a cancel discards the client's unsent
        // messages even when the Interrupt itself can't be sent.
        if cancel_queued {
            self.store.queued_messages.clear();
        }
        if !self.client.send(SessionSocketRequest::Interrupt {
            session_id: self.store.session_id.clone(),
            cancel_queued,
        }) {
            self.store.record_control_not_sent("Interrupt", cancel_queued);
            self.sync_list_state();
        }
        cx.notify();
    }

    fn send_stop(&mut self, cx: &mut Context<Self>) {
        // Stop discards the client's unsent messages either way.
        self.store.queued_messages.clear();
        if !self.client.send(SessionSocketRequest::Stop {
            session_id: self.store.session_id.clone(),
        }) {
            self.store.record_control_not_sent("Stop", true);
            self.sync_list_state();
        }
        cx.notify();
    }

    fn cycle_effort(&mut self, cx: &mut Context<Self>) {
        let current = self.store.plan.effort.as_deref().unwrap_or("medium");
        let idx = EFFORT_LEVELS.iter().position(|&e| e == current).unwrap_or(1);
        let next = EFFORT_LEVELS[(idx + 1) % EFFORT_LEVELS.len()];
        if self.client.send(SessionSocketRequest::SetEffort {
            session_id: self.store.session_id.clone(),
            effort: next.to_owned(),
        }) {
            self.store.plan.effort = Some(next.to_owned());
        }
        cx.notify();
    }

    fn cycle_permission_mode(&mut self, cx: &mut Context<Self>) {
        // The relay takes permission modes for Claude Code sessions only.
        if self.store.plan.harness.as_deref() != Some("claude-code") {
            return;
        }
        let current = self
            .pending_permission_mode
            .as_deref()
            .or(self.store.plan.permission_mode.as_deref())
            .unwrap_or("manual");
        let idx = SAFE_PERMISSION_MODES.iter().position(|&m| m == current).unwrap_or(SAFE_PERMISSION_MODES.len() - 1);
        let next = SAFE_PERMISSION_MODES[(idx + 1) % SAFE_PERMISSION_MODES.len()];
        if is_safe_permission_mode(next) {
            if self.client.send(SessionSocketRequest::SetPermissionMode {
                session_id: self.store.session_id.clone(),
                mode: next.to_owned(),
            }) {
                self.pending_permission_mode = Some(next.to_owned());
            }
            cx.notify();
        }
    }

    fn cycle_model(&mut self, cx: &mut Context<Self>) {
        if self.store.capabilities.models.is_empty() {
            return;
        }
        let current = self.store.plan.model.as_deref().unwrap_or("");
        let idx = self
            .store
            .capabilities
            .models
            .iter()
            .position(|m| m == current)
            .map(|i| (i + 1) % self.store.capabilities.models.len())
            .unwrap_or(0);
        let next = self.store.capabilities.models[idx].clone();
        if self.client.send(SessionSocketRequest::SetModel {
            session_id: self.store.session_id.clone(),
            provider: None,
            model: next.clone(),
        }) {
            self.store.plan.model = Some(next);
        }
        cx.notify();
    }

    fn request_terminal_handoff(&mut self, cx: &mut Context<Self>) {
        if self.client.send(SessionSocketRequest::Handoff {
            session_id: self.store.session_id.clone(),
            target: "terminal".into(),
        }) {
            self.store.handoff_status = Some("terminal: requested".into());
        }
        cx.notify();
    }

    fn jump_to_latest(&mut self, cx: &mut Context<Self>) {
        self.store.scroll_mode = ScrollMode::PinnedBottom;
        self.list_state.set_follow_mode(FollowMode::Tail);
        self.list_state.scroll_to_end();
        cx.notify();
    }

    fn cached_markdown_entity(
        &mut self,
        block_id: u64,
        chunk_index: usize,
        hash: u64,
        text: &str,
        cx: &mut Context<Self>,
    ) -> Entity<TextViewState> {
        let key = (block_id, chunk_index, hash);
        if let Some(existing) = self.markdown_cache.get(&key) {
            return existing.clone();
        }
        let text = strip_invisible(text);
        let entity = cx.new(|cx| TextViewState::markdown(&text, cx));
        self.markdown_cache.insert(key, entity.clone());
        entity
    }

    // --- Header bar ---

    fn render_header(&self, cx: &mut Context<Self>) -> gpui::Div {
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

    // --- Chat timeline row renderer ---

    fn render_timeline_row(&mut self, ix: usize, cx: &mut Context<Self>) -> AnyElement {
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

    fn render_user_block(&self, block_index: usize) -> AnyElement {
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

    fn render_assistant_text(&mut self, block_index: usize, cx: &mut Context<Self>) -> AnyElement {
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

    fn render_thinking_block(&self, ix: usize, row_key: &str, block_index: usize, cx: &mut Context<Self>) -> AnyElement {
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

    fn render_activity_group(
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

    fn render_tool_call_block(&self, ix: usize, row_key: &str, block_index: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(block) = self.store.blocks.get(block_index) else {
            return div().into_any_element();
        };
        let BlockKind::ToolCall(node) = &block.kind else {
            return div().into_any_element();
        };
        self.render_tool_node(ix, row_key, node, cx)
    }

    fn render_tool_node(&self, ix: usize, row_key: &str, node: &ToolCallNode, cx: &mut Context<Self>) -> AnyElement {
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

    fn render_approval_block(&self, block_index: usize) -> AnyElement {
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

    fn render_system_notice(&self, block_index: usize) -> AnyElement {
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

    // --- Plan & Files tabs ---

    fn render_plan_tab(&self) -> gpui::Stateful<gpui::Div> {
        let fg = crate::settings::color("foreground");
        let dim = crate::settings::color("dim");
        let surface = crate::settings::color("surface");
        let border = crate::settings::color("border");
        let done = crate::settings::color("done");
        let accent = crate::settings::color("accent");

        let plan = &self.store.plan;
        let facts: Vec<(&str, String)> = [
            ("State", plan.state.clone()),
            ("Harness", plan.harness.clone().unwrap_or_else(|| "—".into())),
            ("Model", plan.model.clone().unwrap_or_else(|| "—".into())),
            ("Effort", plan.effort.clone().unwrap_or_else(|| "—".into())),
            ("Permissions", plan.permission_mode.clone().unwrap_or_else(|| "manual".into())),
            ("CWD", plan.cwd.clone().unwrap_or_else(|| "—".into())),
            ("Tokens", format!("in {} · out {} · cache {}", plan.input_tokens, plan.output_tokens, plan.cache_read_tokens)),
            ("Cost", plan.cost_usd.map(|c| format!("${c:.4}")).unwrap_or_else(|| "—".into())),
        ]
        .into_iter()
        .collect();

        let mut root = div()
            .id("as-plan-scroll")
            .flex_1()
            .w_full()
            .min_h(px(0.))
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .overflow_y_scroll();

        let mut facts_box = div()
            .w_full()
            .p(px(10.))
            .rounded(px(8.))
            .bg(surface)
            .border_1()
            .border_color(border)
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(div().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(fg).child("Session Facts"));

        for (k, v) in facts {
            facts_box = facts_box.child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(8.))
                    .text_size(px(11.5))
                    .child(div().w(px(96.)).flex_none().text_color(dim).child(k))
                    .child(div().flex_1().min_w(px(0.)).truncate().text_color(fg).child(SharedString::from(v))),
            );
        }
        root = root.child(facts_box);

        let mut todo_box = div()
            .w_full()
            .p(px(10.))
            .rounded(px(8.))
            .bg(surface)
            .border_1()
            .border_color(border)
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(div().text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(fg).child(SharedString::from(format!("Todos ({})", plan.todos.len()))));

        if plan.todos.is_empty() {
            todo_box = todo_box.child(div().text_size(px(11.5)).text_color(dim).child("No active plan items yet."));
        } else {
            for item in &plan.todos {
                let (mark, color) = match item.status.as_str() {
                    "completed" | "done" => ("✓", done),
                    "in_progress" => ("●", accent),
                    _ => ("○", dim),
                };
                todo_box = todo_box.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(8.))
                        .text_size(px(12.))
                        .child(div().text_color(color).child(mark))
                        .child(div().flex_1().text_color(fg).child(SharedString::from(item.content.clone()))),
                );
            }
        }
        root.child(todo_box)
    }

    fn render_files_tab(&self, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let fg = crate::settings::color("foreground");
        let dim = crate::settings::color("dim");
        let surface = crate::settings::color("surface");
        let raised = crate::settings::color("raised");
        let border = crate::settings::color("border");

        let mut root = div()
            .id("as-files-scroll")
            .flex_1()
            .w_full()
            .min_h(px(0.))
            .p(px(12.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .overflow_y_scroll();

        if self.store.files.entries.is_empty() {
            return root.child(div().text_size(px(12.)).text_color(dim).child("No files read or edited in this session yet."));
        }

        for entry in self.store.files.entries.values() {
            let selected = self.selected_file.as_deref() == Some(entry.path.as_str());
            let path_for_click = entry.path.clone();
            let stats = if entry.edited {
                format!("+{} / -{} ({} edits)", entry.added, entry.removed, entry.edit_count)
            } else {
                format!("read {}x", entry.read_count)
            };

            let mut row = div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(4.))
                .px(px(10.))
                .py(px(6.))
                .rounded(px(7.))
                .bg(if selected { raised } else { surface })
                .border_1()
                .border_color(border)
                .child(
                    div()
                        .id(ElementId::Name(format!("as-file-{}", entry.path).into()))
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if this.selected_file.as_deref() == Some(path_for_click.as_str()) {
                                this.selected_file = None;
                            } else {
                                this.selected_file = Some(path_for_click.clone());
                            }
                            cx.notify();
                        }))
                        .child(div().flex_1().min_w(px(0.)).truncate().text_size(px(12.)).text_color(fg).child(SharedString::from(entry.path.clone())))
                        .child(div().flex_none().text_size(px(11.)).text_color(dim).child(SharedString::from(stats))),
                );

            if selected {
                if let Some(diff) = &entry.latest_diff {
                    row = row.child(render_diff_preview(diff, false));
                }
            }
            root = root.child(row);
        }
        root
    }

    // --- Docked composer ---

    fn render_composer(&mut self, cx: &mut Context<Self>) -> gpui::Div {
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

fn render_diff_preview(diff: &DiffSummary, inline_cap: bool) -> gpui::Div {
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

fn render_output_box(text: &str, is_error: bool) -> gpui::Div {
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

impl Focusable for SessionView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for SessionView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bg = crate::settings::color("background");
        let accent = crate::settings::color("accent");
        let fg = crate::settings::color("foreground");

        let body: AnyElement = match self.store.active_tab {
            SessionTab::Chat => {
                let weak = cx.weak_entity();
                let timeline = list(self.list_state.clone(), move |ix, _window, cx| {
                    weak.update(cx, |this, cx| this.render_timeline_row(ix, cx))
                        .unwrap_or_else(|_| div().into_any_element())
                })
                .size_full();

                let detached = self.store.scroll_mode == ScrollMode::DetachedReading && self.store.timeline_len() > 0;

                div()
                    .relative()
                    .flex_1()
                    .w_full()
                    .min_h(px(0.))
                    .overflow_hidden()
                    .child(timeline)
                    .when(detached, |d| {
                        d.child(
                            div()
                                .id("as-jump-latest")
                                .absolute()
                                .bottom(px(10.))
                                .right(px(14.))
                                .px(px(10.))
                                .py(px(5.))
                                .rounded(px(12.))
                                .bg(accent)
                                .text_color(bg)
                                .cursor_pointer()
                                .text_size(px(11.5))
                                .font_weight(FontWeight::MEDIUM)
                                .on_click(cx.listener(|this, _, _, cx| this.jump_to_latest(cx)))
                                .child("↓ Jump to latest"),
                        )
                    })
                    .into_any_element()
            }
            SessionTab::Plan => self.render_plan_tab().into_any_element(),
            SessionTab::Files => self.render_files_tab(cx).into_any_element(),
        };

        div()
            .id(ElementId::Name(format!("astrolabe-session-{}", self.store.session_id).into()))
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .flex_col()
            .bg(bg)
            .text_color(fg)
            .overflow_hidden()
            .child(self.render_header(cx))
            .child(body)
            .child(self.render_composer(cx))
    }
}

/// Agent text drawn as a single-line label: hidden and bidi characters shown as escapes,
/// as on the approval card, so a label cannot read differently from what it names.
fn vis(text: &str) -> String {
    crate::fork::astrolabe_card::visible(text, false)
}

/// Drops the approval card's hidden characters (bidi controls, zero-width, tag characters,
/// fillers) from agent Markdown before it is parsed, keeping newlines and tabs, so rendered
/// text cannot hide or reorder what the agent wrote.
fn strip_invisible(text: &str) -> String {
    text.chars()
        .filter(|&c| c == '\n' || c == '\t' || !crate::fork::astrolabe_card::hidden(c))
        .collect()
}

/// A link in agent Markdown opens only as an http(s) URL with a host, the app's rule for
/// every route out (`herdr-shell` `capability::is_openable_url`). Anything else is ignored.
fn open_link(url: &SharedString, event: &gpui::ClickEvent, _: &mut Window, cx: &mut App) {
    let pressed = match event {
        gpui::ClickEvent::Mouse(click) => matches!(click.up.button, gpui::MouseButton::Left | gpui::MouseButton::Middle),
        gpui::ClickEvent::Keyboard(_) => true,
        gpui::ClickEvent::Touch(click) => !click.long_press,
    };
    if pressed && is_openable_link(url) {
        cx.open_url(url);
    }
}

fn is_openable_link(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    let rest = lower.strip_prefix("https://").or_else(|| lower.strip_prefix("http://"));
    rest.is_some_and(|r| r.chars().next().is_some_and(|c| c.is_ascii_alphanumeric() || c == '['))
}

/// Applies a coalesced batch of `ClientEvent`s in strict arrival order by
/// flushing buffered frames before any connection-state transition.
/// Returns `(saw_reseed, clear_pending_permission_mode)`.
fn apply_ordered_client_events(store: &mut ThreadStore, batch: Vec<ClientEvent>) -> (bool, bool) {
    let mut frames = Vec::with_capacity(batch.len());
    let mut saw_reseed = false;
    let mut clear_pending_perm = false;
    for ev in batch {
        match ev {
            ClientEvent::Frame(f) => {
                match &f {
                    super::protocol::SessionSocketFrame::Reseed { reason, .. }
                        if reason != "event_log_disabled" =>
                    {
                        saw_reseed = true;
                    }
                    super::protocol::SessionSocketFrame::Error { op, .. }
                        if op == "set_permission_mode" =>
                    {
                        clear_pending_perm = true;
                    }
                    _ => {}
                }
                frames.push(f);
            }
            ClientEvent::Reconnecting { attempt, error } => {
                if !frames.is_empty() {
                    store.apply_frames(std::mem::take(&mut frames));
                }
                store.connection = ConnectionState::Reconnecting { attempt, error };
                clear_pending_perm = true;
            }
            ClientEvent::Error(e) => {
                if !frames.is_empty() {
                    store.apply_frames(std::mem::take(&mut frames));
                }
                store.connection = ConnectionState::Error(e);
                clear_pending_perm = true;
            }
        }
    }
    if !frames.is_empty() {
        store.apply_frames(frames);
    }
    (saw_reseed, clear_pending_perm)
}

#[cfg(test)]
mod link_tests {
    use super::{
        ClientEvent, ConnectionState, ThreadStore, apply_ordered_client_events, is_openable_link,
        strip_invisible,
    };
    use crate::fork::astrolabe_session::protocol::SessionSocketFrame;

    #[test]
    fn only_http_links_with_a_host_open() {
        assert!(is_openable_link("https://example.com/x"));
        assert!(is_openable_link("HTTP://example.com"));
        assert!(!is_openable_link("file:///etc/passwd"));
        assert!(!is_openable_link("javascript:alert(1)"));
        assert!(!is_openable_link("https:///nohost"));
        assert!(!is_openable_link("x-custom://do"));
    }

    #[test]
    fn markdown_loses_bidi_and_tag_characters() {
        assert_eq!(strip_invisible("a\u{202E}b\u{E0041}c\u{200B}d"), "abcd");
        assert_eq!(strip_invisible("line\n\tcode"), "line\n\tcode");
    }

    #[test]
    fn batch_preserves_connection_state_order() {
        let mut store = ThreadStore::new("s1");
        let (_, clear_perm) = apply_ordered_client_events(
            &mut store,
            vec![
                ClientEvent::Frame(SessionSocketFrame::Live { session_id: "s1".into(), seq: 1 }),
                ClientEvent::Reconnecting { attempt: 1, error: Some("closed".into()) },
            ],
        );
        assert!(clear_perm);
        assert!(matches!(store.connection, ConnectionState::Reconnecting { attempt: 1, .. }));

        let (_, _) = apply_ordered_client_events(
            &mut store,
            vec![
                ClientEvent::Reconnecting { attempt: 2, error: Some("retry".into()) },
                ClientEvent::Frame(SessionSocketFrame::Live { session_id: "s1".into(), seq: 2 }),
            ],
        );
        assert_eq!(store.connection, ConnectionState::Live);
    }

    #[test]
    fn code_block_highlighter_styles_rust_and_aliases() {
        use super::{CODE_BLOCK_HIGHLIGHTER, CodeBlock};

        let rust_block = CodeBlock::from_code("fn main() { let s = \"hi\"; }", Some("rust"));
        let runs = (CODE_BLOCK_HIGHLIGHTER)(&rust_block);
        assert!(runs.iter().any(|(_, style)| style.color.is_some()), "expected colored runs for rust: {runs:?}");

        let ts_block = CodeBlock::from_code("const x = \"hello\";", Some("ts"));
        let ts_runs = (CODE_BLOCK_HIGHLIGHTER)(&ts_block);
        assert!(ts_runs.iter().any(|(_, style)| style.color.is_some()), "expected colored runs for ts: {ts_runs:?}");

        let plain = CodeBlock::from_code("plain text", None::<&str>);
        assert!((CODE_BLOCK_HIGHLIGHTER)(&plain).is_empty());

        let unknown = CodeBlock::from_code("foo bar", Some("no-such-lang-xyz"));
        assert!((CODE_BLOCK_HIGHLIGHTER)(&unknown).is_empty());

        // Oversized blocks (> 64 KiB) bail out without stalling.
        let giant = CodeBlock::from_code("let x = 1;\n".repeat(7000), Some("rust"));
        assert!((CODE_BLOCK_HIGHLIGHTER)(&giant).is_empty());

        // Individual lines > 4096 bytes are skipped while later lines still highlight.
        let long_line = format!("let a = \"{}\";\nfn after() {{}}\n", "x".repeat(4200));
        let mixed = CodeBlock::from_code(long_line, Some("rust"));
        let mixed_runs = (CODE_BLOCK_HIGHLIGHTER)(&mixed);
        assert!(mixed_runs.iter().any(|(r, s)| r.start > 4200 && s.color.is_some()));
    }
}
