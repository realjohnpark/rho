use std::{cell::RefCell, path::PathBuf};

use futures_util::FutureExt as _;
use pretty_assertions::assert_eq;
use rho_protocol::{FinishedJobs, JobListResponse, JobState, JobSummary, SessionId};

use super::{find_job, lists_to_place};
use crate::caller_context::Workspaces;

fn find(session: &str, workspaces: &Workspaces) -> (Option<JobSummary>, Vec<FinishedJobs>) {
    let asked = RefCell::new(Vec::new());
    let found = find_job(
        &SessionId::new(session),
        lists_to_place(workspaces),
        |finished| {
            asked.borrow_mut().push(finished);
            std::future::ready(Ok(list().listed(finished).jobs))
        },
    )
    .now_or_never()
    .unwrap()
    .unwrap();
    (found, asked.into_inner())
}

fn list() -> JobListResponse {
    let job = |id: &str, session: &str, state: &str| {
        serde_json::json!({
            "id": id, "kind": "session", "session": session, "state": state,
            "workspace": "/work", "created_at": 0, "updated_at": 0,
        })
    };
    serde_json::from_value(serde_json::json!({"jobs": [
        job("1", "reopened", "completed"),
        job("2", "done", "completed"),
        job("3", "working", "running"),
        job("4", "reopened", "waiting_for_input"),
        {
            "id": "5", "kind": "subagent", "session": "subagents", "state": "completed",
            "workspace": "/trees/5", "created_at": 0, "updated_at": 0,
            "worktree": {"origin": "/project", "path": "/trees/5", "branch": "five"},
        },
        {
            "id": "6", "kind": "session", "session": "subagents", "state": "running",
            "workspace": "/trees/5", "created_at": 1, "updated_at": 1,
        },
    ]}))
    .unwrap()
}

// Covers: a daemon keeps thousands of finished jobs, and each call on a
// session reads its job. That must not list the finished ones for a session
// still at work, must still find a finished one, and must take the job that
// writes a session over an earlier one of it.
// Owner: session control.
#[test]
fn a_session_at_work_is_found_without_the_finished_jobs() {
    use FinishedJobs::{Include, Omit};

    let find = |session: &str| {
        let (found, asked) = find(session, &Workspaces::Any);
        (found.map(|job| (job.id.to_string(), job.state)), asked)
    };
    let job = |id: &str, state: JobState| Some((id.to_owned(), state));

    assert_eq!(find("working"), (job("3", JobState::Running), vec![Omit]));
    assert_eq!(
        find("reopened"),
        (job("4", JobState::WaitingForInput), vec![Omit])
    );
    assert_eq!(
        find("done"),
        (job("2", JobState::Completed), vec![Omit, Include])
    );
    assert_eq!(find("unknown"), (None, vec![Omit, Include]));
}

// Covers: a caller held to a project must keep reaching a session that a
// subagent began in a worktree of it, once the session runs under a job of
// its own, which doesn't name the project.
// Owner: session control.
#[test]
fn a_caller_held_to_a_project_reaches_what_its_subagent_began() {
    let project = PathBuf::from("/project");
    let (job, _) = find("subagents", &Workspaces::Only(vec![project.clone()]));
    assert_eq!(job.unwrap().project(), project);
}
