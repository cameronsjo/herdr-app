//! FORK(astrolabe-session): Background Unix-socket NDJSON client for
//! `<passwd_home>/.local/state/astrolabe/session.sock`.
//!
//! Resolves the socket path from the password database (`astrolabe::state_dir`),
//! never `$HOME`. Uses `async_channel` to bridge background I/O into the GPUI
//! foreground event loop.

use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
};

use super::protocol::{SessionSocketFrame, SessionSocketRequest};

/// Inbound events delivered from the background socket thread to `SessionView`.
#[derive(Clone, Debug)]
pub enum ClientEvent {
    Frame(SessionSocketFrame),
    Reconnecting { attempt: u32, error: Option<String> },
    Error(String),
}

/// Handle held by `SessionView` to send requests and receive streamed frames.
pub struct SessionClient {
    cmd_tx: async_channel::Sender<SessionSocketRequest>,
    pub events: async_channel::Receiver<ClientEvent>,
    shutdown: Arc<AtomicBool>,
}

impl SessionClient {
    /// Spawns a background thread that connects to `session.sock`, subscribes
    /// to `session_id`, and streams frames until dropped.
    pub fn connect(session_id: String) -> Self {
        let (cmd_tx, cmd_rx) = async_channel::bounded::<SessionSocketRequest>(128);
        let (ev_tx, ev_rx) = async_channel::bounded::<ClientEvent>(2048);
        let shutdown = Arc::new(AtomicBool::new(false));
        let stop = shutdown.clone();

        std::thread::Builder::new()
            .name(format!("astrolabe-session-{session_id}"))
            .spawn(move || run_loop(session_id, cmd_rx, ev_tx, stop))
            .ok();

        Self { cmd_tx, events: ev_rx, shutdown }
    }

    /// Enqueues a `SessionSocketRequest` for immediate transmission.
    pub fn send(&self, req: SessionSocketRequest) {
        let _ = self.cmd_tx.try_send(req);
    }
}

impl Drop for SessionClient {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
        self.cmd_tx.close();
    }
}

/// Resolves `<passwd_home>/.local/state/astrolabe/session.sock` (never `$HOME`).
#[cfg(unix)]
pub fn session_socket_path() -> Result<std::path::PathBuf, String> {
    crate::fork::astrolabe::state_dir().map(|dir| dir.join("session.sock"))
}

#[cfg(unix)]
fn run_loop(
    session_id: String,
    cmd_rx: async_channel::Receiver<SessionSocketRequest>,
    ev_tx: async_channel::Sender<ClientEvent>,
    shutdown: Arc<AtomicBool>,
) {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixStream;
    use std::time::Duration;

    let sock = match session_socket_path() {
        Ok(p) => p,
        Err(e) => {
            let _ = ev_tx.send_blocking(ClientEvent::Error(e));
            return;
        }
    };

    let last_seq = Arc::new(AtomicU64::new(0));
    let mut attempt: u32 = 0;

    while !shutdown.load(Ordering::Relaxed) {
        match UnixStream::connect(&sock) {
            Ok(stream) => {
                // On macOS, verify the listener is the account's astrolabe-relay.
                #[cfg(target_os = "macos")]
                if let Err(e) = crate::fork::astrolabe::relay_exe()
                    .and_then(|want| crate::fork::astrolabe::peer_exe(&stream).and_then(|got| crate::fork::astrolabe::peer_allowed(&got, &want)))
                {
                    attempt = attempt.saturating_add(1);
                    let _ = ev_tx.send_blocking(ClientEvent::Reconnecting { attempt, error: Some(e) });
                    let delay = Duration::from_millis((200u64 << attempt.min(5)).min(5000));
                    std::thread::sleep(delay);
                    continue;
                }

                attempt = 0;
                let sub = SessionSocketRequest::Subscribe {
                    session_id: session_id.clone(),
                    last_seq: last_seq.load(Ordering::Relaxed),
                };
                if let Ok(line) = serde_json::to_string(&sub) {
                    if (&stream).write_all(format!("{line}\n").as_bytes()).is_err() {
                        continue;
                    }
                }

                // Spawn a writer helper on a cloned fd so outbound commands flush
                // immediately while this thread blocks on inbound NDJSON reads.
                let writer_stop = Arc::new(AtomicBool::new(false));
                let writer_handle = stream.try_clone().ok().map(|mut wstream| {
                    let rx = cmd_rx.clone();
                    let wstop = writer_stop.clone();
                    let gstop = shutdown.clone();
                    std::thread::spawn(move || {
                        while !wstop.load(Ordering::Relaxed) && !gstop.load(Ordering::Relaxed) {
                            match rx.recv_blocking() {
                                Ok(req) => {
                                    if let Ok(line) = serde_json::to_string(&req) {
                                        if wstream.write_all(format!("{line}\n").as_bytes()).is_err() {
                                            break;
                                        }
                                    }
                                }
                                Err(_) => break,
                            }
                        }
                    })
                });

                let mut reader = BufReader::new(stream);
                let mut buf = String::new();
                loop {
                    buf.clear();
                    match reader.read_line(&mut buf) {
                        Ok(0) => break, // EOF
                        Ok(_) => {
                            let trimmed = buf.trim();
                            if trimmed.is_empty() {
                                continue;
                            }
                            if let Ok(frame) = serde_json::from_str::<SessionSocketFrame>(trimmed) {
                                match &frame {
                                    SessionSocketFrame::Seed { latest_seq, .. }
                                    | SessionSocketFrame::Reseed { latest_seq, .. } => {
                                        last_seq.store(*latest_seq, Ordering::Relaxed);
                                    }
                                    SessionSocketFrame::Live { seq, .. } => {
                                        last_seq.fetch_max(*seq, Ordering::Relaxed);
                                    }
                                    SessionSocketFrame::Event { event } => {
                                        last_seq.fetch_max(event.seq, Ordering::Relaxed);
                                    }
                                    _ => {}
                                }
                                if ev_tx.send_blocking(ClientEvent::Frame(frame)).is_err() {
                                    shutdown.store(true, Ordering::Relaxed);
                                    break;
                                }
                            }
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                        Err(_) => break,
                    }
                }

                writer_stop.store(true, Ordering::Relaxed);
                drop(writer_handle);
            }
            Err(e) => {
                attempt = attempt.saturating_add(1);
                let _ = ev_tx.send_blocking(ClientEvent::Reconnecting {
                    attempt,
                    error: Some(format!("session.sock unavailable: {e}")),
                });
                let delay = Duration::from_millis((200u64 << attempt.min(5)).min(5000));
                std::thread::sleep(delay);
            }
        }
    }
}

#[cfg(not(unix))]
fn run_loop(
    _session_id: String,
    _cmd_rx: async_channel::Receiver<SessionSocketRequest>,
    ev_tx: async_channel::Sender<ClientEvent>,
    _shutdown: Arc<AtomicBool>,
) {
    let _ = ev_tx.send_blocking(ClientEvent::Error("Astrolabe sessions require macOS or Linux".into()));
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn session_socket_is_under_accounts_passwd_home() {
        let sock = session_socket_path().unwrap();
        assert!(sock.is_absolute());
        assert!(sock.ends_with(".local/state/astrolabe/session.sock"), "{}", sock.display());
    }
}
