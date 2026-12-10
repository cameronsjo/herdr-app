use astrolabe_relay::http::{HttpState, build_router};
use astrolabe_relay::relay;
use std::fs::{self, File, OpenOptions};
use std::net::SocketAddr;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::net::{TcpListener, UnixListener};
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::mpsc;

fn state_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("ASTROLABE_STATE_DIR") {
        return PathBuf::from(dir);
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    PathBuf::from(home).join(".local/state/astrolabe")
}

/// Short approval TTLs for manual testing. Test and debug builds only; a release relay never
/// reads it.
#[cfg(any(test, debug_assertions))]
fn approval_ttl_override() -> Option<Duration> {
    let raw = std::env::var("ASTROLABE_APPROVAL_TTL_MS").ok()?;
    match raw.parse::<u64>() {
        Ok(ms) if ms > 0 => Some(Duration::from_millis(ms)),
        _ => {
            eprintln!(
                "[astrolabe-relay] ignoring ASTROLABE_APPROVAL_TTL_MS={raw:?}: expected a positive integer"
            );
            None
        }
    }
}

#[cfg(not(any(test, debug_assertions)))]
fn approval_ttl_override() -> Option<Duration> {
    None
}

/// Takes the single-instance lock (`relay.lock`, mode 0600, `flock(LOCK_EX|LOCK_NB)`).
/// `Ok(None)` means another relay holds it. The returned file must live as long as the
/// process: closing it releases the lock.
fn acquire_single_instance_lock(dir: &Path) -> std::io::Result<Option<File>> {
    let path = dir.join("relay.lock");
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(&path)?;
    // SAFETY: the fd belongs to `file`, which is open for the duration of the call.
    let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if rc == 0 {
        return Ok(Some(file));
    }
    let err = std::io::Error::last_os_error();
    if err.raw_os_error() == Some(libc::EWOULDBLOCK) {
        return Ok(None);
    }
    Err(err)
}

/// Logs an `accept()` error and reports whether it is fatal. A transient one (aborted
/// connection, fd or memory pressure) backs off briefly and the relay keeps serving.
async fn accept_failed(socket: &str, err: &std::io::Error) -> bool {
    if relay::accept_error_is_fatal(err) {
        eprintln!(
            "[astrolabe-relay] accept on {socket} failed fatally; shutting down. Error: {err}"
        );
        return true;
    }
    eprintln!("[astrolabe-relay] accept on {socket} failed; retrying in 100 ms. Error: {err}");
    tokio::time::sleep(Duration::from_millis(100)).await;
    false
}

/// Why the serve loop ended. Every reason runs the same clean shutdown; only the process exit
/// status differs (see `exit_status`).
#[derive(Debug, PartialEq, Eq)]
enum ExitReason {
    Signal,
    OperatorStop,
    Idle,
    /// An `accept()` on the named listener failed in a way that leaves it unusable.
    FatalAccept(&'static str),
}

/// The process result for a finished serve loop. A requested stop, a signal and an idle exit
/// are successful (exit 0), and the launchd agent (`KeepAlive` `SuccessfulExit=false`) leaves
/// the relay down. A listener the relay can no longer accept on is a failure (exit 1), so launchd
/// starts a fresh relay instead of leaving a daemon that serves nothing.
fn exit_status(reason: &ExitReason) -> Result<(), Box<dyn std::error::Error>> {
    match reason {
        ExitReason::Signal | ExitReason::OperatorStop | ExitReason::Idle => Ok(()),
        ExitReason::FatalAccept(socket) => Err(format!(
            "accept on {socket} failed fatally; exiting nonzero so a supervisor restarts the relay"
        )
        .into()),
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = state_dir();
    fs::create_dir_all(&dir)?;
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;

    // Before touching the sockets: a second relay must not unlink the live relay's sockets.
    let Some(_instance_lock) = acquire_single_instance_lock(&dir)? else {
        eprintln!(
            "[astrolabe-relay] relay already running (lock held on {}); exiting",
            dir.join("relay.lock").display()
        );
        return Ok(());
    };

    let op_sock = dir.join("operator.sock");
    if op_sock.exists() {
        let _ = fs::remove_file(&op_sock);
    }
    let egress_sock = dir.join("egress.sock");
    if egress_sock.exists() {
        let _ = fs::remove_file(&egress_sock);
    }

    // `hook.sock` (CAM-2611) is off unless ASTROLABE_HOOK_SOCK=1: until the app attributes
    // hook items to a terminal (H2), it would draw them with an Approve and claimed names.
    // A stale socket from a run that had it on is removed either way.
    let hook_sock = dir.join("hook.sock");
    if hook_sock.exists() {
        let _ = fs::remove_file(&hook_sock);
    }
    let hook_on = std::env::var("ASTROLABE_HOOK_SOCK").is_ok_and(|v| v == "1");

    let op_listener = UnixListener::bind(&op_sock)?;
    fs::set_permissions(&op_sock, fs::Permissions::from_mode(0o600))?;
    let egress_listener = UnixListener::bind(&egress_sock)?;
    fs::set_permissions(&egress_sock, fs::Permissions::from_mode(0o600))?;
    // The file mode is the only control on who may send operator requests off macOS, and the
    // first one on macOS: refuse to serve if it did not take.
    astrolabe_relay::peer_auth::verify_private_socket(&op_sock)?;
    astrolabe_relay::peer_auth::verify_private_socket(&egress_sock)?;
    let hook_listener = if hook_on {
        let l = UnixListener::bind(&hook_sock)?;
        fs::set_permissions(&hook_sock, fs::Permissions::from_mode(0o600))?;
        astrolabe_relay::peer_auth::verify_private_socket(&hook_sock)?;
        eprintln!("[astrolabe-relay] hook.sock on: {}", hook_sock.display());
        Some(l)
    } else {
        eprintln!("[astrolabe-relay] hook.sock off (set ASTROLABE_HOOK_SOCK=1 to serve it)");
        None
    };

    let port: u16 = std::env::var("ASTROLABE_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(48110);
    let idle_exit_secs: u64 = std::env::var("ASTROLABE_IDLE_EXIT_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(600);
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());

    // The operator's files in the 0700 state dir (allowed roots, CLAUDE_CONFIG_DIR) are read
    // by `binary_config`, never taken from the environment.
    // SAFETY: geteuid has no preconditions and cannot fail.
    let euid = unsafe { libc::geteuid() };
    let handles = relay::start(relay::binary_config(
        &dir,
        Path::new(&home),
        port,
        approval_ttl_override(),
        euid,
    ))?;
    let state = handles.state;
    let mut shutdown_rx = handles.shutdown_rx;
    {
        let st = state.lock().unwrap();
        eprintln!(
            "[astrolabe-relay] approver policy: approve/deny only from {:?}",
            st.approver_policy.allowed_exes()
        );
    }

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let tcp_listener = TcpListener::bind(addr).await?;
    let allowed_roots = vec![
        PathBuf::from(&home).join("Projects"),
        PathBuf::from(&home).join("Documents"),
    ];
    let web_dist_dir = std::env::var("ASTROLABE_WEB_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            // The web bundle sits beside the source this relay was built from.
            PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/dist"))
        });
    let textfold_addr =
        std::env::var("ASTROLABE_TEXTFOLD_ADDR").unwrap_or_else(|_| "127.0.0.1:8765".into());
    let (command_tx, mut command_rx) = mpsc::unbounded_channel();
    let router = {
        let st = state.lock().unwrap();
        build_router(HttpState {
            port,
            auth: Arc::clone(&st.auth),
            events_tx: st.events_tx.clone(),
            command_tx: Some(command_tx),
            event_log: st.event_log.clone(),
            allowed_roots,
            web_dist_dir,
            textfold_addr,
        })
    };
    let http_task = tokio::spawn(async move {
        if let Err(e) = axum::serve(tcp_listener, router).await {
            eprintln!("[astrolabe-relay] http server error: {e}");
        }
    });

    let state_for_commands = Arc::clone(&state);
    let command_task = tokio::spawn(async move {
        while let Some(cmd) = command_rx.recv().await {
            relay::handle_client_command(&state_for_commands, cmd).await;
        }
    });

    eprintln!(
        "[astrolabe-relay] listening on http://{addr}, {}, {}, and {} (idle_exit={}s)",
        op_sock.display(),
        egress_sock.display(),
        dir.join("session.sock").display(),
        idle_exit_secs
    );

    let mut idle_tick = tokio::time::interval(Duration::from_secs(30));
    idle_tick.tick().await;
    let mut sigterm = signal(SignalKind::terminate())?;

    // Every way out of this loop falls through to relay::shutdown below, so pending
    // approvals are always resolved (child_exit, deny) and recorded before exit.
    let reason = loop {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {
                eprintln!("[astrolabe-relay] shutting down (SIGINT)");
                break ExitReason::Signal;
            }
            _ = sigterm.recv() => {
                eprintln!("[astrolabe-relay] shutting down (SIGTERM)");
                break ExitReason::Signal;
            }
            _ = &mut shutdown_rx => {
                eprintln!("[astrolabe-relay] shutting down (operator stop)");
                break ExitReason::OperatorStop;
            }
            _ = idle_tick.tick(), if idle_exit_secs > 0 => {
                let should_exit = {
                    let st = state.lock().unwrap();
                    let live = st.runtime.lock().unwrap().active_count();
                    let pending = st.approvals.pending_count();
                    live == 0 && pending == 0 && st.last_activity.elapsed().as_secs() >= idle_exit_secs
                };
                if should_exit {
                    eprintln!("[astrolabe-relay] idle for {idle_exit_secs}s with 0 live sessions; exiting cleanly");
                    break ExitReason::Idle;
                }
            }
            res = op_listener.accept() => {
                let stream = match res {
                    Ok((stream, _)) => stream,
                    Err(e) => {
                        if accept_failed("operator.sock", &e).await {
                            break ExitReason::FatalAccept("operator.sock");
                        }
                        continue;
                    }
                };
                let st = Arc::clone(&state);
                tokio::spawn(async move {
                    if let Err(e) = relay::handle_operator_conn(stream, st).await {
                        eprintln!("[astrolabe-relay] operator conn error: {e}");
                    }
                });
            }
            res = async {
                match &hook_listener {
                    Some(l) => l.accept().await,
                    None => std::future::pending().await,
                }
            } => {
                let stream = match res {
                    Ok((stream, _)) => stream,
                    Err(e) => {
                        if accept_failed("hook.sock", &e).await {
                            break ExitReason::FatalAccept("hook.sock");
                        }
                        continue;
                    }
                };
                let st = Arc::clone(&state);
                tokio::spawn(async move {
                    if let Err(e) = relay::handle_hook_conn(stream, st).await {
                        eprintln!("[astrolabe-relay] hook conn error: {e}");
                    }
                });
            }
            res = egress_listener.accept() => {
                let stream = match res {
                    Ok((stream, _)) => stream,
                    Err(e) => {
                        if accept_failed("egress.sock", &e).await {
                            break ExitReason::FatalAccept("egress.sock");
                        }
                        continue;
                    }
                };
                let st = Arc::clone(&state);
                tokio::spawn(async move {
                    if let Err(e) = relay::handle_egress_conn(stream, st).await {
                        eprintln!("[astrolabe-relay] egress conn error: {e}");
                    }
                });
            }
        }
    };

    let started = Instant::now();
    let killed = relay::shutdown(&state).await;
    if killed > 0 {
        eprintln!(
            "[astrolabe-relay] terminated {killed} leaf session(s) in {} ms",
            started.elapsed().as_millis()
        );
    }
    http_task.abort();
    command_task.abort();
    for task in handles.tasks {
        task.abort();
    }
    let _ = fs::remove_file(&op_sock);
    let _ = fs::remove_file(&egress_sock);
    if hook_listener.is_some() {
        let _ = fs::remove_file(&hook_sock);
    }
    let _ = fs::remove_file(dir.join("session.sock"));
    exit_status(&reason)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fatal_accept_error_exits_nonzero() {
        for socket in ["operator.sock", "hook.sock", "egress.sock"] {
            let err = exit_status(&ExitReason::FatalAccept(socket))
                .expect_err("a fatal accept error must not read as a clean exit");
            assert!(err.to_string().contains(socket), "{err}");
        }
    }

    #[test]
    fn a_requested_stop_a_signal_and_an_idle_exit_are_clean() {
        for reason in [
            ExitReason::Signal,
            ExitReason::OperatorStop,
            ExitReason::Idle,
        ] {
            assert!(exit_status(&reason).is_ok(), "{reason:?}");
        }
    }
}
