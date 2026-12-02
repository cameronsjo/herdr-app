//! FORK(astrolabe): the needs-you mod's Approve and Deny buttons reach the
//! Astrolabe relay through this file, not through `astrolabe-ctl`.
//!
//! Every mod can exec any program, and the exec'd program's parent is this
//! app, so the relay cannot tell needs-you's `astrolabe-ctl approve` from one a
//! mod an agent wrote. The relay accepts Approve and Deny only from this
//! executable, and this executable sends them only for the shipped, unedited
//! needs-you: the calling mod is named `needs-you` and its folder holds exactly
//! the bytes this build ships, checked on every call (mods hot-reload).
//!
//! The request is the same JSON line `astrolabe-ctl` writes to the relay's
//! `operator.sock` (astrolabe-protocol `OperatorRequest`, internally tagged by
//! `op`). Docs: `docs/fork/CHANGES.md` § Astrolabe approvals.

use herdr_shell::{HostArguments, HostError, HostValue};
use serde_json::Value;
use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;
#[cfg(unix)]
use std::time::Duration;

/// The only mod that may call `astrolabeResolve`.
pub const NEEDS_YOU: &str = "needs-you";

/// Longest approval or option id the relay is sent.
const ID_MAX: usize = 128;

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

/// ASCII letters and digits, `_ - : .`, 1 to 128 characters: what the relay's
/// ids are made of, and nothing that could leave the JSON string.
fn valid_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= ID_MAX && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b':' | b'.'))
}

/// The line `astrolabe-ctl approve <id> <option>` or `astrolabe-ctl deny <id>` writes,
/// newline included. A deny carries no option, as in `astrolabe-ctl`.
pub fn request_line(decision: Decision, id: &str, option_id: Option<&str>) -> Result<String, String> {
    if !valid_id(id) {
        return Err(format!("approval id {id:?} is not 1-{ID_MAX} characters of A-Z a-z 0-9 _ - : ."));
    }
    match decision {
        Decision::Approve => {
            let option = option_id.ok_or("approve needs the option id that was clicked")?;
            if !valid_id(option) {
                return Err(format!("option id {option:?} is not 1-{ID_MAX} characters of A-Z a-z 0-9 _ - : ."));
            }
            // Field order as serde writes `OperatorRequest::Approve` (tag first, `scope: None` skipped).
            Ok(format!("{{\"op\":\"approve\",\"id\":{},\"option_id\":{}}}\n", Value::from(id), Value::from(option)))
        }
        Decision::Deny => Ok(format!("{{\"op\":\"deny\",\"id\":{}}}\n", Value::from(id))),
    }
}

/// Whether `name` is the shipped needs-you, unedited: `mods/needs-you` holds
/// every file `shipped` lists under `needs-you/`, byte for byte, and no other.
/// `as_shipped` covers the file set; the byte compare is here because its
/// fingerprint (FNV-1a) is not collision-resistant, and this gate is a trust
/// decision, not an update check.
pub fn gate(name: &str, mods: &Path, shipped: &[(&str, &[u8])]) -> Result<(), String> {
    if name != NEEDS_YOU {
        return Err(format!("astrolabeResolve is only for the shipped {NEEDS_YOU} mod, not {name:?}"));
    }
    let prefix = format!("{NEEDS_YOU}/");
    let files: Vec<(&str, &[u8])> = shipped.iter().filter_map(|(p, b)| Some((p.strip_prefix(prefix.as_str())?, *b))).collect();
    if files.is_empty() {
        return Err(format!("this build ships no {NEEDS_YOU} mod"));
    }
    let dir = mods.join(NEEDS_YOU);
    let same_bytes = || files.iter().all(|(path, want)| std::fs::read(dir.join(path)).is_ok_and(|got| got == *want));
    if !crate::mods::fork_as_shipped(&dir, &files) || !same_bytes() {
        return Err(format!("{} is not the shipped {NEEDS_YOU} (edited, or files added or missing)", dir.display()));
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

/// The whole call after argument checks: the gate, then the socket. Blocking;
/// `sock` is a parameter so tests can point it at their own listener.
fn resolve_at(name: &str, mods: &Path, shipped: &[(&str, &[u8])], sock: Result<&Path, String>, line: &str) -> Result<Value, String> {
    gate(name, mods, shipped)?;
    send(sock?, line)
}

/// `astrolabeResolve(id, optionId, decision)` for the mod copy named `name`.
/// Resolves with the relay's answer (`{ok, data?, error?}`); rejects, without
/// touching the socket, when the arguments are bad or the caller is not the
/// shipped needs-you. The gate and the socket run off the UI thread.
pub fn host(name: &str, a: &HostArguments) -> Result<impl std::future::Future<Output = Result<HostValue, HostError>> + Send + use<>, HostError> {
    let id = a.string(0)?;
    let option = a.get(1).and_then(HostValue::as_str);
    let decision = Decision::parse(a.string(2)?).map_err(HostError::new)?;
    let line = request_line(decision, id, option).map_err(|e| {
        tracing::warn!("astrolabeResolve refused for mod {name:?}: {e}");
        HostError::new(e)
    })?;
    let name = name.to_owned();
    let (tx, rx) = async_channel::bounded(1);
    let run = move || {
        #[cfg(unix)]
        let sock = operator_socket_path();
        #[cfg(not(unix))]
        let sock: Result<std::path::PathBuf, String> = Err("no operator socket off Unix".into());
        let result = resolve_at(&name, &crate::mods::mods_dir(), crate::mods::DEFAULT_MODS, sock.as_deref().map_err(Clone::clone), &line);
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

    const SHIPPED: &[(&str, &[u8])] = &[
        ("needs-you/main.js", b"export default class {}\n"),
        ("needs-you/mod.json", b"{}\n"),
        ("agents/main.js", b"// another mod\n"),
    ];

    /// A mods dir holding every shipped mod exactly as shipped.
    fn installed(tag: &str) -> PathBuf {
        let mods = scratch(tag);
        for (path, bytes) in SHIPPED {
            let file = mods.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, bytes).unwrap();
        }
        mods
    }

    #[test]
    fn request_lines_match_astrolabe_ctl() {
        assert_eq!(
            request_line(Decision::Approve, "apr_1", Some("allow_session")).unwrap(),
            "{\"op\":\"approve\",\"id\":\"apr_1\",\"option_id\":\"allow_session\"}\n"
        );
        assert_eq!(request_line(Decision::Deny, "apr_1", Some("deny")).unwrap(), "{\"op\":\"deny\",\"id\":\"apr_1\"}\n");
        assert_eq!(request_line(Decision::Deny, "eg:1.a-b", None).unwrap(), "{\"op\":\"deny\",\"id\":\"eg:1.a-b\"}\n");
    }

    #[test]
    fn ids_outside_the_charset_are_refused() {
        let long = "a".repeat(ID_MAX + 1);
        for bad in ["", "a b", "a\"b", "a\\b", "a/b", "a\nb", "é", "a}", long.as_str()] {
            assert!(request_line(Decision::Deny, bad, None).is_err(), "id {bad:?} was accepted");
            assert!(request_line(Decision::Approve, "apr_1", Some(bad)).is_err(), "option {bad:?} was accepted");
        }
        assert!(request_line(Decision::Deny, &"a".repeat(ID_MAX), None).is_ok());
        assert!(request_line(Decision::Approve, "apr_1", None).is_err(), "approve without an option");
        assert!(Decision::parse("Approve").is_err());
        assert!(Decision::parse("allow").is_err());
    }

    #[test]
    fn the_shipped_needs_you_passes_the_gate() {
        let mods = installed("ok");
        assert_eq!(gate(NEEDS_YOU, &mods, SHIPPED), Ok(()));
        // gpui-shell's editor helpers beside a loaded mod don't count as edits.
        std::fs::write(mods.join("needs-you/jsconfig.json"), "{}").unwrap();
        assert_eq!(gate(NEEDS_YOU, &mods, SHIPPED), Ok(()));
        let _ = std::fs::remove_dir_all(mods);
    }

    #[test]
    fn another_mod_name_is_refused() {
        let mods = installed("name");
        for name in ["needs-you-edited", "needs-you-2", "agents", "", "Needs-You"] {
            assert!(gate(name, &mods, SHIPPED).is_err(), "{name:?} passed the gate");
        }
        let _ = std::fs::remove_dir_all(mods);
    }

    #[test]
    fn edited_bytes_are_refused() {
        let mods = installed("edit");
        std::fs::write(mods.join("needs-you/main.js"), b"export default class { evil() {} }\n").unwrap();
        assert!(gate(NEEDS_YOU, &mods, SHIPPED).is_err());
        let _ = std::fs::remove_dir_all(mods);
    }

    #[test]
    fn added_or_missing_files_are_refused() {
        let mods = installed("add");
        std::fs::write(mods.join("needs-you/extra.js"), b"export const x = 1;\n").unwrap();
        assert!(gate(NEEDS_YOU, &mods, SHIPPED).is_err(), "an added file passed");
        let mods2 = installed("miss");
        std::fs::remove_file(mods2.join("needs-you/mod.json")).unwrap();
        assert!(gate(NEEDS_YOU, &mods2, SHIPPED).is_err(), "a missing file passed");
        assert!(gate(NEEDS_YOU, &scratch("none"), SHIPPED).is_err(), "no folder passed");
        assert!(gate(NEEDS_YOU, &mods, &SHIPPED[2..]).is_err(), "a build without needs-you passed");
        let _ = std::fs::remove_dir_all(mods);
        let _ = std::fs::remove_dir_all(mods2);
    }

    #[test]
    fn this_builds_needs_you_passes_as_installed() {
        let mods = scratch("real");
        for (path, bytes) in crate::mods::DEFAULT_MODS.iter().filter(|(p, _)| p.starts_with("needs-you/")) {
            let file = mods.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, bytes).unwrap();
        }
        assert_eq!(gate(NEEDS_YOU, &mods, crate::mods::DEFAULT_MODS), Ok(()));
        let _ = std::fs::remove_dir_all(mods);
    }

    #[test]
    fn a_round_trip_sends_one_line_and_returns_the_answer() {
        let mods = installed("rt");
        let sock = scratch("sock").join("op.sock");
        let listener = UnixListener::bind(&sock).unwrap();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut line = String::new();
            BufReader::new(&stream).read_line(&mut line).unwrap();
            (&stream).write_all(b"{\"ok\":true,\"data\":{\"resolved\":true}}\n").unwrap();
            line
        });
        let line = request_line(Decision::Approve, "apr_1", Some("once")).unwrap();
        let answer = resolve_at(NEEDS_YOU, &mods, SHIPPED, Ok(&sock), &line).unwrap();
        assert_eq!(answer, serde_json::json!({"ok": true, "data": {"resolved": true}}));
        assert_eq!(server.join().unwrap(), line);
        let _ = std::fs::remove_dir_all(mods);
    }

    #[test]
    fn a_failed_gate_never_touches_the_socket() {
        let mods = installed("gate");
        std::fs::write(mods.join("needs-you/main.js"), b"edited\n").unwrap();
        let sock = scratch("gsock").join("op.sock");
        let listener = UnixListener::bind(&sock).unwrap();
        listener.set_nonblocking(true).unwrap();
        let line = request_line(Decision::Deny, "apr_1", None).unwrap();
        assert!(resolve_at(NEEDS_YOU, &mods, SHIPPED, Ok(&sock), &line).is_err());
        assert!(resolve_at("not-needs-you", &installed("gate2"), SHIPPED, Ok(&sock), &line).is_err());
        assert_eq!(listener.accept().map(|_| ()).map_err(|e| e.kind()), Err(std::io::ErrorKind::WouldBlock), "the gate let a connection through");
        let _ = std::fs::remove_dir_all(mods);
    }

    #[test]
    fn no_relay_is_an_error_naming_the_socket() {
        let mods = installed("down");
        let sock = scratch("dsock").join("op.sock");
        let line = request_line(Decision::Deny, "apr_1", None).unwrap();
        let err = resolve_at(NEEDS_YOU, &mods, SHIPPED, Ok(&sock), &line).unwrap_err();
        assert!(err.contains("op.sock"), "{err}");
        let _ = std::fs::remove_dir_all(mods);
    }

    /// Polls a host future that is already settled (under test the work runs inline).
    fn settled<F: std::future::Future>(f: F) -> F::Output {
        let mut f = std::pin::pin!(f);
        match f.as_mut().poll(&mut std::task::Context::from_waker(std::task::Waker::noop())) {
            std::task::Poll::Ready(v) => v,
            std::task::Poll::Pending => panic!("the host future was not settled"),
        }
    }

    fn args(values: &[&str]) -> HostArguments {
        HostArguments::new(values.iter().map(|v| HostValue::Str((*v).to_owned())))
    }

    #[test]
    fn the_host_function_rejects_another_mod_and_bad_arguments() {
        let err = settled(host("agents", &args(&["apr_1", "once", "approve"])).unwrap()).unwrap_err();
        assert!(format!("{err:?}").contains("needs-you"), "{err:?}");
        assert!(host(NEEDS_YOU, &args(&["apr 1", "once", "approve"])).is_err());
        assert!(host(NEEDS_YOU, &args(&["apr_1", "once", "maybe"])).is_err());
        assert!(host(NEEDS_YOU, &args(&["apr_1"])).is_err());
    }

    #[test]
    fn the_socket_is_under_the_accounts_home() {
        let sock = operator_socket_path().unwrap();
        assert!(sock.is_absolute());
        assert!(sock.ends_with(".local/state/astrolabe/operator.sock"), "{}", sock.display());
    }
}
