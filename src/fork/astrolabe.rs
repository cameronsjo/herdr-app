//! FORK(astrolabe): the Astrolabe relay's `operator.sock` client. Only the
//! native approval card (`astrolabe_card.rs`) sends through it, from a click
//! on a button the card drew itself; no mod JavaScript reaches this file.
//!
//! The request is the JSON line `astrolabe-ctl` writes to the relay's
//! `operator.sock` (astrolabe-protocol `OperatorRequest`, internally tagged by
//! `op`); an approve also carries `shown`, the raw text the card displayed,
//! which the relay compares with its own item before resolving it. Docs:
//! `docs/fork/CHANGES.md` § Astrolabe approvals.

use serde::Serialize;
use serde_json::Value;
use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;
#[cfg(unix)]
use std::time::Duration;

/// Longest approval or option id the relay is sent.
const ID_MAX: usize = 128;

/// Longest `shown` string sent; a longer one is refused, never cut.
pub const SHOWN_MAX: usize = 4096;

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

/// What the card displayed when the operator clicked, as it read it from the
/// `state.json` item (before any escaping for display). Field order is the
/// wire order (contract v2: six strings, each compared byte for byte).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Shown {
    pub title: String,
    pub detail: String,
    pub option_label: String,
    pub session_id: String,
    pub harness: String,
    pub kind: String,
}

impl Shown {
    fn fields(&self) -> [(&'static str, &str); 6] {
        [
            ("title", &self.title),
            ("detail", &self.detail),
            ("option_label", &self.option_label),
            ("session_id", &self.session_id),
            ("harness", &self.harness),
            ("kind", &self.kind),
        ]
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
            let shown = shown.ok_or("approve needs shown: {title, detail, option_label, session_id, harness, kind}")?;
            if let Some((key, text)) = shown.fields().into_iter().find(|(_, text)| text.len() > SHOWN_MAX) {
                return Err(format!("shown.{key} is {} bytes, over the {SHOWN_MAX}-byte limit", text.len()));
            }
            let shown = serde_json::to_string(shown).map_err(|e| e.to_string())?;
            // Field order as serde writes `OperatorRequest::Approve`: tag, id, option_id, then shown.
            Ok(format!("{{\"op\":\"approve\",\"id\":{},\"option_id\":{},\"shown\":{shown}}}\n", Value::from(id), Value::from(option)))
        }
        Decision::Deny => Ok(format!("{{\"op\":\"deny\",\"id\":{}}}\n", Value::from(id))),
    }
}

/// This account's home directory, from the password database, never `$HOME`:
/// an environment variable would let whatever started this app point the card
/// at another `state.json` or approvals at another socket.
#[cfg(unix)]
pub fn account_home() -> Result<PathBuf, String> {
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
        return Ok(home);
    }
}

/// The relay's default state dir, `<home>/.local/state/astrolabe`, never
/// `ASTROLABE_STATE_DIR`.
#[cfg(unix)]
pub fn state_dir() -> Result<PathBuf, String> {
    account_home().map(|home| home.join(".local/state/astrolabe"))
}

/// The relay's `operator.sock`.
#[cfg(unix)]
pub fn operator_socket_path() -> Result<PathBuf, String> {
    state_dir().map(|dir| dir.join("operator.sock"))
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
/// Blocking: call it off the UI thread.
#[cfg(unix)]
pub fn send(sock: &Path, line: &str) -> Result<Value, String> {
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
pub fn send(_sock: &Path, _line: &str) -> Result<Value, String> {
    Err("Astrolabe approvals need a Unix socket (macOS or Linux)".into())
}

/// Sends `line` to this account's relay. Blocking: call it off the UI thread.
/// Tests never call it: the card records its lines instead.
#[cfg_attr(test, allow(dead_code))]
pub fn send_to_relay(line: &str) -> Result<Value, String> {
    #[cfg(unix)]
    return operator_socket_path().and_then(|sock| send(&sock, line));
    #[cfg(not(unix))]
    return send(Path::new(""), line);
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
        Shown { title: title.into(), detail: detail.into(), option_label: label.into(), session_id: "cc-1".into(), harness: "claude-code".into(), kind: "tool".into() }
    }

    #[test]
    fn request_lines_match_the_wire_contract() {
        assert_eq!(
            request_line(Decision::Approve, "apr_x", Some("allow"), Some(&shown("Bash", "rm -rf build", "Allow once"))).unwrap(),
            "{\"op\":\"approve\",\"id\":\"apr_x\",\"option_id\":\"allow\",\"shown\":{\"title\":\"Bash\",\"detail\":\"rm -rf build\",\"option_label\":\"Allow once\",\"session_id\":\"cc-1\",\"harness\":\"claude-code\",\"kind\":\"tool\"}}\n"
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
        let over = "x".repeat(SHOWN_MAX + 1);
        for i in 0..6 {
            let mut s = shown("", "", "");
            *[&mut s.title, &mut s.detail, &mut s.option_label, &mut s.session_id, &mut s.harness, &mut s.kind][i] = over.clone();
            assert!(request_line(Decision::Approve, "apr_1", Some("once"), Some(&s)).is_err(), "{s:?}");
        }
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
    fn the_socket_and_state_are_under_the_accounts_home() {
        let sock = operator_socket_path().unwrap();
        assert!(sock.is_absolute());
        assert!(sock.ends_with(".local/state/astrolabe/operator.sock"), "{}", sock.display());
        assert!(state_dir().unwrap().ends_with(".local/state/astrolabe"));
    }
}
