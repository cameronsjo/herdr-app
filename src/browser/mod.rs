//! Browser panes: a web page in a block (`{ "mod": "browser-prototype", "props": { "browser": "b1", "url": … } }`),
//! as a pane in a tab or a block in the shown layout.
//!
//! macOS builds with an engine feature show each page in a `gpui::NativeView`:
//! GPUI places it where its block paints it and composites it beneath its own
//! drawing, so menus, dialogs and toasts draw over a live page (native.rs,
//! view.rs). The engine is one module behind `engine`:
//! - `browser`: CEF in windowed mode (runtime.rs), Chromium shipped in the bundle.
//! - `browser-webkit`: the system's WKWebView (webkit/), nothing shipped.
//!
//! Both turn on `browser-pane`, the engine-neutral rest: registry, key
//! routing, consent, the agents' token proxy and allowlist.
//! Every other build has the same API with no browser behind it: blocks show
//! a placeholder and the commands say what's missing (off.rs). The window
//! only talks to `Browsers`.
//!
//! What the shared code calls on `engine` (both engines have each):
//! `set_events`, `start`, `open`, `close`, `navigate`, `history`, `reload`,
//! `devtools`, `zoom`, `set_zoom`, `set_viewport`, `page_view`, `fit`,
//! `set_focus`, `pressed`, `agent_event`, `clicked_herdr`, `wake`,
//! `send_devtools` (an allowed CDP message from proxy.rs) and `agent_gone`.
//! Page events and answers go back through `proxy::from_page`.

#[cfg(all(target_os = "macos", feature = "browser", feature = "browser-webkit"))]
compile_error!("pick one browser engine: the `browser` feature (CEF) or `browser-webkit` (WKWebView), not both");
#[cfg(all(target_os = "macos", feature = "browser-pane", not(any(feature = "browser", feature = "browser-webkit"))))]
compile_error!("browser-pane (or dev-agent-access) needs an engine: add the `browser` feature (CEF) or `browser-webkit` (WKWebView)");

/// The control socket is this user's only (every build: `control.rs`).
pub mod socket;
/// Browser blocks: mod blocks the fork reads as browsers (every build).
pub mod block;
/// The page's whole address, painted by the window in its header (every build).
pub mod address;
/// `nativeView`: the mod element a browser block's page, and its header's
/// painted address, sit in (every build).
pub mod element;
/// Fork browser preferences from `settings.json`'s `"browser"` section.
pub mod prefs;
#[cfg(any(test, all(target_os = "macos", feature = "browser-webkit")))]
pub mod privacy;
#[cfg(any(test, all(target_os = "macos", feature = "browser-pane")))]
pub mod agent;
#[cfg(any(test, all(target_os = "macos", feature = "browser-pane")))]
pub mod emulate;
#[cfg(any(test, all(target_os = "macos", feature = "browser-pane")))]
pub mod keys;
#[cfg(any(test, all(target_os = "macos", feature = "browser-pane")))]
pub mod registry;
#[cfg(any(test, all(target_os = "macos", feature = "browser-webkit")))]
pub mod translate;

#[cfg(all(target_os = "macos", feature = "browser-pane"))]
mod confirm;
#[cfg(all(target_os = "macos", feature = "browser-pane"))]
mod native;
#[cfg(all(target_os = "macos", feature = "browser-pane"))]
mod proxy;
#[cfg(all(target_os = "macos", feature = "browser"))]
mod runtime;
#[cfg(all(target_os = "macos", feature = "browser"))]
use runtime as engine;
#[cfg(all(target_os = "macos", feature = "browser-webkit", not(feature = "browser")))]
mod webkit;
#[cfg(all(target_os = "macos", feature = "browser-webkit", not(feature = "browser")))]
use webkit as engine;
#[cfg(all(target_os = "macos", feature = "browser-pane"))]
mod view;
#[cfg(all(target_os = "macos", feature = "browser-pane"))]
pub use native::{Browsers, Event, page};

#[cfg(not(all(target_os = "macos", feature = "browser-pane")))]
mod off;
#[cfg(not(all(target_os = "macos", feature = "browser-pane")))]
pub use off::{Browsers, Event, page};

/// Shows `ask` as an app-modal macOS alert and waits for the person's
/// answer (`confirm::ask`). Call it from a foreground task, never while
/// the window or app is borrowed: AppKit runs a modal loop inside it.
#[cfg(all(target_os = "macos", feature = "browser-pane"))]
pub fn confirm(ask: &Ask) -> Reply {
    confirm::ask(ask)
}

/// No browser here, so no dialog: nothing turns access on.
#[cfg(not(all(target_os = "macos", feature = "browser-pane")))]
pub fn confirm(_: &Ask) -> Reply {
    Reply { answer: Answer::Closed, after: std::time::Duration::ZERO, app_active: false }
}

/// What the window does after a browser reported something.
#[derive(Debug, Default)]
pub struct Update {
    pub browser: String,
    /// The page moved here: the block's saved url follows.
    pub url: Option<String>,
    /// The page took the keyboard (the person clicked it): its pane is the focused one now.
    pub focused: bool,
    /// The page asked to close (`window.close()`): its pane goes.
    pub close: bool,
    /// The person pressed the mouse on Herdr, outside every page.
    pub clicked_herdr: bool,
}

/// The theme colors a browser block's placeholder uses.
#[derive(Clone, Copy)]
pub struct Look {
    pub surface: gpui::Hsla,
    pub text: gpui::Hsla,
    pub dim: gpui::Hsla,
}

/// Which page has the keyboard: none while a dialog or popup is open (it
/// takes typing) or while a Herdr control the person pressed has GPUI focus
/// (a layout mod's input, a floating terminal) or a mod block holds the
/// keyboard (`pane.go` onto a focusable mod); else the layout block's page
/// the person clicked into, while it shows; else the focused pane's page,
/// while its tab shows. An overlay drawn over part of a page (a toast, a
/// float) doesn't take it: the page stays live under GPUI's drawing.
/// `None`: Herdr (GPUI) has it.
pub fn keyboard_page<'a>(dialog: bool, control: bool, layout_page: Option<&'a str>, pane_page: Option<&'a str>) -> Option<&'a str> {
    if dialog || control {
        return None;
    }
    layout_page.or(pane_page)
}

#[cfg(any(test, all(target_os = "macos", feature = "browser-pane")))]
/// Who has the keyboard in Herdr's window, by GPUI's focus: a page's
/// native view (GPUI makes AppKit's first responder follow it), or Herdr.
#[derive(Clone, Debug, PartialEq)]
pub enum Responder {
    /// Anything of Herdr's, or nothing: GPUI's own view then has AppKit's
    /// first responder, and Herdr's keys, terminals and inputs get typing.
    Herdr,
    Page(String),
}

#[cfg(any(test, all(target_os = "macos", feature = "browser-pane")))]
impl std::fmt::Display for Responder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Responder::Herdr => f.write_str("Herdr"),
            Responder::Page(id) => f.write_str(&log_safe(id)),
        }
    }
}

#[cfg(any(test, all(target_os = "macos", feature = "browser-pane")))]
/// What to do so the page `wanted` (None: Herdr) has the keyboard, given
/// who really has it. `TakeBack`: GPUI's focus is on a page, and Herdr puts
/// it back on its own (the window's `restore_focus`).
#[derive(Debug, PartialEq)]
pub enum Hand<'a> {
    Keep,
    Give(&'a str),
    TakeBack,
}

#[cfg(any(test, all(target_os = "macos", feature = "browser-pane")))]
pub fn hand<'a>(wanted: Option<&'a str>, actual: &Responder) -> Hand<'a> {
    match (wanted, actual) {
        (Some(w), Responder::Page(a)) if a == w => Hand::Keep,
        (Some(w), _) => Hand::Give(w),
        (None, Responder::Herdr) => Hand::Keep,
        (None, Responder::Page(_)) => Hand::TakeBack,
    }
}

#[cfg(any(test, all(target_os = "macos", feature = "browser-pane")))]
/// Whether a page may take focus when CEF asks (on creation, on a load, on
/// a click): only the page the window gave the keyboard (`wanted`; None
/// before the window first decided), or one the person just pressed.
#[cfg_attr(not(feature = "browser"), allow(dead_code))] // CEF only
pub fn may_focus(page: &str, wanted: Option<Option<&str>>, pressed: bool) -> bool {
    pressed || wanted.is_none_or(|w| w == Some(page))
}


// ---- agent access: what the window needs in every build (rules: agent.rs)

/// Where a change to agent access came from (and the audit log's `by=`).
#[cfg_attr(not(all(target_os = "macos", feature = "browser-pane")), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The person answered Allow in the native macOS dialog that the pane
    /// header's "Allow agent" opens.
    NativeConfirm,
    /// Automatic agent access on opening an agent-profile browser when
    /// `settings.json` sets `browser.agent_access` to `"auto"` (fork default).
    AutoOpen,
    /// Herdr's own pane header / strip buttons.
    PaneControl,
    /// `herdr-app do` over the control socket: agents can reach it.
    Socket,
    /// A mod's `run()` (and keys.json bindings, the native key monitor): agents write mods and keys.
    Mod,
    /// The dev-only switch (debug builds with the `dev-agent-access` feature,
    /// `HERDR_DEV_AGENT_ACCESS=1` at launch).
    DevSwitch,
    Close,
    Quit,
}

#[cfg_attr(not(all(target_os = "macos", feature = "browser-pane")), allow(dead_code))]
impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Source::NativeConfirm => "native confirm",
            Source::AutoOpen => "auto (agent profile)",
            Source::PaneControl => "pane control",
            Source::Socket => "socket",
            Source::Mod => "mod or key",
            #[cfg(all(debug_assertions, feature = "dev-agent-access"))]
            Source::DevSwitch => "socket (dev switch, dev-agent-access build)",
            // Never set in builds without the dev feature.
            #[cfg(not(all(debug_assertions, feature = "dev-agent-access")))]
            Source::DevSwitch => "socket",
            Source::Close => "close",
            Source::Quit => "quit",
        }
    }
}

/// The audit log line for an agent access change. A browser id can be
/// agent text (a layout block's `browser`), so it is escaped (`log_safe`):
/// an id can't add a line of its own.
#[cfg_attr(not(all(target_os = "macos", feature = "browser-pane")), allow(dead_code))]
pub fn access_line(on: bool, browser: &str, by: Source) -> String {
    format!("browser: agent access {} browser={} by={}", if on { "on" } else { "off" }, log_safe(browser), by.label())
}

/// The access button in an agent browser's header: its label and what a
/// click asks for, both from the state it was painted with. The click acts
/// on what the person saw: a "Stop agent" still on screen after a change it
/// never showed (the socket turned access off) means off. Toggling the live
/// state instead would turn access back on. "Allow agent…" only opens the
/// native dialog (`Browsers::ask`); access turns on only from its answer.
#[cfg(test)]
pub fn access_button(shown_on: bool) -> (&'static str, bool) {
    access_button_for(shown_on, prefs::AgentAccessMode::Confirm)
}

/// Like [`access_button`], omitting the dialog ellipsis when `mode` enables on one click.
pub fn access_button_for(shown_on: bool, mode: prefs::AgentAccessMode) -> (&'static str, bool) {
    if shown_on {
        ("Stop agent", false)
    } else if mode == prefs::AgentAccessMode::Confirm {
        ("Allow agent…", true)
    } else {
        ("Allow agent", true)
    }
}

#[cfg(any(test, all(target_os = "macos", feature = "browser-pane")))]
/// How long the native dialog's Allow stays disabled after it shows, and
/// the least time between showing and an Allow that counts: a double click
/// whose first click opened the dialog can't land its second on Allow.
/// Chromium waits the same 500 ms before its permission prompts take a click
/// (`InputEventActivationProtector`).
pub const ALLOW_AFTER: std::time::Duration = std::time::Duration::from_millis(500);

/// A native "Let agents drive this browser?" dialog about to show
/// (`Browsers::ask`), and what it names.
#[cfg_attr(not(all(target_os = "macos", feature = "browser-pane")), allow(dead_code))]
#[derive(Clone, Debug)]
pub struct Ask {
    pub browser: String,
    /// `scheme://host[:port]` of the page when the dialog opened.
    pub site: String,
    pub title: String,
    pub body: String,
}

/// Which button closed the dialog.
#[cfg_attr(not(all(target_os = "macos", feature = "browser-pane")), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// "Allow" (no key equivalent).
    Allow,
    /// "Cancel": the default button, so Return and Esc too.
    Cancel,
    /// Anything else: the dialog went away without a button.
    Closed,
}

/// What came back from the dialog.
#[cfg_attr(not(all(target_os = "macos", feature = "browser-pane")), allow(dead_code))]
#[derive(Clone, Copy, Debug)]
pub struct Reply {
    pub answer: Answer,
    /// How long it was up.
    pub after: std::time::Duration,
    /// Herdr was the active app when it was answered.
    pub app_active: bool,
}

#[cfg(all(debug_assertions, feature = "dev-agent-access"))]
static DEV_SWITCH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// What every agent header and the window's agent strip say while the dev
/// switch is on: the person's click is no longer the only way in. Builds
/// without the dev feature carry no such text.
pub fn dev_switch_note() -> Option<&'static str> {
    #[cfg(all(debug_assertions, feature = "dev-agent-access"))]
    if dev_switch() {
        return Some("DEV SWITCH: the control socket can turn agent access on");
    }
    None
}

/// Debug builds with the `dev-agent-access` feature only:
/// `HERDR_DEV_AGENT_ACCESS=1` in the app's own environment at launch lets
/// the control socket turn agent access on, so an agent can test the path
/// end to end without a person's click. That drops the consent property, so
/// the dev bundle people run (`just browser-dev`) is built without it. Read
/// once at startup and removed from the environment, so terminals never
/// inherit it. Other builds compile none of this: the variable means nothing.
#[cfg_attr(not(all(target_os = "macos", feature = "browser-pane")), allow(dead_code))]
pub fn read_dev_switch() {
    #[cfg(all(debug_assertions, feature = "dev-agent-access"))]
    {
        const NAME: &str = "HERDR_DEV_AGENT_ACCESS";
        let on = std::env::var(NAME).is_ok_and(|v| v == "1");
        // SAFETY: called first thing in main, before any other thread exists.
        unsafe { std::env::remove_var(NAME) };
        DEV_SWITCH.store(on, std::sync::atomic::Ordering::SeqCst);
    }
}

pub fn dev_switch() -> bool {
    #[cfg(all(debug_assertions, feature = "dev-agent-access"))]
    return DEV_SWITCH.load(std::sync::atomic::Ordering::SeqCst);
    #[cfg(not(all(debug_assertions, feature = "dev-agent-access")))]
    false
}

/// The url as scheme and host only (`scheme://host[:port]`), wherever a url
/// leaves the browser module: mods' `browsers()` and `panes()`,
/// `herdr-app ls` and `status`, and logs, agent access on or off. No path,
/// query, fragment or userinfo: OAuth codes, magic links, signed download
/// paths and passwords stay out of reach (CAM-2398). A url with no
/// authority goes out as its scheme (`mailto:`, `data:`), `about:blank` as
/// itself, and text with no valid scheme as nothing. The tab document keeps
/// the whole url (restore needs it; CAM-2530 tracks that copy).
pub fn public_url(url: &str) -> String {
    if url == "about:blank" {
        return url.to_owned();
    }
    match (url_authority(url), url_scheme(url)) {
        (Some((scheme, host)), _) => format!("{scheme}://{host}"),
        (None, Some((scheme, _))) => format!("{scheme}:"),
        (None, None) => String::new(),
    }
}

/// A url's scheme and host (`host[:port]`), as written: a valid scheme
/// followed by `//`, the authority ending at the first `/`, `\`, `?` or `#`,
/// userinfo up to its last `@` dropped. None when the url has no valid
/// scheme or no authority. The one authority parse for `public_url`, the
/// popup same-origin check, the consent dialog's site and CDP's
/// `securityOrigin`. Reading `\` as a delimiter is right for the special
/// schemes (http, https and the like) only; the frame and page urls the
/// popup check compares come canonicalized from the engine, which has
/// already rewritten `\` to `/` there.
pub fn url_authority(url: &str) -> Option<(&str, &str)> {
    let (scheme, rest) = url_scheme(url)?;
    rest.strip_prefix("//").map(|after| (scheme, url_host(after)))
}

/// `url_authority` of a url's origin: a `blob:` url's origin is its inner
/// url's (`blob:https://a.test/x` → `https`, `a.test`), as Chromium reads it.
/// Only a lowercase `blob:` prefix, and only one, is unwrapped. A `blob:`
/// inside a `blob:` (any case) has no authority: Chromium gives such a url
/// an opaque origin, so `blob:blob://a.test/1` and `blob:blob://a.test/2`
/// never compare equal.
#[cfg_attr(not(all(target_os = "macos", feature = "browser-pane")), allow(dead_code))]
pub fn origin_authority(url: &str) -> Option<(&str, &str)> {
    match url.strip_prefix("blob:") {
        Some(inner) if inner.get(..5).is_some_and(|s| s.eq_ignore_ascii_case("blob:")) => None,
        Some(inner) => url_authority(inner),
        None => url_authority(url),
    }
}

/// A url's scheme (`^[A-Za-z][A-Za-z0-9+.-]*`, before the first `:`) and
/// what follows the `:`; None when the text before the first `:` is no scheme.
fn url_scheme(url: &str) -> Option<(&str, &str)> {
    let (scheme, rest) = url.split_once(':')?;
    let mut chars = scheme.chars();
    let valid = chars.next().is_some_and(|c| c.is_ascii_alphabetic()) && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'));
    valid.then_some((scheme, rest))
}

/// The host (and port) of what follows a url's `//`: the authority ends at
/// the first `/`, `\` (Chromium reads it as `/`), `?` or `#`; userinfo up to
/// its last `@` goes.
fn url_host(after_slashes: &str) -> &str {
    let authority = after_slashes.split(['/', '\\', '?', '#']).next().unwrap_or_default();
    authority.rsplit_once('@').map_or(authority, |(_, host)| host)
}

/// A url's path as it is: after the authority, before `?` or `#`. Empty for
/// a url with no authority.
fn url_path(url: &str) -> &str {
    let Some(after) = url_scheme(url).and_then(|(_, rest)| rest.strip_prefix("//")) else { return "" };
    let tail = &after[after.find(['/', '\\', '?', '#']).unwrap_or(after.len())..];
    tail.split(['?', '#']).next().unwrap_or_default()
}

/// Whether `text` is a hostname by the strict rule the browser bar also
/// uses: `localhost`, an IPv4 address, or labels of ASCII letters, digits
/// and `-` (1-63 each, none starting or ending with `-`, 253 in all) whose
/// last is letters only, at least 2.
fn strict_host(text: &str) -> bool {
    let host = text.to_ascii_lowercase();
    if host == "localhost" || host.parse::<std::net::Ipv4Addr>().is_ok() {
        return true;
    }
    let labels: Vec<&str> = host.split('.').collect();
    host.len() <= 253
        && labels.len() >= 2
        && labels.iter().all(|l| (1..=63).contains(&l.len()) && !l.starts_with('-') && !l.ends_with('-') && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        && labels.last().is_some_and(|l| l.len() >= 2 && l.chars().all(|c| c.is_ascii_alphabetic()))
}

/// [`strict_host`], or the same shape in Unicode (Chromium shows an IDN
/// host as `bücher.localhost`): for reading a title, never for opening.
fn title_host(text: &str) -> bool {
    let labels: Vec<&str> = text.split('.').collect();
    strict_host(text)
        || (labels.len() >= 2
            && labels.iter().all(|l| !l.is_empty() && !l.starts_with('-') && !l.ends_with('-') && l.chars().all(|c| c.is_alphanumeric() || c == '-'))
            && labels.last().is_some_and(|l| l.chars().count() >= 2 && l.chars().all(char::is_alphabetic)))
}

/// A page's title wherever its url goes out as `public_url`. Chromium titles
/// a page that has none with its url ("127.0.0.1:8765/cb?code=…", no scheme
/// or userinfo, maybe unescaped, the host maybe in Unicode), so a title
/// that starts with the page's host, ends its head with the page's path
/// (as is or unescaped), or reads as a url (a host with a `.` or `:`, then
/// `/`, then `?` or `#`, and no space before those) goes out as its host,
/// as the url does. So does a title whose first word is a hostname (ASCII
/// or Unicode) and a `/`, whatever the page's url (an untitled page's
/// title can trail its url after a redirect to another host; see also
/// [`public_title_after`]).
/// Then, whatever the title looks like, the url's query, fragment,
/// userinfo, and its path, path segments and query values of
/// [`TITLE_PIECE`] or more characters come out of it, matched as they are
/// and unescaped: the shape tests miss a Unicode host with a space in the
/// path, and a page may write a piece of its url into its own title.
/// Other titles pass.
#[cfg_attr(not(all(target_os = "macos", feature = "browser-pane")), allow(dead_code))]
pub fn public_title(title: &str, url: &str) -> String {
    without_url_secrets(&url_title_cut(title, url), url)
}

/// [`public_title`] for a page that moved from `previous`: an engine can
/// report the old page's title with the new url (WebKit's url changes when
/// a navigation starts), so the old url's pieces come out too.
#[cfg_attr(not(all(target_os = "macos", feature = "browser-pane")), allow(dead_code))]
pub fn public_title_after(title: &str, url: &str, previous: &str) -> String {
    let title = if previous.is_empty() || previous == url { title.to_owned() } else { public_title(title, previous) };
    public_title(&title, url)
}

/// The least length of a url piece (its path, a path segment, a query
/// value) cut from any title: shorter ones (`/a`, `/en`, `docs`) are
/// ordinary words in ordinary titles.
const TITLE_PIECE: usize = 8;

fn url_title_cut(title: &str, url: &str) -> String {
    let query = url.split_once('?').map_or("", |(_, q)| q.split('#').next().unwrap_or_default());
    let host = public_url(url).split_once("://").map(|(_, h)| h.to_ascii_lowercase()).unwrap_or_default();
    let path = url_path(url);
    let shown = title.trim_start();
    let shown = shown.split_once("://").filter(|(scheme, _)| !scheme.contains([' ', '/'])).map_or(shown, |(_, rest)| rest);
    let shown = shown.split_once('@').filter(|(user, _)| !user.contains(['/', ' '])).map_or(shown, |(_, rest)| rest).to_ascii_lowercase();
    let hosts = [host.as_str(), host.strip_prefix("www.").unwrap_or_default()];
    let carries_query = !query.is_empty() && title.contains(query);
    let head = shown.split(['?', '#']).next().unwrap_or_default();
    let hostish = head.split_once('/').is_some_and(|(host, _)| host.contains(['.', ':']));
    let reads_as_url = head.len() < shown.len() && hostish && !head.contains(char::is_whitespace);
    // The page's path after a host-shaped head, as Chromium shows it (a
    // Unicode host, `%20` as a space): the url, whatever its host looks like.
    let has_path = path.len() > 1 && hostish && [path.to_ascii_lowercase(), unescape(path).to_lowercase()].iter().any(|p| head.ends_with(p.as_str()));
    let starts_with_host = hosts.iter().any(|h| !h.is_empty() && shown.starts_with(h));
    // Any url, not only this page's (a title left from a page on another
    // host): the title's first word is a hostname (and port), ASCII or
    // Unicode, followed by `/`, and either that word is the whole title or
    // a second `/`, a `?` or a `#` follows. `Node.js/Deno comparison` stays.
    let first_word = shown.split(char::is_whitespace).next().unwrap_or_default();
    let more_url = first_word == shown.trim_end() || shown.split_once('/').is_some_and(|(_, rest)| rest.contains(['/', '?', '#']));
    let any_url = more_url
        && first_word.split_once('/').is_some_and(|(authority, _)| {
            let host = authority.rsplit_once(':').filter(|(_, port)| !port.is_empty() && port.chars().all(|c| c.is_ascii_digit())).map_or(authority, |(h, _)| h);
            title_host(host)
        });
    if reads_as_url || has_path || starts_with_host || any_url {
        return title_authority(title);
    }
    if !carries_query {
        return title.to_owned();
    }
    let title = title.replace(query, "");
    let cut = title.split(['?', '#']).next().unwrap_or_default();
    match cut.split_once('@') {
        Some((user, rest)) if !user.contains(['/', ' ']) => rest.to_owned(),
        _ => cut.to_owned(),
    }
}

/// A url-shaped title as its authority: leading whitespace and a
/// `scheme://` kept, `userinfo@` dropped, cut at the first `/`, `\`, `?`,
/// `#` or whitespace (`127.0.0.1:18766/notitle.html?code=…` →
/// `127.0.0.1:18766`).
fn title_authority(title: &str) -> String {
    let shown = title.trim_start();
    let lead = &title[..title.len() - shown.len()];
    let (scheme, rest) = match shown.split_once("://") {
        Some((scheme, rest)) if !scheme.contains([' ', '/']) => (Some(scheme), rest),
        _ => (None, shown),
    };
    let authority = rest.split(|c: char| matches!(c, '/' | '\\' | '?' | '#') || c.is_whitespace()).next().unwrap_or_default();
    let host = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    match scheme {
        Some(scheme) => format!("{lead}{scheme}://{host}"),
        None => format!("{lead}{host}"),
    }
}

/// `title` with the url's query, fragment, `userinfo@` and password taken
/// out, and its path, path segments, query and fragment values and
/// hash-route segments of [`TITLE_PIECE`] or more characters, each matched as it is in the url,
/// unescaped (Chromium shows a url's `%20` as a space) and with `+` read as
/// a space, longest first, then any `?`,
/// `#`, `&` or `=` left dangling at its end. A title that carries none of
/// them passes as it is.
fn without_url_secrets(title: &str, url: &str) -> String {
    let (pre, fragment) = url.split_once('#').unwrap_or((url, ""));
    let query = pre.split_once('?').map_or("", |(_, q)| q);
    let authority = pre.split_once("://").map_or("", |(_, rest)| rest.split(['/', '\\', '?']).next().unwrap_or_default());
    let userinfo = authority.rsplit_once('@').map_or(String::new(), |(u, _)| format!("{u}@"));
    let password = userinfo.trim_end_matches('@').split_once(':').map_or("", |(_, p)| p);
    let path = url_path(url);
    let long = |s: &&str| s.chars().count() >= TITLE_PIECE;
    // Query values, and fragment ones (`#access_token=…`, an implicit grant).
    let values = query.split('&').chain(fragment.split('&')).map(|pair| pair.split_once('=').map_or(pair, |(_, value)| value));
    // A hash route's segments too (`#/reset/<token>`, a single-page app's link).
    let routes = fragment.split(['/', '\\', '?', '&', '=']);
    let pieces = std::iter::once(path).chain(path.split(['/', '\\'])).chain(values).chain(routes).filter(long);
    let mut secrets: Vec<&str> = [query, fragment, userinfo.as_str(), password].into_iter().chain(pieces).filter(|s| !s.is_empty()).collect();
    secrets.sort_by_key(|s| std::cmp::Reverse(s.len()));
    secrets.dedup();
    let mut out = title.to_owned();
    let mut found = false;
    for s in &secrets {
        if out.contains(s) {
            out = out.replace(s, "");
            found = true;
        }
    }
    // Unescaped, and with `+` read as a space (a form's query: `q=Bearer+KEY`).
    let mut unescaped: Vec<String> = secrets.iter().flat_map(|s| [unescape(s), unescape(&s.replace('+', " "))]).filter(|s| !s.is_empty()).collect();
    unescaped.sort_by_key(|s| std::cmp::Reverse(s.len()));
    unescaped.dedup();
    let plain = unescape(&out);
    if unescaped.iter().any(|s| plain.contains(s.as_str())) {
        out = plain;
        for s in &unescaped {
            out = out.replace(s.as_str(), "");
        }
        found = true;
    }
    if found { out.trim_end_matches(['?', '#', '&', '=']).to_owned() } else { out }
}

/// `%XX` escapes decoded (invalid UTF-8 as U+FFFD); `+` stays a `+`, as
/// in Chromium's display of a url.
fn unescape(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        match (bytes[i], bytes.get(i + 1).copied().and_then(hex), bytes.get(i + 2).copied().and_then(hex)) {
            (b'%', Some(h), Some(l)) => {
                out.push((h * 16 + l) as u8);
                i += 3;
            }
            (b, _, _) => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The one mod whose `run()` may run `browser.copy_url` (CAM-2531): the
/// shipped palette. A key runs it too; nothing else does.
pub const COPY_URL_MOD: &str = "frame-palette";

/// Whether a mod named `caller` may `run()` `command`. `browser.copy_url`
/// puts a page's whole url on the clipboard, which every mod can read, so a
/// mod runs it only if it is the shipped palette: an agent refused on the
/// control socket could otherwise write a mod that copies and reads the
/// address. An exact name, not the `frame-` prefix: `mods::scan` names a user
/// mod after its directory, so a user mod can take any other `frame-` name.
/// `frame-palette` itself is safe, because the frame directory is rewritten
/// from the shipped set at every start (`mods::write_workspace`) and a frame mod wins
/// a clash over its name (`mods::scan`).
pub fn mod_may_run(caller: &str, command: &str) -> Result<(), &'static str> {
    if command == "browser.copy_url" && caller != COPY_URL_MOD {
        return Err("browser.copy_url runs only from its key or the palette");
    }
    Ok(())
}

/// `browser.copy_url`: what to put on the clipboard, and the reply. `person`
/// is false on the control socket, which is refused (an agent running
/// `herdr-app do browser.copy_url` and then `pbpaste` is the accident this
/// stops). `focused` is the focused browser and `url` its page's whole url
/// from Herdr's own record. The scheme check is `url_authority`'s, not
/// `agent::allowed_url`: `agent` is not built without the browser feature,
/// and this runs in every build. The reply and every error name no part of the
/// url: an error reaches a mod as a toast's props, and the log.
pub fn copy_url(person: bool, focused: Option<String>, url: Option<String>) -> Result<(String, serde_json::Value), &'static str> {
    if !person {
        return Err("browser.copy_url is refused on the control socket: it runs only from its key or the palette");
    }
    let browser = focused.ok_or("no browser pane has the focus")?;
    let url = url.filter(|u| !u.is_empty()).ok_or("the focused browser has no page yet")?;
    let web = url == "about:blank"
        || url_authority(&url).is_some_and(|(scheme, host)| !host.is_empty() && (scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")));
    if !web || url.chars().any(char::is_control) {
        return Err("the focused page's address is not an http, https or about:blank url");
    }
    Ok((url, serde_json::json!({ "browser": browser, "copied": true })))
}

/// Text from outside Herdr (an agent's CDP method name, a url it asked for,
/// a key binding's action, a site the consent dialog names) as a log line or
/// the dialog may carry it: control characters, line and paragraph
/// separators, bidi controls and invisible format characters escaped
/// (`\n`, `\u{202e}`, `\u{200b}`), so it can't start a line of its own,
/// reorder one, or hide text in one; at most 200 characters.
#[cfg_attr(not(all(target_os = "macos", feature = "browser-pane")), allow(dead_code))]
pub fn log_safe(text: &str) -> String {
    let mut out = String::new();
    for (i, ch) in text.chars().enumerate() {
        if i == 200 {
            out.push('…');
            break;
        }
        if ch.is_control() || hidden(ch) {
            out.extend(ch.escape_default());
        } else {
            out.push(ch);
        }
    }
    out
}

/// A failed command's error as its warning line carries it: escaped like
/// [`log_safe`], but whole, since errors quote ids and urls an agent wrote.
pub fn log_escaped(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        if ch.is_control() || hidden(ch) {
            out.extend(ch.escape_default());
        } else {
            out.push(ch);
        }
    }
    out
}

/// Line and paragraph separators, bidi controls, and format characters
/// that draw nothing (soft hyphen, zero-width spaces and joiners, word
/// joiner and invisible operators, the byte order mark, the tag block).
fn hidden(ch: char) -> bool {
    matches!(ch,
        '\u{00ad}' | '\u{061c}' | '\u{115f}' | '\u{1160}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
        | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{feff}' | '\u{ffa0}' | '\u{fff9}'..='\u{fffb}' | '\u{1d173}'..='\u{1d17a}' | '\u{e0000}'..='\u{e007f}')
}

// Errors an agent sees (pinned in agent.rs's tests).

pub fn other_core(terminal: &str) -> String {
    format!("terminal {terminal} is on another Herdr core than this Herdr's: run agent-browser from a terminal in this Herdr")
}
pub fn unknown_core(terminal: &str) -> String {
    format!("Herdr could not tell which core terminal {terminal} is on (hc did not answer), so it isn't attached")
}
/// `browser.agent_browser_setup`: adds Herdr's provider to agent-browser's
/// user config (`~/.agent-browser/config.json`), so a terminal that started
/// before this Herdr (with none of Herdr's `AGENT_BROWSER_*`) can drive a
/// pane with `-p herdr`. It only declares the plugin: agent-browser outside
/// Herdr keeps its own default provider.
pub fn agent_browser_setup() -> Result<serde_json::Value, String> {
    #[cfg(all(target_os = "macos", feature = "browser-pane"))]
    {
        let home = std::env::var_os("HOME").ok_or("HOME is unset")?;
        let path = std::path::Path::new(&home).join(".agent-browser").join("config.json");
        let exe = std::env::current_exe().map_err(|e| format!("cannot find Herdr's own binary: {e}"))?;
        let socket = crate::mods::app_dir().join("herdr-app.sock");
        let existing = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
        };
        let text = agent::with_herdr_plugin(&existing, &exe.to_string_lossy(), &socket.to_string_lossy())
            .map_err(|e| format!("{}: {e}", path.display()))?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
        }
        std::fs::write(&path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
        tracing::info!("browser: added Herdr's agent-browser plugin to {}", path.display());
        Ok(serde_json::json!({ "config": path.to_string_lossy(), "use": "agent-browser -p herdr --session herdr-$HC_TERMINAL_ID <command>" }))
    }
    #[cfg(not(all(target_os = "macos", feature = "browser-pane")))]
    {
        Err("this Herdr build has no browser panes".into())
    }
}

/// Whether a caller's core (from the provider) is this app's core. A caller
/// whose core couldn't be read isn't attached: its terminal id could name a
/// terminal of this core that isn't it.
pub fn same_core(terminal: &str, caller: Option<&str>, own: Option<&str>) -> Result<(), String> {
    match (caller, own) {
        (Some(c), Some(o)) if c == o => Ok(()),
        (Some(_), Some(_)) => Err(other_core(terminal)),
        _ => Err(unknown_core(terminal)),
    }
}

/// `result.core.id` of a core's hello.
pub fn core_id(hello: &serde_json::Value) -> Option<String> {
    hello.pointer("/result/core/id").or_else(|| hello.pointer("/core/id")).and_then(serde_json::Value::as_str).filter(|s| !s.is_empty()).map(str::to_owned)
}

pub fn not_in_herdr() -> String {
    "this terminal is not in Herdr (HC_TERMINAL_ID is unset): agent-browser can only drive a Herdr browser pane from a Herdr terminal".into()
}
/// The error for a terminal this app doesn't know. The provider's
/// `agent::not_here` matches it to ask the next app, so it is built here
/// only (cameronsjo/herdr-app#6).
pub fn no_terminal(terminal: &str) -> String {
    format!("no terminal {terminal} in Herdr")
}
pub fn parked(terminal: &str) -> String {
    format!("terminal {terminal} has no pane in Herdr (parked): give it one with herdr-app do terminal.keep --terminal {terminal}")
}
pub fn remote(terminal: &str) -> String {
    format!("terminal {terminal} runs on another machine: browser panes are only for this machine's terminals")
}

/// Whether browser panes work in this build.
pub const AVAILABLE: bool = cfg!(all(target_os = "macos", feature = "browser-pane"));

#[cfg(test)]
mod tests {
    use super::{Hand, Responder, Source, access_line, copy_url, hand, keyboard_page, mod_may_run, log_escaped, log_safe, may_focus, public_title, public_title_after, public_url, url_title_cut};

    #[test]
    fn public_urls_go_out_as_scheme_and_host() {
        assert_eq!(public_url("https://user:pw@example.test/cb?code=SECRET#frag"), "https://example.test");
        assert_eq!(public_url("http://me@127.0.0.1:8765/x"), "http://127.0.0.1:8765");
        assert_eq!(public_url("http://127.0.0.1:8765/x.html"), "http://127.0.0.1:8765");
        assert_eq!(public_url("https://a.test/p@q?x=1"), "https://a.test");
        // As written: case is kept (the origin checks lowercase their own copy).
        assert_eq!(public_url("HTTPS://A.Test/x"), "HTTPS://A.Test");
        assert_eq!(public_url("about:blank"), "about:blank");
        // A token in the path (a magic link, a signed download) stays in.
        assert_eq!(public_url("https://a.test/login/MADEUPPATHTOKEN0001"), "https://a.test");
        assert_eq!(public_url("https://a.test/dl/MADEUPPATHTOKEN0001?sig=MADEUPSIG"), "https://a.test");
        // Chromium reads `\` as `/`; an `@` after it is in the path, not userinfo.
        assert_eq!(public_url(r"https://a.test\@b.test/x"), "https://a.test");
        assert_eq!(public_url("https://b.test#@a.test"), "https://b.test");
        assert_eq!(public_url("http://[::1]:8080/MADEUPPATHTOKEN0001"), "http://[::1]:8080");
        // No authority: the scheme alone, whatever follows (a later `://` too).
        assert_eq!(public_url("mailto:x@a.test"), "mailto:");
        assert_eq!(public_url("data:text/plain,MADEUPPATHTOKEN0001 x://y"), "data:");
        assert_eq!(public_url("blob:https://a.test/MADEUP"), "blob:");
        // No valid scheme: nothing.
        assert_eq!(public_url("1nvalid://a.test/MADEUPPATHTOKEN0001"), "");
        assert_eq!(public_url("a.test/MADEUPPATHTOKEN0001"), "");
        assert_eq!(public_url(""), "");
    }

    #[test]
    fn a_path_token_never_reaches_a_title() {
        // An untitled page: Chromium titles it with its url.
        assert_eq!(public_title("a.test/login/MADEUPPATHTOKEN0001", "https://a.test/login/MADEUPPATHTOKEN0001"), "a.test");
        // A page that writes its path, or one segment, into its own title.
        let dl = "https://a.test/dl/MADEUPPATHTOKEN0001";
        assert_eq!(public_title("Download /dl/MADEUPPATHTOKEN0001", dl), "Download ");
        assert_eq!(public_title("MADEUPPATHTOKEN0001 (800×600)", dl), " (800×600)");
        // A query value alone, without its name.
        assert_eq!(public_title("Code MADEUPQUERYVALUE01 sent", "https://a.test/cb?code=MADEUPQUERYVALUE01"), "Code  sent");
        // A stale title from before a redirect to another host: bare, with
        // its scheme, with a Unicode host, with a space in the path.
        assert_eq!(public_title("login.a.test/magic/MADEUPPATHTOKEN0001", "https://app.b.test/"), "login.a.test");
        assert_eq!(public_title("https://login.a.test/magic/MADEUPPATHTOKEN0001", "https://app.b.test/"), "https://login.a.test");
        assert_eq!(public_title("bücher.test/magic/MADEUPPATHTOKEN0001", "https://app.b.test/"), "bücher.test");
        assert_eq!(public_title("login.a.test/my magic/MADEUPPATHTOKEN0001", "https://app.b.test/"), "login.a.test");
        // The old page's own title with the new page's url (WebKit's url moves first).
        let dl = "https://a.test/dl/MADEUPPATHTOKEN0001";
        assert_eq!(public_title_after("Download MADEUPPATHTOKEN0001", "https://b.test/", dl), "Download ");
        assert_eq!(public_title_after("Rust docs", "https://b.test/", dl), "Rust docs");
        // A form's query reads `+` as a space; an implicit grant's token rides the fragment.
        assert_eq!(public_title("Bearer MADEUPKEY0001 at Search", "https://s.test/?q=Bearer+MADEUPKEY0001"), " at Search");
        assert_eq!(public_title("Signed in MADEUPFRAGTOKEN01", "https://a.test/cb#access_token=MADEUPFRAGTOKEN01&x=1"), "Signed in ");
        // A hash route's segment.
        assert_eq!(public_title("Reset password MADEUPTOKEN0001", "https://app.test/#/reset/MADEUPTOKEN0001"), "Reset password ");
        // Controls: short pieces are ordinary words and stay.
        assert_eq!(public_title("Data/analytics", "https://docs.test/a"), "Data/analytics");
        assert_eq!(public_title("Learn Rust en ligne", "https://docs.test/en"), "Learn Rust en ligne");
        assert_eq!(public_title("Rust docs", "https://docs.test/docs/std"), "Rust docs");
        // A dotted name and one `/` followed by words is a title, not a url.
        assert_eq!(public_title("Node.js/Deno comparison", "https://blog.test/a"), "Node.js/Deno comparison");
        assert_eq!(public_title("Next.js/React: what to pick", "https://blog.test/a"), "Next.js/React: what to pick");
    }

    #[test]
    fn a_title_ending_in_the_pages_path_is_cut_by_has_path() {
        // A one-label Unicode host Chromium shows in Unicode, with a space in
        // the path: not the url's host as written, not a hostname to the
        // any-url test (one label), so only the path match (`has_path`) sees
        // this title as the url.
        let url = "http://xn--bcher-kva:18795/no%20title.html";
        assert_eq!(url_title_cut("bücher:18795/no title.html", url), "bücher:18795");
    }

    #[test]
    fn a_title_that_is_the_url_goes_out_as_its_host() {
        // Chromium's title for a page with no <title>: the url with no scheme.
        let url = "http://127.0.0.1:18766/notitle.html?code=SECRETQ2#frag";
        assert_eq!(public_title("127.0.0.1:18766/notitle.html?code=SECRETQ2", url), "127.0.0.1:18766");
        assert_eq!(public_title("http://127.0.0.1:18766/notitle.html?code=SECRETQ2", url), "http://127.0.0.1:18766");
        assert_eq!(public_title("user:pw@127.0.0.1:18766/notitle.html?code=SECRETQ2", "http://user:pw@127.0.0.1:18766/notitle.html?code=SECRETQ2"), "127.0.0.1:18766");
        assert_eq!(public_title("example.test/cb?code=1", "https://www.example.test/cb?code=1"), "example.test");
        assert_eq!(public_title("EXAMPLE.test/cb#t=1", "https://example.test/cb#t=1"), "EXAMPLE.test");
        // A title that carries the query, however it starts.
        assert_eq!(public_title("Signed in: code=SECRETQ3", "https://a.test/cb?code=SECRETQ3"), "Signed in: ");
        assert!(!public_title("x ?code=SECRETQ3", "https://a.test/cb?code=SECRETQ3").contains("SECRET"));
        // A Unicode host and an unescaped query: the host and query differ
        // from the url's, but the title still reads as a url.
        let idn = "http://xn--bcher-kva.localhost:18791/notitle.html?code=SECRET%20C1#fragSECRET";
        assert_eq!(public_title("bücher.localhost:18791/notitle.html?code=SECRET C1", idn), "bücher.localhost:18791");
        assert_eq!(public_title(" bücher.localhost:18791/notitle.html?code=SECRETH1é", idn), " bücher.localhost:18791");
        assert_eq!(public_title("bücher.localhost:18791/notitle.html#fragSECRET", idn), "bücher.localhost:18791");
        // Seen live: a Unicode host and a space in the path.
        // The host prefix (punycode), the raw query (`%20`) and the
        // no-whitespace url shape all missed at once.
        let b4 = concat!("http://me:", "p", "w", "@xn--bcher-kva.localhost:18795/no%20title.html?code=SECRET%20Q3#fragSECRET");
        assert_eq!(public_title("bücher.localhost:18795/no title.html?code=SECRET Q3#fragSECRET", b4), "bücher.localhost:18795");
        assert_eq!(public_title("bücher.localhost:18795/no title.html#fragSECRET", b4), "bücher.localhost:18795");
        // A title cut short (Chromium caps titles): the head still reads as the url.
        assert_eq!(public_title("bücher.localhost:18795/no title.html?code=SEC", b4), "bücher.localhost:18795");
        // Whatever the title looks like, the query, fragment and userinfo come out.
        for t in ["Done: code=SECRET Q3", "Done: code=SECRET%20Q3", "x fragSECRET y", "as me:pw@ here", "pw"] {
            let out = public_title(t, b4);
            assert!(!out.contains("SECRET") && !out.contains("pw"), "{t:?} → {out:?}");
        }
        // Control: a Unicode host with no space and no query goes out as its host, as the url does.
        let plain = "http://xn--bcher-kva.localhost:18795/notitle.html";
        assert_eq!(public_title("bücher.localhost:18795/notitle.html", plain), "bücher.localhost:18795");
        // A page's own title passes, question marks and all.
        assert_eq!(public_title("What is a pane? · Docs", "https://docs.test/panes?x=1"), "What is a pane? · Docs");
        assert_eq!(public_title("Herdr fixture", "http://127.0.0.1:8765/browser-fixture.html"), "Herdr fixture");
        assert_eq!(public_title("Input/output? A primer", "https://docs.test/io?x=1"), "Input/output? A primer");
        assert_eq!(public_title("C# in 10 minutes", "https://docs.test/cs"), "C# in 10 minutes");
        assert_eq!(public_title("", "about:blank"), "");
    }

    #[test]
    fn logged_text_cannot_start_a_line_of_its_own() {
        assert_eq!(log_safe("Page.navigate"), "Page.navigate");
        assert_eq!(log_safe("Evil.x\nFORGED\r\u{1b}[2J\u{2028}\u{202e}"), "Evil.x\\nFORGED\\r\\u{1b}[2J\\u{2028}\\u{202e}");
        let long = "a".repeat(500);
        assert_eq!(log_safe(&long).chars().count(), 201);
        // Invisible format characters can't hide text either.
        for ch in ['\u{00ad}', '\u{061c}', '\u{200b}', '\u{200d}', '\u{2060}', '\u{2064}', '\u{feff}', '\u{e0041}', '\u{e007f}'] {
            let out = log_safe(&format!("a{ch}b"));
            assert!(!out.contains(ch) && out.starts_with("a\\u{"), "{ch:?} → {out}");
        }
        assert_eq!(log_safe("bücher.localhost"), "bücher.localhost");
    }

    #[test]
    fn an_agent_written_browser_id_cannot_forge_an_access_line() {
        // A person-profile layout block may carry any id; its "off" is logged.
        let forged = "x by=close\nbrowser: agent access on browser=b1 by=native confirm";
        let line = access_line(false, forged, Source::Socket);
        assert!(!line.contains('\n'), "{line}");
        assert!(line.ends_with(" by=socket"), "{line}");
        assert_eq!(access_line(true, "b1", Source::NativeConfirm), "browser: agent access on browser=b1 by=native confirm");
    }

    #[test]
    fn a_failed_command_quoting_an_agent_id_is_logged_on_one_line() {
        // `browser.close` on a layout block quotes the block's id in its error.
        let id = format!("x\u{2028}{}\nbrowser: agent access on browser=b1 by=native confirm", "y".repeat(300));
        let error = format!("browser {id} is a block of the shown layout");
        let line = log_escaped(&error);
        assert!(!line.contains('\n') && !line.contains('\u{2028}'), "{line}");
        assert!(line.ends_with("is a block of the shown layout"), "kept whole: {line}");
    }

    #[test]
    fn a_page_holding_the_keyboard_is_logged_escaped() {
        // The keyboard lines log the holder through `Display`.
        let forged = Responder::Page("x\nbrowser: agent access on browser=b1 by=native confirm".into());
        let shown = forged.to_string();
        assert!(!shown.contains('\n'), "{shown}");
        assert_eq!(Responder::Page("b1".into()).to_string(), "b1");
    }

    #[test]
    fn an_overlay_over_a_page_leaves_it_the_keyboard() {
        // GPUI draws a toast or a float over the live page: nothing to hide,
        // so the focused pane's page keeps typing.
        assert_eq!(keyboard_page(false, false, None, Some("b1")), Some("b1"));
        assert_eq!(keyboard_page(false, false, Some("b1"), Some("b2")), Some("b1"));
    }

    #[test]
    fn closing_the_page_with_the_keyboard_hands_it_back_to_herdr() {
        // GPUI's focus is still on the page: Herdr puts it back on its own.
        assert_eq!(hand(None, &Responder::Page("b1".into())), Hand::TakeBack);
        assert_eq!(hand(None, &Responder::Herdr), Hand::Keep);
    }

    #[test]
    fn a_page_gets_the_keyboard_from_anyone_else() {
        assert_eq!(hand(Some("b2"), &Responder::Page("b2".into())), Hand::Keep);
        assert_eq!(hand(Some("b2"), &Responder::Page("b1".into())), Hand::Give("b2"));
        assert_eq!(hand(Some("b2"), &Responder::Herdr), Hand::Give("b2"));
    }

    #[test]
    fn only_the_wanted_or_pressed_page_takes_focus() {
        // CEF's creation focus on a page that shouldn't have the keyboard.
        assert!(!may_focus("b1", Some(Some("b2")), false));
        assert!(!may_focus("b1", Some(None), false));
        // The window gave it the keyboard, or the person clicked it.
        assert!(may_focus("b2", Some(Some("b2")), false));
        assert!(may_focus("b1", Some(None), true));
        // Before the window decided anything.
        assert!(may_focus("b1", None, false));
    }

    #[test]
    fn a_dialog_takes_the_keyboard_from_every_page() {
        assert_eq!(keyboard_page(true, false, Some("b5"), Some("b1")), None);
        assert_eq!(keyboard_page(true, false, None, Some("b1")), None);
    }

    #[test]
    fn a_control_the_person_pressed_keeps_the_keyboard_from_every_page() {
        // The Changes panel's commit box, a floating terminal: typing goes there.
        assert_eq!(keyboard_page(false, true, None, Some("b1")), None);
        assert_eq!(keyboard_page(false, true, Some("b5"), Some("b1")), None);
    }

    #[test]
    fn a_clicked_layout_page_wins_over_the_focused_pane() {
        assert_eq!(keyboard_page(false, false, Some("b5"), Some("b1")), Some("b5"));
        assert_eq!(keyboard_page(false, false, Some("b5"), None), Some("b5"));
    }

    #[test]
    fn otherwise_the_focused_panes_page_or_herdr() {
        assert_eq!(keyboard_page(false, false, None, Some("b1")), Some("b1"));
        assert_eq!(keyboard_page(false, false, None, None), None);
    }

    // CAM-2531: only the shipped palette's run() may copy a page's address.
    #[test]
    fn copy_url_is_refused_to_any_mod_but_the_palette() {
        assert_eq!(mod_may_run("frame-palette", "browser.copy_url"), Ok(()));
        // Another frame-named mod (a user mod can take any such directory name),
        // a user mod and a near miss are refused.
        for caller in ["frame-x", "frame-palettes", "my-mod", "Frame-palette", ""] {
            assert!(mod_may_run(caller, "browser.copy_url").is_err(), "{caller} ran browser.copy_url");
        }
        // Every other command is as before.
        assert_eq!(mod_may_run("my-mod", "browser.open_external"), Ok(()));
        assert_eq!(mod_may_run("frame-x", "tab.new"), Ok(()));
    }

    #[test]
    fn copy_url_takes_only_http_https_and_blank() {
        let url = "https://a.test/dl/MADEUPPATHTOKEN0001?code=MADEUPQUERYVALUE01#frag";
        let (copied, reply) = copy_url(true, Some("b1".into()), Some(url.into())).unwrap();
        assert_eq!(copied, url, "the whole address, as the page has it");
        assert_eq!(reply, serde_json::json!({ "browser": "b1", "copied": true }), "the reply names no part of the url");
        assert_eq!(copy_url(true, Some("b1".into()), Some("about:blank".into())).unwrap().0, "about:blank");
        assert_eq!(copy_url(true, Some("b1".into()), Some("HTTP://A.Test/x".into())).unwrap().0, "HTTP://A.Test/x");
        // The control socket is refused, whatever the page.
        let socket = copy_url(false, Some("b1".into()), Some(url.into())).unwrap_err();
        assert!(socket.contains("control socket"), "{socket}");
        assert!(copy_url(true, None, Some(url.into())).unwrap_err().contains("focus"));
        assert!(copy_url(true, Some("b1".into()), None).unwrap_err().contains("no page"));
        assert!(copy_url(true, Some("b1".into()), Some(String::new())).unwrap_err().contains("no page"));
    }

    /// A refusal becomes a mod's toast props and a log line: it is a fixed
    /// string, naming no part of the url.
    #[test]
    fn copy_url_errors_carry_no_part_of_the_url() {
        for bad in ["data:text/html,MADEUP", "file:///etc/MADEUP", "javascript:MADEUP", "https:///MADEUP", "https://a.test/MADEUP\u{7}x", "https://a.test/MADEUP\nx", "about:blankMADEUP"] {
            let e = copy_url(true, Some("b1".into()), Some(bad.into())).unwrap_err();
            assert!(!e.contains("MADEUP") && !e.contains("a.test"), "an error carries part of the url: {e}");
        }
    }

    /// The gate trusts the name `frame-palette`: a user mod by that name (or a
    /// planted `frame/palette`) never runs as it, because every start rewrites
    /// the frame dir from the binary and the frame mod wins the name in `scan`.
    /// Another `frame-` name stays a user mod's, which `mod_may_run` refuses.
    #[test]
    fn a_user_mod_named_frame_palette_loses_to_the_shipped_one() {
        const CHILD: &str = "HERDR_TEST_FRAME_PALETTE_NAME";
        let me = "browser::tests::a_user_mod_named_frame_palette_loses_to_the_shipped_one";
        if std::env::var_os(CHILD).is_none() {
            let home = crate::test_tmp().join(format!("herdr-frame-palette-name-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&home);
            let out = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", me, "--nocapture", "--test-threads=1"])
                .env(CHILD, "1")
                .env("HERDR_APP_HOME", &home)
                .output()
                .unwrap();
            let _ = std::fs::remove_dir_all(&home);
            let log = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
            assert!(out.status.success() && log.contains("1 passed"), "{log}");
            return;
        }
        let home = crate::mods::app_dir();
        assert!(std::env::var_os("HERDR_APP_HOME").is_some_and(|h| home == std::path::Path::new(&h)), "never the real app home");
        let planted = "export default () => null; // MADEUP-PLANTED\n";
        for dir in [crate::mods::mods_dir().join("frame-palette"), crate::mods::mods_dir().join("frame-x"), crate::mods::frame_dir().join("palette")] {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("main.js"), planted).unwrap();
        }
        crate::mods::write_workspace().unwrap();
        let found = crate::mods::scan(&Default::default());
        assert_eq!(found["frame-palette"].dir, crate::mods::frame_dir().join("palette"), "the shipped palette wins its name");
        let shipped = std::fs::read_to_string(crate::mods::frame_dir().join("palette/main.js")).unwrap();
        assert!(!shipped.contains("MADEUP-PLANTED"), "a planted frame/palette survived a start");
        assert_eq!(shipped, include_str!("../../defaults/frame/palette/main.js"));
        // A user mod can take another `frame-` name; the gate refuses it.
        assert_eq!(found["frame-x"].dir, crate::mods::mods_dir().join("frame-x"));
        assert!(mod_may_run("frame-x", "browser.copy_url").is_err());
    }

    /// The gate is wired: `run()` in `mods::module` asks `mod_may_run` before
    /// it looks the command up, for the copy's own name.
    #[test]
    fn a_mods_run_asks_the_copy_url_gate() {
        let source = include_str!("../mods.rs");
        let module = &source[source.find("fn module(inst: Instance").unwrap()..];
        let caller = module.find("let fork_caller = inst.name.clone();").expect("the caller is the copy's own name");
        let run = module.find(".function(\"run\", move |a|").expect("run() takes the caller");
        let gate = module.find("crate::browser::mod_may_run(&fork_caller, &name).map_err(HostError::new)?;").expect("run() asks the gate");
        let lookup = module[run..].find("crate::commands::find(&name)").map(|i| i + run).expect("run() looks the command up");
        assert!(caller < run && run < gate && gate < lookup, "the gate runs before the command does");
    }
}
