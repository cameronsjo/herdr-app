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

/// `command`'s output, or None when it can't start or runs past `deadline`
/// (then it is killed). A git call reads ignore files in every untracked
/// folder it walks, so one inside a watched repo (`outside-agents/`, when the
/// app home sits in a repo) can plant a pipe that would hang it for good.
/// The output is waited for only as long as the deadline leaves too: a child
/// that leaves something running with its pipes open gives None, not a wait.
#[cfg(target_os = "linux")]
pub fn output_within(command: &mut std::process::Command, deadline: Duration) -> Option<std::process::Output> {
    use std::io::Read;
    use std::process::Stdio;
    let mut child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().ok()?;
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
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed() < deadline => std::thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    let (mut stdout, mut stderr) = (None, None);
    while stdout.is_none() || stderr.is_none() {
        let left = deadline.checked_sub(start.elapsed())?;
        let (is_stdout, bytes) = rx.recv_timeout(left).ok()?;
        if is_stdout {
            stdout = Some(bytes);
        } else {
            stderr = Some(bytes);
        }
    }
    Some(std::process::Output { status, stdout: stdout?, stderr: stderr? })
}

/// True when `path` is the app's `outside-agents/` folder or anything in it.
#[cfg(target_os = "linux")]
pub fn untrusted_folder(path: &Path) -> bool {
    within(path, &crate::mods::app_dir().join("outside-agents"))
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
