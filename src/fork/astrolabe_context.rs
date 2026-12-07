//! FORK(astrolabe): what an approval card shows beside the request (CAM-2611):
//! the folder the agent runs in ("Runs in"), its git branch, and the agent's
//! last lines ("Last from"). All of it is display only: none of it is part of
//! what an Approve vouches for (`shown`), and every string is escaped with
//! `astrolabe_card::visible` where it is drawn.
//!
//! `cwd` and `lastLines` come from the relay's `state.json` item. That file is
//! writable by any process running as the person, and `lastLines` is the
//! agent's own text, so both are read as untrusted: capped here, escaped when
//! drawn, never rendered as markdown or a link. The branch is read from the
//! folder's `.git/HEAD` as a plain file: never by running `git`, never
//! through a symlink, and never following a worktree's `gitdir:` pointer.

use serde_json::Value;
use std::io::Read;
use std::path::Path;

/// Most "Last from" lines drawn (the relay sends at most this many).
pub const LAST_LINES_MAX: usize = 3;
/// Most characters of one "Last from" line; a longer line ends in "…".
pub const LAST_LINE_CHARS: usize = 200;
/// Most characters of a folder shown in "Runs in"; a longer one starts with "…".
const CWD_CHARS: usize = 400;
/// Largest `.git/HEAD` read.
const HEAD_MAX: u64 = 4096;
/// Most characters of a branch name shown.
const BRANCH_CHARS: usize = 80;

/// `s` cut to `max` characters, the cut marked with "…" at the end.
fn cap_end(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_owned();
    }
    let mut out: String = s.chars().take(max - 1).collect();
    out.push('…');
    out
}

/// The item's `cwd`: a non-empty absolute path, else none.
pub fn cwd_of(item: &Value) -> Option<String> {
    item.get("cwd").and_then(Value::as_str).filter(|c| c.starts_with('/')).map(str::to_owned)
}

/// The item's `lastLines`: its last [`LAST_LINES_MAX`] strings, each capped
/// to [`LAST_LINE_CHARS`]. A value that isn't a list of strings reads as none
/// (an entry that isn't a string is skipped).
pub fn last_lines_of(item: &Value) -> Vec<String> {
    let lines: Vec<&str> = item.get("lastLines").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let skip = lines.len().saturating_sub(LAST_LINES_MAX);
    lines[skip..].iter().map(|l| cap_end(l, LAST_LINE_CHARS)).collect()
}

/// `cwd` as "Runs in" shows it: the home folder as `~` (only a whole path
/// component matches), and a long path cut at its start so its end stays.
pub fn runs_in(cwd: &str, home: Option<&Path>) -> String {
    let home = home.and_then(Path::to_str).map(|h| h.trim_end_matches('/')).filter(|h| !h.is_empty());
    let short = match home {
        Some(h) if cwd == h => "~".to_owned(),
        Some(h) if cwd.strip_prefix(h).is_some_and(|rest| rest.starts_with('/')) => format!("~{}", &cwd[h.len()..]),
        _ => cwd.to_owned(),
    };
    let n = short.chars().count();
    if n <= CWD_CHARS {
        return short;
    }
    format!("…{}", short.chars().skip(n - (CWD_CHARS - 1)).collect::<String>())
}

/// The branch checked out in `cwd`, from `cwd/.git/HEAD`: the name after
/// `ref: refs/heads/`, any other ref as written, or a detached head's first 7
/// hex digits. None when `.git` is not a real directory (a symlink, or a
/// worktree's `gitdir:` file), when `HEAD` is a symlink, not a regular file,
/// larger than 4 KiB, or says anything else.
pub fn branch_of(cwd: &Path) -> Option<String> {
    let git = cwd.join(".git");
    if !std::fs::symlink_metadata(&git).ok()?.file_type().is_dir() {
        return None;
    }
    let head = read_head(&git.join("HEAD"))?;
    parse_head(&head)
}

/// `HEAD`'s text, opened without following a symlink or blocking on a FIFO,
/// and only when it is a regular file of at most [`HEAD_MAX`] bytes.
#[cfg(unix)]
fn read_head(path: &Path) -> Option<String> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut file = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC).open(path).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.file_type().is_file() || meta.len() > HEAD_MAX {
        return None;
    }
    let mut text = String::new();
    file.by_ref().take(HEAD_MAX).read_to_string(&mut text).ok()?;
    Some(text)
}

#[cfg(not(unix))]
fn read_head(_path: &Path) -> Option<String> {
    None
}

/// The branch a `HEAD` file names (see [`branch_of`]).
fn parse_head(head: &str) -> Option<String> {
    let line = head.lines().next()?.trim();
    if let Some(r) = line.strip_prefix("ref:") {
        let r = r.trim();
        let name = r.strip_prefix("refs/heads/").unwrap_or(r);
        return (!name.is_empty()).then(|| cap_end(name, BRANCH_CHARS));
    }
    let hex = line.len() >= 7 && line.len() <= 64 && line.bytes().all(|b| b.is_ascii_hexdigit());
    hex.then(|| line[..7].to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn cwd_and_last_lines_read_leniently_and_capped() {
        assert_eq!(cwd_of(&json!({"cwd": "/w/app"})).as_deref(), Some("/w/app"));
        for bad in [json!({}), json!({"cwd": ""}), json!({"cwd": "rel"}), json!({"cwd": 3})] {
            assert_eq!(cwd_of(&bad), None, "{bad}");
        }
        let item = json!({"lastLines": ["a", 1, "b", "c", "d"]});
        assert_eq!(last_lines_of(&item), ["b", "c", "d"]);
        assert!(last_lines_of(&json!({"lastLines": "x"})).is_empty());
        let long = "y".repeat(LAST_LINE_CHARS + 9);
        let got = last_lines_of(&json!({ "lastLines": [long] }));
        assert_eq!(got[0].chars().count(), LAST_LINE_CHARS);
        assert!(got[0].ends_with('…'));
    }

    #[test]
    fn runs_in_shortens_home_only_at_a_component() {
        let home = Path::new("/Users/op");
        assert_eq!(runs_in("/Users/op/src/app", Some(home)), "~/src/app");
        assert_eq!(runs_in("/Users/op", Some(home)), "~");
        assert_eq!(runs_in("/Users/operator/x", Some(home)), "/Users/operator/x");
        assert_eq!(runs_in("/srv/x", None), "/srv/x");
        let deep = format!("/w/{}/end", "d".repeat(CWD_CHARS));
        let got = runs_in(&deep, None);
        assert_eq!(got.chars().count(), CWD_CHARS);
        assert!(got.starts_with('…') && got.ends_with("/end"));
    }

    #[test]
    fn head_names_a_branch_a_ref_or_a_detached_commit() {
        assert_eq!(parse_head("ref: refs/heads/feat/x\n").as_deref(), Some("feat/x"));
        assert_eq!(parse_head("ref: refs/remotes/o/m").as_deref(), Some("refs/remotes/o/m"));
        assert_eq!(parse_head("0123456789abcdef0123456789abcdef01234567\n").as_deref(), Some("0123456"));
        for bad in ["", "ref:", "ref: refs/heads/", "hello", "0123zz6789"] {
            assert_eq!(parse_head(bad), None, "{bad:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn branch_of_reads_only_a_plain_head_in_a_real_git_dir() {
        let base = std::env::temp_dir().join(format!("astro-ctx-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let repo = base.join("repo");
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        std::fs::write(repo.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        assert_eq!(branch_of(&repo).as_deref(), Some("main"));

        // A worktree's `.git` file is not followed.
        let wt = base.join("wt");
        std::fs::create_dir_all(&wt).unwrap();
        std::fs::write(wt.join(".git"), format!("gitdir: {}\n", repo.join(".git").display())).unwrap();
        assert_eq!(branch_of(&wt), None);

        // Neither is a symlinked `.git` or `HEAD`.
        let linked = base.join("linked");
        std::fs::create_dir_all(&linked).unwrap();
        std::os::unix::fs::symlink(repo.join(".git"), linked.join(".git")).unwrap();
        assert_eq!(branch_of(&linked), None);
        let head_link = base.join("headlink");
        std::fs::create_dir_all(head_link.join(".git")).unwrap();
        std::os::unix::fs::symlink(repo.join(".git/HEAD"), head_link.join(".git/HEAD")).unwrap();
        assert_eq!(branch_of(&head_link), None);

        // A HEAD over the cap, or no repo at all.
        std::fs::write(repo.join(".git/HEAD"), format!("ref: refs/heads/{}", "b".repeat(5000))).unwrap();
        assert_eq!(branch_of(&repo), None);
        assert_eq!(branch_of(&base.join("none")), None);
        let _ = std::fs::remove_dir_all(&base);
    }
}
