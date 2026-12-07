//! FORK(astrolabe): what an approval card shows beside the request (CAM-2611):
//! the folder the agent runs in ("Runs in") and the agent's last lines ("Last
//! from"). The lines are display only. The folder is display only under
//! `shown` contract v2; under v3 an Approve vouches for it, so it is drawn in
//! full ([`runs_in_full`]). Every string is escaped with
//! `astrolabe_card::visible` and [`calm`]ed where it is drawn.
//!
//! `cwd` and `lastLines` come from the relay's `state.json` item. That file is
//! writable by any process running as the person, and `lastLines` is the
//! agent's own text, so both are read as untrusted: capped here, escaped when
//! drawn, never rendered as markdown or a link. The branch is not shown yet:
//! it should come from the core's record of the agent's terminal, which the
//! card can't name until attribution (plan step H2).

use serde_json::Value;
use std::path::Path;
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};

/// Most "Last from" lines drawn (the relay sends at most this many).
pub const LAST_LINES_MAX: usize = 3;
/// Most characters of one "Last from" line; a longer line ends in "…".
pub const LAST_LINE_CHARS: usize = 200;
/// Most characters of a folder shown in "Runs in" (one line of the card); a
/// longer one starts with "…", so its end stays.
const CWD_CHARS: usize = 90;
/// Most combining marks drawn after one character; [`calm`] escapes the rest.
const MARKS_PER_CHAR: usize = 2;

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
    let lines: Vec<&str> = item.get("lastLines").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).filter(|l| !l.trim().is_empty()).collect()).unwrap_or_default();
    let skip = lines.len().saturating_sub(LAST_LINES_MAX);
    lines[skip..].iter().map(|l| cap_end(l, LAST_LINE_CHARS)).collect()
}

/// `cwd` with the home folder as `~` (only a whole path component matches),
/// never cut: what "Runs in" draws when an Approve vouches for it (`shown` v3).
pub fn runs_in_full(cwd: &str, home: Option<&Path>) -> String {
    let home = home.and_then(Path::to_str).map(|h| h.trim_end_matches('/')).filter(|h| !h.is_empty());
    match home {
        Some(h) if cwd == h => "~".to_owned(),
        Some(h) if cwd.strip_prefix(h).is_some_and(|rest| rest.starts_with('/')) => format!("~{}", &cwd[h.len()..]),
        _ => cwd.to_owned(),
    }
}

/// Longest folder an Approve can vouch for: drawn in full, a longer one
/// would push the buttons out of the panel, so Approve says why instead.
pub const CWD_VOUCH_CHARS: usize = 1024;

/// `s` with every space but a plain inner one written as an escape
/// (`\u{a0}`, the form `astrolabe_card::visible` uses): a no-break space,
/// a wide space or a trailing space would look like a plain one, or like
/// nothing.
pub fn plain_spaces(s: &str) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(s.len());
    let last = s.char_indices().last().map(|(i, _)| i);
    for (i, c) in s.char_indices() {
        if c.is_whitespace() && (c != ' ' || Some(i) == last) {
            let _ = write!(out, "\\u{{{:x}}}", c as u32);
        } else {
            out.push(c);
        }
    }
    out
}

/// [`runs_in_full`] on one line: a long path is cut at its start so its end stays.
pub fn runs_in(cwd: &str, home: Option<&Path>) -> String {
    let short = runs_in_full(cwd, home);
    let n = short.chars().count();
    if n <= CWD_CHARS {
        return short;
    }
    format!("…{}", short.chars().skip(n - (CWD_CHARS - 1)).collect::<String>())
}

/// `s` with at most [`MARKS_PER_CHAR`] combining marks drawn after each base
/// character: a longer run could draw outside its line, over the rows around
/// it. Each extra mark is written as an escape (`\u{301}`, the form
/// `astrolabe_card::visible` uses), so no character goes missing.
pub fn calm(s: &str) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(s.len());
    let mut run = 0;
    for c in s.chars() {
        if matches!(c.general_category_group(), GeneralCategoryGroup::Mark) {
            run += 1;
            if run > MARKS_PER_CHAR {
                let _ = write!(out, "\\u{{{:x}}}", c as u32);
                continue;
            }
        } else {
            run = 0;
        }
        out.push(c);
    }
    out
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
        let item = json!({"lastLines": ["a", 1, "b", "c", " ", "d"]});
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
    fn odd_spaces_are_escaped() {
        assert_eq!(plain_spaces("/w/my app"), "/w/my app");
        assert_eq!(plain_spaces("/w/app "), "/w/app\\u{20}");
        assert_eq!(plain_spaces("/w/a\u{a0}b\u{3000}"), "/w/a\\u{a0}b\\u{3000}");
    }

    #[test]
    fn runs_in_full_never_cuts() {
        let deep = format!("/Users/op/{}/end", "d".repeat(CWD_CHARS * 2));
        let got = runs_in_full(&deep, Some(Path::new("/Users/op")));
        assert_eq!(got, format!("~/{}/end", "d".repeat(CWD_CHARS * 2)));
        assert_eq!(runs_in_full("/Users/operator", Some(Path::new("/Users/op"))), "/Users/operator");
    }

    #[test]
    fn calm_keeps_two_marks_per_character() {
        let piled = format!("a{}b\u{301}c", "\u{301}".repeat(4));
        assert_eq!(calm(&piled), "a\u{301}\u{301}\\u{301}\\u{301}b\u{301}c");
        assert_eq!(calm("plain"), "plain");
    }
}
