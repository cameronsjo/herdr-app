//! The one place that decides a session's next `state` (`SessionPhase`). Every writer
//! reports what it saw as an [`Observed`] event and `SessionManager::observe` applies
//! [`next_state`]; nothing else assigns `state`. A new race fix belongs here, with a row in
//! the table test below.

use crate::sessions::SessionState;

/// What a writer saw happen to a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Observed {
    /// Read back from `sessions.json` at relay start: no child outlives the relay.
    Restored,
    /// The relay is about to spawn (or respawn) the session's child.
    Spawning,
    /// The child is up. `after_handoff`: a handoff back to the UI, whose earlier kill left
    /// the session `Exited`.
    Spawned { after_handoff: bool },
    /// The child exited, was killed, failed to spawn, or its start was refused.
    Gone,
    /// The current child reported its own state (a turn's result, a `session.state`).
    Reported(SessionState),
    /// The child asked for an approval.
    ApprovalAsked,
    /// An approval was answered by the operator, expiry or hang-up (not by the child's
    /// exit), and no other approval for the session is pending.
    ApprovalsCleared,
    /// A prompt reached the child. `alive`: the runtime still has the child.
    /// `spawned`: the prompt started it. `approval_pending`: it has asked for an approval
    /// since the prompt went out.
    PromptSent {
        alive: bool,
        spawned: bool,
        approval_pending: bool,
    },
}

/// The state a session moves to from `current` on `event`; `current` when nothing changes.
pub fn next_state(current: SessionState, event: Observed) -> SessionState {
    use SessionState as S;
    match event {
        Observed::Restored | Observed::Gone => S::Exited,
        Observed::Spawning => S::Starting,
        // A fast child may already have exited or reported work: that state stands.
        Observed::Spawned { after_handoff } => match current {
            S::Starting => S::Idle,
            S::Exited if after_handoff => S::Idle,
            other => other,
        },
        Observed::Reported(state) => state,
        Observed::ApprovalAsked => S::Blocked,
        Observed::ApprovalsCleared if current == S::Blocked => S::Working,
        Observed::ApprovalsCleared => current,
        // A child that exited keeps `Exited` until it is respawned. On a spawn, `Exited`
        // counts only while the runtime agrees the child is gone: another writer (a failed
        // handoff respawn) can leave `Exited` beside a live child.
        Observed::PromptSent { alive, spawned, .. }
            if current == S::Exited && (!spawned || !alive) =>
        {
            current
        }
        // An approval the child raised since the prompt keeps it `Blocked`.
        Observed::PromptSent {
            approval_pending: true,
            ..
        } => current,
        Observed::PromptSent { .. } => S::Working,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use SessionState as S;

    const ALL: [S; 6] = [
        S::Starting,
        S::Idle,
        S::Working,
        S::Blocked,
        S::Done,
        S::Exited,
    ];

    fn prompt(alive: bool, spawned: bool, approval_pending: bool) -> Observed {
        Observed::PromptSent {
            alive,
            spawned,
            approval_pending,
        }
    }

    #[test]
    fn every_transition_from_every_state() {
        // (event, the next state from each of ALL in order)
        let table: Vec<(Observed, [S; 6])> = vec![
            (Observed::Restored, [S::Exited; 6]),
            (Observed::Gone, [S::Exited; 6]),
            (Observed::Spawning, [S::Starting; 6]),
            (
                Observed::Spawned {
                    after_handoff: false,
                },
                [S::Idle, S::Idle, S::Working, S::Blocked, S::Done, S::Exited],
            ),
            (
                Observed::Spawned {
                    after_handoff: true,
                },
                [S::Idle, S::Idle, S::Working, S::Blocked, S::Done, S::Idle],
            ),
            (Observed::Reported(S::Idle), [S::Idle; 6]),
            (Observed::Reported(S::Done), [S::Done; 6]),
            (Observed::ApprovalAsked, [S::Blocked; 6]),
            (
                Observed::ApprovalsCleared,
                [
                    S::Starting,
                    S::Idle,
                    S::Working,
                    S::Working,
                    S::Done,
                    S::Exited,
                ],
            ),
            (
                prompt(true, false, false),
                [
                    S::Working,
                    S::Working,
                    S::Working,
                    S::Working,
                    S::Working,
                    S::Exited,
                ],
            ),
            (
                prompt(false, false, false),
                [
                    S::Working,
                    S::Working,
                    S::Working,
                    S::Working,
                    S::Working,
                    S::Exited,
                ],
            ),
            (
                prompt(true, true, false),
                [
                    S::Working,
                    S::Working,
                    S::Working,
                    S::Working,
                    S::Working,
                    S::Working,
                ],
            ),
            (
                prompt(false, true, false),
                [
                    S::Working,
                    S::Working,
                    S::Working,
                    S::Working,
                    S::Working,
                    S::Exited,
                ],
            ),
            (
                prompt(true, true, true),
                [
                    S::Starting,
                    S::Idle,
                    S::Working,
                    S::Blocked,
                    S::Done,
                    S::Exited,
                ],
            ),
            (
                prompt(true, false, true),
                [
                    S::Starting,
                    S::Idle,
                    S::Working,
                    S::Blocked,
                    S::Done,
                    S::Exited,
                ],
            ),
        ];
        for (event, want) in table {
            for (from, to) in ALL.iter().zip(want) {
                assert_eq!(next_state(*from, event), to, "{from:?} on {event:?}");
            }
        }
    }
}
