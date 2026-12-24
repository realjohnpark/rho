//! What a run does next, decided from its state and what the daemon knows of
//! its session.

use super::super::store::StoredState;

/// How many restarts in a row may cut a run short with nothing new saved
/// before it fails, so a run that brings the daemon down ends.
const STALLED_RESTARTS: u32 = 2;

/// What the daemon knows of a run's session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SessionNow {
    /// Nothing is left of it.
    Missing,
    /// It was opened, and never saved anything.
    Unsaved,
    /// Saved, with no turn begun.
    Untouched,
    /// A turn is under way, or something the session waits for is.
    Working,
    /// It asks a person something.
    NeedsYou,
    /// The daemon ended before its work did.
    Interrupted,
    Completed,
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Stay,
    /// It is in this state now, and failed for this reason if it did.
    Now(StoredState, Option<String>),
    /// Waits again, its session forgotten.
    StartAnew,
    /// Sends its session the prompt again, with the key it was sent with.
    PromptAgain,
    /// Has its session go on with the turn that was cut short.
    Continue,
}

fn deleted() -> Step {
    failed("its session was deleted".to_owned())
}

fn failed(reason: String) -> Step {
    Step::Now(StoredState::Failed, Some(reason))
}

/// The next step of a run in `state` while the daemon runs.
pub(crate) fn live(state: StoredState, session: SessionNow) -> Step {
    use StoredState::{Done, Failed, NeedsYou, Running, Starting, Waiting};
    match state {
        // The task that starts it moves it on.
        Waiting | Starting | Done | Failed => return Step::Stay,
        Running | NeedsYou => {}
    }
    let next = match session {
        SessionNow::Missing => return deleted(),
        SessionNow::Failed(reason) => return failed(reason),
        // Only the daemon's end interrupts, so the next daemon decides.
        SessionNow::Interrupted => return Step::Stay,
        SessionNow::Working => Running,
        SessionNow::NeedsYou => NeedsYou,
        // Untouched once a person moved its conversation back to the start.
        SessionNow::Completed | SessionNow::Untouched | SessionNow::Unsaved => Done,
    };
    match next == state {
        true => Step::Stay,
        false => Step::Now(next, None),
    }
}

/// The first step a daemon takes for a run the last one left in `state`,
/// before anything else reaches its session.
pub(crate) fn after_restart(state: StoredState, session: Option<SessionNow>) -> Step {
    use StoredState::{Done, Failed, NeedsYou, Running, Starting, Waiting};
    match (state, session) {
        (Waiting | Done | Failed, _) => Step::Stay,
        // Its first prompt was never saved, so nothing ran.
        (Starting, None | Some(SessionNow::Missing)) => Step::StartAnew,
        (Starting | Running | NeedsYou, Some(SessionNow::Unsaved)) => Step::StartAnew,
        (Starting, Some(_)) => Step::PromptAgain,
        (Running | NeedsYou, None) => deleted(),
        (Running | NeedsYou, Some(SessionNow::Interrupted)) => Step::Continue,
        (Running | NeedsYou, Some(session)) => live(state, session),
    }
}

/// How far a run came by each restart that cut it short.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Progress {
    /// How much its session had saved of its own work at the last one.
    pub(crate) saved: u64,
    /// Restarts in a row before which it saved nothing new.
    pub(crate) stalled: u32,
}

impl Progress {
    /// After another restart, with `saved` now; `None` once it may not go on.
    pub(crate) fn restarted(self, saved: u64) -> Option<Self> {
        let stalled = match saved > self.saved {
            true => 0,
            false => self.stalled + 1,
        };
        (stalled < STALLED_RESTARTS).then_some(Self { saved, stalled })
    }
}

#[cfg(test)]
#[path = "step_tests.rs"]
mod tests;
