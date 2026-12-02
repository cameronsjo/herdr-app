//! FORK(astrolabe): the fork's additions to gpui-shell, reached only from
//! `FORK(` seams (herdr-app `CLAUDE.md` § Merge-friendly by construction).
//!
//! Source pinning: a host can name a host module, an entry file name and the
//! exact source that entry must be. Any application whose policy carries that
//! module then runs that source and nothing else: its entry is served from
//! memory, never read from disk, any other module it tries to load is refused,
//! and evaluated code is never reused from the code cache. So nothing written
//! to disk, before or after the load, changes what code holds the grant.

use std::cell::RefCell;
use std::path::Path;

struct Pin {
    module: &'static str,
    entry: &'static str,
    source: &'static str,
}

thread_local! {
    static PINS: RefCell<Vec<Pin>> = const { RefCell::new(Vec::new()) };
}

/// Pins the code of every application whose policy carries the host module
/// named `module`: its `entry` is `source`, and it may load no other module.
/// Pinning the same module again replaces the earlier pin.
pub fn pin_entry_source(module: &'static str, entry: &'static str, source: &'static str) {
    PINS.with_borrow_mut(|pins| {
        pins.retain(|pin| pin.module != module);
        pins.push(Pin { module, entry, source });
    });
}

/// Whether `module` is pinned on this thread.
pub fn is_pinned(module: &str) -> bool {
    PINS.with_borrow(|pins| pins.iter().any(|pin| pin.module == module))
}

/// The pin the innermost scope's policy falls under, as (entry, source).
fn current_pin() -> Option<(&'static str, &'static str)> {
    let policy = crate::scope::current_policy()?;
    let modules = policy.modules();
    PINS.with_borrow(|pins| pins.iter().find(|pin| modules.get(pin.module).is_ok()).map(|pin| (pin.entry, pin.source)))
}

/// Whether code loaded now must skip the code cache.
pub(crate) fn pinned_now() -> bool {
    current_pin().is_some()
}

/// Whether the innermost scope (the code calling a host function, during the
/// call) runs under a pinned policy.
pub fn current_policy_pinned() -> bool {
    current_pin().is_some()
}

/// The source to evaluate for `path` when the loading policy is pinned:
/// the pinned entry, or an error for any other module. None when not pinned.
pub(crate) fn pinned_read(path: &Path) -> Option<Result<String, String>> {
    let (entry, source) = current_pin()?;
    Some(if path.file_name().is_some_and(|name| name == entry) {
        Ok(source.to_owned())
    } else {
        Err(format!("{} cannot be loaded: this application runs only its shipped {entry}", path.display()))
    })
}
