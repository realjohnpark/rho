//! What a routine's runs need of their sessions: a prompt nobody attached
//! sends, and going on by itself after the daemon ended under it.
//!
//! A client's session goes on once the client attaches again, since what it
//! runs with never reaches disk (see `restart_resume.rs`). A routine's runs
//! with the login shell's environment, which the daemon can read again.

use std::sync::Arc;

use rho_protocol::{
    self as wire, ClientEnvironment, ErrorCode, IdleWake, MessageOrigin, RpcError,
    SessionMcpInventoryAnswer, SessionMcpParams, SessionNewResponse, SessionPromptParams,
    SessionSetup,
};

use super::{
    engine::Engine,
    reopen::{parse_session, saved_to_read, FirstTurn},
    restart_resume,
    start::Behind,
    store::store_blocking,
    tool_sources::attach_loaded,
    turn::TurnTask,
    worktree::Act,
    OpenWith, SessionJob, Sessions,
};
use crate::{
    app::{
        daemon_host::{
            jobs::{JobId, JobRecord, JobState, TurnEnd},
            wire::session_to_wire,
        },
        routines::runs::SessionNow,
        session_runtime::SessionRuntime,
    },
    caller_context::CallerContext,
    session::Session as StoredSession,
};

/// How a routine's sessions are set up: no client would start the turns
/// their finished background work needs.
pub(in crate::app::daemon_host) fn routine_setup() -> SessionSetup {
    SessionSetup {
        idle_wake: IdleWake::Turn,
        ..SessionSetup::default()
    }
}

impl Sessions {
    /// Prompts a run's session as its routine, which `origin` names, and
    /// returns once the prompt is saved.
    pub(in crate::app::daemon_host) async fn prompt_for_routine(
        &self,
        params: SessionPromptParams,
        origin: MessageOrigin,
    ) -> Result<(), RpcError> {
        self.prompt_from(params.into(), Behind::Routine(origin))
            .await
            .map(drop)
    }

    /// Has a run's saved session go on with the work the daemon's end cut
    /// short, unless a turn of it is under way.
    pub(in crate::app::daemon_host) async fn continue_for_routine(
        &self,
        id: &wire::SessionId,
        environment: &ClientEnvironment,
    ) -> Result<(), RpcError> {
        let with = OpenWith::under(CallerContext::ROOT, environment, routine_setup())?;
        let (session, started) = self
            .enter_session(id, &with, FirstTurn::Daemon, |session, turn| {
                if self.at_work(&session.job) {
                    return Ok(None);
                }
                // This turn takes the place of the one an attach would start.
                self.restart_resumes.take(&session.id);
                self.continue_interrupted(session, turn)
                    .map(Some)
                    .ok_or_else(|| {
                        RpcError::new(
                            ErrorCode::InternalError,
                            "could not continue the turn the daemon's restart interrupted",
                        )
                    })
            })
            .await?;
        if let Some(turn) = started {
            TurnTask {
                session: Arc::clone(&session),
                turn,
                stopping: self.stopping.clone(),
                pull_requests: self.pull_requests.service().clone(),
            }
            .spawn_daemon(restart_resume::resume_turn());
        }
        Ok(())
    }

    /// The MCP servers of session `id`, just opened, once each connected or
    /// failed to.
    pub(in crate::app::daemon_host) async fn mcp_once_started(
        &self,
        id: &wire::SessionId,
    ) -> Result<SessionMcpInventoryAnswer, RpcError> {
        if let Some(session) = self.loaded_session(id).await? {
            let loading = {
                let engine = session.engine.lock().await;
                engine
                    .as_ref()
                    .and_then(Engine::as_rho)
                    .and_then(SessionRuntime::tool_sources_loaded)
            };
            if let Some(loading) = loading {
                loading.await;
                attach_loaded(&session).await;
            }
        }
        self.mcp(SessionMcpParams {
            session: id.clone(),
        })
        .await
    }

    fn at_work(&self, job: &JobId) -> bool {
        self.jobs
            .get(job)
            .is_some_and(|record| record.state.in_progress())
    }

    /// Where the session of a run is, from its job. One the daemon has no
    /// job of was deleted.
    pub(in crate::app::daemon_host) fn routine_session(&self, id: &wire::SessionId) -> SessionNow {
        let Ok(id) = parse_session(id) else {
            return SessionNow::Missing;
        };
        // Its subagents' questions wait for a person too, and leave its job
        // running.
        let asks = self
            .session_live(&id)
            .is_some_and(|live| !live.inputs.is_empty());
        let record = match self.jobs.session_job(&id) {
            SessionJob::New => return SessionNow::Missing,
            SessionJob::Busy(job) => match self.jobs.get(&job) {
                Some(record) => record,
                None => return SessionNow::Missing,
            },
            SessionJob::Last(record) => *record,
        };
        let active = self
            .loaded()
            .get(&id)
            .is_some_and(|session| session.feed.is_active());
        match record.state {
            JobState::WaitingForInput => SessionNow::NeedsYou,
            JobState::Ended(TurnEnd::Interrupted) => SessionNow::Interrupted,
            _ if asks => SessionNow::NeedsYou,
            JobState::Queued | JobState::Running | JobState::Requeued => SessionNow::Working,
            JobState::Ended(_) if active => SessionNow::Working,
            JobState::Idle => SessionNow::Untouched,
            JobState::Ended(TurnEnd::Completed) => SessionNow::Completed,
            JobState::Ended(TurnEnd::Failed(reason)) => SessionNow::Failed(reason),
            JobState::Ended(TurnEnd::Cancelled) => {
                SessionNow::Failed("its turn was cancelled".to_owned())
            }
            JobState::Ended(TurnEnd::TimedOut { .. }) => {
                SessionNow::Failed("its turn ran out of time".to_owned())
            }
        }
    }

    /// Where the session of a run the last daemon left at work is, before
    /// anything of this one reaches it.
    pub(in crate::app::daemon_host) async fn routine_session_left(
        &self,
        id: &wire::SessionId,
    ) -> Result<SessionNow, RpcError> {
        let session = parse_session(id)?;
        let record = match self.jobs.session_job(&session) {
            SessionJob::Last(record) => Some(record),
            SessionJob::New | SessionJob::Busy(_) => None,
        };
        if !self.is_saved(id).await? {
            // A turn that waited for its place in line saved nothing yet.
            let began = record
                .and_then(|record| record.turn)
                .is_some_and(|turn| turn.began);
            return Ok(match began {
                true => SessionNow::Missing,
                false => SessionNow::Unsaved,
            });
        }
        Ok(match self.routine_session(id) {
            SessionNow::Missing => SessionNow::Untouched,
            SessionNow::Completed if self.left_work(record.as_deref()) => SessionNow::Interrupted,
            now => now,
        })
    }

    /// Whether the last daemon's end cut short work that session job
    /// `parent` had started and waited for once its last turn ended, such as
    /// a workflow.
    fn left_work(&self, parent: Option<&JobRecord>) -> bool {
        parent.is_some_and(|parent| {
            self.jobs.list().iter().any(|child| {
                child.parent.as_ref() == Some(&parent.id)
                    && child.state == JobState::Ended(TurnEnd::Interrupted)
                    && child.updated_at >= parent.updated_at
            })
        })
    }

    /// The session opened for run `run`, whether or not anything of it is
    /// saved.
    pub(in crate::app::daemon_host) fn session_of_run(
        &self,
        run: &wire::RoutineRunId,
    ) -> Option<wire::SessionId> {
        let jobs = self.jobs.list();
        let job = jobs
            .iter()
            .find(|job| job.routine.as_ref().is_some_and(|tag| tag.run == *run))?;
        Some(session_to_wire(job.subject.session()?.clone()))
    }

    /// Whether anything of session `id` is saved.
    pub(in crate::app::daemon_host) async fn is_saved(
        &self,
        id: &wire::SessionId,
    ) -> Result<bool, RpcError> {
        let id = parse_session(id)?;
        let rho_home = self.rho_home.clone();
        store_blocking("look the session up", move || {
            StoredSession::file_of(&rho_home, id.as_str()).map(|file| file.is_some())
        })
        .await
    }

    /// How much of its own work session `id` saved: what the agent wrote and
    /// its tools returned, not what it was sent.
    pub(in crate::app::daemon_host) async fn saved_work(
        &self,
        id: &wire::SessionId,
    ) -> Result<u64, RpcError> {
        let stored = saved_to_read(&parse_session(id)?).await?;
        store_blocking("read the session", move || stored.saved_work()).await
    }

    /// Drops `opened`, whose prompt it never took, as if it never opened.
    pub(in crate::app::daemon_host) async fn drop_unprompted(&self, opened: &SessionNewResponse) {
        self.discard_opened(opened).await;
        self.forget_unsaved(&opened.session).await;
    }

    /// Forgets the job of a session nothing was saved of, and its worktree
    /// if cleanup may remove it.
    pub(in crate::app::daemon_host) async fn forget_unsaved(&self, id: &wire::SessionId) {
        let Ok(id) = parse_session(id) else {
            return;
        };
        let SessionJob::Last(record) = self.jobs.session_job(&id) else {
            return;
        };
        self.jobs.remove(&record.id);
        self.prune_worktree(&record, Act::Remove).await;
    }
}
