//! FORK(harness-alerts): programs' own desktop notices, by terminal. A
//! terminal view hands its VT's notices (`crate::vt::HarnessNote`) here with
//! [`push`]; the window takes them on its tick with [`drain`] and folds each
//! into that agent's toast (`src/window/fork_agent_toasts.rs`).

use crate::vt::HarnessNote;
use std::sync::Mutex;

/// Notices waiting for the window, across all terminals; older ones go first.
const MAX_WAITING: usize = 64;

/// The queue itself, apart from the global so tests own one.
#[derive(Default)]
struct Waiting(Vec<(String, HarnessNote)>);

impl Waiting {
    fn push(&mut self, address: &str, notes: Vec<HarnessNote>) {
        self.0.extend(notes.into_iter().map(|n| (address.to_owned(), n)));
        let over = self.0.len().saturating_sub(MAX_WAITING);
        self.0.drain(..over);
    }

    fn drain(&mut self) -> Vec<(String, HarnessNote)> {
        std::mem::take(&mut self.0)
    }
}

static WAITING: Mutex<Waiting> = Mutex::new(Waiting(Vec::new()));

/// Queues the notices of the terminal at `address`.
pub fn push(address: &str, notes: Vec<HarnessNote>) {
    if !notes.is_empty() {
        WAITING.lock().unwrap_or_else(|e| e.into_inner()).push(address, notes);
    }
}

/// Every queued notice, oldest first, with its terminal's address.
pub fn drain() -> Vec<(String, HarnessNote)> {
    WAITING.lock().unwrap_or_else(|e| e.into_inner()).drain()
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
        let mut q = Waiting::default();
        q.push("t1", vec![note("", "a")]);
        q.push("t2", vec![note("", "b")]);
        assert_eq!(q.drain(), [("t1".to_owned(), note("", "a")), ("t2".to_owned(), note("", "b"))]);
        q.push("t1", (0..MAX_WAITING + 3).map(|i| note("", &i.to_string())).collect());
        let got = q.drain();
        assert_eq!(got.len(), MAX_WAITING);
        assert_eq!(got[0].1.body, "3");
        assert!(q.drain().is_empty());
    }
}
