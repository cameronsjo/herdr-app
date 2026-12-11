//! FORK(session-timeline): a live list of what the person asked a Claude Code
//! session, read from the session's transcript (`<config>/projects/<folder>/<id>.jsonl`).
//!
//! No model runs here. Each row is one thing the person typed (or another
//! session sent), with its time and the pull requests and issues the session
//! created before the next row. Compactions get their own row. The facts line
//! holds the start time, folder, branch and counts.
//!
//! Transcripts grow to tens of megabytes, past what a mod may read, so
//! [`Reader`] keeps its place: each [`Reader::poll`] parses only the bytes
//! written since the last one. A file that got shorter was replaced, so the
//! reader starts over.
//!
//! The pane finds the transcript through the terminal's `transcript_path`
//! label, which the person's status-line script sets (Claude Code hands the
//! status line `transcript_path`). Any process can set a label, so
//! [`transcript_from_label`] takes only an absolute `.../projects/<folder>/<uuid>.jsonl`.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};

use serde_json::Value;

/// Most of a row's text kept: the first line, cut to this many characters.
const ASK_CHARS: usize = 240;
/// Most bytes one poll reads. A longer backlog takes several polls, so the
/// first open of a big transcript doesn't stall its thread.
const POLL_BYTES: u64 = 16 * 1024 * 1024;
/// A line longer than this (a huge tool result) is skipped unread.
const LINE_BYTES: usize = 32 * 1024 * 1024;
/// Envelopes that mark a message from another session or agent, not the person.
const PEER_OPENINGS: &[&str] = &["<hc ", "<hc>", "<relay", "<teammate-message", "<cross-session-message", "<agent-message"];
/// Text Claude Code writes as a user row that nobody typed.
const INJECTED: &[&str] = &["This session is being continued", "[Request interrupted", "Caveat: The messages below"];

/// The measured facts about a session.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    /// First and last timestamp seen, ms since the Unix epoch.
    pub started_ms: Option<i64>,
    pub last_ms: Option<i64>,
    /// Folder and branch the session started in.
    pub cwd: Option<String>,
    pub branch: Option<String>,
    pub asks: usize,
    pub compactions: usize,
    /// Pull request URLs Claude Code linked to the session, first seen first.
    pub prs: Vec<String>,
}

/// Something the session created during a row.
#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    pub kind: MadeKind,
    /// A URL or a tracker id such as `CAM-12`.
    pub reference: String,
    /// The title it was created with, when the call named one.
    pub title: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MadeKind {
    PullRequest,
    Issue,
}

/// One row of the timeline.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    Ask(Ask),
    Compacted { at_ms: Option<i64> },
}

/// One thing the person typed, or another session sent.
#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub at_ms: Option<i64>,
    /// First line, cut to [`ASK_CHARS`]; a slash command shows as `/name args`.
    pub text: String,
    /// Sent by another session or agent, not typed by the person.
    pub from_peer: bool,
    pub made: Vec<Made>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Timeline {
    pub facts: Facts,
    pub entries: Vec<Entry>,
}

/// A tool call waiting for its result, kept only when it can create something.
struct Pending {
    kind: MadeKind,
    title: Option<String>,
    /// A tracker tool, whose result holds the new item's id or URL.
    tracker: bool,
}

/// Reads one transcript, a little more on each poll.
pub struct Reader {
    path: PathBuf,
    offset: u64,
    partial: Vec<u8>,
    pending: HashMap<String, Pending>,
    timeline: Timeline,
}

impl Reader {
    pub fn new(path: PathBuf) -> Self {
        Self { path, offset: 0, partial: Vec::new(), pending: HashMap::new(), timeline: Timeline::default() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn timeline(&self) -> &Timeline {
        &self.timeline
    }

    /// Reads what was written since the last poll. `Ok(true)` when the
    /// timeline changed. A missing file is an empty timeline, not an error.
    pub fn poll(&mut self) -> std::io::Result<bool> {
        let mut file = match File::open(&self.path) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let had = self.offset > 0;
                self.reset();
                return Ok(had);
            }
            Err(e) => return Err(e),
        };
        let len = file.metadata()?.len();
        let mut changed = false;
        if len < self.offset {
            self.reset();
            changed = true;
        }
        if len == self.offset {
            return Ok(changed);
        }
        file.seek(SeekFrom::Start(self.offset))?;
        let mut chunk = Vec::new();
        file.take(POLL_BYTES).read_to_end(&mut chunk)?;
        self.offset += chunk.len() as u64;
        Ok(self.feed(&chunk) || changed)
    }

    fn reset(&mut self) {
        let path = std::mem::take(&mut self.path);
        *self = Self::new(path);
    }

    /// Parses whole lines from `bytes`, keeping a trailing part line for the next call.
    fn feed(&mut self, bytes: &[u8]) -> bool {
        let before = self.timeline.clone();
        let mut rest = bytes;
        while let Some(end) = rest.iter().position(|&b| b == b'\n') {
            let (line, tail) = rest.split_at(end);
            rest = &tail[1..];
            if self.partial.is_empty() {
                self.line(line);
            } else {
                let mut whole = std::mem::take(&mut self.partial);
                whole.extend_from_slice(line);
                self.line(&whole);
            }
        }
        if self.partial.len() + rest.len() <= LINE_BYTES {
            self.partial.extend_from_slice(rest);
        } else {
            // Too long to keep: drop it, and the rest of that line when it arrives.
            self.partial.clear();
        }
        self.timeline != before
    }

    fn line(&mut self, line: &[u8]) {
        if line.len() > LINE_BYTES {
            return;
        }
        let Ok(row) = serde_json::from_slice::<Value>(line) else { return };
        if row.get("isSidechain").and_then(Value::as_bool) == Some(true) {
            return;
        }
        let at = row.get("timestamp").and_then(Value::as_str).and_then(iso_ms);
        if let Some(at) = at {
            let facts = &mut self.timeline.facts;
            facts.started_ms = Some(facts.started_ms.map_or(at, |s| s.min(at)));
            facts.last_ms = Some(facts.last_ms.map_or(at, |l| l.max(at)));
        }
        if self.timeline.facts.cwd.is_none()
            && let Some(cwd) = row.get("cwd").and_then(Value::as_str)
        {
            self.timeline.facts.cwd = Some(cwd.to_owned());
            self.timeline.facts.branch = row.get("gitBranch").and_then(Value::as_str).filter(|b| !b.is_empty()).map(str::to_owned);
        }
        match row.get("type").and_then(Value::as_str) {
            Some("pr-link") => {
                if let Some(url) = row.get("prUrl").and_then(Value::as_str)
                    && !self.timeline.facts.prs.iter().any(|p| p == url)
                {
                    self.timeline.facts.prs.push(url.to_owned());
                }
            }
            Some("system") if row.get("subtype").and_then(Value::as_str) == Some("compact_boundary") => {
                self.timeline.facts.compactions += 1;
                self.timeline.entries.push(Entry::Compacted { at_ms: at });
            }
            Some("assistant") => self.assistant(&row),
            Some("user") => self.user(&row, at),
            Some("attachment") => {
                // A message typed or sent while Claude was working.
                let a = &row["attachment"];
                if a["type"] == "queued_command"
                    && a["commandMode"] == "prompt"
                    && let Some(text) = a.get("prompt").map(text_of)
                {
                    let origin = a.get("origin").and_then(|o| o.get("kind")).and_then(Value::as_str);
                    self.ask(&text, origin, a["isMeta"] == true, at);
                }
            }
            _ => {}
        }
    }

    fn assistant(&mut self, row: &Value) {
        let Some(parts) = row.pointer("/message/content").and_then(Value::as_array) else { return };
        for part in parts {
            if part["type"] != "tool_use" {
                continue;
            }
            let (Some(id), Some(name)) = (part["id"].as_str(), part["name"].as_str()) else { continue };
            let input = &part["input"];
            let pending = if name.ends_with("save_issue") || name.ends_with("create_issue") {
                // `save_issue` with an id updates an issue; only a new one counts.
                if input.get("id").is_some_and(|v| !v.is_null()) {
                    continue;
                }
                Pending { kind: MadeKind::Issue, title: input["title"].as_str().map(str::to_owned), tracker: true }
            } else if name == "Bash" {
                let Some(command) = input["command"].as_str() else { continue };
                let Some(kind) = gh_create(command) else { continue };
                Pending { kind, title: flag_title(command), tracker: false }
            } else {
                continue;
            };
            self.pending.insert(id.to_owned(), pending);
        }
    }

    fn user(&mut self, row: &Value, at: Option<i64>) {
        let content = row.pointer("/message/content").unwrap_or(&Value::Null);
        if let Some(parts) = content.as_array()
            && parts.iter().any(|p| p["type"] == "tool_result")
        {
            for part in parts.iter().filter(|p| p["type"] == "tool_result") {
                self.result(part, row.get("toolUseResult"));
            }
            return;
        }
        let origin = row.get("origin").and_then(|o| o.get("kind")).and_then(Value::as_str);
        self.ask(&text_of(content), origin, row["isMeta"] == true, at);
    }

    fn result(&mut self, part: &Value, stored: Option<&Value>) {
        let Some(id) = part["tool_use_id"].as_str() else { return };
        let Some(pending) = self.pending.remove(id) else { return };
        if part["is_error"] == true {
            return;
        }
        let output = {
            let text = text_of(&part["content"]);
            if text.trim().is_empty() { stored.map(stored_text).unwrap_or_default() } else { text }
        };
        let references: Vec<String> = if pending.tracker {
            tracker_ref(&output).into_iter().collect()
        } else {
            output.lines().map(str::trim).filter(|l| github_url(l, pending.kind)).map(str::to_owned).collect()
        };
        let Some(Entry::Ask(ask)) = self.timeline.entries.iter_mut().rev().find(|e| matches!(e, Entry::Ask(_))) else { return };
        for reference in references {
            if !ask.made.iter().any(|m| m.reference == reference) {
                ask.made.push(Made { kind: pending.kind, reference, title: pending.title.clone() });
            }
        }
    }

    /// Adds a row when `raw` is something a person or another session sent.
    fn ask(&mut self, raw: &str, origin: Option<&str>, meta: bool, at: Option<i64>) {
        let raw = raw.trim();
        let command = slash_command(raw);
        let peer = origin == Some("peer") || PEER_OPENINGS.iter().any(|p| raw.starts_with(p));
        let typed = match origin {
            Some("human") | Some("peer") => true,
            Some(_) => false,
            None => !meta && (command.is_some() || peer || (!raw.starts_with('<') && !INJECTED.iter().any(|p| raw.starts_with(p)))),
        };
        if !typed || raw.is_empty() {
            return;
        }
        let text = command.unwrap_or_else(|| first_line(raw));
        self.timeline.facts.asks += 1;
        self.timeline.entries.push(Entry::Ask(Ask { at_ms: at, text, from_peer: peer, made: Vec::new() }));
    }
}

/// The transcript a terminal's `transcript_path` label names, if it looks like
/// one: absolute, `.../projects/<folder>/<uuid>.jsonl`, with no `..`.
pub fn transcript_from_label(label: &str) -> Option<PathBuf> {
    let path = Path::new(label.trim());
    if !path.is_absolute() || path.components().any(|c| matches!(c, Component::ParentDir | Component::CurDir)) {
        return None;
    }
    let stem = path.file_name()?.to_str()?.strip_suffix(".jsonl")?;
    if !is_uuid(stem) {
        return None;
    }
    let folder = path.parent()?;
    folder.file_name()?;
    (folder.parent()?.file_name()? == "projects").then(|| path.to_path_buf())
}

fn is_uuid(s: &str) -> bool {
    s.len() == 36
        && s.char_indices().all(|(i, c)| if matches!(i, 8 | 13 | 18 | 23) { c == '-' } else { c.is_ascii_hexdigit() })
}

/// The text of a message's content: a string, or the text blocks of a list.
fn text_of(content: &Value) -> String {
    match content {
        Value::String(s) => s.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter_map(|p| match p {
                Value::String(s) => Some(s.as_str()),
                Value::Object(_) if p["type"] == "text" => p["text"].as_str(),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(" "),
        _ => String::new(),
    }
}

/// A tool's output as Claude Code stored it beside the row.
fn stored_text(stored: &Value) -> String {
    match stored {
        Value::Object(_) => stored["stdout"].as_str().map(str::to_owned).unwrap_or_else(|| stored.to_string()),
        other => text_of(other),
    }
}

/// `/name args` for a slash command row.
fn slash_command(raw: &str) -> Option<String> {
    let name = between(raw, "<command-name>", "</command-name>")?.trim();
    if !name.starts_with('/') {
        return None;
    }
    let args = between(raw, "<command-args>", "</command-args>").map(str::trim).unwrap_or("");
    Some(cut(format!("{name} {}", first_line(args)).trim_end()))
}

fn between<'a>(s: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let start = s.find(open)? + open.len();
    let len = s[start..].find(close)?;
    Some(&s[start..start + len])
}

fn first_line(s: &str) -> String {
    cut(s.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or(""))
}

fn cut(s: &str) -> String {
    match s.char_indices().nth(ASK_CHARS) {
        Some((i, _)) => format!("{}…", &s[..i]),
        None => s.to_owned(),
    }
}

/// `gh pr create` or `gh issue create` run as a command (not quoted in a search).
fn gh_create(command: &str) -> Option<MadeKind> {
    let words: Vec<&str> = command.split_whitespace().collect();
    words.windows(3).find_map(|w| match w {
        ["gh", "pr", "create"] => Some(MadeKind::PullRequest),
        ["gh", "issue", "create"] => Some(MadeKind::Issue),
        _ => None,
    })
}

/// The `--title "…"` / `-t '…'` a gh command passed.
fn flag_title(command: &str) -> Option<String> {
    for flag in ["--title ", "--title=", "-t "] {
        let Some(at) = command.find(flag) else { continue };
        let rest = command[at + flag.len()..].trim_start();
        let quote = rest.chars().next().filter(|c| *c == '"' || *c == '\'')?;
        let body = &rest[1..];
        let title = &body[..body.find(quote)?];
        if !title.trim().is_empty() {
            return Some(cut(title.trim()));
        }
    }
    None
}

/// A line that is exactly a GitHub pull request or issue URL of `kind`.
fn github_url(line: &str, kind: MadeKind) -> bool {
    let Some(rest) = line.strip_prefix("https://github.com/") else { return false };
    let parts: Vec<&str> = rest.split('/').collect();
    let want = match kind {
        MadeKind::PullRequest => "pull",
        MadeKind::Issue => "issues",
    };
    parts.len() == 4
        && !parts[0].is_empty()
        && !parts[1].is_empty()
        && parts[2] == want
        && !parts[3].is_empty()
        && parts[3].bytes().all(|b| b.is_ascii_digit())
}

/// The id (`ABC-123`) or URL a tracker tool's result names for the new item.
fn tracker_ref(output: &str) -> Option<String> {
    let made: Value = serde_json::from_str(output.trim()).ok()?;
    let id = made["identifier"].as_str().or(made["id"].as_str()).filter(|id| is_tracker_id(id));
    id.or(made["url"].as_str()).map(str::to_owned)
}

fn is_tracker_id(id: &str) -> bool {
    let Some((team, number)) = id.split_once('-') else { return false };
    !team.is_empty() && team.bytes().all(|b| b.is_ascii_uppercase()) && !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())
}

/// Milliseconds since the Unix epoch for `YYYY-MM-DDTHH:MM:SS[.fff]Z`, the
/// form Claude Code writes. Anything else is `None`.
fn iso_ms(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() < 20 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' || b[16] != b':' || *b.last()? != b'Z' {
        return None;
    }
    let num = |r: std::ops::Range<usize>| -> Option<i64> { s.get(r)?.parse().ok() };
    let (y, mo, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (h, mi, sec) = (num(11..13)?, num(14..16)?, num(17..19)?);
    let frac = &s[19..s.len() - 1];
    let ms = match frac.strip_prefix('.') {
        Some(digits) if !digits.is_empty() && digits.bytes().all(|c| c.is_ascii_digit()) => {
            format!("{:0<3}", &digits[..digits.len().min(3)]).parse::<i64>().ok()?
        }
        None if frac.is_empty() => 0,
        _ => return None,
    };
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || sec > 60 {
        return None;
    }
    // Days from 1970-01-01 (Howard Hinnant's days_from_civil).
    let y = if mo <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if mo > 2 { mo - 3 } else { mo + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(((days * 24 + h) * 60 + mi) * 60_000 + sec * 1000 + ms)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::Write as _;

    fn lines(rows: &[Value]) -> String {
        rows.iter().map(|r| format!("{r}\n")).collect()
    }

    fn read(rows: &[Value]) -> Timeline {
        let mut reader = Reader::new(PathBuf::new());
        reader.feed(lines(rows).as_bytes());
        reader.timeline
    }

    fn user(text: &str, at: &str) -> Value {
        json!({"type": "user", "timestamp": at, "cwd": "/w/app", "gitBranch": "main", "message": {"role": "user", "content": text}})
    }

    fn asks(t: &Timeline) -> Vec<&Ask> {
        t.entries.iter().filter_map(|e| if let Entry::Ask(a) = e { Some(a) } else { None }).collect()
    }

    #[test]
    fn typed_rows_become_asks_with_facts() {
        let t = read(&[
            user("Add issue trailers\nto PR bodies", "2026-12-11T13:05:00.000Z"),
            json!({"type": "assistant", "timestamp": "2026-12-11T13:06:00Z", "message": {"content": [{"type": "text", "text": "ok"}]}}),
            user("go", "2026-12-11T13:22:00.500Z"),
        ]);
        let a = asks(&t);
        assert_eq!(a.iter().map(|a| a.text.as_str()).collect::<Vec<_>>(), ["Add issue trailers", "go"]);
        assert_eq!(t.facts.asks, 2);
        assert_eq!(t.facts.cwd.as_deref(), Some("/w/app"));
        assert_eq!(t.facts.branch.as_deref(), Some("main"));
        assert_eq!(t.facts.started_ms, iso_ms("2026-12-11T13:05:00Z"));
        assert_eq!(t.facts.last_ms, Some(iso_ms("2026-12-11T13:22:00Z").unwrap() + 500));
    }

    #[test]
    fn injected_meta_sidechain_and_tool_results_are_not_asks() {
        let t = read(&[
            json!({"type": "user", "isMeta": true, "message": {"content": "skill text"}}),
            json!({"type": "user", "isSidechain": true, "message": {"content": "subagent prompt"}}),
            user("<system-reminder>x</system-reminder>", "2026-12-11T13:00:00Z"),
            user("This session is being continued from a previous conversation", "2026-12-11T13:00:00Z"),
            json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "t1", "content": "out"}]}}),
            json!({"type": "user", "origin": {"kind": "auto-continuation"}, "message": {"content": "plan"}}),
        ]);
        assert!(t.entries.is_empty());
        assert_eq!(t.facts.asks, 0);
    }

    #[test]
    fn slash_commands_peers_and_queued_prompts() {
        let t = read(&[
            user("<command-message>timeline</command-message>\n<command-name>/go:timeline</command-name>\n<command-args>last hour</command-args>", "2026-12-11T13:00:00Z"),
            user("<hc from=\"t3\">review findings</hc>", "2026-12-11T13:01:00Z"),
            json!({"type": "user", "origin": {"kind": "peer"}, "message": {"content": "from a teammate"}}),
            json!({"type": "attachment", "timestamp": "2026-12-11T13:02:00Z", "attachment": {"type": "queued_command", "commandMode": "prompt", "prompt": "also fix the test"}}),
        ]);
        let a = asks(&t);
        assert_eq!(a[0].text, "/go:timeline last hour");
        assert!(!a[0].from_peer);
        assert!(a[1].from_peer && a[2].from_peer);
        assert_eq!(a[3].text, "also fix the test");
        assert!(!a[3].from_peer);
    }

    #[test]
    fn created_prs_and_issues_land_on_the_ask_before_them() {
        let t = read(&[
            user("ship it", "2026-12-11T13:00:00Z"),
            json!({"type": "assistant", "message": {"content": [
                {"type": "tool_use", "id": "a", "name": "Bash", "input": {"command": "gh pr create --title \"Add issue trailers\" --body x"}},
                {"type": "tool_use", "id": "b", "name": "mcp__linear__save_issue", "input": {"title": "Toast link", "team": "CAM"}},
                {"type": "tool_use", "id": "c", "name": "mcp__linear__save_issue", "input": {"id": "CAM-1", "title": "update"}},
                {"type": "tool_use", "id": "d", "name": "Bash", "input": {"command": "gh search issues 'gh issue create'"}},
                {"type": "tool_use", "id": "e", "name": "Bash", "input": {"command": "gh issue create -t 'Broken' -b x"}},
            ]}}),
            json!({"type": "user", "message": {"content": [
                {"type": "tool_result", "tool_use_id": "a", "content": "Creating pull request\nhttps://github.com/o/r/pull/12\n"},
                {"type": "tool_result", "tool_use_id": "b", "content": "{\"identifier\": \"CAM-2731\", \"url\": \"https://linear.app/x\"}"},
                {"type": "tool_result", "tool_use_id": "c", "content": "{\"identifier\": \"CAM-1\"}"},
                {"type": "tool_result", "tool_use_id": "d", "content": "https://github.com/o/r/issues/9"},
                {"type": "tool_result", "tool_use_id": "e", "is_error": true, "content": "https://github.com/o/r/issues/10"},
            ]}}),
        ]);
        let made = &asks(&t)[0].made;
        assert_eq!(made.len(), 2, "{made:?}");
        assert_eq!(made[0], Made { kind: MadeKind::PullRequest, reference: "https://github.com/o/r/pull/12".into(), title: Some("Add issue trailers".into()) });
        assert_eq!(made[1], Made { kind: MadeKind::Issue, reference: "CAM-2731".into(), title: Some("Toast link".into()) });
    }

    #[test]
    fn output_stored_beside_the_row_counts() {
        let t = read(&[
            user("open the pr", "2026-12-11T13:00:00Z"),
            json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "a", "name": "Bash", "input": {"command": "cd x && gh pr create --fill"}}]}}),
            json!({"type": "user", "toolUseResult": {"stdout": "https://github.com/o/r/pull/3"}, "message": {"content": [{"type": "tool_result", "tool_use_id": "a", "content": ""}]}}),
        ]);
        assert_eq!(asks(&t)[0].made[0].reference, "https://github.com/o/r/pull/3");
        assert_eq!(asks(&t)[0].made[0].title, None);
    }

    #[test]
    fn compactions_and_pr_links() {
        let t = read(&[
            user("a", "2026-12-11T13:00:00Z"),
            json!({"type": "system", "subtype": "compact_boundary", "timestamp": "2026-12-11T14:10:00Z"}),
            json!({"type": "pr-link", "prUrl": "https://github.com/o/r/pull/12"}),
            json!({"type": "pr-link", "prUrl": "https://github.com/o/r/pull/12"}),
            user("b", "2026-12-11T14:12:00Z"),
        ]);
        assert!(matches!(t.entries[1], Entry::Compacted { at_ms: Some(_) }));
        assert_eq!(t.facts.compactions, 1);
        assert_eq!(t.facts.prs, ["https://github.com/o/r/pull/12"]);
    }

    #[test]
    fn long_text_is_cut_and_bad_lines_are_skipped() {
        let long = "x".repeat(500);
        let mut reader = Reader::new(PathBuf::new());
        reader.feed(format!("not json\n{}\n", user(&long, "2026-12-11T13:00:00Z")).as_bytes());
        let a = asks(&reader.timeline);
        assert_eq!(a[0].text.chars().count(), ASK_CHARS + 1);
        assert!(a[0].text.ends_with('…'));
    }

    #[test]
    fn polls_read_only_new_bytes_and_restart_on_a_shorter_file() {
        let dir = std::env::temp_dir().join(format!("st-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.jsonl");
        let first = lines(&[user("one", "2026-12-11T13:00:00Z")]);
        let second = format!("{}", user("two", "2026-12-11T13:01:00Z"));
        std::fs::write(&path, &first).unwrap();
        let mut reader = Reader::new(path.clone());
        assert!(reader.poll().unwrap());
        assert!(!reader.poll().unwrap(), "nothing new");

        // Half a line waits for its end.
        let mut f = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
        let (head, tail) = second.split_at(20);
        f.write_all(head.as_bytes()).unwrap();
        assert!(!reader.poll().unwrap());
        f.write_all(format!("{tail}\n").as_bytes()).unwrap();
        assert!(reader.poll().unwrap());
        assert_eq!(asks(reader.timeline()).len(), 2);

        // Replaced by a shorter file: start over.
        std::fs::write(&path, lines(&[user("fresh", "2026-12-11T15:00:00Z")])).unwrap();
        assert!(reader.poll().unwrap());
        assert_eq!(asks(reader.timeline()).iter().map(|a| a.text.as_str()).collect::<Vec<_>>(), ["fresh"]);

        std::fs::remove_file(&path).unwrap();
        assert!(reader.poll().unwrap(), "gone: empty again");
        assert!(reader.timeline().entries.is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn label_must_name_a_transcript() {
        let ok = "/Users/a/.claude/projects/-Users-a-app/0b6f2a4e-1c2d-4e5f-8a9b-0c1d2e3f4a5b.jsonl";
        assert_eq!(transcript_from_label(ok), Some(PathBuf::from(ok)));
        assert_eq!(transcript_from_label(&format!(" {ok}\n")), Some(PathBuf::from(ok)));
        for bad in [
            "",
            "relative/projects/x/0b6f2a4e-1c2d-4e5f-8a9b-0c1d2e3f4a5b.jsonl",
            "/Users/a/.claude/projects/x/notes.jsonl",
            "/Users/a/.claude/projects/x/0b6f2a4e-1c2d-4e5f-8a9b-0c1d2e3f4a5b.json",
            "/Users/a/.claude/other/x/0b6f2a4e-1c2d-4e5f-8a9b-0c1d2e3f4a5b.jsonl",
            "/Users/a/.claude/projects/0b6f2a4e-1c2d-4e5f-8a9b-0c1d2e3f4a5b.jsonl",
            "/Users/a/.claude/projects/x/../../../etc/0b6f2a4e-1c2d-4e5f-8a9b-0c1d2e3f4a5b.jsonl",
        ] {
            assert_eq!(transcript_from_label(bad), None, "{bad}");
        }
    }

    #[test]
    fn iso_times() {
        assert_eq!(iso_ms("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(iso_ms("2026-12-11T14:46:25.123Z"), Some(1_797_000_385_123));
        assert_eq!(iso_ms("2024-02-29T00:00:00.5Z"), Some(1_709_164_800_500));
        for bad in ["", "2026-12-11 14:46:25Z", "2026-13-11T14:46:25Z", "2026-12-11T14:46:25+01:00", "2026-12-11T14:46:25.Z"] {
            assert_eq!(iso_ms(bad), None, "{bad}");
        }
    }
}
