//! Starting a run: its session opens as the routine says, with nobody
//! attached, and gets the routine's prompt.

use std::sync::Arc;

use rho_protocol::{
    ClientEnvironment, ContentBlock, ErrorCode, IdempotencyKey, MessageOrigin, PromptAuthor,
    RoutineProblem, RoutineProblemKind, RoutineTag, RoutineTask, RpcError, SessionId,
    SessionNewParams, SessionNewQuery, SessionNewResponse, SessionPromptParams,
};

use super::{unix_now, Routines};
use crate::app::{
    daemon_host::sessions::{routine_setup, Opener},
    routines::store::{StoredRoutine, StoredRun, StoredState},
};

/// Why a run did not start.
enum NotStarted {
    /// The routine is stopped: the run waits until it is not.
    Stopped(RoutineProblem),
    Failed(RpcError),
}

impl From<RpcError> for NotStarted {
    fn from(error: RpcError) -> Self {
        Self::Failed(error)
    }
}

impl Routines {
    /// Starts every waiting run that may, each in a task of its own, since
    /// one may take its login shell's time.
    pub(super) async fn start_waiting(self: &Arc<Self>) -> Result<(), RpcError> {
        while let Some(run) = self.stored(|store| store.claim_next(unix_now())).await? {
            self.publish().await;
            tokio::spawn(Arc::clone(self).start_run(run));
        }
        Ok(())
    }

    async fn start_run(self: Arc<Self>, run: StoredRun) {
        let result = self.open_and_prompt(&run).await;
        self.settle_start(&run, result).await;
    }

    async fn settle_start(&self, run: &StoredRun, result: Result<(), NotStarted>) {
        let settled = match result {
            Ok(()) => self.set_state(run, StoredState::Running, None).await,
            // The next daemon takes the run up where this one left it.
            Err(NotStarted::Failed(_)) if self.stopping.is_cancelled() => return,
            Err(NotStarted::Failed(error)) => {
                self.set_state(run, StoredState::Failed, Some(error.message))
                    .await
            }
            Err(NotStarted::Stopped(problem)) => {
                let stopped = self.stop_for(&run.routine, Some(problem)).await;
                let id = run.id.clone();
                stopped.and(self.stored(move |store| store.release(&id)).await)
            }
        };
        super::logged("settle a routine's run", settled);
        self.publish().await;
        self.poked.notify_one();
    }

    async fn open_and_prompt(&self, run: &StoredRun) -> Result<(), NotStarted> {
        let id = run.routine.clone();
        let routine = self.stored(move |store| store.get(&id)).await?;
        if let Some(problem) = self.disagreement(&routine).await {
            return Err(NotStarted::Stopped(problem));
        }
        let environment = self
            .environment(&routine.definition.trust)
            .await
            .map_err(|text| {
                let kind = RoutineProblemKind::Environment;
                NotStarted::Stopped(RoutineProblem::new(kind, text, unix_now()))
            })?;
        let mut tag = RoutineTag::new(run.routine.clone(), run.id.clone());
        tag.item = run.item.as_ref().map(|item| item.0.clone());
        let opened = self.open(&routine, tag, environment.clone()).await?;
        let session = opened.session.clone();
        #[cfg(debug_assertions)]
        super::test_hold::at("opened").await;
        let saved = {
            let (run, session) = (run.id.clone(), session.clone());
            self.stored(move |store| store.set_session(&run, Some(&session)))
                .await
        };
        #[cfg(debug_assertions)]
        super::test_hold::at("saved").await;
        let prompted = match saved {
            Ok(()) => {
                self.prompt_once_ready(&routine, run, environment, &session)
                    .await
            }
            Err(error) => Err(error.into()),
        };
        // One that never took its prompt would show as an empty session.
        if prompted.is_err() && !self.stopping.is_cancelled() {
            if let Ok(false) = self.sessions.is_saved(&opened.session).await {
                self.sessions.drop_unprompted(&opened).await;
                let run = run.id.clone();
                self.stored(move |store| store.set_session(&run, None))
                    .await?;
            }
        }
        #[cfg(debug_assertions)]
        super::test_hold::at("prompted").await;
        prompted
    }

    /// Prompts the run's new session, once the MCP servers it needs
    /// connected.
    async fn prompt_once_ready(
        &self,
        routine: &StoredRoutine,
        run: &StoredRun,
        environment: ClientEnvironment,
        session: &SessionId,
    ) -> Result<(), NotStarted> {
        let needed = &routine.definition.mcp_servers;
        if let Some(problem) = self.not_ready_in(session, needed).await? {
            return Err(NotStarted::Stopped(problem));
        }
        Ok(self
            .prompt(routine, run, session.clone(), environment)
            .await?)
    }

    /// Opens a session as `routine` says, tagged `tag`.
    pub(super) async fn open(
        &self,
        routine: &StoredRoutine,
        tag: RoutineTag,
        environment: ClientEnvironment,
    ) -> Result<SessionNewResponse, RpcError> {
        let definition = &routine.definition;
        let params = SessionNewParams {
            cwd: definition.folder.clone(),
            environment,
            agent: definition.agent.clone(),
            setup: routine_setup(),
            parent: None,
            grant: None,
            worktree: definition.worktree,
        };
        let mut query = SessionNewQuery::from(params);
        query.permission_mode = definition.permission_mode;
        self.sessions
            .open_new_for(query, Opener::Routine(tag))
            .await
    }

    /// Sends the run's prompt to its session, under the run's id as its key:
    /// one the session took before starts nothing.
    pub(super) async fn prompt(
        &self,
        routine: &StoredRoutine,
        run: &StoredRun,
        session: SessionId,
        environment: ClientEnvironment,
    ) -> Result<(), RpcError> {
        let (text, author) = message(&routine.definition.task, &run.content)?;
        let params = SessionPromptParams {
            author,
            session,
            content: vec![ContentBlock::Text { text }],
            timeout_ms: None,
            environment,
            idempotency_key: Some(IdempotencyKey::new(run.id.as_str())),
            grant: None,
        };
        let origin = MessageOrigin::routine(routine.id.clone(), routine.definition.title.clone());
        self.sessions.prompt_for_routine(params, origin).await
    }
}

/// What a run of `task` is sent, with what its request brought.
fn message(task: &RoutineTask, content: &str) -> Result<(String, PromptAuthor), RpcError> {
    match task {
        RoutineTask::Prompt { text, .. } if content.is_empty() => {
            Ok((text.clone(), PromptAuthor::Person))
        }
        RoutineTask::Prompt { text, .. } => {
            Ok((format!("{text}\n\n{content}"), PromptAuthor::Person))
        }
        // Nobody typed it, and a workflow takes its inputs alone.
        RoutineTask::Workflow { name, inputs, .. } => {
            let inputs = serde_json::to_string(inputs).expect("workflow inputs are JSON");
            Ok((format!("/workflow:{name} {inputs}"), PromptAuthor::Client))
        }
        // `RoutineTask` is non-exhaustive, and saving one refuses others.
        _ => Err(RpcError::new(
            ErrorCode::RoutineInvalid,
            "this rho does not know what the routine does",
        )),
    }
}
