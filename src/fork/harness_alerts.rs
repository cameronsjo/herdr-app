//! FORK(harness-alerts): programs' own desktop notices, by terminal. A
//! terminal view hands its VT's notices (`crate::vt::HarnessNote`) here with
//! [`push`]; the window takes them on its tick with [`drain`] and folds each
//! into that agent's toast (`src/window/fork_agent_toasts.rs`).

use crate::vt::HarnessNote;
use std::sync::Mutex;

/// Notices waiting for the window, across all terminals; older ones go first.
const MAX_WAITING: usize = 64;

static WAITING: Mutex<Vec<(String, HarnessNote)>> = Mutex::new(Vec::new());

/// Queues the notices of the terminal at `address`.
pub fn push(address: &str, notes: Vec<HarnessNote>) {
    if notes.is_empty() {
        return;
    }
    let mut waiting = WAITING.lock().unwrap_or_else(|e| e.into_inner());
    waiting.extend(notes.into_iter().map(|n| (address.to_owned(), n)));
    let over = waiting.len().saturating_sub(MAX_WAITING);
    waiting.drain(..over);
}

/// Every queued notice, oldest first, with its terminal's address.
pub fn drain() -> Vec<(String, HarnessNote)> {
    std::mem::take(&mut *WAITING.lock().unwrap_or_else(|e| e.into_inner()))
}

/// The line a toast shows for a notice: its title and body, joined.
pub fn line(note: &HarnessNote) -> String {
    match (note.title.is_empty(), note.body.is_empty()) {
        (false, false) => format!("{}: {}", note.title, note.body),
        (true, _) => note.body.clone(),
        (false, true) => note.title.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(title: &str, body: &str) -> HarnessNote {
        HarnessNote { title: title.into(), body: body.into() }
    }

    #[test]
    fn a_notice_reads_as_one_line() {
        assert_eq!(line(&note("Codex", "Approve a command")), "Codex: Approve a command");
        assert_eq!(line(&note("", "Claude needs your permission")), "Claude needs your permission");
        assert_eq!(line(&note("Done", "")), "Done");
    }

    #[test]
    fn the_queue_keeps_order_and_a_bound() {
        drain();
        push("t1", vec![note("", "a")]);
        push("t2", vec![]);
        push("t2", vec![note("", "b")]);
        assert_eq!(drain(), [("t1".to_owned(), note("", "a")), ("t2".to_owned(), note("", "b"))]);
        push("t1", (0..MAX_WAITING + 3).map(|i| note("", &i.to_string())).collect());
        let got = drain();
        assert_eq!(got.len(), MAX_WAITING);
        assert_eq!(got[0].1.body, "3");
    }
}
