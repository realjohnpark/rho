//! A routine's runs: what asks for one, and what becomes of it.
//!
//! [`StartRequest`] is all that a trigger and the runs share. The runs never
//! learn what fired, and a trigger never learns of a session.

mod step;

use rho_protocol::{RoutineId, RoutineProblem};

pub(crate) use step::{after_restart, live, Progress, SessionNow, Step};

/// Asks for one run of a routine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StartRequest {
    pub(crate) routine: RoutineId,
    /// Names what asks, once for each time it asks: a request with a key the
    /// routine was asked with before starts nothing.
    pub(crate) key: String,
    /// What the run is about. Runs about something work beside each other.
    /// Of those about nothing, one works and at most one waits.
    pub(crate) item: Option<ItemRef>,
    /// Given to the run after the routine's own prompt; empty for nothing.
    /// The asker marks text other people wrote as such. A workflow takes its
    /// own inputs alone, and never sees it.
    pub(crate) content: String,
    pub(crate) urgency: Urgency,
}

/// What a run is about, as its asker names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ItemRef(pub(crate) String);

/// Which of the waiting runs starts first. Within one, the oldest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Urgency {
    #[default]
    Normal,
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "for what fires, which nothing does yet")
    )]
    High,
}

/// What came of a [`StartRequest`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[expect(clippy::enum_variant_names, reason = "it was started before, not now")]
pub(crate) enum Started {
    /// Saved: a run starts now, or once the one at work ends, also after a
    /// restart.
    Accepted,
    /// Its key was used before.
    AlreadyStarted,
    Held(HeldReason),
}

/// Why a request starts nothing now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum HeldReason {
    /// The routine is off. Nothing was saved.
    Off,
    /// Saved, and starts once this is settled.
    Problem(RoutineProblem),
}

/// Who asks for a run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Asker {
    /// Something that fired. The routine must be on.
    Trigger,
    /// A person, for a routine that is on or off.
    Person,
}
