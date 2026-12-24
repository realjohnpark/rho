//! The runs the last daemon left at work, taken up as this one starts.

use std::{
    collections::HashSet,
    sync::{Arc, MutexGuard, PoisonError},
};

use rho_protocol::{
    ClientEnvironment, ErrorCode, RoutineProblem, RoutineProblemKind, RoutineRunId, RpcError,
};

use super::{logged, unix_now, Routines, CHECK_EVERY};
use crate::app::routines::{
    runs::{self, SessionNow, Step},
    store::{StoredRun, StoredState},
};

const UNFINISHED: &str = "rho restarted twice while it ran, and it got no further in between";

impl Routines {
    /// Takes up each run the last daemon left at work, side by side: one may
    /// wait for the login shell.
    pub(super) async fn take_up_runs(self: &Arc<Self>) {
        let Some(runs) = logged(
            "read the routines' runs",
            self.stored(|s| s.at_work()).await,
        ) else {
            return;
        };
        self.taking_up()
            .extend(runs.iter().map(|run| run.id.clone()));
        for run in runs {
            let routines = Arc::clone(self);
            tokio::spawn(async move {
                logged("take up a routine's run", routines.take_up(&run).await);
                routines.taking_up().remove(&run.id);
                routines.publish().await;
                routines.poked.notify_one();
            });
        }
    }

    /// The runs being taken up, which nothing else may move on: their
    /// sessions read as ended until they go on.
    pub(super) fn taking_up(&self) -> MutexGuard<'_, HashSet<RoutineRunId>> {
        self.taking_up
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    async fn take_up(&self, run: &StoredRun) -> Result<(), RpcError> {
        let mut run = run.clone();
        // An agent on another runtime saves its session as it opens, before
        // the run may name it.
        if run.session.is_none() {
            run.session = self.sessions.session_of_run(&run.id);
            if let Some(session) = run.session.clone() {
                let id = run.id.clone();
                self.stored(move |store| store.set_session(&id, Some(&session)))
                    .await?;
            }
        }
        let run = &run;
        let now = match &run.session {
            None => None,
            Some(session) => Some(self.sessions.routine_session_left(session).await?),
        };
        let step = runs::after_restart(run.state, now);
        tracing::info!(routine = %run.routine, run = %run.id, ?step, "taking up a routine's run");
        let done = match step {
            Step::Stay => return Ok(()),
            Step::Now(state, error) => return self.set_state(run, state, error).await,
            Step::StartAnew => {
                if let Some(session) = &run.session {
                    self.sessions.forget_unsaved(session).await;
                }
                let id = run.id.clone();
                return self.stored(move |store| store.release(&id)).await;
            }
            Step::PromptAgain => self.prompt_again(run).await,
            Step::Continue => self.go_on(run).await,
        };
        match done {
            Ok(()) => self.set_state(run, StoredState::Running, None).await,
            Err(_) if self.stopping.is_cancelled() => Ok(()),
            Err(error) => {
                self.set_state(run, StoredState::Failed, Some(error.message))
                    .await
            }
        }
    }

    /// Sends the prompt again. A session whose turn had begun starts no
    /// other for it, and goes on with that one.
    async fn prompt_again(&self, run: &StoredRun) -> Result<(), RpcError> {
        let Some(session) = run.session.clone() else {
            return Ok(());
        };
        let id = run.routine.clone();
        let routine = self.stored(move |store| store.get(&id)).await?;
        let environment = self.environment_of(run).await?;
        self.prompt(&routine, run, session.clone(), environment)
            .await?;
        match self.sessions.routine_session(&session) {
            SessionNow::Interrupted => self.go_on(run).await,
            _ => Ok(()),
        }
    }

    async fn go_on(&self, run: &StoredRun) -> Result<(), RpcError> {
        let Some(session) = &run.session else {
            return Ok(());
        };
        let saved = self.sessions.saved_work(session).await?;
        let Some(progress) = run.progress.restarted(saved) else {
            return Err(RpcError::new(ErrorCode::InternalError, UNFINISHED));
        };
        let id = run.id.clone();
        self.stored(move |store| store.set_progress(&id, progress))
            .await?;
        let environment = self.environment_of(run).await?;
        self.sessions
            .continue_for_routine(session, &environment)
            .await
    }

    /// What `run`'s session opens with. While the login shell gives nothing,
    /// or an MCP server it needs is not ready, the routine is stopped, and
    /// this waits: the run did nothing wrong.
    async fn environment_of(&self, run: &StoredRun) -> Result<ClientEnvironment, RpcError> {
        let mut stopped = false;
        loop {
            let id = run.routine.clone();
            let routine = self.stored(move |store| store.get(&id)).await?;
            // The routines' checks try its servers again.
            let tried_elsewhere = stopped
                && routine
                    .problem
                    .as_ref()
                    .is_some_and(|problem| problem.kind == RoutineProblemKind::McpServer);
            if tried_elsewhere {
                self.wait_to_check().await?;
                continue;
            }
            // What it was agreed to with, not what its record says since.
            let agreed = routine.agreed.as_ref();
            let trust = agreed.map(|terms| terms.trust.as_slice());
            let needed = agreed.map(|terms| terms.mcp_servers.as_slice());
            let needed = needed.unwrap_or_default();
            let problem = match self.environment(trust.unwrap_or_default()).await {
                Ok(environment) => match self.not_ready(&routine, needed, &environment).await? {
                    None => return Ok(environment),
                    Some(problem) => problem,
                },
                Err(text) => RoutineProblem::new(RoutineProblemKind::Environment, text, unix_now()),
            };
            // What a person has to settle first stays what the list shows.
            let replaces = routine.problem.is_none_or(|current| {
                [
                    RoutineProblemKind::Environment,
                    RoutineProblemKind::McpServer,
                ]
                .contains(&current.kind)
            });
            if replaces {
                self.stop_for(&run.routine, Some(problem)).await?;
            }
            stopped = true;
            self.wait_to_check().await?;
        }
    }

    async fn wait_to_check(&self) -> Result<(), RpcError> {
        tokio::select! {
            () = tokio::time::sleep(CHECK_EVERY) => Ok(()),
            () = self.stopping.cancelled() => {
                Err(RpcError::new(ErrorCode::DaemonStopping, "the daemon stops"))
            }
        }
    }
}
