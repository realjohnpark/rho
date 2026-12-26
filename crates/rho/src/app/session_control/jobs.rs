//! What the core reads of a daemon's job list to place a session, name it
//! and say what it does. The list of a daemon that ran for weeks is long, and
//! nearly all of it is finished jobs, so each lookup says which it needs.

use std::{future::Future, path::PathBuf};

use rho_protocol::{
    methods::JobListQueried, FinishedJobs, JobKind, JobListQuery, JobState, JobSummary, SessionId,
};

use super::{
    catalog,
    params::WaitResult,
    router::{Reached, Routed},
    ControlError,
};
use crate::caller_context::Workspaces;

/// Where a session works: its workspace, and the project it works for,
/// which for a session in a worktree is the workspace the worktree was
/// added from (`JobSummary::project`), with its job, if one writes it.
pub(super) struct Place {
    pub(super) workspace: PathBuf,
    pub(super) project: PathBuf,
    pub(super) job: Option<JobSummary>,
}

/// The job lists that place a session for a caller held to `workspaces`. A
/// session a subagent began in a worktree has a job of its own once someone
/// opens it, which names no project. A caller held to the project reaches it
/// by the first job, so for such a caller the whole list decides.
pub(super) fn lists_to_place(workspaces: &Workspaces) -> &'static [FinishedJobs] {
    match workspaces {
        Workspaces::Any => UNFINISHED_FIRST,
        Workspaces::Only(_) => &[FinishedJobs::Include],
    }
}

/// Where `session` works: its job's workspace and project, by the first of
/// `lists` that has one, or, for a saved session no daemon has run, the
/// catalog's workspace.
pub(super) async fn place_of(
    daemon: &Reached<'_>,
    session: &SessionId,
    lists: &[FinishedJobs],
) -> Result<Place, ControlError> {
    if let Some(job) = job_of(daemon, session, lists).await? {
        return Ok(Place {
            workspace: job.workspace.clone(),
            project: job.project().to_path_buf(),
            job: Some(job),
        });
    }
    catalog::scan(daemon, /*cwd*/ None, |saved| {
        (&saved.session == session).then(|| Place {
            workspace: saved.cwd.clone(),
            project: saved.cwd,
            job: None,
        })
    })
    .await?
    .ok_or_else(|| {
        let shown = Routed {
            target: daemon.target(),
            session: session.clone(),
        };
        ControlError::UnknownSession(shown.shown())
    })
}

/// `waited`, with its turn's place in line while it is `queued`, which the
/// daemon's job list knows and the session's events do not. A list that
/// fails leaves the place out rather than failing the wait.
pub(super) async fn placed(daemon: &Reached<'_>, mut waited: WaitResult) -> WaitResult {
    if waited.state != JobState::Queued {
        return waited;
    }
    match unfinished_jobs(daemon).await {
        Ok(jobs) => waited.queue = session_job(jobs, &waited.session).and_then(|job| job.queue),
        Err(error) => {
            tracing::warn!(%error, session = %waited.session, "could not read a queued turn's place; waiting without it");
        }
    }
    waited
}

/// The job that writes `session`.
fn session_job(jobs: Vec<JobSummary>, session: &SessionId) -> Option<JobSummary> {
    jobs.into_iter()
        .find(|job| job.kind == JobKind::Session && job.session.as_ref() == Some(session))
}

/// The title of `session`, which `job` writes, if any does, and the job's
/// state, for [`super::SessionControl::now`].
pub(super) async fn title_and_state(
    daemon: &Reached<'_>,
    session: &SessionId,
    job: Option<JobSummary>,
) -> Result<(Option<String>, Option<JobState>), ControlError> {
    let state = job.as_ref().map(|job| job.state);
    let title = match job {
        Some(JobSummary {
            live: Some(live), ..
        }) => live.title,
        Some(job) => catalog::titles(daemon, [(session, job.workspace.as_path())])
            .await
            .remove(session),
        None => catalog::scan(daemon, /*cwd*/ None, |saved| {
            (&saved.session == session).then_some(saved.title)
        })
        .await?
        .flatten(),
    };
    daemon.heard(session, title.clone(), state);
    Ok((title, state))
}

/// `looked_up`, or neither title nor state when it failed.
pub(super) fn or_untitled(
    at: &Routed,
    looked_up: Result<(Option<String>, Option<JobState>), ControlError>,
) -> (Option<String>, Option<JobState>) {
    looked_up.unwrap_or_else(|error| {
        tracing::warn!(%error, session = %at.shown(), "could not look up the session's title; answering without it");
        (None, None)
    })
}

/// The lists to look for a session's job in. A daemon keeps the jobs it
/// finished, and a list costs it time for each, so those are read only when
/// the session is in none of the others.
pub(super) const UNFINISHED_FIRST: &[FinishedJobs] = &[FinishedJobs::Omit, FinishedJobs::Include];

/// The job of `session` on `daemon`, from the first of `lists` that has one.
pub(super) async fn job_of(
    daemon: &Reached<'_>,
    session: &SessionId,
    lists: &[FinishedJobs],
) -> Result<Option<JobSummary>, ControlError> {
    find_job(session, lists, |finished| jobs_of(daemon, finished)).await
}

/// [`job_of`], where `jobs` reads a list.
async fn find_job<Jobs>(
    session: &SessionId,
    lists: &[FinishedJobs],
    jobs: impl Fn(FinishedJobs) -> Jobs,
) -> Result<Option<JobSummary>, ControlError>
where
    Jobs: Future<Output = Result<Vec<JobSummary>, ControlError>>,
{
    for finished in lists {
        let found = jobs(*finished)
            .await?
            .into_iter()
            .find(|job| job.session.as_ref() == Some(session));
        if found.is_some() {
            return Ok(found);
        }
    }
    Ok(None)
}

/// The jobs of `daemon` that are not finished ([`JobSummary::finished`]):
/// each that runs or waits is among them.
pub(super) async fn unfinished_jobs(daemon: &Reached<'_>) -> Result<Vec<JobSummary>, ControlError> {
    jobs_of(daemon, FinishedJobs::Omit).await
}

pub(super) async fn jobs_of(
    daemon: &Reached<'_>,
    finished: FinishedJobs,
) -> Result<Vec<JobSummary>, ControlError> {
    let query = JobListQuery::once(finished);
    Ok(daemon.read::<JobListQueried>(&query).await?.jobs)
}

#[cfg(test)]
#[path = "jobs_tests.rs"]
mod tests;
