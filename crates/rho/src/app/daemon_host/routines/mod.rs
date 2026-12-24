//! The daemon's routines: their runs' sessions, and `rho/routine/*`.
//!
//! The rules and the record are `app::routines`. A run is saved, then its
//! session opens, tagged with the run, and its id is saved, then the session
//! gets its prompt under the run's id as its key. So a daemon that ends
//! anywhere between leaves either a run of which nothing is saved, which
//! starts anew, or one whose session the next daemon finds and goes on with
//! (see `restart.rs`).

mod environment;
mod restart;
mod servers;
mod service;
mod start;
#[cfg(debug_assertions)]
mod test_hold;

use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};

use rho_protocol::{
    ErrorCode, RoutineId, RoutineListResponse, RoutineProblem, RoutineProblemKind, RoutineRunId,
    RoutineTerms, RpcError,
};
use rho_sdk::CancellationToken;
use tokio::sync::{watch, Notify};

pub(super) use service::RoutineCalls;

use super::{jobs::JobRegistry, sessions::Sessions};
use crate::{
    app::{
        routines::{
            runs::{self, Asker, StartRequest, Started},
            store::{RoutineStore, StoreError, StoredRoutine, StoredRun, StoredState},
            terms,
        },
        user_login::UserLogin,
    },
    config::Config,
};

/// How often the routines that are on are checked against what was agreed
/// to, and what stopped one is tried again.
const CHECK_EVERY: Duration = Duration::from_secs(30);

/// How often runs at work are looked at besides each time a job changes: a
/// session whose last turn ended settles without one.
const LOOK_EVERY: Duration = Duration::from_secs(2);

pub(super) struct Routines {
    store: Arc<RoutineStore>,
    sessions: Arc<Sessions>,
    jobs: Arc<JobRegistry>,
    login: Arc<UserLogin>,
    /// Every routine, as clients follow them.
    list: watch::Sender<Arc<RoutineListResponse>>,
    /// Something asked for a run, or one moved on.
    poked: Notify,
    stopping: CancellationToken,
    /// See [`Self::taking_up`].
    taking_up: Mutex<HashSet<RoutineRunId>>,
    /// The last try of the MCP servers that stop a routine.
    tried: Mutex<HashMap<RoutineId, servers::Try>>,
}

impl Routines {
    pub(super) fn new(
        rho_home: &Path,
        sessions: &Arc<Sessions>,
        jobs: &Arc<JobRegistry>,
        login: Arc<UserLogin>,
    ) -> Arc<Self> {
        Arc::new(Self {
            store: Arc::new(RoutineStore::new(&rho_home.join("daemon"))),
            sessions: Arc::clone(sessions),
            jobs: Arc::clone(jobs),
            login,
            list: watch::Sender::new(Arc::default()),
            poked: Notify::new(),
            stopping: sessions.stopping(),
            taking_up: Mutex::default(),
            tried: Mutex::default(),
        })
    }

    /// Takes up the runs the last daemon left, then starts and follows runs
    /// until the daemon starts stopping.
    pub(super) async fn run(self: Arc<Self>) {
        self.take_up_runs().await;
        let mut checked = None::<tokio::time::Instant>;
        loop {
            // Enabled before anything is read, so a change meanwhile wakes
            // the next pass.
            let changed = self.jobs.changed();
            tokio::pin!(changed);
            changed.as_mut().enable();
            if checked.is_none_or(|at| at.elapsed() >= CHECK_EVERY) {
                logged("check the routines", self.check_all().await);
                checked = Some(tokio::time::Instant::now());
            }
            logged("start a routine's runs", self.start_waiting().await);
            let at_work = logged("follow the routines' runs", self.follow_runs().await);
            let at_work = at_work.unwrap_or_default();
            tokio::select! {
                () = changed, if at_work => {}
                () = self.poked.notified() => {}
                () = tokio::time::sleep(LOOK_EVERY), if at_work => {}
                () = tokio::time::sleep(CHECK_EVERY) => {}
                () = self.stopping.cancelled() => return,
            }
        }
    }

    /// Asks for a run: what a trigger calls, and `rho/routine/run`. A run it
    /// accepted starts once, also when the daemon ends right after.
    pub(super) async fn start(
        self: &Arc<Self>,
        request: StartRequest,
        by: Asker,
    ) -> Result<Started, RpcError> {
        let started = self
            .stored(move |store| store.accept(&request, by, unix_now()))
            .await?;
        self.publish().await;
        self.poked.notify_one();
        Ok(started)
    }

    /// Runs `work` on the store, off the async runtime.
    async fn stored<T: Send + 'static>(
        &self,
        work: impl FnOnce(&RoutineStore) -> Result<T, StoreError> + Send + 'static,
    ) -> Result<T, RpcError> {
        let store = Arc::clone(&self.store);
        super::machine::blocking(move || work(&store))
            .await?
            .map_err(|error| match error {
                StoreError::NoRoutine(_) => {
                    RpcError::new(ErrorCode::RoutineNotFound, error.to_string())
                }
                StoreError::Conflict(_) => {
                    RpcError::new(ErrorCode::RoutineInvalid, error.to_string())
                }
                StoreError::Io(_) | StoreError::Sqlite(_) | StoreError::Newer(_) => RpcError::new(
                    ErrorCode::InternalError,
                    format!("could not use the routines' database: {error}"),
                ),
            })
    }

    /// Tells the clients that follow the routines how they are now.
    async fn publish(&self) {
        match self.stored(|store| store.summaries()).await {
            Ok(routines) => {
                self.list.send_if_modified(|current| {
                    let differs = current.routines != routines;
                    if differs {
                        *current = Arc::new(RoutineListResponse::new(routines));
                    }
                    differs
                });
            }
            Err(error) => tracing::warn!(%error, "could not list the routines"),
        }
    }

    /// The config new sessions open with.
    async fn config(&self) -> Result<Arc<Config>, RpcError> {
        let config = self.sessions.settings().config_to_open().await;
        config.map_err(|error| RpcError::new(ErrorCode::ConfigInvalid, error.to_string()))
    }

    /// The terms of `routine` now, or what it names that is missing.
    async fn terms(&self, routine: &StoredRoutine) -> Result<RoutineTerms, String> {
        let config = self.config().await.map_err(|error| error.message)?;
        let definition = routine.definition.clone();
        super::machine::blocking(move || terms::of(&definition, &config))
            .await
            .map_err(|error| error.message)?
    }

    /// What stops `routine` from running unattended: its terms are not
    /// those a person agreed to, or there are none.
    async fn disagreement(&self, routine: &StoredRoutine) -> Option<RoutineProblem> {
        let (kind, text) = match self.terms(routine).await {
            Err(missing) => (RoutineProblemKind::Invalid, missing),
            Ok(terms) if routine.agreed_to(&terms) => return None,
            Ok(_) => (
                RoutineProblemKind::NotAgreed,
                "it changed since it was turned on".to_owned(),
            ),
        };
        Some(RoutineProblem::new(kind, text, unix_now()))
    }

    /// Checks every routine that is on, or stopped.
    async fn check_all(self: &Arc<Self>) -> Result<(), RpcError> {
        for routine in self.stored(|store| store.to_check()).await? {
            self.check(&routine).await?;
        }
        Ok(())
    }

    /// Sets or clears what stops `routine`, as it is now.
    async fn check(self: &Arc<Self>, routine: &StoredRoutine) -> Result<(), RpcError> {
        let problem = match (self.disagreement(routine).await, &routine.problem) {
            (Some(problem), _) => Some(problem),
            (None, Some(problem)) if problem.kind == RoutineProblemKind::McpServer => {
                self.try_servers_again(routine, problem);
                return Ok(());
            }
            // Only its environment is left to have stopped it.
            (None, Some(_)) => self
                .environment(&routine.definition.trust)
                .await
                .err()
                .map(|text| RoutineProblem::new(RoutineProblemKind::Environment, text, unix_now())),
            (None, None) => None,
        };
        self.stop_for(&routine.id, problem).await
    }

    /// Has `problem` stop the routine, or nothing.
    async fn stop_for(
        &self,
        id: &RoutineId,
        problem: Option<RoutineProblem>,
    ) -> Result<(), RpcError> {
        let (routine, new) = (id.clone(), problem.clone());
        let changed = self
            .stored(move |store| store.set_problem(&routine, new))
            .await?;
        if !changed {
            return Ok(());
        }
        match problem {
            Some(problem) => {
                tracing::warn!(routine = %id, kind = ?problem.kind, reason = problem.text, "a routine is stopped");
            }
            None => tracing::info!(routine = %id, "nothing stops the routine any more"),
        }
        self.publish().await;
        Ok(())
    }

    /// Moves each run at work to where its session is now. Returns whether
    /// any is at work.
    async fn follow_runs(&self) -> Result<bool, RpcError> {
        let runs = self.stored(|store| store.at_work()).await?;
        let mut moved = false;
        for run in &runs {
            // One without a session is still being started.
            let Some(session) = &run.session else {
                continue;
            };
            if self.taking_up().contains(&run.id) {
                continue;
            }
            let step = runs::live(run.state, self.sessions.routine_session(session));
            if let runs::Step::Now(state, error) = step {
                self.set_state(run, state, error).await?;
                moved = true;
            }
        }
        if moved {
            self.publish().await;
            // One that ended may let the next start.
            self.poked.notify_one();
        }
        Ok(!runs.is_empty())
    }

    async fn set_state(
        &self,
        run: &StoredRun,
        state: StoredState,
        error: Option<String>,
    ) -> Result<(), RpcError> {
        tracing::info!(routine = %run.routine, run = %run.id, ?state, error, "a routine's run moved on");
        let id = run.id.clone();
        self.stored(move |store| store.set_state(&id, state, error.as_deref(), unix_now()))
            .await
    }
}

fn logged<T>(what: &str, result: Result<T, RpcError>) -> Option<T> {
    result
        .inspect_err(|error| tracing::warn!(%error, "could not {what}"))
        .ok()
}

fn unix_now() -> u64 {
    super::jobs::unix_now()
}
