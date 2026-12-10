//! The `astrolabe-hook` binary against a stand-in `hook.sock`: what it sends, and what it
//! prints for each answer.

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn dir(name: &str) -> PathBuf {
    let d = PathBuf::from(format!("/tmp/ahk-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn payload(tool: &str) -> String {
    json!({
        "session_id": "7c80",
        "cwd": "/w",
        "hook_event_name": "PermissionRequest",
        "tool_name": tool,
        "tool_input": {"command": "touch probe", "description": "make a file"}
    })
    .to_string()
}

/// A Codex CLI payload, in the shape the P0 probe recorded (Codex 0.169).
fn codex_payload(tool: &str) -> String {
    json!({
        "session_id": "01a251ba-6961-7e42-9c92-aec129c1b779",
        "turn_id": "01a251ba-92fe-7012-8884-93f59290bbdd",
        "transcript_path": "/nonexistent/sessions/rollout.jsonl",
        "cwd": "/w",
        "hook_event_name": "PermissionRequest",
        "model": "gpt",
        "permission_mode": "default",
        "tool_name": tool,
        "tool_input": {"command": "touch probe-h", "description": "May I run it outside the sandbox?"}
    })
    .to_string()
}

/// Runs `astrolabe-hook claude` against a relay stand-in that answers with
/// `answer(request)`. Returns the hook's stdout and the request the stand-in got.
fn run(name: &str, tool: &str, answer: fn(&Value) -> Option<Value>) -> (String, Option<Value>) {
    run_as("claude", &payload(tool), name, tool, answer)
}

/// The same for `astrolabe-hook codex` with a Codex payload.
fn run_codex(
    name: &str,
    tool: &str,
    answer: fn(&Value) -> Option<Value>,
) -> (String, Option<Value>) {
    run_as("codex", &codex_payload(tool), name, tool, answer)
}

fn run_as(
    mode: &str,
    payload: &str,
    name: &str,
    tool: &str,
    answer: fn(&Value) -> Option<Value>,
) -> (String, Option<Value>) {
    let d = dir(name);
    let listener = UnixListener::bind(d.join("hook.sock")).unwrap();
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().ok()?;
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).ok()?;
        let req: Value = serde_json::from_str(line.trim()).ok()?;
        if let Some(a) = answer(&req) {
            (&stream)
                .write_all((a.to_string() + "\n").as_bytes())
                .ok()?;
        }
        Some(req)
    });
    let mut child = Command::new(env!("CARGO_BIN_EXE_astrolabe-hook"))
        .arg(mode)
        .env("ASTROLABE_STATE_DIR", &d)
        .env("HC_TERMINAL_ID", "t1")
        .env("ASTROLABE_HOOK_DEADLINE_MS", "3000")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(payload.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    let got = if tool == "Bash" {
        server.join().unwrap()
    } else {
        None
    };
    let _ = std::fs::remove_dir_all(&d);
    (String::from_utf8(out.stdout).unwrap(), got)
}

fn reply(req: &Value, decision: &str, reason: Option<&str>) -> Value {
    let input = req["toolInput"].clone();
    let mut v = json!({
        "reqId": req["reqId"],
        "decision": decision,
        "inputSha256": astrolabe_protocol::tool_input_sha256(&input),
    });
    if let Some(r) = reason {
        v["reason"] = json!(r);
    }
    v
}

#[test]
fn an_allow_prints_the_allow_decision_and_the_request_carries_the_claim() {
    let (out, req) = run("allow", "Bash", |r| Some(reply(r, "allow", None)));
    let req = req.unwrap();
    assert_eq!(req["harness"], "claude");
    assert_eq!(req["toolName"], "Bash");
    assert_eq!(req["cwd"], "/w");
    assert_eq!(req["terminalClaim"], "t1");
    let printed: Value = serde_json::from_str(out.trim()).unwrap();
    assert_eq!(
        printed,
        json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": {"behavior": "allow"}}})
    );
}

#[test]
fn a_deny_prints_the_reason() {
    let (out, _) = run("deny", "Bash", |r| Some(reply(r, "deny", Some("use x"))));
    let printed: Value = serde_json::from_str(out.trim()).unwrap();
    assert_eq!(
        printed["hookSpecificOutput"]["decision"]["behavior"],
        "deny"
    );
    assert_eq!(
        printed["hookSpecificOutput"]["decision"]["message"],
        "Denied by the operator via Astrolabe. The operator's reason: use x"
    );
}

#[test]
fn no_decision_a_wrong_hash_or_silence_prints_nothing() {
    assert_eq!(run("none", "Bash", |r| Some(reply(r, "none", None))).0, "");
    assert_eq!(
        run("hash", "Bash", |r| {
            let mut v = reply(r, "allow", None);
            v["inputSha256"] = json!("0");
            Some(v)
        })
        .0,
        ""
    );
    assert_eq!(run("quiet", "Bash", |_| None).0, "");
}

#[test]
fn an_ungated_tool_or_no_relay_prints_nothing() {
    assert_eq!(run("read", "Read", |r| Some(reply(r, "allow", None))).0, "");
    let d = dir("norelay");
    let mut child = Command::new(env!("CARGO_BIN_EXE_astrolabe-hook"))
        .arg("claude")
        .env("ASTROLABE_STATE_DIR", &d)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(payload("Bash").as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    assert!(out.stdout.is_empty());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn codex_an_allow_prints_the_allow_decision_and_the_request_names_codex() {
    let (out, req) = run_codex("cx-allow", "Bash", |r| Some(reply(r, "allow", None)));
    let req = req.unwrap();
    assert_eq!(req["harness"], "codex");
    assert_eq!(req["toolName"], "Bash");
    assert_eq!(req["cwd"], "/w");
    assert_eq!(
        req["agentSessionId"],
        "01a251ba-6961-7e42-9c92-aec129c1b779"
    );
    assert_eq!(req["terminalClaim"], "t1");
    assert_eq!(req["transcriptTail"], json!([]));
    assert_eq!(req["toolInput"]["command"], "touch probe-h");
    let printed: Value = serde_json::from_str(out.trim()).unwrap();
    assert_eq!(
        printed,
        json!({"hookSpecificOutput": {"hookEventName": "PermissionRequest", "decision": {"behavior": "allow"}}})
    );
}

#[test]
fn codex_a_deny_prints_the_reason() {
    let (out, _) = run_codex("cx-deny", "Bash", |r| Some(reply(r, "deny", Some("use x"))));
    let printed: Value = serde_json::from_str(out.trim()).unwrap();
    assert_eq!(
        printed["hookSpecificOutput"]["decision"]["behavior"],
        "deny"
    );
    assert_eq!(
        printed["hookSpecificOutput"]["decision"]["message"],
        "Denied by the operator via Astrolabe. The operator's reason: use x"
    );
}

#[test]
fn codex_no_decision_or_a_wrong_hash_prints_nothing() {
    assert_eq!(
        run_codex("cx-none", "Bash", |r| Some(reply(r, "none", None))).0,
        ""
    );
    assert_eq!(
        run_codex("cx-hash", "Bash", |r| {
            let mut v = reply(r, "allow", None);
            v["inputSha256"] = json!("0");
            Some(v)
        })
        .0,
        ""
    );
}

#[test]
fn codex_an_ungated_tool_prints_nothing() {
    // Codex gates Bash only; Claude's file tools stay out.
    for tool in ["Edit", "Write"] {
        assert_eq!(
            run_codex(&format!("cx-{tool}"), tool, |r| Some(reply(
                r, "allow", None
            )))
            .0,
            "",
            "{tool}"
        );
    }
}
