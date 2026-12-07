//! FORK(astrolabe-session): Native GPUI rich session pane (`sessionView(id)`),
//! registered in `herdr-native` as a method-free component so mod JavaScript
//! never sees session text, prompts, or stream events and never sends an
//! approval (`astrolabe_card::tests::no_js_api_sends_an_approval`).

pub mod client;
pub mod diff;
pub mod markdown;
pub mod protocol;
pub mod store;
pub mod view;

use std::{cell::RefCell, collections::HashMap, sync::Arc};

use gpui::{AnyElement, Entity, WindowId, div, prelude::*, px};
use herdr_shell::{
    ArgumentDescriptor, ArgumentSchema, ComponentArgument, ComponentDescriptor,
    ComponentMaterializer, ComponentPayload, ComponentRegistry, ConstructorDescriptor,
    MaterializeRequest, RegistryError,
};

use self::view::SessionView;

/// The constructor a mod imports from `herdr-native`.
pub const CONSTRUCTOR: &str = "sessionView";

/// The registered component's name.
pub const COMPONENT: &str = "AstrolabeSession";

thread_local! {
    /// Retained `Entity<SessionView>` instances keyed by `(WindowId, session_id)`
    /// so mod re-renders reuse the live GPUI view, scroll position, Markdown
    /// chunk cache, and Unix socket connection without recreating them.
    static VIEWS: RefCell<HashMap<(WindowId, String), Entity<SessionView>>> = RefCell::default();
}

/// Registers method-free `sessionView(id)` in `herdr-native`'s catalog (`src/browser/element.rs`).
pub fn register(registry: &mut ComponentRegistry) -> Result<(), RegistryError> {
    registry.register(
        ComponentDescriptor::new(COMPONENT, Arc::new(Materializer))
            .with_constructors(vec![ConstructorDescriptor::new(
                CONSTRUCTOR,
                vec![ArgumentDescriptor::new("id", ArgumentSchema::String)],
                payload,
            )])
            .with_methods(Vec::new())
            .with_documentation(
                "A native Astrolabe session pane, drawn by Herdr: `sessionView(id)` with the relay's session id. \
                 Streams events directly from `session.sock` in Rust; no session text or stream events pass through mod JavaScript, \
                 and waiting approvals embed the native `approvalCard`.",
            ),
    )?;
    Ok(())
}

/// The relay's session id rule: 1-64 ASCII letters, digits, `-` or `_`. Checked before an id
/// reaches the socket client, so a bad id fails once here instead of reconnecting forever.
pub fn is_valid_session_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

struct Named {
    id: String,
}

fn payload(args: &[ComponentArgument]) -> Result<ComponentPayload, String> {
    match args {
        // An empty id draws the "no session selected" placeholder.
        [ComponentArgument::String(id)] if id.is_empty() || is_valid_session_id(id) => {
            Ok(ComponentPayload::new(Named { id: id.clone() }))
        }
        _ => Err("sessionView(id): id is an Astrolabe session id, 1-64 letters, digits, '-' or '_'".into()),
    }
}

struct Materializer;

impl ComponentMaterializer for Materializer {
    fn materialize(&self, mut request: MaterializeRequest<'_>) -> anyhow::Result<AnyElement> {
        let id = request
            .payload()
            .downcast_ref::<Named>()
            .map(|n| n.id.clone())
            .ok_or_else(|| anyhow::anyhow!("sessionView: no session id"))?;
        let _ = request.take_style();
        let _ = request.take_children()?;

        if id.trim().is_empty() {
            return Ok(div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.))
                .text_color(crate::settings::color("dim"))
                .child("No Astrolabe session selected.")
                .into_any_element());
        }

        request.with_window_app(|window, cx| {
            let key = (window.window_handle().window_id(), id.clone());
            let view = VIEWS.with_borrow_mut(|map| {
                if let Some(existing) = map.get(&key) {
                    return existing.clone();
                }
                let created = cx.new(|cx| SessionView::new(id, window, cx));
                map.insert(key, created.clone());
                created
            });
            Ok(view.into_any_element())
        })
    }
}
