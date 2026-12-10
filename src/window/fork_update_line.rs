//! FORK(update-line): after an app update, a layout can say "Updated to X" as a
//! quiet line in its sidebar instead of the frame's floating pill. The layout
//! option `update_line` (a switch, off when missing) turns the pill's
//! "Updated to" state off; the restart pill for a waiting update stays. The
//! window publishes the version just updated to as the shared value
//! [`SHARED_KEY`] (`{"version": "..."}`, or null), which the sidebar mod draws
//! and clears when its "What's new" is clicked. `src/window.rs` carries two
//! call sites.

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

/// Publishes whether this launch followed an app update. A stale value from an
/// earlier launch is cleared, since shared values outlive the app.
pub(super) fn publish(updated: bool) {
    mods::set_shared(SHARED_KEY.to_owned(), updated_value(updated.then_some(env!("CARGO_PKG_VERSION"))));
}

impl AppWindow {
    /// Whether the layout draws "Updated to" itself, so the frame's pill skips it.
    pub(super) fn update_line_in_layout(&self) -> bool {
        let options = self.chrome.resolve_options(self.person.layouts.get(&self.layout_name).unwrap_or(&Value::Null));
        options.get(OPTION).and_then(Value::as_bool) == Some(true)
    }
}

#[cfg(test)]
mod tests {
    use super::updated_value;

    #[test]
    fn the_shared_value_names_the_version_or_is_null() {
        assert_eq!(updated_value(Some("0.1.21")), serde_json::json!({ "version": "0.1.21" }));
        assert!(updated_value(None).is_null());
    }
}
