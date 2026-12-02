//! FORK(astrolabe): the needs-you mod's Approve and Deny buttons reach the
//! Astrolabe relay through this file, not through `astrolabe-ctl`.
//!
//! Every mod can exec any program, and the exec'd program's parent is this
//! app, so the relay cannot tell needs-you's `astrolabe-ctl approve` from one a
//! mod an agent wrote. The relay accepts Approve and Deny only from this
//! executable, and this executable sends them only for code that is the
//! shipped needs-you:
//!
//! - A copy named `needs-you` gets a policy carrying [`PIN_MODULE`] ([`mark`]), and
//!   herdr-shell runs any application under such a policy from this build's
//!   embedded `main.js`, never from disk, never from the code cache, and with
//!   no other module (`crates/herdr-shell/src/fork.rs`). Editing
//!   `mods/needs-you`, before or after a load, changes nothing that runs.
//! - `astrolabeResolve` answers only a call made under such a policy by the copy
//!   named `needs-you`, checked on every call ([`gate`]).
//! - A link handler never runs under that name ([`link_refused`]).
//!
//! The request is the JSON line `astrolabe-ctl` writes to the relay's
//! `operator.sock` (astrolabe-protocol `OperatorRequest`, internally tagged by
//! `op`); an approve also carries `shown`, the raw text the person saw, which the
//! relay compares with its own item before resolving it. Docs:
//! `docs/fork/CHANGES.md` § Astrolabe approvals.

use herdr_shell::{HostArguments, HostError, HostModule, HostValue};
use serde::Serialize;
use serde_json::Value;
use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;
#[cfg(unix)]
use std::time::Duration;

/// The only mod that may call `astrolabeResolve`.
pub const NEEDS_YOU: &str = "needs-you";

/// The host module that marks a policy as needs-you's; herdr-shell pins any
/// application carrying it to the shipped entry. Mods never import it.
pub const PIN_MODULE: &str = "herdr-fork-needs-you";

const ENTRY: &str = "main.js";

/// Longest approval or option id the relay is sent.
const ID_MAX: usize = 128;

/// Longest `shown` string sent; a longer one is refused, never cut.
const SHOWN_MAX: usize = 4096;

/// Connect, write and read each give up after this long.
#[cfg(unix)]
const IO_TIMEOUT: Duration = Duration::from_secs(2);

/// The relay answers with one short JSON line; anything longer is cut here.
#[cfg(unix)]
const REPLY_MAX: u64 = 64 << 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Approve,
    Deny,
}

impl Decision {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "approve" => Ok(Self::Approve),
            "deny" => Ok(Self::Deny),
            other => Err(format!("decision must be \"approve\" or \"deny\", got {other:?}")),
        }
    }
}

/// What the person was shown when they clicked, as needs-you received it from
/// `state.json` (before any cleanup for display). Field order is the wire order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Shown {
    pub title: String,
    pub detail: String,
    pub option_label: String,
}

impl Shown {
    /// Reads `{title, detail, option_label}`, each a string of at most 4096 bytes.
    fn from_host(value: Option<&HostValue>) -> Result<Self, String> {
        let value = value.filter(|v| !v.is_null()).ok_or("approve needs shown: {title, detail, option_label}")?;
        let field = |key: &str| -> Result<String, String> {
            let text = value.get(key).and_then(HostValue::as_str).ok_or_else(|| format!("shown.{key} must be a string"))?;
            if text.len() > SHOWN_MAX {
                return Err(format!("shown.{key} is {} bytes, over the {SHOWN_MAX}-byte limit", text.len()));
            }
            Ok(text.to_owned())
        };
        Ok(Self { title: field("title")?, detail: field("detail")?, option_label: field("option_label")? })
    }
}

/// ASCII letters and digits, `_ - : .`, 1 to 128 characters: what the relay's
/// ids are made of, and nothing that could leave the JSON string.
fn valid_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= ID_MAX && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b':' | b'.'))
}

/// The line written to `operator.sock`, newline included: `astrolabe-ctl`'s
/// approve line plus `shown`, or its deny line unchanged.
pub fn request_line(decision: Decision, id: &str, option_id: Option<&str>, shown: Option<&Shown>) -> Result<String, String> {
    if !valid_id(id) {
        return Err(format!("approval id {id:?} is not 1-{ID_MAX} characters of A-Z a-z 0-9 _ - : ."));
    }
    match decision {
        Decision::Approve => {
            let option = option_id.ok_or("approve needs the option id that was clicked")?;
            if !valid_id(option) {
                return Err(format!("option id {option:?} is not 1-{ID_MAX} characters of A-Z a-z 0-9 _ - : ."));
            }
            let shown = shown.ok_or("approve needs shown: {title, detail, option_label}")?;
            if let Some((key, len)) = [("title", shown.title.len()), ("detail", shown.detail.len()), ("option_label", shown.option_label.len())].into_iter().find(|(_, len)| *len > SHOWN_MAX) {
                return Err(format!("shown.{key} is {len} bytes, over the {SHOWN_MAX}-byte limit"));
            }
            let shown = serde_json::to_string(shown).map_err(|e| e.to_string())?;
            // Field order as serde writes `OperatorRequest::Approve`: tag, id, option_id, then shown.
            Ok(format!("{{\"op\":\"approve\",\"id\":{},\"option_id\":{},\"shown\":{shown}}}\n", Value::from(id), Value::from(option)))
        }
        Decision::Deny => Ok(format!("{{\"op\":\"deny\",\"id\":{}}}\n", Value::from(id))),
    }
}

/// This build's needs-you entry, as text.
fn shipped_entry() -> Option<&'static str> {
    let path = format!("{NEEDS_YOU}/{ENTRY}");
    crate::mods::DEFAULT_MODS.iter().find(|(p, _)| *p == path).and_then(|(_, bytes)| std::str::from_utf8(bytes).ok())
}

/// Marks the policy of a copy named needs-you, so herdr-shell runs it from the
/// embedded `main.js` only. Other copies' policies pass through unchanged.
pub fn mark(policy: herdr_shell::policy::Policy, name: &str) -> herdr_shell::policy::Policy {
    if name != NEEDS_YOU {
        return policy;
    }
    let Some(source) = shipped_entry() else {
        tracing::warn!("this build ships no {NEEDS_YOU}/{ENTRY}; astrolabeResolve stays refused");
        return policy;
    };
    herdr_shell::fork::pin_entry_source(PIN_MODULE, ENTRY, source);
    policy.with_host_module(HostModule::new(PIN_MODULE)).expect("an empty host module is valid")
}

/// Why a link handler may not run for the mod named `name`, if it may not:
/// needs-you ships none, and one would run under its grant.
pub fn link_refused(name: &str) -> Option<String> {
    (name == NEEDS_YOU).then(|| format!("{NEEDS_YOU} runs only its shipped code, which has no link handler"))
}

/// The call's permission: the copy is named needs-you and the code calling
/// runs under a pinned policy.
pub fn gate(name: &str, pinned: bool) -> Result<(), String> {
    if name != NEEDS_YOU {
        return Err(format!("astrolabeResolve is only for the shipped {NEEDS_YOU} mod, not {name:?}"));
    }
    if !pinned {
        return Err(format!("astrolabeResolve refused: this {NEEDS_YOU} is not running the shipped code from memory"));
    }
    Ok(())
}

/// The relay's `operator.sock` at its default state dir,
/// `<home>/.local/state/astrolabe`. The home is the account's, from the
/// password database, never `$HOME` or `ASTROLABE_STATE_DIR`: an environment
/// variable would let whatever started this app point approvals elsewhere.
#[cfg(unix)]
pub fn operator_socket_path() -> Result<PathBuf, String> {
    use std::ffi::{CStr, OsStr};
    use std::os::unix::ffi::OsStrExt;
    let mut size = 4096;
    loop {
        let mut buf = vec![0u8; size];
        // SAFETY: an all-zero passwd is a valid value for the out-parameter;
        // getpwuid_r fills it with pointers into buf.
        let mut pwd: libc::passwd = unsafe { std::mem::zeroed() };
        let mut found: *mut libc::passwd = std::ptr::null_mut();
        // SAFETY: every pointer is valid for the call and buf.len() is its true size.
        let rc = unsafe { libc::getpwuid_r(libc::getuid(), &mut pwd, buf.as_mut_ptr().cast(), buf.len(), &mut found) };
        if rc == libc::ERANGE && size < (1 << 20) {
            size *= 4;
            continue;
        }
        if rc != 0 || found.is_null() || pwd.pw_dir.is_null() {
            return Err(format!("could not read this account's home directory (getpwuid_r returned {rc})"));
        }
        // SAFETY: pw_dir is non-null and points at a NUL-terminated string inside buf, which lives until the end of this scope.
        let home = PathBuf::from(OsStr::from_bytes(unsafe { CStr::from_ptr(pwd.pw_dir) }.to_bytes()));
        if !home.is_absolute() {
            return Err(format!("this account's home directory {} is not absolute", home.display()));
        }
        return Ok(home.join(".local/state/astrolabe/operator.sock"));
    }
}

#[cfg(unix)]
fn connect(sock: &Path) -> Result<std::os::unix::net::UnixStream, String> {
    // std has no connect timeout for Unix sockets; a full backlog can block, so connect on a helper thread.
    let (tx, rx) = std::sync::mpsc::channel();
    let path = sock.to_owned();
    std::thread::spawn(move || {
        let _ = tx.send(std::os::unix::net::UnixStream::connect(path));
    });
    match rx.recv_timeout(IO_TIMEOUT) {
        Ok(Ok(stream)) => Ok(stream),
        Ok(Err(e)) => Err(format!("could not connect to the Astrolabe relay at {}: {e}", sock.display())),
        Err(_) => Err(format!("connecting to the Astrolabe relay at {} timed out after {}s", sock.display(), IO_TIMEOUT.as_secs())),
    }
}

/// Writes `line` to the relay at `sock` and returns its one-line JSON answer.
#[cfg(unix)]
fn send(sock: &Path, line: &str) -> Result<Value, String> {
    use std::io::{BufRead, BufReader, Read, Write};
    let stream = connect(sock)?;
    stream.set_read_timeout(Some(IO_TIMEOUT)).map_err(|e| e.to_string())?;
    stream.set_write_timeout(Some(IO_TIMEOUT)).map_err(|e| e.to_string())?;
    (&stream).write_all(line.as_bytes()).map_err(|e| format!("writing to the Astrolabe relay failed: {e}"))?;
    let mut reply = String::new();
    BufReader::new((&stream).take(REPLY_MAX)).read_line(&mut reply).map_err(|e| format!("reading the Astrolabe relay's answer failed: {e}"))?;
    if reply.trim().is_empty() {
        return Err("the Astrolabe relay closed the connection without answering".into());
    }
    serde_json::from_str(reply.trim()).map_err(|e| format!("the Astrolabe relay's answer is not JSON: {e}"))
}

#[cfg(not(unix))]
fn send(_sock: &Path, _line: &str) -> Result<Value, String> {
    Err("Astrolabe approvals need a Unix socket (macOS or Linux)".into())
}

/// `astrolabeResolve(id, optionId, decision, shown)` for the mod copy named `name`.
/// Resolves with the relay's answer (`{ok, data?, error?}`); rejects, without
/// touching the socket, when the arguments are bad or the caller is not the
/// shipped needs-you. The gate runs at the call, under the caller's policy;
/// the socket runs off the UI thread.
pub fn host(name: &str, a: &HostArguments) -> Result<impl std::future::Future<Output = Result<HostValue, HostError>> + Send + use<>, HostError> {
    let refuse = |e: String| {
        tracing::warn!("astrolabeResolve refused for mod {name:?}: {e}");
        HostError::new(e)
    };
    gate(name, herdr_shell::fork::current_policy_pinned()).map_err(refuse)?;
    let id = a.string(0)?;
    let option = a.get(1).and_then(HostValue::as_str);
    let decision = Decision::parse(a.string(2)?).map_err(HostError::new)?;
    let shown = match decision {
        Decision::Approve => Some(Shown::from_host(a.get(3)).map_err(refuse)?),
        Decision::Deny => None,
    };
    let line = request_line(decision, id, option, shown.as_ref()).map_err(refuse)?;
    let name = name.to_owned();
    let (tx, rx) = async_channel::bounded(1);
    let run = move || {
        #[cfg(unix)]
        let result = operator_socket_path().and_then(|sock| send(&sock, &line));
        #[cfg(not(unix))]
        let result = send(Path::new(""), &line);
        if let Err(e) = &result {
            tracing::warn!("astrolabeResolve failed for mod {name:?}: {e}");
        }
        let _ = tx.send_blocking(result);
    };
    #[cfg(not(test))]
    std::thread::spawn(run);
    // As exec_future in src/mods.rs: GPUI tests cannot be woken from a foreign thread.
    #[cfg(test)]
    run();
    Ok(async move {
        let answer = rx.recv().await.map_err(|_| HostError::new("the Astrolabe request was lost"))?.map_err(HostError::new)?;
        Ok(crate::mods::to_host(&answer))
    })
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixListener;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static SEQ: AtomicUsize = AtomicUsize::new(0);

    /// A fresh, empty directory. Short, because a socket path must fit in 104 bytes on macOS.
    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("hca-{tag}-{}-{}", std::process::id(), SEQ.fetch_add(1, Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn shown(title: &str, detail: &str, label: &str) -> Shown {
        Shown { title: title.into(), detail: detail.into(), option_label: label.into() }
    }

    #[test]
    fn request_lines_match_the_wire_contract() {
        assert_eq!(
            request_line(Decision::Approve, "apr_x", Some("allow"), Some(&shown("Bash", "rm -rf build", "Allow once"))).unwrap(),
            "{\"op\":\"approve\",\"id\":\"apr_x\",\"option_id\":\"allow\",\"shown\":{\"title\":\"Bash\",\"detail\":\"rm -rf build\",\"option_label\":\"Allow once\"}}\n"
        );
        assert_eq!(request_line(Decision::Deny, "apr_1", Some("deny"), None).unwrap(), "{\"op\":\"deny\",\"id\":\"apr_1\"}\n");
        // A deny never carries shown, even when one is passed.
        assert_eq!(request_line(Decision::Deny, "eg:1.a-b", None, Some(&shown("t", "d", "l"))).unwrap(), "{\"op\":\"deny\",\"id\":\"eg:1.a-b\"}\n");
    }

    #[test]
    fn shown_text_is_quoted_by_serde_and_kept_raw() {
        let raw = shown("Bash \"x\"\n\tend", "line1\nline2 </script> \u{202e}rtl é", "Allow \\ once");
        let line = request_line(Decision::Approve, "apr_1", Some("once"), Some(&raw)).unwrap();
        assert!(line.ends_with("}\n") && line.matches('\n').count() == 1, "one line: {line:?}");
        let parsed: Value = serde_json::from_str(line.trim_end()).unwrap();
        assert_eq!(parsed["shown"]["title"], raw.title);
        assert_eq!(parsed["shown"]["detail"], raw.detail);
        assert_eq!(parsed["shown"]["option_label"], raw.option_label);
    }

    #[test]
    fn bad_ids_and_oversized_or_missing_shown_are_refused() {
        let ok = shown("t", "d", "l");
        let long = "a".repeat(ID_MAX + 1);
        for bad in ["", "a b", "a\"b", "a\\b", "a/b", "a\nb", "é", "a}", long.as_str()] {
            assert!(request_line(Decision::Deny, bad, None, None).is_err(), "id {bad:?} was accepted");
            assert!(request_line(Decision::Approve, "apr_1", Some(bad), Some(&ok)).is_err(), "option {bad:?} was accepted");
        }
        assert!(request_line(Decision::Deny, &"a".repeat(ID_MAX), None, None).is_ok());
        assert!(request_line(Decision::Approve, "apr_1", None, Some(&ok)).is_err(), "approve without an option");
        assert!(request_line(Decision::Approve, "apr_1", Some("once"), None).is_err(), "approve without shown");
        let at_limit = "é".repeat(SHOWN_MAX / 2);
        assert!(request_line(Decision::Approve, "apr_1", Some("once"), Some(&shown(&at_limit, "", ""))).is_ok());
        for over in [shown(&"x".repeat(SHOWN_MAX + 1), "", ""), shown("", &"x".repeat(SHOWN_MAX + 1), ""), shown("", "", &"x".repeat(SHOWN_MAX + 1))] {
            assert!(request_line(Decision::Approve, "apr_1", Some("once"), Some(&over)).is_err(), "{over:?}");
        }
        assert!(Decision::parse("Approve").is_err());
        assert!(Decision::parse("allow").is_err());
    }

    #[test]
    fn shown_is_read_from_the_mods_object() {
        let obj = |pairs: &[(&str, HostValue)]| HostValue::Object(pairs.iter().map(|(k, v)| ((*k).to_owned(), v.clone())).collect());
        let s = |v: &str| HostValue::Str(v.to_owned());
        let full = obj(&[("title", s("T")), ("detail", s("")), ("option_label", s("L"))]);
        assert_eq!(Shown::from_host(Some(&full)), Ok(shown("T", "", "L")));
        assert!(Shown::from_host(None).is_err());
        assert!(Shown::from_host(Some(&HostValue::Null)).is_err());
        assert!(Shown::from_host(Some(&obj(&[("title", s("T")), ("detail", s("D"))]))).is_err(), "missing option_label");
        assert!(Shown::from_host(Some(&obj(&[("title", HostValue::Number(1.0)), ("detail", s("D")), ("option_label", s("L"))]))).is_err());
        let big = obj(&[("title", s(&"x".repeat(SHOWN_MAX + 1))), ("detail", s("")), ("option_label", s(""))]);
        assert!(Shown::from_host(Some(&big)).is_err());
    }

    #[test]
    fn the_gate_needs_the_name_and_a_pinned_policy() {
        assert_eq!(gate(NEEDS_YOU, true), Ok(()));
        assert!(gate(NEEDS_YOU, false).is_err(), "unpinned needs-you");
        for name in ["needs-you-edited", "needs-you-2", "agents", "", "Needs-You"] {
            assert!(gate(name, true).is_err(), "{name:?} passed the gate");
        }
        assert!(link_refused(NEEDS_YOU).is_some());
        assert!(link_refused("agents").is_none());
    }

    fn args(values: &[&str]) -> HostArguments {
        HostArguments::new(values.iter().map(|v| HostValue::Str((*v).to_owned())))
    }

    #[test]
    fn the_host_function_refuses_outside_a_pinned_policy_and_another_mod() {
        // No scope here, so no pinned policy: even the right name is refused before anything else.
        let err = host(NEEDS_YOU, &args(&["apr_1", "once", "deny"])).err().expect("refused");
        assert!(err.message().contains("not running the shipped code"), "{}", err.message());
        let err = host("agents", &args(&["apr_1", "once", "deny"])).err().expect("refused");
        assert!(err.message().contains("only for the shipped"), "{}", err.message());
    }

    #[test]
    fn a_round_trip_sends_one_line_and_returns_the_answer() {
        let sock = scratch("sock").join("op.sock");
        let listener = UnixListener::bind(&sock).unwrap();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut line = String::new();
            BufReader::new(&stream).read_line(&mut line).unwrap();
            (&stream).write_all(b"{\"ok\":true,\"data\":{\"resolved\":true}}\n").unwrap();
            line
        });
        let line = request_line(Decision::Approve, "apr_1", Some("once"), Some(&shown("T", "D", "Allow once"))).unwrap();
        let answer = send(&sock, &line).unwrap();
        assert_eq!(answer, serde_json::json!({"ok": true, "data": {"resolved": true}}));
        assert_eq!(server.join().unwrap(), line);
    }

    #[test]
    fn no_relay_is_an_error_naming_the_socket() {
        let sock = scratch("dsock").join("op.sock");
        let line = request_line(Decision::Deny, "apr_1", None, None).unwrap();
        let err = send(&sock, &line).unwrap_err();
        assert!(err.contains("op.sock"), "{err}");
    }

    #[test]
    fn the_socket_is_under_the_accounts_home() {
        let sock = operator_socket_path().unwrap();
        assert!(sock.is_absolute());
        assert!(sock.ends_with(".local/state/astrolabe/operator.sock"), "{}", sock.display());
    }

    #[test]
    fn this_build_ships_a_needs_you_entry() {
        assert!(shipped_entry().is_some_and(|s| s.contains("astrolabeResolve")));
    }

    use herdr_shell::{ShellRuntime, policy::Policy};
    use std::{cell::RefCell, rc::Rc};

    fn noting(notes: &Rc<RefCell<Vec<String>>>) -> HostModule {
        let notes = notes.clone();
        HostModule::new("fixture").function("note", move |a| {
            notes.borrow_mut().push(a.string(0)?.to_owned());
            Ok(HostValue::Null)
        })
    }

    const EDITED: &str = "import { View, div } from \"gpui-kit\";\nimport { note } from \"fixture\";\nexport default class extends View { init() { note(\"edited\"); } render() { return div(); } }\n";
    const PINNED: &str = "import { View, div } from \"gpui-kit\";\nimport { note } from \"fixture\";\nexport default class extends View { init() { note(\"pinned\"); } render() { return div(); } }\n";

    /// The regression for Gate 2's finding: an edited folder, loaded, then the
    /// shipped bytes put back, then edited again and reloaded. Under a pinned
    /// policy the edited code never runs at any step, so no edited copy ever
    /// holds the grant; the unpinned control shows the same folder does run it.
    #[gpui::test]
    fn pinned_code_comes_from_memory_never_disk_or_cache(cx: &mut gpui::TestAppContext) {
        cx.update(herdr_shell::init);
        let dir = scratch("pin");
        std::fs::write(dir.join("main.js"), EDITED).unwrap();
        herdr_shell::fork::pin_entry_source("fork-test-pin", "main.js", PINNED);
        let notes = Rc::new(RefCell::new(Vec::new()));
        let runtime = ShellRuntime::new_isolated().unwrap();
        let window = cx.add_window(|_, _| gpui::Empty);

        // Control: unpinned, the edited file on disk runs (and its code is cached).
        herdr_shell::policy::set_default(Policy::new().with_host_module(noting(&notes)).unwrap());
        window.update(cx, |_, window, cx| runtime.try_load(&dir, window, cx).unwrap()).unwrap();

        // Pinned: the same folder, same revision, runs the pinned source.
        herdr_shell::policy::set_default(Policy::new().with_host_module(noting(&notes)).unwrap().with_host_module(HostModule::new("fork-test-pin")).unwrap());
        let root = window.update(cx, |_, window, cx| runtime.try_load(&dir, window, cx).unwrap()).unwrap();

        // Shipped bytes back on disk, then edited again: a reload still runs the pinned source.
        std::fs::write(dir.join("main.js"), PINNED).unwrap();
        std::fs::write(dir.join("main.js"), EDITED.replace("edited", "edited again")).unwrap();
        window.update(cx, |_, window, cx| runtime.reload_now(&root, window, cx).unwrap()).unwrap();

        assert_eq!(*notes.borrow(), ["edited", "pinned", "pinned"]);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// `mark` pins exactly the copy named needs-you, to this build's entry:
    /// an edited folder that throws on load is never evaluated under it.
    #[gpui::test]
    fn mark_runs_needs_you_from_the_embedded_entry(cx: &mut gpui::TestAppContext) {
        cx.update(herdr_shell::init);
        let dir = scratch("mark");
        std::fs::write(dir.join("main.js"), "throw new Error(\"EDITED NEEDS-YOU RAN\");\n").unwrap();
        let runtime = ShellRuntime::new_isolated().unwrap();
        let window = cx.add_window(|_, _| gpui::Empty);
        let load = |policy: Policy, cx: &mut gpui::TestAppContext| {
            herdr_shell::policy::set_default(policy);
            window.update(cx, |_, window, cx| runtime.try_load(&dir, window, cx).err().map(|e| format!("{e:#}"))).unwrap()
        };
        // Control: another name loads the folder on disk.
        let other = load(mark(Policy::new(), "agents"), cx).expect("the edited file throws");
        assert!(other.contains("EDITED NEEDS-YOU RAN"), "{other}");
        // needs-you runs the shipped entry instead. It imports the herdr module,
        // which this bare policy lacks, so it fails for that reason and no other.
        let pinned = load(mark(Policy::new(), NEEDS_YOU), cx).expect("no herdr module in this policy");
        assert!(!pinned.contains("EDITED NEEDS-YOU RAN"), "{pinned}");
        assert!(pinned.contains("herdr"), "{pinned}");
        let _ = std::fs::remove_dir_all(dir);
    }
}
