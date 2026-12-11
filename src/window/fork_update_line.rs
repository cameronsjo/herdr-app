//! FORK(update-line): after an app update, a layout can say "Updated to X" as a
//! quiet line in its sidebar instead of the frame's floating pill. The layout
//! option `update_line` (a switch, off when missing) turns the pill's
//! "Updated to" state off; the restart pill for a waiting update stays. The
//! window publishes the version just updated to as the shared value
//! [`SHARED_KEY`] (`{"version": "..."}`, or null), which the sidebar mod draws
//! and clears when its "What's new" is clicked. `src/window.rs` carries three
//! seams: the `mod` line, the publish and the pill's check.

use super::*;

/// The layout option's key.
const OPTION: &str = "update_line";

/// The shared value the sidebar reads.
pub(super) const SHARED_KEY: &str = "fork.updated";

/// The shared value for a window that did (`Some(version)`) or did not update
/// this launch.
pub(super) fn updated_value(version: Option<&str>) -> Value {
    version.map_or(Value::Null, |v| json!({ "version": v }))
}

/// Set once the first window of this launch has published.
static PUBLISHED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Publishes whether this launch followed an app update, once a launch: a later
/// window must not bring back a line the person already cleared. A stale value
/// from an earlier launch is cleared, since shared values outlive the app.
pub(super) fn publish(updated: bool) {
    if !PUBLISHED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        mods::set_shared(SHARED_KEY.to_owned(), updated_value(updated.then_some(env!("CARGO_PKG_VERSION"))));
    }
}

/// Whether the pill may say "Updated to": not while the layout draws the line,
/// nor once the line's What's new cleared it (so a layout switch can't bring the
/// pill back for an update already seen).
pub(super) fn pill_says_updated(line_in_layout: bool, shared_value: Option<&Value>) -> bool {
    !line_in_layout && shared_value.is_some_and(|v| !v.is_null())
}

impl AppWindow {
    /// The pill's "Updated to" state, given upstream's own `success`: off when the
    /// layout draws the line, or once the line was cleared.
    pub(super) fn update_pill_success(&self, success: bool) -> bool {
        success && pill_says_updated(self.update_line_in_layout(), mods::shared(SHARED_KEY).as_ref())
    }

    /// Whether the layout draws "Updated to" itself.
    fn update_line_in_layout(&self) -> bool {
        let options = self.chrome.resolve_options(self.person.layouts.get(&self.layout_name).unwrap_or(&Value::Null));
        options.get(OPTION).and_then(Value::as_bool) == Some(true)
    }
}

#[cfg(test)]
mod tests {
    use super::{pill_says_updated, updated_value};
    use serde_json::{Value, json};

    #[test]
    fn the_shared_value_names_the_version_or_is_null() {
        assert_eq!(updated_value(Some("0.1.21")), serde_json::json!({ "version": "0.1.21" }));
        assert!(updated_value(None).is_null());
    }

    #[test]
    fn the_pill_says_updated_only_without_the_line_and_until_cleared() {
        let set = json!({ "version": "0.1.21" });
        assert!(pill_says_updated(false, Some(&set)));
        assert!(!pill_says_updated(true, Some(&set)), "the layout's sidebar says it");
        assert!(!pill_says_updated(false, Some(&Value::Null)), "cleared by What's new");
        assert!(!pill_says_updated(false, None));
    }
}
