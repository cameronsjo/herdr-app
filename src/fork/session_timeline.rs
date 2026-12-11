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
//!
//! Every string in a [`Timeline`] is display text from the transcript, which
//! holds what the model and its tools wrote. Control and bidi characters are
//! removed and links are `https://` only, but a reader still shows them as
//! plain text, never as markup or a command.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};

use serde_json::Value;

/// Most of a row's text kept: the first line, cut to this many characters.
const ASK_CHARS: usize = 240;
/// Most characters of a folder path kept.
const PATH_CHARS: usize = 1024;
/// Most bytes one poll reads. A longer backlog takes several polls, so the
/// first open of a big transcript doesn't stall its thread.
const POLL_BYTES: u64 = 16 * 1024 * 1024;
/// A line longer than this (a huge tool result) is skipped unread.
const LINE_BYTES: usize = 32 * 1024 * 1024;
/// Envelopes that mark a message from another session or agent, not the person.
const PEER_OPENINGS: &[&str] = &["<hc ", "<hc>", "<relay", "<teammate-message", "<cross-session-message", "<agent-message"];
/// Wrapper tags around a peer's text; only these come off a peer row.
const PEER_TAGS: &[&str] = &["hc", "relay", "teammate-message", "cross-session-message", "agent-message"];
/// Text Claude Code writes as a user row that nobody typed.
const INJECTED: &[&str] = &[
    "This session is being continued",
    "[Request interrupted",
    "Caveat: The messages below",
    "<system-reminder",
    "<local-command-",
    "<task-notification",
    "<user-prompt-submit-hook",
    "<bash-stdout",
    "<bash-stderr",
];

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
    /// The row the call was made under: a result can arrive after a newer row.
    ask: Option<usize>,
}

/// Reads one transcript, a little more on each poll.
pub struct Reader {
    path: PathBuf,
    offset: u64,
    partial: Vec<u8>,
    /// Inside a line too long to keep: drop bytes until its newline.
    skipping: bool,
    /// The file's first bytes, to notice it was replaced by one at least as long.
    head: Vec<u8>,
    /// More bytes were waiting than one poll reads.
    behind: bool,
    /// The timeline changed since the last poll.
    dirty: bool,
    pending: HashMap<String, Pending>,
    timeline: Timeline,
}

/// How many first bytes identify a file across polls.
const HEAD_BYTES: usize = 256;

impl Reader {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            offset: 0,
            partial: Vec::new(),
            skipping: false,
            head: Vec::new(),
            behind: false,
            dirty: false,
            pending: HashMap::new(),
            timeline: Timeline::default(),
        }
    }

    /// The last poll left bytes unread: poll again soon rather than waiting.
    pub fn behind(&self) -> bool {
        self.behind
    }

    pub fn timeline(&self) -> &Timeline {
        &self.timeline
    }

    /// Reads what was written since the last poll. `Ok(true)` when the
    /// timeline changed. A missing file is an empty timeline, not an error;
    /// anything but a regular file (a pipe would block the read) is an error.
    pub fn poll(&mut self) -> std::io::Result<bool> {
        let mut file = match open_regular(&self.path) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let had = self.offset > 0;
                self.reset();
                return Ok(had);
            }
            Err(e) => return Err(e),
        };
        let len = file.metadata()?.len();
        let mut head = Vec::new();
        (&mut file).take(HEAD_BYTES as u64).read_to_end(&mut head)?;
        // Shorter, or different first bytes: a new file at the same path. Claude Code
        // only appends to a transcript, so a same-head rewrite isn't looked for.
        let replaced = len < self.offset || !(head.starts_with(&self.head) || self.head.starts_with(&head));
        if replaced {
            self.reset();
            self.dirty = true;
        }
        if self.head.len() < head.len() {
            self.head = head;
        }
        if len > self.offset {
            file.seek(SeekFrom::Start(self.offset))?;
            let mut chunk = Vec::new();
            file.take(POLL_BYTES).read_to_end(&mut chunk)?;
            self.offset += chunk.len() as u64;
            self.feed(&chunk);
        }
        self.behind = len > self.offset;
        Ok(std::mem::take(&mut self.dirty))
    }

    fn reset(&mut self) {
        let path = std::mem::take(&mut self.path);
        *self = Self::new(path);
    }

    /// Parses whole lines from `bytes`, keeping a trailing part line for the next call.
    fn feed(&mut self, bytes: &[u8]) {
        let mut rest = bytes;
        while let Some(end) = rest.iter().position(|&b| b == b'\n') {
            let (line, tail) = rest.split_at(end);
            rest = &tail[1..];
            if std::mem::take(&mut self.skipping) {
                continue;
            }
            if self.partial.is_empty() {
                self.line(line);
            } else {
                let mut whole = std::mem::take(&mut self.partial);
                whole.extend_from_slice(line);
                self.line(&whole);
            }
        }
        if self.skipping {
            return;
        }
        if self.partial.len() + rest.len() <= LINE_BYTES {
            self.partial.extend_from_slice(rest);
        } else {
            // Too long to keep: drop it, and the rest of that line when it arrives.
            self.partial.clear();
            self.skipping = true;
        }
    }

    fn line(&mut self, line: &[u8]) {
        if line.len() > LINE_BYTES {
            return;
        }
        // Zero-DOM borrowed header peek: skips full `serde_json::Value` allocation for
        // `isSidechain: true` rows and ignored types (`progress`, `file-history-snapshot`, etc.)
        // while still updating session `started_ms`/`last_ms`/`cwd`/`branch`.
        #[derive(serde::Deserialize)]
        struct RowPeek<'a> {
            #[serde(rename = "isSidechain")]
            is_sidechain: Option<bool>,
            #[serde(rename = "type", borrow)]
            typ: Option<std::borrow::Cow<'a, str>>,
            #[serde(borrow)]
            subtype: Option<std::borrow::Cow<'a, str>>,
            #[serde(borrow)]
            timestamp: Option<std::borrow::Cow<'a, str>>,
            #[serde(borrow)]
            cwd: Option<std::borrow::Cow<'a, str>>,
            #[serde(rename = "gitBranch", borrow)]
            git_branch: Option<std::borrow::Cow<'a, str>>,
        }
        let Ok(peek) = serde_json::from_slice::<RowPeek<'_>>(line) else { return };
        if peek.is_sidechain == Some(true) {
            return;
        }
        let at = peek.timestamp.as_deref().and_then(iso_ms);
        if let Some(at) = at {
            let facts = &mut self.timeline.facts;
            let (started, last) = (Some(facts.started_ms.map_or(at, |s| s.min(at))), Some(facts.last_ms.map_or(at, |l| l.max(at))));
            if (started, last) != (facts.started_ms, facts.last_ms) {
                (facts.started_ms, facts.last_ms) = (started, last);
                self.dirty = true;
            }
        }
        if self.timeline.facts.cwd.is_none()
            && let Some(cwd) = peek.cwd.as_deref()
        {
            self.timeline.facts.cwd = Some(clean(cwd, PATH_CHARS));
            self.timeline.facts.branch = peek.git_branch.as_deref().filter(|b| !b.is_empty()).map(|b| clean(b, ASK_CHARS));
            self.dirty = true;
        }
        match peek.typ.as_deref() {
            Some("system") if peek.subtype.as_deref() == Some("compact_boundary") => {
                self.timeline.facts.compactions += 1;
                self.timeline.entries.push(Entry::Compacted { at_ms: at });
                self.dirty = true;
                return;
            }
            Some("pr-link" | "assistant" | "user" | "attachment") => {}
            _ => return,
        }
        let Ok(row) = serde_json::from_slice::<Value>(line) else { return };
        match peek.typ.as_deref() {
            Some("pr-link") => {
                if let Some(url) = row.get("prUrl").and_then(Value::as_str)
                    && github_url(url, MadeKind::PullRequest)
                    && !self.timeline.facts.prs.iter().any(|p| p == url)
                {
                    self.timeline.facts.prs.push(url.to_owned());
                    self.dirty = true;
                }
            }
            Some("assistant") => self.assistant(&row),
            Some("user") => self.user(&row, at),
            Some("attachment") => {
                // A message typed or sent while Claude was working.
                let a = &row["attachment"];
                if a["type"] == "queued_command"
                    && a["commandMode"] == "prompt"
                    && let Some(text) = a.get("prompt").map(typed_text)
                {
                    let origin = a.get("origin").and_then(|o| o.get("kind")).and_then(Value::as_str);
                    self.ask(&text, origin, a["isMeta"] == true, at);
                }
            }
            _ => {}
        }
    }

    fn assistant(&mut self, row: &Value) {
        let ask = self.timeline.entries.iter().rposition(|e| matches!(e, Entry::Ask(_)));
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
                Pending { kind: MadeKind::Issue, title: input["title"].as_str().map(|t| clean(t, ASK_CHARS)), tracker: true, ask }
            } else if name == "Bash" {
                let Some(command) = input["command"].as_str() else { continue };
                let Some(kind) = gh_create(command) else { continue };
                Pending { kind, title: flag_title(command), tracker: false, ask }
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
        self.ask(&typed_text(content), origin, row["isMeta"] == true, at);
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
        // A pull request the session opened counts in the facts as Claude Code's own link does,
        // whether or not a row asked for it.
        if pending.kind == MadeKind::PullRequest {
            for reference in &references {
                if !self.timeline.facts.prs.contains(reference) {
                    self.timeline.facts.prs.push(reference.clone());
                    self.dirty = true;
                }
            }
        }
        let Some(Entry::Ask(ask)) = pending.ask.and_then(|i| self.timeline.entries.get_mut(i)) else { return };
        for reference in references {
            if !ask.made.iter().any(|m| m.reference == reference) {
                ask.made.push(Made { kind: pending.kind, reference, title: pending.title.clone() });
                self.dirty = true;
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
            None => !meta && (command.is_some() || peer || !injected(raw)),
        };
        let text = command.unwrap_or_else(|| first_line(if peer { peer_body(raw) } else { raw }));
        if !typed || text.is_empty() {
            return;
        }
        self.timeline.facts.asks += 1;
        self.timeline.entries.push(Entry::Ask(Ask { at_ms: at, text, from_peer: peer, made: Vec::new() }));
        self.dirty = true;
    }
}

/// The transcript a terminal's `transcript_path` label names, if it looks like
/// one: absolute, `.../projects/<folder>/<uuid>.jsonl`, with no `..`.
pub fn transcript_from_label(label: &str) -> Option<PathBuf> {
    let path = Path::new(label.trim());
    if !path.is_absolute() || path.components().any(|c| matches!(c, Component::ParentDir)) {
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

/// Opens `path` only when it is a regular file, without blocking on a pipe.
fn open_regular(path: &Path) -> std::io::Result<File> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NONBLOCK);
    }
    let file = options.open(path)?;
    if !file.metadata()?.is_file() {
        return Err(std::io::Error::other("not a regular file"));
    }
    Ok(file)
}

/// Text Claude Code put in a user row that nobody typed.
fn injected(text: &str) -> bool {
    INJECTED.iter().any(|p| text.starts_with(p))
}

/// What the sender wrote in a user row: a string, or the text blocks of a
/// list, leaving out blocks Claude Code added (a reminder before the prompt).
fn typed_text(content: &Value) -> String {
    match content {
        Value::Array(parts) => parts
            .iter()
            .filter_map(|p| match p {
                Value::String(s) => Some(s.as_str()),
                Value::Object(_) if p["type"] == "text" => p["text"].as_str(),
                _ => None,
            })
            .filter(|t| !injected(t.trim_start()))
            .collect::<Vec<_>>()
            .join("\n"),
        other => text_of(other),
    }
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

/// A peer message's text inside its wrapper (`<hc from="t3">text</hc>` → `text`, up to the
/// first `</hc>`), or the message as it is when its opening tag doesn't end on its first line.
fn peer_body(raw: &str) -> &str {
    let Some(rest) = raw.strip_prefix('<') else { return raw };
    let first = rest.split('\n').next().unwrap_or_default();
    let Some(end) = first.find('>') else { return raw };
    let name = &first[..first.find(|c: char| c.is_whitespace() || c == '>').unwrap_or(end)];
    if !PEER_TAGS.contains(&name) {
        return raw;
    }
    let open = &rest[end + 1..];
    let body = match open.find(&format!("</{name}>")) {
        Some(i) if !name.is_empty() => &open[..i],
        _ => open,
    };
    if body.trim().is_empty() { raw } else { body }
}

fn first_line(s: &str) -> String {
    s.lines().map(|l| cut(l.trim())).map(|l| l.trim().to_owned()).find(|l| !l.is_empty()).unwrap_or_default()
}

fn cut(s: &str) -> String {
    clean(s, ASK_CHARS)
}

/// `s` without control, format or bidi characters (terminal escapes, a
/// right-to-left override), cut to `max` characters with an ellipsis.
fn clean(s: &str, max: usize) -> String {
    let mut out = String::new();
    for (n, c) in s.chars().filter(|c| !hidden(*c)).enumerate() {
        if n == max {
            out.push('…');
            break;
        }
        out.push(c);
    }
    out
}

fn hidden(c: char) -> bool {
    c.is_control() || unicode_properties::UnicodeGeneralCategory::general_category(c) == unicode_properties::GeneralCategory::Format || matches!(c, '\u{2028}' | '\u{2029}')
}

/// `gh pr create` or `gh issue create` run as a command (not quoted in a search).
/// `gh -R o/r pr create` and `gh --repo=o/r issue create` count too.
fn gh_create(command: &str) -> Option<MadeKind> {
    let words: Vec<&str> = command.split_whitespace().collect();
    (0..words.len()).filter(|&i| words[i] == "gh").find_map(|i| {
        let mut rest = &words[i + 1..];
        while let [flag, tail @ ..] = rest {
            rest = match *flag {
                "-R" | "--repo" => tail.get(1..).unwrap_or(&[]),
                f if f.starts_with("--repo=") => tail,
                _ => break,
            };
        }
        match rest {
            ["pr", "create", ..] => Some(MadeKind::PullRequest),
            ["issue", "create", ..] => Some(MadeKind::Issue),
            _ => None,
        }
    })
}

/// The `--title "…"` / `-t '…'` a gh command passed: best effort, the first
/// quoted one up to its next quote (an escaped quote ends it early).
fn flag_title(command: &str) -> Option<String> {
    for flag in [" --title ", " --title=", " -t "] {
        let Some(at) = command.find(flag) else { continue };
        let rest = command[at + flag.len()..].trim_start();
        let Some(quote) = rest.chars().next().filter(|c| *c == '"' || *c == '\'') else { continue };
        let body = &rest[1..];
        let Some(end) = body.find(quote) else { continue };
        let title = body[..end].trim();
        if !title.is_empty() {
            return Some(cut(title));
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
    let name = |p: &str, max: usize| !p.is_empty() && p != "." && p != ".." && p.len() <= max && p.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
    parts.len() == 4
        && name(parts[0], 39)
        && !parts[0].starts_with('.')
        && name(parts[1], 100)
        && parts[2] == want
        && parts[3].len() <= 9
        && !parts[3].is_empty()
        && parts[3].bytes().all(|b| b.is_ascii_digit())
}

/// The id (`ABC-123`) or URL a tracker tool's result names for the new item.
fn tracker_ref(output: &str) -> Option<String> {
    let made: Value = serde_json::from_str(output.trim()).ok()?;
    let id = [&made["identifier"], &made["id"]].into_iter().filter_map(Value::as_str).find(|id| is_tracker_id(id));
    let url = made["url"].as_str().filter(|u| u.starts_with("https://") && u.len() <= 2048 && !u.chars().any(|c| hidden(c) || c.is_whitespace()));
    id.or(url).map(str::to_owned)
}

/// `TEAM-123`: a team key (an uppercase letter, then uppercase letters or digits) and a number.
fn is_tracker_id(id: &str) -> bool {
    let Some((team, number)) = id.split_once('-') else { return false };
    team.len() <= 10
        && team.starts_with(|c: char| c.is_ascii_uppercase())
        && team.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        && !number.is_empty()
        && number.len() <= 9
        && number.bytes().all(|b| b.is_ascii_digit())
}

/// Milliseconds since the Unix epoch for `YYYY-MM-DDTHH:MM:SS[.fff]Z`, the
/// form Claude Code writes. Anything else is `None`.
fn iso_ms(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() < 20 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' || b[16] != b':' || *b.last()? != b'Z' {
        return None;
    }
    let num = |r: std::ops::Range<usize>| -> Option<i64> { s.get(r).filter(|d| d.bytes().all(|c| c.is_ascii_digit()))?.parse().ok() };
    let (y, mo, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (h, mi, sec) = (num(11..13)?, num(14..16)?, num(17..19)?);
    let frac = &s[19..s.len() - 1];
    let ms = match frac.strip_prefix('.') {
        Some(digits) if !digits.is_empty() && digits.bytes().all(|c| c.is_ascii_digit()) => {
            let db = digits.as_bytes();
            let d0 = i64::from(db[0] - b'0');
            let d1 = db.get(1).map_or(0, |&c| i64::from(c - b'0'));
            let d2 = db.get(2).map_or(0, |&c| i64::from(c - b'0'));
            d0 * 100 + d1 * 10 + d2
        }
        None if frac.is_empty() => 0,
        _ => return None,
    };
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let month_days = match mo {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if !(1..=12).contains(&mo) || !(1..=month_days).contains(&d) || h > 23 || mi > 59 || sec > 60 {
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
        assert_eq!(a[1].text, "review findings");
        assert_eq!(a[3].text, "also fix the test");
        assert!(!a[3].from_peer);
        // A peer's text that only starts with an ordinary tag keeps it.
        let t = read(&[json!({"type": "user", "origin": {"kind": "peer"}, "message": {"content": "<Button disabled> remains clickable"}})]);
        assert_eq!(asks(&t)[0].text, "<Button disabled> remains clickable");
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
        assert_eq!(t.facts.prs, ["https://github.com/o/r/pull/3"], "an opened PR counts in the facts");
        let early = read(&[
            json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "a", "name": "Bash", "input": {"command": "gh pr create --fill"}}]}}),
            json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "a", "content": "https://github.com/o/r/pull/4"}]}}),
        ]);
        assert_eq!(early.facts.prs, ["https://github.com/o/r/pull/4"], "with no row before it too");
    }

    #[test]
    fn peer_wrappers_come_off() {
        assert_eq!(peer_body("<hc from=\"t3\">review found a gap</hc>"), "review found a gap");
        assert_eq!(peer_body("<relay session=\"x\">\nline one\nline two\n</relay>"), "\nline one\nline two\n");
        assert_eq!(peer_body("<hc>open only"), "open only");
        assert_eq!(peer_body("<hc from=t3"), "<hc from=t3");
        assert_eq!(peer_body("<hc></hc>"), "<hc></hc>");
        assert_eq!(peer_body("<hc>a</hc>\n<hc>b</hc>"), "a");
        assert_eq!(peer_body("<hc>use <b>x</b></hc>"), "use <b>x</b>");
        assert_eq!(peer_body("<hc>日本語</hc>"), "日本語");
        assert_eq!(peer_body("<hc from=t3 long\ntext > more"), "<hc from=t3 long\ntext > more");
        assert_eq!(peer_body("<Button disabled> remains clickable"), "<Button disabled> remains clickable");
        assert_eq!(peer_body("<b>bold</b> text"), "<b>bold</b> text");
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
        // An absolute path on this OS (a Unix path is relative on Windows).
        let ok = std::env::temp_dir().join(".claude/projects/-Users-a-app/0b6f2a4e-1c2d-4e5f-8a9b-0c1d2e3f4a5b.jsonl");
        let ok = ok.to_str().unwrap();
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
    fn a_reminder_block_before_the_prompt_is_left_out() {
        let t = read(&[
            json!({"type": "user", "message": {"content": [
                {"type": "text", "text": "<system-reminder>ctx</system-reminder>"},
                {"type": "text", "text": "the real prompt"},
            ]}}),
            user("<div> why is this broken", "2026-12-11T13:00:00Z"),
            json!({"type": "user", "message": {"content": [{"type": "text", "text": "<system-reminder>only</system-reminder>"}]}}),
        ]);
        assert_eq!(asks(&t).iter().map(|a| a.text.as_str()).collect::<Vec<_>>(), ["the real prompt", "<div> why is this broken"]);
    }

    #[test]
    fn a_result_after_a_queued_prompt_stays_on_the_row_that_made_it() {
        let t = read(&[
            user("first", "2026-12-11T13:00:00Z"),
            json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "a", "name": "Bash", "input": {"command": "gh -R o/r pr create --title 'One'"}}]}}),
            json!({"type": "attachment", "attachment": {"type": "queued_command", "commandMode": "prompt", "prompt": "queued"}}),
            json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "a", "content": "https://github.com/o/r/pull/7"}]}}),
        ]);
        let a = asks(&t);
        assert_eq!(a[0].made.len(), 1);
        assert_eq!(a[0].made[0].title.as_deref(), Some("One"));
        assert!(a[1].made.is_empty());
    }

    #[test]
    fn gh_commands_and_titles() {
        assert_eq!(gh_create("gh --repo=o/r issue create -t x"), Some(MadeKind::Issue));
        assert_eq!(gh_create("cd a && gh --repo o/r pr create"), Some(MadeKind::PullRequest));
        assert_eq!(gh_create("gh pr view 3"), None);
        assert_eq!(flag_title("gh pr create --title foo --title=\"Bar\""), Some("Bar".into()));
        assert_eq!(flag_title("gh pr create --fill-first"), None);
    }

    #[test]
    fn tracker_ids_and_urls() {
        assert_eq!(tracker_ref(r#"{"identifier": "T3-12"}"#), Some("T3-12".into()));
        assert_eq!(tracker_ref(r#"{"identifier": "nope", "id": "CAM-4"}"#), Some("CAM-4".into()));
        assert_eq!(tracker_ref(r#"{"id": "uuid", "url": "https://linear.app/x"}"#), Some("https://linear.app/x".into()));
        assert_eq!(tracker_ref(r#"{"url": "javascript:alert(1)"}"#), None);
        let t = read(&[json!({"type": "pr-link", "prUrl": "javascript:x"})]);
        assert!(t.facts.prs.is_empty());
    }

    #[test]
    fn control_and_bidi_characters_are_removed() {
        let t = read(&[json!({"type": "user", "cwd": "/a\u{1b}]8;;x\u{7}", "message": {"content": "hi\u{1b}[2J\u{202e}evil"}})]);
        assert_eq!(asks(&t)[0].text, "hi[2Jevil");
        assert_eq!(t.facts.cwd.as_deref(), Some("/a]8;;x"));
    }

    #[test]
    fn the_rest_of_a_dropped_line_is_skipped() {
        let mut reader = Reader::new(PathBuf::new());
        reader.feed(&vec![b'x'; LINE_BYTES + 1]);
        reader.feed(format!("{}\n{}\n", user("tail", "2026-12-11T13:00:00Z"), user("next", "2026-12-11T13:01:00Z")).as_bytes());
        assert_eq!(asks(&reader.timeline).iter().map(|a| a.text.as_str()).collect::<Vec<_>>(), ["next"]);
    }

    #[test]
    fn a_replaced_file_as_long_as_the_old_one_starts_over() {
        let dir = std::env::temp_dir().join(format!("st-r-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.jsonl");
        std::fs::write(&path, lines(&[user("old", "2026-12-11T13:00:00Z")])).unwrap();
        let mut reader = Reader::new(path.clone());
        assert!(reader.poll().unwrap());
        std::fs::write(&path, lines(&[user("new one", "2026-12-11T15:00:00Z"), user("and more", "2026-12-11T15:01:00Z")])).unwrap();
        assert!(reader.poll().unwrap());
        assert_eq!(asks(reader.timeline()).iter().map(|a| a.text.as_str()).collect::<Vec<_>>(), ["new one", "and more"]);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[cfg(unix)]
    #[test]
    fn a_pipe_is_refused_without_blocking() {
        let dir = std::env::temp_dir().join(format!("st-p-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("p.jsonl");
        let c = std::ffi::CString::new(path.to_str().unwrap()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
        assert!(Reader::new(path).poll().is_err());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn github_urls_need_plain_names_and_format_characters_go() {
        assert!(github_url("https://github.com/o-1/r.x_y/pull/12", MadeKind::PullRequest));
        assert!(!github_url("https://github.com/o\u{1b}[2J/r/pull/1", MadeKind::PullRequest));
        assert!(!github_url(&format!("https://github.com/{}/r/pull/1", "a".repeat(40)), MadeKind::PullRequest));
        assert!(!github_url("https://github.com/../../pull/1", MadeKind::PullRequest));
        assert!(github_url("https://github.com/org/.github/issues/4", MadeKind::Issue));
        assert!(!github_url("https://github.com/.org/r/issues/4", MadeKind::Issue));
        assert_eq!(first_line("\u{200b}\nreal"), "real");
        assert_eq!(clean("a\u{2028}b\u{061c}c\u{e0041}d\u{ad}e", 10), "abcde");
    }

    #[test]
    fn iso_times() {
        assert_eq!(iso_ms("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(iso_ms("2026-12-11T14:46:25.123Z"), Some(1_797_000_385_123));
        assert_eq!(iso_ms("2024-02-29T00:00:00.5Z"), Some(1_709_164_800_500));
        for bad in ["", "2026-12-11 14:46:25Z", "2026-13-11T14:46:25Z", "2026-12-11T14:46:25+01:00", "2026-12-11T14:46:25.Z", "2026-02-31T00:00:00Z", "+026-12-11T14:46:25Z"] {
            assert_eq!(iso_ms(bad), None, "{bad}");
        }
    }
}
