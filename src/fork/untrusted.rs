//! FORK(outside-agents): the app home's `outside-agents/` folder is the one a
//! sandboxed agent may write. Code that would otherwise run a program on a
//! folder's say-so (git reading a planted `.git/config`, `.gitignore` or a pipe
//! named like one) checks here first and leaves that folder alone.

// Everything here serves `src/files.rs`'s Linux-only `watchFolder` git calls,
// so other targets build none of it (no dead-code warnings there).
#[cfg(target_os = "linux")]
use std::path::{Path, PathBuf};
#[cfg(target_os = "linux")]
use std::time::{Duration, Instant};

/// How long `watchFolder`'s git calls may take before they are stopped.
#[cfg(target_os = "linux")]
pub const GIT_DEADLINE: Duration = Duration::from_secs(5);

/// How long the output is still waited for once the child exits, even at the
/// deadline: git exiting at 4.99 s leaves its readers a few ms to send.
#[cfg(target_os = "linux")]
const EXIT_GRACE: Duration = Duration::from_millis(100);

/// `command`'s output, or None when it can't start or runs past `deadline`
/// (then it is killed). A git call reads ignore files in every untracked
/// folder it walks, so one inside a watched repo (`outside-agents/`, when the
/// app home sits in a repo) can plant a pipe that would hang it for good.
/// The output is waited for only as long as the deadline leaves, or
/// `EXIT_GRACE` after the child exits when that is later: a child that leaves
/// something running with its pipes open gives None, not a wait. The command
/// runs in its own process group, and the whole group is killed when it is
/// given up on, so nothing it left running keeps the reader threads blocked;
/// being its own group also keeps a Ctrl-C in the app's terminal from reaching it.
#[cfg(target_os = "linux")]
pub fn output_within(command: &mut std::process::Command, deadline: Duration) -> Option<std::process::Output> {
    output_within_grace(command, deadline, EXIT_GRACE)
}

#[cfg(target_os = "linux")]
fn output_within_grace(command: &mut std::process::Command, deadline: Duration, grace: Duration) -> Option<std::process::Output> {
    use std::io::Read;
    use std::os::unix::process::CommandExt;
    use std::process::Stdio;
    let mut child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).process_group(0).spawn().ok()?;
    // The child leads its own group: its pid is the group id. Killing the
    // group reaches whatever it left running with the pipes open. The child
    // is left unreaped (a zombie keeps its pid) until after the last killpg,
    // so the group id can't have been handed to another process by then.
    let Ok(group) = libc::pid_t::try_from(child.id()) else {
        let _ = child.kill();
        let _ = child.wait();
        return None;
    };
    let kill_group = || {
        // SAFETY: killpg takes plain integers and touches no memory.
        unsafe { libc::killpg(group, libc::SIGKILL) };
    };
    // Some(true) once the child has exited, without reaping it; None when
    // that can't be asked.
    let exited = || -> Option<bool> {
        loop {
            // SAFETY: an all-zero siginfo_t is valid, and waitid only writes it.
            let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
            // SAFETY: `info` is a valid siginfo_t for waitid to fill in.
            let r = unsafe { libc::waitid(libc::P_PID, group as libc::id_t, &mut info, libc::WEXITED | libc::WNOWAIT | libc::WNOHANG) };
            if r == 0 {
                // With WNOHANG, si_pid stays 0 while the child is running.
                // SAFETY: waitid succeeded, so the fields si_pid reads are set.
                return Some(unsafe { info.si_pid() } != 0);
            }
            if std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
                return None;
            }
        }
    };
    // Read both pipes on threads, so a full pipe never stalls the child. Each
    // sends what it read (true: stdout) once its pipe closes.
    let (tx, rx) = std::sync::mpsc::channel::<(bool, Vec<u8>)>();
    let drain = |pipe: Option<Box<dyn Read + Send>>, is_stdout: bool| {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let mut out = Vec::new();
            if let Some(mut p) = pipe {
                let _ = p.read_to_end(&mut out);
            }
            let _ = tx.send((is_stdout, out));
        });
    };
    drain(child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>), true);
    drain(child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>), false);
    drop(tx);
    let start = Instant::now();
    let give_up = |child: &mut std::process::Child| {
        kill_group();
        let _ = child.kill();
        let _ = child.wait();
    };
    loop {
        match exited() {
            Some(true) => break,
            Some(false) if start.elapsed() < deadline => std::thread::sleep(Duration::from_millis(10)),
            Some(false) => {
                give_up(&mut child);
                return None;
            }
            // waitid failed (ECHILD: something else reaped the child): its pid
            // may no longer be reserved, so no signal is sent unless std can
            // still see the child as running and unreaped.
            None => {
                stop_unasked(&mut child, kill_group);
                return None;
            }
        }
    }
    let until = (start + deadline).max(Instant::now() + grace);
    let (mut stdout, mut stderr) = (None, None);
    while stdout.is_none() || stderr.is_none() {
        let received = until.checked_duration_since(Instant::now()).and_then(|left| rx.recv_timeout(left).ok());
        let Some((is_stdout, bytes)) = received else {
            give_up(&mut child);
            return None;
        };
        if is_stdout {
            stdout = Some(bytes);
        } else {
            stderr = Some(bytes);
        }
    }
    // It has exited already, so this reaps it without waiting.
    let status = child.wait().ok()?;
    Some(std::process::Output { status, stdout: stdout?, stderr: stderr? })
}

/// Gives up on `child` after waitid couldn't say whether it exited. When
/// something else reaped it (ECHILD), its pid and group id may already name
/// another process, so signalling either could kill a stranger. `try_wait`
/// asks again by pid: only while it reports the child still running is the
/// pid known to be ours (an unreaped child keeps it), and only then are the
/// group and the child killed and reaped. An error or an exit status means
/// there is nothing left to signal.
///
/// Known limit: if something outside this code reaped git and its pid was
/// reused by *another* child of this process before `try_wait` runs, that
/// child would be killed (or, if it had already exited, reaped here, its
/// status lost to its owner). Nothing in `src/` reaps children it didn't
/// spawn, and the pid would have to wrap within one poll interval (~10 ms),
/// so it is accepted; a pidfd and `pidfd_send_signal` would close it
/// (cameronsjo/herdr-app#169).
#[cfg(target_os = "linux")]
fn stop_unasked(child: &mut std::process::Child, kill_group: impl Fn()) {
    if let Ok(None) = child.try_wait() {
        kill_group();
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// True when `path` is the app's `outside-agents/` folder or anything in it.
#[cfg(target_os = "linux")]
pub fn untrusted_folder(path: &Path) -> bool {
    within(path, &crate::mods::app_dir().join("outside-agents"))
}

/// `git -C <root> <args>` as `watchFolder` (`src/files.rs`) runs it: never in
/// the agents' folder ([`untrusted_folder`]), where git would read config and
/// ignore files an agent planted; with `core.fsmonitor` off, so no watched
/// repo's setting runs a command (before git 2.36 the setting was a hook path,
/// so `false` runs /usr/bin/false: harmless); and stopped after
/// [`GIT_DEADLINE`] ([`output_within`]), since a repo holding the app home
/// walks into `outside-agents/` too. None when it doesn't run, can't start or
/// runs past the deadline.
#[cfg(target_os = "linux")]
pub fn watch_git(root: &Path, args: &[&str]) -> Option<std::process::Output> {
    if untrusted_folder(root) {
        return None;
    }
    output_within(
        std::process::Command::new("git")
            .args(["-c", "core.fsmonitor=false"])
            .arg("-C")
            .arg(root)
            .args(args),
        GIT_DEADLINE,
    )
}

/// True when `path` is `dir` or inside it, links resolved where they exist.
#[cfg(target_os = "linux")]
pub fn within(path: &Path, dir: &Path) -> bool {
    let real = |p: &Path| -> PathBuf { std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()) };
    path.starts_with(dir) || real(path).starts_with(real(dir))
}

#[cfg(test)]
mod tests {
    #[cfg(target_os = "linux")]
    use super::within;

    #[cfg(target_os = "linux")]
    #[test]
    fn a_command_past_its_deadline_is_stopped() {
        let start = std::time::Instant::now();
        assert!(super::output_within(std::process::Command::new("sleep").arg("30"), std::time::Duration::from_millis(200)).is_none());
        assert!(start.elapsed() < std::time::Duration::from_secs(5));
        let out = super::output_within(std::process::Command::new("echo").arg("hi"), super::GIT_DEADLINE).unwrap();
        assert!(out.status.success());
        assert_eq!(out.stdout, b"hi\n");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn output_held_open_past_the_deadline_is_not_waited_for() {
        // The child exits at once, but what it leaves running keeps its stdout
        // open: the output is waited for only until the deadline.
        let start = std::time::Instant::now();
        let out = super::output_within(std::process::Command::new("sh").args(["-c", "sleep 30 & echo started"]), std::time::Duration::from_millis(300));
        assert!(out.is_none());
        assert!(start.elapsed() < std::time::Duration::from_secs(5), "waited on a held pipe: {:?}", start.elapsed());
        // A child whose pipes close with it gives its output, stderr too.
        let out = super::output_within(std::process::Command::new("sh").args(["-c", "echo out; echo err >&2"]), super::GIT_DEADLINE).unwrap();
        assert_eq!((out.stdout.as_slice(), out.stderr.as_slice()), (&b"out\n"[..], &b"err\n"[..]));
    }

    /// Waits up to 5 s for `pid` to be gone (or a zombie nobody reaped yet).
    #[cfg(target_os = "linux")]
    fn gone(pid: &str) -> bool {
        let start = std::time::Instant::now();
        while start.elapsed() < std::time::Duration::from_secs(5) {
            match std::fs::read_to_string(format!("/proc/{pid}/stat")) {
                Err(_) => return true,
                Ok(stat) if stat.rsplit(')').next().is_some_and(|rest| rest.trim_start().starts_with('Z')) => return true,
                Ok(_) => std::thread::sleep(std::time::Duration::from_millis(20)),
            }
        }
        false
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn what_the_command_left_running_is_killed_with_it() {
        let root = crate::test_tmp().join(format!("herdr-fork-group-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let pid_file = root.join("pid");
        // The grandchild's pid, written by the script (waited for, bounded).
        let read_pid = || {
            let start = std::time::Instant::now();
            loop {
                let pid = std::fs::read_to_string(&pid_file).unwrap_or_default().trim().to_string();
                if !pid.is_empty() || start.elapsed() > std::time::Duration::from_secs(5) {
                    return pid;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        };
        // Stopped at the deadline: the grandchild goes with the child. The
        // pid is written to a temp name and moved, so it is never read half done.
        let script = r#"sleep 30 & echo $! > "$0.tmp"; mv "$0.tmp" "$0"; wait"#;
        let out = super::output_within(std::process::Command::new("sh").args(["-c", script]).arg(&pid_file), std::time::Duration::from_secs(1));
        assert!(out.is_none());
        let pid = read_pid();
        assert!(!pid.is_empty(), "the script wrote no pid");
        assert!(gone(&pid), "the grandchild outlived the deadline kill");
        // The child exits, but the grandchild holds its stdout past the
        // deadline: given up on, and killed so the readers are freed.
        let _ = std::fs::remove_file(&pid_file);
        let script = r#"sleep 30 & echo $! > "$0.tmp"; mv "$0.tmp" "$0"; echo started"#;
        let out = super::output_within(std::process::Command::new("sh").args(["-c", script]).arg(&pid_file), std::time::Duration::from_secs(1));
        assert!(out.is_none());
        let pid = read_pid();
        assert!(!pid.is_empty(), "the script wrote no pid");
        assert!(gone(&pid), "the grandchild holding the pipe outlived the give-up");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_child_reaped_elsewhere_gets_no_signal() {
        use std::os::unix::process::CommandExt;
        // Something else reaps the child (what makes waitid fail with ECHILD):
        // its pid may name another process now, so nothing is signalled.
        let mut child = std::process::Command::new("true").process_group(0).spawn().unwrap();
        let pid = libc::pid_t::try_from(child.id()).unwrap();
        // SAFETY: waitpid with a null status pointer writes nothing.
        assert_eq!(unsafe { libc::waitpid(pid, std::ptr::null_mut(), 0) }, pid);
        let signalled = std::cell::Cell::new(false);
        super::stop_unasked(&mut child, || signalled.set(true));
        assert!(!signalled.get(), "signalled a group whose leader was reaped elsewhere");
        // A child still running is ours to stop: the group is killed and the
        // child reaped.
        let mut child = std::process::Command::new("sleep").arg("30").process_group(0).spawn().unwrap();
        let group = libc::pid_t::try_from(child.id()).unwrap();
        let signalled = std::cell::Cell::new(false);
        super::stop_unasked(&mut child, || {
            signalled.set(true);
            // SAFETY: killpg takes plain integers and touches no memory.
            unsafe { libc::killpg(group, libc::SIGKILL) };
        });
        assert!(signalled.get());
        assert!(child.try_wait().unwrap().is_some(), "the running child was left unreaped");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn output_closing_just_after_exit_is_kept_for_the_grace() {
        // The child exits at once; what it left running closes stdout at
        // ~600 ms, past the 300 ms deadline. With no grace that is None; with
        // a grace longer than that, the output is kept.
        let script = "{ sleep 0.6; echo late; } & echo early";
        let deadline = std::time::Duration::from_millis(300);
        let none = super::output_within_grace(std::process::Command::new("sh").args(["-c", script]), deadline, std::time::Duration::ZERO);
        assert!(none.is_none());
        let start = std::time::Instant::now();
        let out = super::output_within_grace(std::process::Command::new("sh").args(["-c", script]), deadline, std::time::Duration::from_secs(3)).unwrap();
        assert_eq!(out.stdout, b"early\nlate\n");
        assert!(start.elapsed() < std::time::Duration::from_secs(3));
    }

    #[cfg(unix)]
    #[test]
    fn a_pipe_or_a_device_is_refused_without_waiting() {
        let root = crate::test_tmp().join(format!("herdr-fork-plain-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let pipe = root.join("b.json");
        assert!(std::process::Command::new("mkfifo").arg(&pipe).status().unwrap().success());
        // `readTextFile` (upstream's `mod_files::read` since 0.1.17, which
        // replaced the fork's own open): without O_NONBLOCK this waits forever.
        let read = crate::mod_files::read;
        assert!(read(&pipe).is_err());
        assert!(read(std::path::Path::new("/dev/null")).is_err());
        assert!(read(&root).is_err());
        std::fs::write(root.join("a.json"), "{}").unwrap();
        std::os::unix::fs::symlink(root.join("a.json"), root.join("link.json")).unwrap();
        assert_eq!(read(&root.join("a.json")).unwrap().as_deref(), Some("{}"));
        assert_eq!(read(&root.join("link.json")).unwrap().as_deref(), Some("{}"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_folder_and_what_is_in_it_are_untrusted() {
        let root = crate::test_tmp().join(format!("herdr-fork-untrusted-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("home/outside-agents");
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        assert!(within(&dir, &dir));
        assert!(within(&dir.join("sub"), &dir));
        assert!(!within(&root.join("home"), &dir));
        assert!(!within(&root.join("home/outside-agents-2"), &dir));
        #[cfg(unix)]
        {
            // The same folder reached through a link.
            std::os::unix::fs::symlink(&dir, root.join("link")).unwrap();
            assert!(within(&root.join("link"), &dir));
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}
