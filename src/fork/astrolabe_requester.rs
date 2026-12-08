//! FORK(astrolabe): who asked for a hook item (Linear CAM-2611, H2).
//!
//! The relay queues a Claude Code `PermissionRequest` hook as a needs-you item
//! with a `hook` object: the pid of the `astrolabe-hook` process that
//! connected, its parent pid and parent program as the relay read them at
//! accept, and the requester's claims (`agentSessionId`, `agentType`,
//! `terminalClaim`). `state.json` is writable by any process running as the
//! person, so none of it is taken on trust: [`attribute`] checks it against
//! the live process table and Herdr's own terminal list.
//!
//! A requester is verified, and named by its terminal, only when the hook is a
//! direct child of a Claude binary and that binary descends from one of this
//! machine's terminals. This stops accidents (a hook from another terminal, a
//! stale item, a hand-edited pid). It is advice, not a boundary: a process
//! that runs a program named `claude` on purpose, or that rewrites the
//! `hook` object in `state.json` to name a process that is a Claude child,
//! still passes. The relay's own Approve checks (`shown` v3) are what decide.

// Off macOS nothing reads the process table, so the checks run only in tests.
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use std::{
    cell::RefCell,
    collections::HashMap,
    path::Path,
    time::{Duration, Instant},
};

use serde_json::Value;

/// How long an attribution is reused before the process table is read again.
const CACHE_FOR: Duration = Duration::from_secs(1);

/// The most ancestors [`attribute`] walks from the agent up.
const WALK_MAX: usize = 32;

/// The reason every hook item has where the process table isn't read.
pub const ONLY_MACOS: &str = "only checked on macOS";

/// A hook item's `hook` object as `state.json` has it. A field of the wrong
/// type, or a pid of 0 (the relay could not read it), reads as absent.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Hook {
    pub pid: Option<u32>,
    /// The hook process's own program, as the relay read it (astrolabe#31).
    pub exe: Option<String>,
    pub parent_pid: Option<u32>,
    pub parent_exe: Option<String>,
    /// Claimed by the requester.
    pub agent_session_id: Option<String>,
    /// Claimed by the requester.
    pub agent_type: Option<String>,
    /// Claimed by the requester (`$HC_TERMINAL_ID` where the agent started).
    pub terminal_claim: Option<String>,
}

/// The item's `hook`, or None when it has none (not a hook item). A `hook`
/// that is not an object is a hook item with nothing readable, so it fails
/// every check rather than passing as an ordinary item.
pub fn hook_of(item: &Value) -> Option<Hook> {
    let hook = item.get("hook").filter(|h| !h.is_null())?;
    let pid = |key: &str| hook.get(key).and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).filter(|n| *n != 0);
    let text = |key: &str| hook.get(key).and_then(Value::as_str).map(str::to_owned);
    Some(Hook {
        pid: pid("pid"),
        exe: text("exe"),
        parent_pid: pid("parentPid"),
        parent_exe: text("parentExe"),
        agent_session_id: text("agentSessionId"),
        agent_type: text("agentType"),
        terminal_claim: text("terminalClaim"),
    })
}

/// Who asked, as far as this app can tell.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Requester {
    /// The hook's agent runs inside this local terminal.
    Terminal { address: String, name: String },
    /// A check failed; `reason` says which, in plain words.
    Unverified { reason: String },
}

impl Requester {
    fn unverified(reason: &str) -> Self {
        Requester::Unverified { reason: reason.to_owned() }
    }
}

/// One local terminal from Herdr's list: its shell and its foreground program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalRec {
    pub address: String,
    /// What the card draws for it (raw; escape it when drawing).
    pub name: String,
    pub pid: Option<u32>,
    pub foreground_pid: Option<u32>,
}

/// The local, live terminals in a `terminals` snapshot list. A remote
/// terminal's address carries its machine (`mac/t7`): its pids are another
/// machine's, so it is left out. So is any terminal not `live`: a finished
/// one keeps its old shell pid, which the system may since have given to
/// another process.
pub fn terminals_from(list: &Value) -> Vec<TerminalRec> {
    let pid = |v: &Value| v.as_u64().and_then(|n| u32::try_from(n).ok()).filter(|n| *n > 1);
    let text = |t: &Value, key: &str| t.get(key).and_then(Value::as_str).filter(|s| !s.trim().is_empty()).map(str::to_owned);
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| {
            // Only a terminal the core calls live; any other or missing state fails closed.
            if t.get("state").and_then(Value::as_str) != Some("live") {
                return None;
            }
            let address = text(t, "address").filter(|a| !a.contains('/'))?;
            let name = text(t, "name").or_else(|| text(t, "title")).unwrap_or_else(|| address.clone());
            Some(TerminalRec { name, pid: t.get("pid").and_then(pid), foreground_pid: t.pointer("/foreground/pid").and_then(pid), address })
        })
        .collect()
}

/// The parts of the process table [`attribute`] reads.
pub trait ProcTable {
    /// The parent of `pid`, or None when `pid` is not running.
    fn ppid(&self, pid: u32) -> Option<u32>;
    /// The executable path of `pid`, or None when it can't be read.
    fn exe(&self, pid: u32) -> Option<String>;
}

/// Whether `path` is a Claude Code binary: named `claude`, or a file directly
/// in `<home>/.local/share/claude/versions/` (where each is named by its version).
pub fn agent_binary(path: &str, home: Option<&Path>) -> bool {
    let path = Path::new(path);
    if path.file_name().is_some_and(|n| n == "claude") {
        return true;
    }
    let versions = home.map(|h| h.join(".local/share/claude/versions"));
    path.file_name().is_some() && versions.is_some_and(|v| path.parent() == Some(v.as_path()))
}

/// The program name of Astrolabe's hook client.
pub const HOOK_PROGRAM: &str = "astrolabe-hook";

/// Who asked for a hook item. Verified only when all of these hold:
/// the hook is still running as the `astrolabe-hook` program the relay read
/// (so it is not some other child of the agent, such as its Bash tool's
/// shell), with the parent the relay read; that parent is
/// still the program the relay read, and it is a Claude binary
/// ([`agent_binary`]); walking up from it reaches a local terminal's shell or
/// foreground program; and the terminal the requester claims, if any, is that one.
pub fn attribute(hook: &Hook, procs: &impl ProcTable, terminals: &[TerminalRec], home: Option<&Path>) -> Requester {
    let (Some(pid), Some(parent)) = (hook.pid, hook.parent_pid) else {
        return Requester::unverified("the relay did not record the hook's process");
    };
    let Some(own) = hook.exe.as_deref() else {
        return Requester::unverified("the relay did not record the hook's program");
    };
    if Path::new(own).file_name().is_none_or(|n| n != HOOK_PROGRAM) {
        return Requester::unverified("the asking program is not astrolabe-hook");
    }
    match procs.exe(pid) {
        None => return Requester::unverified("the hook process is gone"),
        Some(exe) if exe != own => return Requester::unverified("the hook's program changed since the relay read it"),
        Some(_) => {}
    }
    match procs.ppid(pid) {
        None => return Requester::unverified("the hook process is gone"),
        Some(p) if p != parent => return Requester::unverified("the hook's parent changed since the relay read it"),
        Some(_) => {}
    }
    let Some(recorded) = hook.parent_exe.as_deref() else {
        return Requester::unverified("the relay did not record the hook's parent program");
    };
    match procs.exe(parent) {
        None => return Requester::unverified("the hook's parent program can't be read"),
        Some(exe) if exe != recorded => return Requester::unverified("the hook's parent program changed since the relay read it"),
        Some(_) => {}
    }
    if !agent_binary(recorded, home) {
        return Requester::unverified("the hook's parent is not a Claude binary");
    }
    let Some(terminal) = terminal_above(parent, procs, terminals) else {
        return Requester::unverified("the agent does not run inside a terminal here");
    };
    if hook.terminal_claim.as_deref().is_some_and(|claim| claim != terminal.address) {
        return Requester::unverified("the claimed terminal is not the one the agent runs in");
    }
    Requester::Terminal { address: terminal.address.clone(), name: terminal.name.clone() }
}

/// The nearest terminal whose shell or foreground program is `pid` or one of
/// its ancestors. Stops at pid 1, after [`WALK_MAX`] steps, or on a loop.
fn terminal_above<'a>(pid: u32, procs: &impl ProcTable, terminals: &'a [TerminalRec]) -> Option<&'a TerminalRec> {
    let mut seen = Vec::with_capacity(WALK_MAX);
    let mut at = pid;
    for _ in 0..WALK_MAX {
        if at <= 1 || seen.contains(&at) {
            return None;
        }
        if let Some(t) = terminals.iter().find(|t| t.pid == Some(at) || t.foreground_pid == Some(at)) {
            return Some(t);
        }
        seen.push(at);
        at = procs.ppid(at)?;
    }
    None
}

/// The live process table, through libproc.
#[cfg(target_os = "macos")]
struct Darwin;

#[cfg(target_os = "macos")]
impl ProcTable for Darwin {
    fn ppid(&self, pid: u32) -> Option<u32> {
        let pid = libc::c_int::try_from(pid).ok()?;
        // SAFETY: an all-zero proc_bsdshortinfo (integers and a byte array) is a valid value.
        let mut info: libc::proc_bsdshortinfo = unsafe { std::mem::zeroed() };
        let size = libc::c_int::try_from(std::mem::size_of::<libc::proc_bsdshortinfo>()).ok()?;
        // SAFETY: info is valid for writes of `size` bytes, which is what the call is told.
        let n = unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDT_SHORTBSDINFO, 0, (&raw mut info).cast(), size) };
        (n == size).then_some(info.pbsi_ppid)
    }

    fn exe(&self, pid: u32) -> Option<String> {
        let pid = libc::c_int::try_from(pid).ok()?;
        let mut buf = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
        // SAFETY: buf is valid for writes of its full length, which is what the call is told.
        let n = unsafe { libc::proc_pidpath(pid, buf.as_mut_ptr().cast(), buf.len() as u32) };
        (n > 0).then(|| String::from_utf8_lossy(&buf[..n as usize]).into_owned())
    }
}

/// The last attribution per item id: when, for which `hook`, and what it found.
type Cache = HashMap<String, (Instant, Hook, Requester)>;

thread_local! {
    static CACHE: RefCell<Cache> = RefCell::default();
}

/// Who asked for item `id`, checked against this machine now, reused for
/// [`CACHE_FOR`] so a redraw doesn't read the process table every frame. A
/// rewritten `hook` is checked afresh.
pub fn requester_for(id: &str, hook: &Hook) -> Requester {
    let now = Instant::now();
    if let Some(found) = CACHE.with_borrow(|c| c.get(id).filter(|(at, h, _)| now.duration_since(*at) < CACHE_FOR && h == hook).map(|(_, _, r)| r.clone())) {
        return found;
    }
    let found = check(hook);
    CACHE.with_borrow_mut(|c| {
        c.retain(|_, (at, _, _)| now.duration_since(*at) < CACHE_FOR);
        c.insert(id.to_owned(), (now, hook.clone(), found.clone()));
    });
    found
}

#[cfg(target_os = "macos")]
fn check(hook: &Hook) -> Requester {
    let terminals = terminals_from(&crate::mods::terminal_list());
    let home = super::astrolabe::account_home().ok();
    let found = attribute(hook, &Darwin, &terminals, home.as_deref());
    if let Requester::Unverified { reason } = &found {
        tracing::debug!(pid = ?hook.pid, parent_pid = ?hook.parent_pid, parent_exe = ?hook.parent_exe, "astrolabe: hook requester unverified: {reason}");
    }
    found
}

#[cfg(not(target_os = "macos"))]
fn check(_hook: &Hook) -> Requester {
    Requester::unverified(ONLY_MACOS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A process table: pid -> (parent, exe).
    #[derive(Default)]
    struct Fake(HashMap<u32, (u32, &'static str)>);

    impl Fake {
        fn with(mut self, pid: u32, parent: u32, exe: &'static str) -> Self {
            self.0.insert(pid, (parent, exe));
            self
        }
    }

    impl ProcTable for Fake {
        fn ppid(&self, pid: u32) -> Option<u32> {
            self.0.get(&pid).map(|p| p.0)
        }
        fn exe(&self, pid: u32) -> Option<String> {
            self.0.get(&pid).map(|p| p.1.to_owned())
        }
    }

    const CLAUDE: &str = "/opt/homebrew/bin/claude";
    const VERSIONED: &str = "/Users/op/.local/share/claude/versions/2.1.3";
    const HOOK_EXE: &str = "/Users/op/.local/bin/astrolabe-hook";

    fn home() -> PathBuf {
        PathBuf::from("/Users/op")
    }

    /// launchd 1 -> Herdr core 50 -> zsh 100 (terminal t23y's shell) -> claude 200 -> hook 300.
    fn table(claude_exe: &'static str) -> Fake {
        Fake::default().with(50, 1, "/Applications/Herdr.app/herdr-core").with(100, 50, "/bin/zsh").with(200, 100, claude_exe).with(300, 200, HOOK_EXE)
    }

    fn hook(exe: &str) -> Hook {
        Hook {
            pid: Some(300),
            exe: Some(HOOK_EXE.into()),
            parent_pid: Some(200),
            parent_exe: Some(exe.into()),
            agent_session_id: Some("sess-1".into()),
            agent_type: None,
            terminal_claim: None,
        }
    }

    fn terminal(address: &str, pid: Option<u32>, fg: Option<u32>) -> TerminalRec {
        TerminalRec { address: address.into(), name: format!("{address} name"), pid, foreground_pid: fg }
    }

    fn t23y() -> Vec<TerminalRec> {
        vec![terminal("t1", Some(900), None), terminal("t23y", Some(100), Some(200))]
    }

    fn run(hook: &Hook, procs: &Fake, terminals: &[TerminalRec]) -> Requester {
        attribute(hook, procs, terminals, Some(&home()))
    }

    fn reason(r: Requester) -> String {
        match r {
            Requester::Unverified { reason } => reason,
            other => panic!("verified: {other:?}"),
        }
    }

    fn verified(address: &str) -> Requester {
        Requester::Terminal { address: address.into(), name: format!("{address} name") }
    }

    #[test]
    fn a_claude_parented_hook_inside_a_terminal_is_verified() {
        assert_eq!(run(&hook(CLAUDE), &table(CLAUDE), &t23y()), verified("t23y"));
        // A matching claim changes nothing.
        let claimed = Hook { terminal_claim: Some("t23y".into()), ..hook(CLAUDE) };
        assert_eq!(run(&claimed, &table(CLAUDE), &t23y()), verified("t23y"));
    }

    /// Some other child of the agent (its Bash tool's shell) is not the hook, even with
    /// the right parent; nor is a hook item the relay recorded no program for.
    #[test]
    fn only_the_astrolabe_hook_program_is_verified() {
        let shell = Hook { exe: Some("/bin/zsh".into()), ..hook(CLAUDE) };
        let procs = table(CLAUDE).with(300, 200, "/bin/zsh");
        assert_eq!(reason(run(&shell, &procs, &t23y())), "the asking program is not astrolabe-hook");
        let unrecorded = Hook { exe: None, ..hook(CLAUDE) };
        assert_eq!(reason(run(&unrecorded, &table(CLAUDE), &t23y())), "the relay did not record the hook's program");
        // A recorded astrolabe-hook whose pid now runs something else.
        let procs = table(CLAUDE).with(300, 200, "/bin/zsh");
        assert_eq!(reason(run(&hook(CLAUDE), &procs, &t23y())), "the hook's program changed since the relay read it");
    }

    #[test]
    fn a_file_in_the_versions_folder_is_a_claude_binary() {
        assert_eq!(run(&hook(VERSIONED), &table(VERSIONED), &t23y()), verified("t23y"));
        assert!(agent_binary(VERSIONED, Some(&home())));
        // Only directly in that folder, and only that account's.
        assert!(!agent_binary("/Users/op/.local/share/claude/versions/2.1.3/node", Some(&home())));
        assert!(!agent_binary("/Users/eve/.local/share/claude/versions/2.1.3", Some(&home())));
        assert!(!agent_binary(VERSIONED, None));
        assert!(!agent_binary("/Users/op/.local/share/claude/versions", Some(&home())));
        assert!(!agent_binary("/bin/zsh", Some(&home())));
        assert!(!agent_binary("/usr/bin/claude-wrapper", Some(&home())));
    }

    #[test]
    fn a_gone_hook_is_unverified() {
        let procs = table(CLAUDE);
        let gone = Fake(procs.0.into_iter().filter(|(pid, _)| *pid != 300).collect());
        assert_eq!(reason(run(&hook(CLAUDE), &gone, &t23y())), "the hook process is gone");
        let unread = Hook { pid: None, ..hook(CLAUDE) };
        assert!(reason(run(&unread, &table(CLAUDE), &t23y())).contains("did not record"));
    }

    #[test]
    fn a_hook_with_another_parent_is_unverified() {
        // The hook now has a shell for a parent: a model-run command, or the parent exited.
        let procs = table(CLAUDE).with(300, 100, "/Users/op/.local/bin/astrolabe-hook");
        assert_eq!(reason(run(&hook(CLAUDE), &procs, &t23y())), "the hook's parent changed since the relay read it");
    }

    #[test]
    fn a_parent_that_is_not_claude_is_unverified() {
        assert_eq!(reason(run(&hook("/bin/bash"), &table("/bin/bash"), &t23y())), "the hook's parent is not a Claude binary");
    }

    #[test]
    fn a_parent_program_that_changed_since_accept_is_unverified() {
        assert_eq!(reason(run(&hook(CLAUDE), &table("/bin/bash"), &t23y())), "the hook's parent program changed since the relay read it");
        // A forged record of a Claude parent over a real shell parent fails the same way.
        let no_exe = Hook { parent_exe: None, ..hook(CLAUDE) };
        assert!(reason(run(&no_exe, &table(CLAUDE), &t23y())).contains("parent program"));
    }

    #[test]
    fn the_walk_finds_a_terminal_by_its_foreground_program() {
        // No shell pid listed (lost), but the agent is the foreground program.
        let terminals = [terminal("t5", None, Some(200))];
        assert_eq!(run(&hook(CLAUDE), &table(CLAUDE), &terminals), verified("t5"));
        // Or by a shell further up.
        let deep = table(CLAUDE).with(200, 150, CLAUDE).with(150, 100, "/usr/bin/tmux");
        assert_eq!(run(&hook(CLAUDE), &deep, &[terminal("t6", Some(100), None)]), verified("t6"));
    }

    #[test]
    fn an_agent_outside_every_terminal_is_unverified() {
        let elsewhere = [terminal("t1", Some(900), Some(901))];
        assert_eq!(reason(run(&hook(CLAUDE), &table(CLAUDE), &elsewhere)), "the agent does not run inside a terminal here");
        assert!(matches!(run(&hook(CLAUDE), &table(CLAUDE), &[]), Requester::Unverified { .. }));
        // pid 1 is never a terminal, even if a record says so.
        assert!(matches!(run(&hook(CLAUDE), &table(CLAUDE), &[terminal("t0", Some(1), None)]), Requester::Unverified { .. }));
    }

    #[test]
    fn the_walk_stops_on_a_loop_and_after_its_bound() {
        let looped = table(CLAUDE).with(100, 200, "/bin/zsh");
        assert!(matches!(run(&hook(CLAUDE), &looped, &[terminal("t1", Some(900), None)]), Requester::Unverified { .. }));
        // A chain longer than the bound: the terminal above it is not reached.
        let mut long = Fake::default().with(300, 200, HOOK_EXE).with(200, 1000, CLAUDE);
        for pid in 1000..1000 + WALK_MAX as u32 + 5 {
            long = long.with(pid, pid + 1, "/bin/sh");
        }
        let top = 1000 + WALK_MAX as u32 + 5;
        assert!(matches!(run(&hook(CLAUDE), &long, &[terminal("t9", Some(top), None)]), Requester::Unverified { .. }));
        // Within the bound it is.
        assert_eq!(run(&hook(CLAUDE), &long, &[terminal("t9", Some(1010), None)]), verified("t9"));
    }

    #[test]
    fn a_claim_of_another_terminal_is_unverified() {
        let claimed = Hook { terminal_claim: Some("t1".into()), ..hook(CLAUDE) };
        assert_eq!(reason(run(&claimed, &table(CLAUDE), &t23y())), "the claimed terminal is not the one the agent runs in");
    }

    #[test]
    fn the_hook_reads_tolerantly() {
        let item = serde_json::json!({"hook": {"pid": 300, "parentPid": "200", "parentExe": 5, "agentSessionId": "s", "agentType": "Explore", "terminalClaim": null}});
        assert_eq!(hook_of(&item), Some(Hook { pid: Some(300), exe: None, agent_session_id: Some("s".into()), agent_type: Some("Explore".into()), ..Hook::default() }));
        assert_eq!(hook_of(&serde_json::json!({"hook": {"pid": 0, "parentPid": 4_294_967_296_u64}})), Some(Hook::default()));
        assert_eq!(hook_of(&serde_json::json!({"hook": "x"})), Some(Hook::default()), "a hook of the wrong type is still a hook item");
        assert_eq!(hook_of(&serde_json::json!({"hook": null})), None);
        assert_eq!(hook_of(&serde_json::json!({})), None);
    }

    #[test]
    fn only_local_terminals_are_listed() {
        let list = serde_json::json!([
            {"address": "t23y", "state": "live", "pid": 100, "foreground": {"pid": 200, "name": "claude"}, "title": "api work", "labels": {}},
            {"address": "mac/t7", "state": "live", "pid": 100, "title": "remote"},
            {"address": "t2", "state": "live", "pid": null, "title": "  "},
            {"address": "t3", "state": "live", "name": "Build", "title": "x", "pid": "7"},
            {"address": "t4", "state": "finished", "pid": 300, "title": "done"},
            {"address": "t5", "pid": 301, "title": "no state"},
            {"pid": 5}
        ]);
        let got = terminals_from(&list);
        assert_eq!(
            got,
            [
                TerminalRec { address: "t23y".into(), name: "api work".into(), pid: Some(100), foreground_pid: Some(200) },
                TerminalRec { address: "t2".into(), name: "t2".into(), pid: None, foreground_pid: None },
                TerminalRec { address: "t3".into(), name: "Build".into(), pid: None, foreground_pid: None },
            ]
        );
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn off_macos_every_hook_is_unverified() {
        assert_eq!(requester_for("hk_1", &hook(CLAUDE)), Requester::unverified(ONLY_MACOS));
    }
}
