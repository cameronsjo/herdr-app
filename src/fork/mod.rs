//! FORK: features the fork adds that aren't the browser pane. Each lives in
//! its own module here and reaches upstream code through `FORK(<feature>)`
//! seams only (`CLAUDE.md` § Merge-friendly by construction).

pub mod a11y;
pub mod approval;
pub mod arrange;
pub mod astrolabe;
#[cfg(unix)]
pub mod astrolabe_autostart;
pub mod astrolabe_card;
pub mod astrolabe_context;
pub mod astrolabe_modal;
pub mod astrolabe_requester;
pub mod astrolabe_session;
pub mod hardware;
pub mod harness_alerts;
pub mod attention;
pub mod bold;
pub mod keys_fill;
pub mod proxy;
// The pane that reads it is the next PR; drop this allow then.
#[cfg_attr(not(test), allow(dead_code))]
pub mod session_timeline;
pub mod spaces;
pub mod untrusted;
