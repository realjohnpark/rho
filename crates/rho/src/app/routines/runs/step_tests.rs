//! Covers: what a run does next, live and after the daemon ended under it.
//! Owner: `routines::runs::step`.

use pretty_assertions::assert_eq;

use super::*;
use StoredState::{Done, Failed, NeedsYou, Running, Starting, Waiting};

fn now(state: StoredState) -> Step {
    Step::Now(state, None)
}

#[test]
fn a_run_follows_its_session() {
    let gave_up = || SessionNow::Failed("no model".to_owned());
    let cases = [
        // Starting it is the start's own business, whatever its session says.
        (Starting, SessionNow::Untouched, Step::Stay),
        (Waiting, SessionNow::Missing, Step::Stay),
        (Running, SessionNow::Working, Step::Stay),
        (Running, SessionNow::NeedsYou, now(NeedsYou)),
        (NeedsYou, SessionNow::Working, now(Running)),
        (Running, SessionNow::Completed, now(Done)),
        (
            Running,
            gave_up(),
            Step::Now(Failed, Some("no model".to_owned())),
        ),
        (Running, SessionNow::Missing, deleted()),
        // The daemon is on its way out: the next one goes on with it.
        (Running, SessionNow::Interrupted, Step::Stay),
        // A person took the session further; the run is over.
        (Done, SessionNow::Working, Step::Stay),
        (Failed, SessionNow::Completed, Step::Stay),
    ];
    for (state, session, expected) in cases {
        assert_eq!(
            live(state, session.clone()),
            expected,
            "{state:?} {session:?}"
        );
    }
}

#[test]
fn a_restarted_daemon_starts_a_run_again_only_when_nothing_of_it_was_saved() {
    let cases = [
        (Waiting, None, Step::Stay),
        (Starting, None, Step::StartAnew),
        (Starting, Some(SessionNow::Unsaved), Step::StartAnew),
        // Its prompt was taken, but waited for its place in line.
        (Running, Some(SessionNow::Unsaved), Step::StartAnew),
        (Starting, Some(SessionNow::Untouched), Step::PromptAgain),
        (Starting, Some(SessionNow::Interrupted), Step::PromptAgain),
        (Starting, Some(SessionNow::Completed), Step::PromptAgain),
        (Running, Some(SessionNow::Interrupted), Step::Continue),
        (NeedsYou, Some(SessionNow::Interrupted), Step::Continue),
        (Running, Some(SessionNow::Completed), now(Done)),
        (Running, Some(SessionNow::Missing), deleted()),
        (Done, Some(SessionNow::Interrupted), Step::Stay),
    ];
    for (state, session, expected) in cases {
        assert_eq!(
            after_restart(state, session.clone()),
            expected,
            "{state:?} {session:?}"
        );
    }
}

#[test]
fn a_run_ends_at_the_second_restart_in_a_row_that_found_nothing_new() {
    let first = Progress::default().restarted(3).unwrap();
    assert_eq!(
        first,
        Progress {
            saved: 3,
            stalled: 0
        }
    );
    let stalled = first.restarted(3).unwrap();
    assert_eq!(
        stalled,
        Progress {
            saved: 3,
            stalled: 1
        }
    );
    assert_eq!(stalled.restarted(3), None);
    // Getting further starts the count over.
    assert_eq!(
        stalled.restarted(4),
        Some(Progress {
            saved: 4,
            stalled: 0
        })
    );
}
