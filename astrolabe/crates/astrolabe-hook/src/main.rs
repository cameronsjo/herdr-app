//! `astrolabe-hook claude` and `astrolabe-hook codex`: Claude Code's and Codex CLI's
//! `PermissionRequest` hook. It asks the relay over `hook.sock` and prints the operator's
//! answer from herdr-app (CAM-2611 A3, H6). Both agents send the same payload fields this
//! reads and take the same output shape (the P0 probe).
//!
//! Every failure prints nothing and exits 0. The agent then keeps its own prompt, which it
//! shows beside the hook anyway (the P0 probe), so a broken or absent relay never blocks the
//! agent and is never an allow. Only an allow, or a deny with a message, is ever printed:
//! never a permission update, a changed input, a mode change or an interrupt.

use astrolabe_protocol::{
    HOOK_ALLOW, HOOK_DENY, HookHarness, HookRequest, HookResponse, hook_tools, last_lines,
    tool_input_sha256,
};
use serde_json::{Value, json};
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Longest hook payload read from stdin. Longer: no decision.
const STDIN_MAX: u64 = 1 << 20;
/// How much of the end of the transcript is read for the agent's last words.
const TRANSCRIPT_TAIL_BYTES: u64 = 256 * 1024;
/// Longest answer line read from the relay.
const ANSWER_MAX: usize = 64 * 1024;
/// Connecting to the relay.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(2);
/// The longest the hook waits for an answer: below the 600 s hook `timeout` the settings
/// snippet sets, and above the relay's 580 s item life.
const DEFAULT_DEADLINE: Duration = Duration::from_secs(590);

/// The deny message the agent shows the model; the operator's reason follows when given.
/// The same words as the relay's own deny for relay sessions.
const DENY_MESSAGE: &str = "Denied by the operator via Astrolabe";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let harness = match args.as_slice() {
        [a] if a == "claude" => HookHarness::Claude,
        [a] if a == "codex" => HookHarness::Codex,
        _ => {
            eprintln!(
                "usage: astrolabe-hook claude|codex   (Claude Code or Codex CLI PermissionRequest hook; reads the payload on stdin)"
            );
            std::process::exit(2);
        }
    };
    let mut input = Vec::new();
    if std::io::stdin()
        .take(STDIN_MAX + 1)
        .read_to_end(&mut input)
        .is_err()
        || input.len() as u64 > STDIN_MAX
    {
        log("payload unread or over 1 MiB; no decision");
        return;
    }
    let Some(env) = Env::from_process() else {
        log("no ASTROLABE_STATE_DIR and no HOME; no decision");
        return;
    };
    if let Some(out) = run(harness, &input, &env) {
        let mut stdout = std::io::stdout().lock();
        let _ = writeln!(stdout, "{out}");
        let _ = stdout.flush();
    }
}

/// What the hook reads from its environment, kept apart so tests can set it.
pub struct Env {
    pub socket: PathBuf,
    pub terminal_claim: Option<String>,
    pub deadline: Duration,
}

impl Env {
    /// `None` with neither `ASTROLABE_STATE_DIR` nor `HOME`: the relay's `/tmp` fallback is
    /// a shared folder, and this is the side that would print an allow.
    fn from_process() -> Option<Self> {
        let state_dir = match std::env::var("ASTROLABE_STATE_DIR") {
            Ok(dir) if !dir.is_empty() => PathBuf::from(dir),
            _ => PathBuf::from(std::env::var("HOME").ok().filter(|h| !h.is_empty())?)
                .join(".local/state/astrolabe"),
        };
        let deadline = std::env::var("ASTROLABE_HOOK_DEADLINE_MS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .map(Duration::from_millis)
            .filter(|d| *d <= DEFAULT_DEADLINE)
            .unwrap_or(DEFAULT_DEADLINE);
        Some(Self {
            socket: state_dir.join("hook.sock"),
            terminal_claim: std::env::var("HC_TERMINAL_ID")
                .ok()
                .filter(|v| !v.is_empty()),
            deadline,
        })
    }
}

fn log(msg: &str) {
    eprintln!("[astrolabe-hook] {msg}");
}

/// The whole hook: the line to print, or `None` for no decision.
pub fn run(harness: HookHarness, payload: &[u8], env: &Env) -> Option<String> {
    let payload: Value = match serde_json::from_slice(payload) {
        Ok(v) => v,
        Err(e) => {
            log(&format!("payload is not JSON; no decision. Error: {e}"));
            return None;
        }
    };
    let req = request_from_payload(harness, &payload, env)?;
    let sha = tool_input_sha256(&req.tool_input);
    let resp = ask(&env.socket, &req, env.deadline)?;
    output_for(&req.req_id, &sha, &resp)
}

/// The relay request for a Claude Code or Codex `PermissionRequest` payload, or `None` when
/// the hook should stay out (another event, a tool `harness` does not gate, a missing field).
/// A Codex request carries no transcript lines: its rollout format is not known well enough
/// to read the agent's last words from it.
pub fn request_from_payload(
    harness: HookHarness,
    payload: &Value,
    env: &Env,
) -> Option<HookRequest> {
    let s = |k: &str| payload.get(k).and_then(Value::as_str).map(str::to_string);
    if s("hook_event_name").as_deref() != Some("PermissionRequest") {
        log("not a PermissionRequest payload; no decision");
        return None;
    }
    let tool_name = s("tool_name")?;
    if !hook_tools(harness).contains(&tool_name.as_str()) {
        return None;
    }
    let tool_input = payload.get("tool_input")?.clone();
    let cwd = s("cwd").filter(|c| !c.is_empty())?;
    // Only what the card shows: the relay keeps the same 3 cleaned lines, so a long message
    // never pushes the request past the relay's line limit.
    let transcript_tail = match harness {
        HookHarness::Claude => s("transcript_path")
            .map(|p| last_lines(&last_assistant_text(Path::new(&p)).join("\n")))
            .unwrap_or_default(),
        HookHarness::Codex => Vec::new(),
    };
    Some(HookRequest {
        req_id: new_req_id(),
        harness,
        tool_name,
        tool_input,
        cwd,
        agent_session_id: s("session_id").unwrap_or_default(),
        agent_type: s("agent_type"),
        terminal_claim: env.terminal_claim.clone(),
        transcript_tail,
    })
}

/// A request id unlikely to repeat: time, pid, and a stack address.
fn new_req_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let marker = 0u8;
    format!(
        "hook-{nanos:x}-{:x}-{:x}",
        std::process::id(),
        &marker as *const u8 as usize & 0xffff
    )
}

/// The text of the main agent's last assistant message in the current turn of a Claude Code
/// transcript, as lines: nothing from before the person's latest prompt, so the card never
/// shows an earlier turn's words. Reads at most the file's last 256 KiB; subagent
/// (sidechain) messages are skipped. Anything unreadable, or not a regular file, gives no
/// lines (checked before opening, and opened non-blocking, so a FIFO can't hang the hook).
pub fn last_assistant_text(path: &Path) -> Vec<String> {
    use std::os::unix::fs::OpenOptionsExt;
    if !std::fs::metadata(path).is_ok_and(|m| m.is_file()) {
        return Vec::new();
    }
    let Ok(mut f) = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(O_NONBLOCK)
        .open(path)
    else {
        return Vec::new();
    };
    let Ok(meta) = f.metadata() else {
        return Vec::new();
    };
    if !meta.is_file() {
        return Vec::new();
    }
    let start = meta.len().saturating_sub(TRANSCRIPT_TAIL_BYTES);
    if f.seek(SeekFrom::Start(start)).is_err() {
        return Vec::new();
    }
    let mut buf = Vec::new();
    if f.take(TRANSCRIPT_TAIL_BYTES).read_to_end(&mut buf).is_err() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&buf);
    for line in text.lines().rev() {
        // Cheap pre-filter before full JSON Value parsing: only non-sidechain
        // `assistant` or `user` lines can produce text or stop the scan.
        if (!line.contains("\"assistant\"") && !line.contains("\"user\""))
            || line.contains("\"isSidechain\":true")
        {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if v.get("isSidechain").and_then(Value::as_bool) != Some(true) && is_prompt(&v) {
            break;
        }
        if v.get("type").and_then(Value::as_str) != Some("assistant")
            || v.get("isSidechain").and_then(Value::as_bool) == Some(true)
        {
            continue;
        }
        let words: Vec<&str> = v
            .pointer("/message/content")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|b| b.get("type").and_then(Value::as_str) == Some("text"))
            .filter_map(|b| b.get("text").and_then(Value::as_str))
            .collect();
        if !words.is_empty() {
            return words.join("\n").lines().map(str::to_string).collect();
        }
    }
    Vec::new()
}

/// A person's prompt: a `user` line whose content is text, not a tool result.
fn is_prompt(v: &Value) -> bool {
    if v.get("type").and_then(Value::as_str) != Some("user") {
        return false;
    }
    match v.pointer("/message/content") {
        Some(Value::String(_)) => true,
        Some(Value::Array(blocks)) => blocks
            .iter()
            .all(|b| b.get("type").and_then(Value::as_str) != Some("tool_result")),
        _ => false,
    }
}

/// `O_NONBLOCK` without a libc dependency.
#[cfg(any(target_os = "macos", target_os = "freebsd", target_os = "openbsd"))]
const O_NONBLOCK: i32 = 0x0004;
#[cfg(not(any(target_os = "macos", target_os = "freebsd", target_os = "openbsd")))]
const O_NONBLOCK: i32 = 0o4000;

/// Sends `req` and waits for one answer line, until `deadline`.
pub fn ask(socket: &Path, req: &HookRequest, deadline: Duration) -> Option<HookResponse> {
    let started = Instant::now();
    let stream = match connect(socket) {
        Ok(s) => s,
        Err(e) => {
            log(&format!(
                "relay not reached at {}; no decision. Error: {e}",
                socket.display()
            ));
            return None;
        }
    };
    let line = serde_json::to_string(req).ok()? + "\n";
    let _ = stream.set_write_timeout(Some(CONNECT_TIMEOUT));
    if let Err(e) = (&stream).write_all(line.as_bytes()) {
        log(&format!("request not sent; no decision. Error: {e}"));
        return None;
    }
    // One read at a time, each with only the time left, so the whole wait ends at the
    // deadline however the bytes arrive.
    let mut answer = Vec::new();
    let mut chunk = [0u8; 4096];
    while !answer.contains(&b'\n') {
        let left = deadline.saturating_sub(started.elapsed());
        if left.is_zero() || stream.set_read_timeout(Some(left)).is_err() {
            log("no answer before the deadline; no decision");
            return None;
        }
        match (&stream).read(&mut chunk) {
            Ok(0) => {
                log("relay closed without an answer; no decision");
                return None;
            }
            Ok(n) if answer.len() + n <= ANSWER_MAX => answer.extend_from_slice(&chunk[..n]),
            Ok(_) => {
                log("answer over 64 KiB; no decision");
                return None;
            }
            Err(e) => {
                log(&format!(
                    "no answer before the deadline; no decision. Error: {e}"
                ));
                return None;
            }
        }
    }
    let line = answer.split(|b| *b == b'\n').next().unwrap_or_default();
    match serde_json::from_slice(line) {
        Ok(r) => Some(r),
        Err(e) => {
            log(&format!("answer unreadable; no decision. Error: {e}"));
            None
        }
    }
}

/// Connects with [`CONNECT_TIMEOUT`]. A Unix socket connect does not block on a listening
/// relay, so the timeout only guards a wedged one, by running the connect on a thread.
fn connect(socket: &Path) -> std::io::Result<UnixStream> {
    let (tx, rx) = std::sync::mpsc::channel();
    let path = socket.to_path_buf();
    std::thread::spawn(move || {
        let _ = tx.send(UnixStream::connect(path));
    });
    rx.recv_timeout(CONNECT_TIMEOUT)
        .unwrap_or_else(|_| Err(std::io::Error::other("connect timed out")))
}

/// What to print for the relay's answer: an allow or a deny for exactly this request and
/// input, or `None`. An answer naming another request or another input is ignored.
pub fn output_for(req_id: &str, input_sha256: &str, resp: &HookResponse) -> Option<String> {
    if resp.req_id != req_id || resp.input_sha256 != input_sha256 {
        if !resp.req_id.is_empty() {
            log("answer is for another request or input; no decision");
        }
        return None;
    }
    let decision = match resp.decision.as_str() {
        HOOK_ALLOW => json!({"behavior": "allow"}),
        HOOK_DENY => {
            let message = match resp.reason.as_deref().map(str::trim) {
                Some(r) if !r.is_empty() => format!("{DENY_MESSAGE}. The operator's reason: {r}"),
                _ => format!("{DENY_MESSAGE}."),
            };
            json!({"behavior": "deny", "message": message})
        }
        _ => return None,
    };
    Some(
        json!({
            "hookSpecificOutput": {
                "hookEventName": "PermissionRequest",
                "decision": decision
            }
        })
        .to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env() -> Env {
        Env {
            socket: PathBuf::from("/nonexistent/hook.sock"),
            terminal_claim: Some("t1".into()),
            deadline: Duration::from_secs(1),
        }
    }

    fn payload(tool: &str) -> Value {
        json!({
            "session_id": "7c80",
            "cwd": "/w",
            "hook_event_name": "PermissionRequest",
            "tool_name": tool,
            "tool_input": {"command": "touch probe", "description": "make a file"},
            "permission_suggestions": [{"type": "setMode", "mode": "acceptEdits"}]
        })
    }

    #[test]
    fn a_gated_tool_becomes_a_request_and_others_stay_out() {
        let req = request_from_payload(HookHarness::Claude, &payload("Bash"), &env()).unwrap();
        assert_eq!(req.tool_name, "Bash");
        assert_eq!(req.cwd, "/w");
        assert_eq!(req.agent_session_id, "7c80");
        assert_eq!(req.terminal_claim.as_deref(), Some("t1"));
        assert_eq!(req.tool_input["command"], "touch probe");
        assert!(request_from_payload(HookHarness::Claude, &payload("Read"), &env()).is_none());
        let mut p = payload("Bash");
        p["hook_event_name"] = json!("PreToolUse");
        assert!(request_from_payload(HookHarness::Claude, &p, &env()).is_none());
        let mut p = payload("Bash");
        p["cwd"] = json!("");
        assert!(request_from_payload(HookHarness::Claude, &p, &env()).is_none());
    }

    #[test]
    fn a_codex_payload_gates_bash_only_and_sends_no_lines() {
        let mut p = payload("Bash");
        p["turn_id"] = json!("01a2");
        p["model"] = json!("gpt");
        p["transcript_path"] = json!("/nonexistent/rollout.jsonl");
        let req = request_from_payload(HookHarness::Codex, &p, &env()).unwrap();
        assert_eq!(req.harness, HookHarness::Codex);
        assert_eq!(req.agent_session_id, "7c80");
        assert_eq!(req.terminal_claim.as_deref(), Some("t1"));
        assert!(req.transcript_tail.is_empty());
        for tool in ["Edit", "Write", "WebFetch", "Read"] {
            assert!(
                request_from_payload(HookHarness::Codex, &payload(tool), &env()).is_none(),
                "{tool}"
            );
        }
    }

    #[test]
    fn only_a_matching_allow_or_deny_prints_and_never_anything_else() {
        let resp = |d: &str, reason: Option<&str>| HookResponse {
            req_id: "r".into(),
            decision: d.into(),
            input_sha256: "h".into(),
            reason: reason.map(str::to_string),
        };
        let allow: Value =
            serde_json::from_str(&output_for("r", "h", &resp("allow", None)).unwrap()).unwrap();
        assert_eq!(
            allow,
            json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": {"behavior": "allow"}}})
        );
        let deny: Value = serde_json::from_str(
            &output_for("r", "h", &resp("deny", Some("use the test db"))).unwrap(),
        )
        .unwrap();
        assert_eq!(deny["hookSpecificOutput"]["decision"]["behavior"], "deny");
        assert_eq!(
            deny["hookSpecificOutput"]["decision"]["message"],
            "Denied by the operator via Astrolabe. The operator's reason: use the test db"
        );
        assert!(output_for("r", "h", &resp("none", None)).is_none());
        assert!(output_for("r", "h", &resp("ALLOW", None)).is_none());
        assert!(output_for("other", "h", &resp("allow", None)).is_none());
        assert!(output_for("r", "other", &resp("allow", None)).is_none());
    }

    #[test]
    fn no_relay_means_no_decision() {
        let input = serde_json::to_vec(&payload("Bash")).unwrap();
        assert_eq!(run(HookHarness::Claude, &input, &env()), None);
        assert_eq!(run(HookHarness::Claude, b"not json", &env()), None);
    }

    #[test]
    fn the_transcript_gives_the_main_agents_last_text() {
        let dir = std::env::temp_dir().join(format!("ahook-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.jsonl");
        let lines = [
            json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "old words"}]}}),
            json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "Making the file.\nNow."}, {"type": "tool_use", "name": "Bash"}]}}),
            json!({"type": "assistant", "isSidechain": true, "message": {"content": [{"type": "text", "text": "subagent words"}]}}),
            json!({"type": "user", "message": {"content": [{"type": "tool_result", "content": "ok"}]}}),
            json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "name": "Bash"}]}}),
        ];
        let body: String = lines.iter().map(|l| l.to_string() + "\n").collect();
        std::fs::write(&path, &body).unwrap();
        assert_eq!(last_assistant_text(&path), ["Making the file.", "Now."]);
        // A new prompt starts a new turn: the earlier turn's words are not shown.
        let prompt = json!({"type": "user", "message": {"content": "now delete it"}});
        let call = json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "name": "Bash"}]}});
        std::fs::write(&path, format!("{body}{prompt}\n{call}\n")).unwrap();
        assert!(last_assistant_text(&path).is_empty());
        assert!(last_assistant_text(&dir.join("missing")).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
