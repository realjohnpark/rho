//! Covers: which servers keep a run from starting, when a person has to
//! know, and how often they are tried.
//! Owner: `daemon_host::routines::servers`.

use pretty_assertions::assert_eq;

use super::*;

const NOW: u64 = 1_000;

fn server(state: RoutineMcpState) -> RoutineMcpServer {
    is("tickets", state, /*error*/ None)
}

#[test]
fn a_person_is_needed_at_once_unless_every_server_may_recover() {
    use RoutineMcpState::{Failed, NeedsLogin, NeedsSecret, NotConfigured, Ready};
    let later = Some(NOW + RECOVERS_WITHIN);
    for (states, needs_you_at) in [
        (vec![], None),
        (vec![Ready, Ready], None),
        (vec![Ready, Failed], later),
        (vec![Failed, NeedsSecret], Some(NOW)),
        (vec![NeedsLogin], Some(NOW)),
        (vec![NotConfigured], Some(NOW)),
    ] {
        let servers: Vec<_> = states.iter().copied().map(server).collect();
        let problem = problem_of(&servers, NOW);
        let at = problem.map(|problem| problem.needs_you_at);
        assert_eq!(at, needs_you_at, "{states:?}");
    }
    // One nobody started is not ready.
    assert!(problem_of(&[RoutineMcpServer::new("tickets")], NOW).is_some());
}

#[test]
fn a_server_that_does_not_start_is_tried_ever_more_seldom() {
    let settle = RoutineProblem::new(RoutineProblemKind::McpServer, "signed out", NOW);
    assert!(due(&settle, Some(Try::Ended(NOW)), NOW));
    assert!(!due(&settle, Some(Try::UnderWay), NOW));

    let down = settle.after(RECOVERS_WITHIN);
    let mut tried = None;
    let mut waits = Vec::new();
    let mut last = NOW;
    for now in NOW..NOW + 3_000 {
        if due(&down, tried, now) {
            waits.push(now - last);
            tried = Some(Try::Ended(now));
            last = now;
        }
    }
    assert_eq!(waits, [60, 60, 120, 240, 480, 900, 900]);
    // One tried for an earlier problem waits as the first time.
    assert!(!due(&down, Some(Try::Ended(NOW - 500)), NOW + 59));
    assert!(due(&down, Some(Try::Ended(NOW - 500)), NOW + 60));
}

#[test]
fn a_server_that_exited_says_what_it_wrote_last() {
    let exited = McpProbeOutcome::Exited {
        exit_code: Some(3),
        stderr_tail: Some("starting\nno such module\n\n".into()),
    };
    let expected = Some("it exited with code 3: no such module".to_owned());
    assert_eq!(probed("tickets", exited).error, expected);
}
